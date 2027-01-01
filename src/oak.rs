//! Lessons from Oak National Academy's official Curriculum API.
//!
//! Terms, read on 2026-12-28 (version of 8 September 2026): lesson content, including video, may be
//! copied, adapted and distributed under the Open Government Licence v3.0, with a fixed attribution
//! sentence and a link to the licence. Third-party material keeps its own licence. The limit is
//! 1000 requests per hour.
//! <https://www.thenational.academy/legal/terms-and-conditions-api-version>

use crate::media;
use crate::quiz::{Answer, Choice, Image, Mistake, Question, Quiz};
use crate::source::{Entry, Lesson, Source};
use anyhow::{anyhow, bail, Context, Result};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::http::{header, HeaderMap, Response};
use ureq::{Agent, Body};

pub const API: &str = "https://open-api.thenational.academy/api/v1";
pub const KEY_VARIABLE: &str = "OAK_API_KEY";
const LICENCE: &str = "Open Government Licence v3.0";
const LICENCE_URL: &str =
    "https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/";
const PAGE: usize = 300;
const TRIES: u32 = 4;
/// Labels in quiz pictures stay readable at this size, for about 5 KB each.
const PICTURE: u32 = 480;

/// Never shown, not even in debug output.
struct Key(String);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("(hidden)")
    }
}

#[derive(Debug)]
pub struct Oak {
    api: String,
    key: Key,
    /// Follows no redirects, so that the key is never sent to another server.
    agent: Agent,
    /// For the server that holds the videos. Knows nothing about the key.
    downloads: Agent,
    key_stage: String,
    subject: String,
    /// Waiting time after a failed try. Shorter in tests.
    pause: Duration,
    /// School year of each unit, which takes a separate request.
    years: Mutex<HashMap<String, String>>,
    /// Starter and exit quiz of every lesson. One request brings 300 lessons.
    questions: Mutex<Option<HashMap<String, Questions>>>,
    /// From lesson summaries that were already fetched.
    notes: Mutex<HashMap<String, Notes>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UnitLessons {
    unit_slug: String,
    unit_title: String,
    lessons: Vec<LessonName>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LessonName {
    lesson_slug: String,
    lesson_title: String,
}

#[derive(Deserialize)]
struct UnitSummary {
    /// A number, or text such as "All years".
    year: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    lesson_title: String,
    canonical_url: String,
    subject_title: String,
    content_guidance: Option<Vec<Guidance>>,
    supervision_level: Option<String>,
    #[serde(flatten)]
    notes: Notes,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Notes {
    key_learning_points: Option<Vec<KeyPoint>>,
    misconceptions_and_common_mistakes: Option<Vec<Misconception>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyPoint {
    key_learning_point: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Misconception {
    misconception: String,
    #[serde(default)]
    response: String,
}

/// Questions stay unread until their lesson needs them, so that one strange question cannot spoil
/// the answer for 300 lessons.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Questions {
    lesson_slug: String,
    #[serde(default)]
    starter_quiz: Vec<Value>,
    #[serde(default)]
    exit_quiz: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guidance {
    content_guidance_label: String,
}

#[derive(Deserialize)]
struct Assets {
    #[serde(default)]
    attribution: Vec<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Transcript {
    vtt: String,
}

impl Oak {
    pub fn new(key_stage: &str, subject: &str) -> Result<Self> {
        let key = std::env::var(KEY_VARIABLE).unwrap_or_default();
        if key.trim().is_empty() {
            bail!(
                "no Oak API key. Request one at https://open-api.thenational.academy/ and set the \
                 environment variable {KEY_VARIABLE}"
            );
        }
        Ok(Self::at(API, key.trim(), key_stage, subject, Duration::from_secs(5)))
    }

    /// For tests against a local server.
    pub fn at(api: &str, key: &str, key_stage: &str, subject: &str, pause: Duration) -> Self {
        // Without time limits, one silent connection could stop a run that takes days.
        let patient = || {
            Agent::config_builder()
                .timeout_connect(Some(Duration::from_secs(20)))
                .timeout_per_read(Some(Duration::from_secs(60)))
                .user_agent("onebar")
        };
        let agent = patient().max_redirects(0).http_status_as_error(false).build().into();
        Self {
            api: api.trim_end_matches('/').to_owned(),
            key: Key(key.to_owned()),
            agent,
            downloads: patient().build().into(),
            key_stage: key_stage.to_owned(),
            subject: subject.to_owned(),
            pause,
            years: Mutex::default(),
            questions: Mutex::default(),
            notes: Mutex::default(),
        }
    }

    /// Asks the API, waiting when the hourly limit is reached and trying again after short failures.
    fn ask(&self, path: &str) -> Result<Response<Body>> {
        let mut problem = anyhow!("not tried");
        for attempt in 0..TRIES {
            let sent = self
                .agent
                .get(format!("{}{path}", self.api))
                .header(header::AUTHORIZATION, format!("Bearer {}", self.key.0))
                .call();
            let mut response = match sent {
                Ok(r) => r,
                Err(e) => {
                    problem = anyhow!("{e}");
                    sleep(self.pause * 2u32.pow(attempt));
                    continue;
                }
            };
            let status = response.status().as_u16();
            match status {
                200..=399 => return Ok(response),
                429 => {
                    problem = anyhow!("hourly request limit reached");
                    let wait = until_reset(response.headers()).unwrap_or(self.pause * 12);
                    if wait.as_secs() > 60 {
                        println!("Oak's hourly limit is reached; waiting {} minutes", wait.as_secs() / 60);
                    }
                    sleep(wait);
                }
                500..=599 => {
                    problem = anyhow!("server error {status}");
                    sleep(self.pause * 2u32.pow(attempt));
                }
                401 => bail!("Oak does not accept the API key in {KEY_VARIABLE}"),
                _ => bail!("{}", explain(status, &mut response)),
            }
        }
        Err(problem.context(format!("gave up on {path} after {TRIES} tries")))
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.ask(path)?
            .body_mut()
            .with_config()
            .limit(200 << 20)
            .read_json()
            .with_context(|| format!("unexpected answer for {path}"))
    }

    /// Collects all pages of a list. `add` returns how many lessons a page held.
    fn pages<T: DeserializeOwned>(
        &self,
        what: &str,
        mut add: impl FnMut(T) -> usize,
    ) -> Result<()> {
        for page in 0.. {
            let path = format!(
                "/key-stages/{}/subject/{}/{what}?limit={PAGE}&offset={}",
                self.key_stage,
                self.subject,
                page * PAGE
            );
            // A page can hold fewer lessons than asked for, so only an empty one is the end.
            if add(self.get(&path)?) == 0 {
                break;
            }
        }
        Ok(())
    }

    fn year(&self, unit: &str) -> Result<String> {
        if let Some(y) = self.years.lock().expect("not poisoned").get(unit) {
            return Ok(y.clone());
        }
        let summary: UnitSummary = self.get(&format!("/units/{unit}/summary"))?;
        let year = match summary.year {
            serde_json::Value::String(s) => s,
            other => other.to_string(),
        };
        self.years.lock().expect("not poisoned").insert(unit.to_owned(), year.clone());
        Ok(year)
    }
}

/// Collects the questions of one lesson and fetches each picture once.
struct Import<'a> {
    oak: &'a Oak,
    folder: &'a Path,
    images: Vec<Image>,
    places: HashMap<String, usize>,
}

impl Import<'_> {
    /// The outer error stops the lesson, for example without internet. The inner one is about this
    /// question only.
    fn question(&mut self, q: &Value) -> Result<Result<Question, String>> {
        let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_owned();
        let answers: &[Value] = q["answers"].as_array().map_or(&[], Vec::as_slice);
        let mut image = None;
        if q["questionImage"]["url"].is_string() {
            match self.image(&q["questionImage"])? {
                Ok(n) => image = Some(n),
                Err(reason) => return Ok(Err(reason)),
            }
        }
        let words_only = |parts: &[&Value]| parts.iter().all(|p| p["content"].is_string());
        let answer = match q["questionType"].as_str().unwrap_or_default() {
            "multiple-choice" => {
                let mut options = Vec::new();
                for a in answers {
                    options.push(if a["content"]["url"].is_string() {
                        match self.image(&a["content"])? {
                            Ok(n) => Choice::Image(n, text(&a["content"]["text"])),
                            Err(reason) => return Ok(Err(reason)),
                        }
                    } else {
                        Choice::Text(text(&a["content"]))
                    });
                }
                let right = (0..answers.len()).filter(|n| answers[*n]["distractor"] == false).collect();
                Answer::Choice { options, right }
            }
            "short-answer" => Answer::Short(answers.iter().map(|a| text(&a["content"])).collect()),
            "match" if answers.iter().all(|a| words_only(&[&a["matchOption"], &a["correctChoice"]])) => {
                let side = |a: &Value, name: &str| text(&a[name]["content"]);
                Answer::Match(answers.iter().map(|a| (side(a, "matchOption"), side(a, "correctChoice"))).collect())
            }
            "order" if words_only(&answers.iter().collect::<Vec<_>>()) => {
                let mut sorted: Vec<&Value> = answers.iter().collect();
                sorted.sort_by_key(|a| a["order"].as_i64());
                Answer::Order(sorted.iter().map(|a| text(&a["content"])).collect())
            }
            "match" | "order" => return Ok(Err("pictures to match or to put in order".into())),
            other => return Ok(Err(format!("unknown question type \"{other}\""))),
        };
        let question = Question { ask: text(&q["question"]), image, answer };
        Ok(match question.problem() {
            None => Ok(question),
            Some(reason) => Err(reason),
        })
    }

    fn image(&mut self, from: &Value) -> Result<Result<usize, String>> {
        let url = from["url"].as_str().unwrap_or_default();
        if let Some(n) = self.places.get(url) {
            return Ok(Ok(*n));
        }
        let credit = from["attribution"].as_str().unwrap_or_default().trim();
        // Making a picture smaller changes it, which a few licences do not allow.
        let name = credit.to_lowercase().replace('-', " ");
        if name.contains("noderiv") || name.contains("no deriv") || name.contains(" nd ")
            || name.ends_with(" nd") || name.contains("all rights reserved")
        {
            return Ok(Err("the licence of a picture does not allow changed copies".into()));
        }
        let original = self.folder.join("picture.part");
        let mut tries = 0;
        loop {
            tries += 1;
            match self.oak.downloads.get(url).call() {
                Err(ureq::Error::StatusCode(400..=499)) => {
                    return Ok(Err("a picture is missing at Oak".into()));
                }
                Err(_) if tries < TRIES => sleep(self.oak.pause),
                Err(e) => return Err(e).context("cannot fetch a quiz picture"),
                Ok(r) => {
                    let mut body = r.into_body();
                    io::copy(&mut body.as_reader().take(50 << 20), &mut File::create(&original)?)?;
                    break;
                }
            }
        }
        let file = format!("q{}.webp", self.images.len() + 1);
        let to = self.folder.join(&file);
        let made = media::small_picture(&original, &to, PICTURE);
        let _ = std::fs::remove_file(&original);
        let Ok((w, h)) = made else { return Ok(Err("a picture cannot be read".into())) };
        self.images.push(Image {
            file,
            w,
            h,
            bytes: std::fs::metadata(&to)?.len(),
            alt: from["alt"].as_str().unwrap_or_default().trim().to_owned(),
            credit: credit.to_owned(),
        });
        self.places.insert(url.to_owned(), self.images.len() - 1);
        Ok(Ok(self.images.len() - 1))
    }
}

/// Time until the request limit starts again, from Oak's headers (milliseconds since 1970).
fn until_reset(headers: &HeaderMap) -> Option<Duration> {
    let reset: u64 = headers.get("x-ratelimit-reset")?.to_str().ok()?.parse().ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let wait = Duration::from_millis(reset).checked_sub(now).unwrap_or_default();
    // The limit is per hour, so a longer wait means the header was misread.
    Some(wait.min(Duration::from_secs(3600)) + Duration::from_millis(500))
}

/// Oak explains errors in `data.cause`, for example "blocked for copyright reasons".
fn explain(status: u16, response: &mut Response<Body>) -> String {
    let body: serde_json::Value = response.body_mut().read_json().unwrap_or_default();
    let part = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    let (message, cause) = (part(&body["message"]), part(&body["data"]["cause"]));
    format!("Oak answered {status}: {message} {cause}").trim().to_owned()
}

impl Source for Oak {
    fn name(&self) -> &str {
        "oak"
    }

    fn list(&self) -> Result<Vec<Entry>> {
        let mut status: HashMap<String, String> = HashMap::new();
        self.pages("check-restricted", |page: HashMap<String, String>| {
            let n = page.len();
            status.extend(page);
            n
        })?;
        // A lesson can be part of several units. The first one names it.
        let mut order = Vec::new();
        let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
        self.pages("lessons", |units: Vec<UnitLessons>| {
            let mut n = 0;
            for unit in units {
                for lesson in unit.lessons {
                    n += 1;
                    let id = lesson.lesson_slug;
                    if entries.contains_key(&id) {
                        continue;
                    }
                    // Only a clear yes counts.
                    let blocked = match status.get(&id).map(String::as_str) {
                        Some("ogl-compatible") => None,
                        Some(s) => Some(format!("Oak marks it as {s} (third-party content)")),
                        None => Some("Oak gives no licence status for it".to_owned()),
                    };
                    order.push(id.clone());
                    entries.insert(
                        id.clone(),
                        Entry {
                            id,
                            title: lesson.lesson_title,
                            unit: unit.unit_title.clone(),
                            unit_id: unit.unit_slug.clone(),
                            blocked,
                        },
                    );
                }
            }
            n
        })?;
        Ok(order.iter().filter_map(|id| entries.remove(id)).collect())
    }

    fn lesson(&self, entry: &Entry) -> Result<Lesson> {
        let summary: Summary = self.get(&format!("/lessons/{}/summary", entry.id))?;
        let assets: Assets = self.get(&format!("/lessons/{}/assets?type=video", entry.id))?;
        if !assets.assets.iter().any(|a| a.kind == "video") {
            bail!("the lesson has no video");
        }
        let guidance = summary
            .content_guidance
            .into_iter()
            .flatten()
            .map(|g| g.content_guidance_label)
            .chain(summary.supervision_level)
            .collect();
        self.notes.lock().expect("not poisoned").insert(entry.id.clone(), summary.notes);
        Ok(Lesson {
            id: entry.id.clone(),
            source: self.name().to_owned(),
            title: summary.lesson_title,
            // The sentence Oak's terms ask for.
            attribution: format!(
                "A {} lesson by Oak National Academy licensed under Open Government Licence (OGL)",
                summary.subject_title
            ),
            subject: summary.subject_title,
            years: vec![self.year(&entry.unit_id)?],
            unit: entry.unit.clone(),
            source_url: summary.canonical_url,
            licence: LICENCE.to_owned(),
            licence_url: LICENCE_URL.to_owned(),
            third_party: assets.attribution,
            guidance,
        })
    }

    fn video(&self, entry: &Entry, to: &Path) -> Result<()> {
        let response = self.ask(&format!("/lessons/{}/assets/video", entry.id))?;
        let mut body = if response.status().is_redirection() {
            let next = response
                .headers()
                .get(header::LOCATION)
                .and_then(|l| l.to_str().ok())
                .context("Oak sent no address for the video")?;
            let answer = self.downloads.get(next).call().context("the video server refused the download")?;
            answer.into_body()
        } else {
            response.into_body()
        };
        let expected = body.content_length();
        let mut file = File::create(to)?;
        let copied = io::copy(&mut body.as_reader().take(20 << 30), &mut file)?;
        if copied == 0 || expected.is_some_and(|e| e != copied) {
            bail!("the video download was cut off");
        }
        Ok(())
    }

    fn captions(&self, entry: &Entry) -> Result<Option<String>> {
        // Not every lesson has a transcript, and a lesson is still useful without one.
        let transcript: Result<Transcript> = self.get(&format!("/lessons/{}/transcript", entry.id));
        Ok(transcript.ok().map(|t| t.vtt).filter(|v| v.starts_with("WEBVTT")))
    }

    fn quiz(&self, entry: &Entry, folder: &Path) -> Result<Option<Quiz>> {
        let found = {
            let mut all = self.questions.lock().expect("not poisoned");
            if all.is_none() {
                let mut map = HashMap::new();
                self.pages("questions", |page: Vec<Questions>| {
                    let n = page.len();
                    map.extend(page.into_iter().map(|q| (q.lesson_slug.clone(), q)));
                    n
                })?;
                *all = Some(map);
            }
            all.as_ref().and_then(|a| a.get(&entry.id)).cloned()
        };
        let Some(found) = found else { return Ok(None) };
        let known = self.notes.lock().expect("not poisoned").remove(&entry.id);
        let notes = match known {
            Some(n) => n,
            None => self.get(&format!("/lessons/{}/summary", entry.id))?,
        };
        let mut import = Import { oak: self, folder, images: Vec::new(), places: HashMap::new() };
        let mut quiz = Quiz {
            points: notes.key_learning_points.into_iter().flatten().map(|p| p.key_learning_point).collect(),
            mistakes: notes
                .misconceptions_and_common_mistakes
                .into_iter()
                .flatten()
                .map(|m| Mistake { mistake: m.misconception, help: m.response })
                .collect(),
            ..Quiz::default()
        };
        for (from, to) in [(&found.starter_quiz, &mut quiz.starter), (&found.exit_quiz, &mut quiz.exit)] {
            for q in from {
                match import.question(q)? {
                    Ok(question) => to.push(question),
                    Err(reason) => {
                        let text = q["question"].as_str().unwrap_or_default();
                        quiz.skipped.push(format!("{reason}: {text}"));
                    }
                }
            }
        }
        quiz.images = import.images;
        Ok(Some(quiz))
    }
}
