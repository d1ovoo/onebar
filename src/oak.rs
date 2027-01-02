//! Lessons from Oak National Academy's official Curriculum API.
//!
//! Terms, read on 2026-12-28 (version of 8 September 2026): lesson content, including video, may be
//! copied, adapted and distributed under the Open Government Licence v3.0, with a fixed attribution
//! sentence and a link to the licence. Third-party material keeps its own licence. The limit is
//! 1000 requests per hour.
//! <https://www.thenational.academy/legal/terms-and-conditions-api-version>
//!
//! To stay far below that limit, everything except the videos is fetched for a whole subject at
//! once and kept in a cache folder:
//!
//! | File | Requests |
//! |---|---|
//! | `bulk-<date>.zip`: curriculum, summaries, transcripts | 1 per subject and phase |
//! | `<key stage>-videos.json`: which lessons have a video, third-party credits | 1 per 300 |
//! | `<key stage>-questions.json`: starter and exit quizzes | 1 per 300 |
//!
//! All are fetched again after a week. Oak's licence check is one request in every run and is never
//! kept, so that lessons which Oak restricts or withdraws are noticed.

mod bulk;

use crate::colours::Rgb;
use crate::media;
use crate::quiz::{Answer, Choice, Image, Mistake, Question, Quiz};
use crate::source::{Entry, Lesson, Source};
use anyhow::{anyhow, bail, Context, Result};
use bulk::{Details, Listed};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::http::{header, HeaderMap, Response};
use ureq::{Agent, Body};

pub const API: &str = "https://open-api.thenational.academy/api";
pub const KEY_VARIABLE: &str = "OAK_API_KEY";
const LICENCE: &str = "Open Government Licence v3.0";
const LICENCE_URL: &str =
    "https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/";
const PAGE: usize = 300;
const TRIES: u32 = 4;
/// Labels in quiz pictures stay readable at this size, for about 5 KB each.
const PICTURE: u32 = 480;
/// Oldest bulk file that is used without fetching a new one.
const MAX_AGE_DAYS: u64 = 7;
/// Lessons in one licence check. Oak answers at least 2700.
const CHECK: usize = 2500;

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
    cache: PathBuf,
    /// Fetch everything again instead of using the cache.
    refresh: bool,
    catalogue: OnceLock<Catalogue>,
    /// Read or fetched when the first lesson needs them.
    questions: Mutex<Option<HashMap<String, Questions>>>,
}

/// What `list` learned about all lessons of the subject.
#[derive(Debug)]
struct Catalogue {
    bulk: PathBuf,
    lessons: HashMap<String, Listed>,
    /// Only lessons that have a video.
    videos: BTreeMap<String, Video>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Video {
    /// Credits for third-party material.
    attribution: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assets {
    lesson_slug: String,
    attribution: Option<Vec<String>>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    #[serde(rename = "type")]
    kind: String,
}

/// Questions stay unread until their lesson needs them, so that one strange question cannot spoil
/// the answer for 300 lessons.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Questions {
    lesson_slug: String,
    #[serde(default)]
    starter_quiz: Vec<Value>,
    #[serde(default)]
    exit_quiz: Vec<Value>,
}

#[derive(Deserialize)]
struct Transcript {
    vtt: String,
}

impl Oak {
    pub fn new(key_stage: &str, subject: &str, cache: &Path) -> Result<Self> {
        let key = std::env::var(KEY_VARIABLE).unwrap_or_default();
        if key.trim().is_empty() {
            bail!(
                "no Oak API key. Request one at https://open-api.thenational.academy/ and set the \
                 environment variable {KEY_VARIABLE}"
            );
        }
        Ok(Self::at(API, key.trim(), key_stage, subject, cache, Duration::from_secs(5)))
    }

    /// For tests against a local server.
    pub fn at(
        api: &str,
        key: &str,
        key_stage: &str,
        subject: &str,
        cache: &Path,
        pause: Duration,
    ) -> Self {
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
            cache: cache.to_owned(),
            refresh: false,
            catalogue: OnceLock::new(),
            questions: Mutex::default(),
        }
    }

    /// Fetch everything again instead of using the cache.
    pub fn refresh(mut self, yes: bool) -> Self {
        self.refresh = yes;
        self
    }

    /// Asks the API, waiting when the hourly limit is reached and trying again after short failures.
    /// Sends `json` if there is any.
    fn ask(&self, path: &str, json: Option<&serde_json::Value>) -> Result<Response<Body>> {
        let mut problem = anyhow!("not tried");
        for attempt in 0..TRIES {
            let url = format!("{}{path}", self.api);
            let key = format!("Bearer {}", self.key.0);
            let sent = match json {
                None => self.agent.get(url).header(header::AUTHORIZATION, key).call(),
                Some(json) => self.agent.post(url).header(header::AUTHORIZATION, key).send_json(json),
            };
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
        parse(&mut self.ask(path, None)?, path)
    }

    /// Collects all pages of something that Oak lists for a whole key stage and subject.
    fn pages<T: DeserializeOwned>(&self, what: &str, query: &str) -> Result<Vec<T>> {
        let mut all = Vec::new();
        for page in 0.. {
            let path = format!(
                "/v1/key-stages/{}/subject/{}/{what}?{query}limit={PAGE}&offset={}",
                self.key_stage,
                self.subject,
                page * PAGE
            );
            let mut response = self.ask(&path, None)?;
            // Oak leaves out blocked lessons after counting, so a short page is not the end.
            let more = has_next_page(response.headers());
            all.extend(parse::<Vec<T>>(&mut response, &path)?);
            if !more {
                break;
            }
        }
        Ok(all)
    }

    /// Oak's name for a subject in the bulk files, for example `maths-secondary`.
    fn sequence(&self) -> Result<String> {
        let phase = match self.key_stage.as_str() {
            "ks1" | "ks2" => "primary",
            "ks3" | "ks4" => "secondary",
            other => bail!("unknown key stage {other}; use ks1, ks2, ks3 or ks4"),
        };
        // Part of a path and of web addresses.
        if self.subject.is_empty() || !self.subject.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
            bail!("unknown subject {}; use a name such as maths or physical-education", self.subject);
        }
        Ok(format!("{}-{phase}", self.subject))
    }

    /// The bulk file, from the cache if possible. A new one replaces the whole folder, so that the
    /// other files in it are never older than the bulk file.
    fn bulk(&self, sequence: &str) -> Result<PathBuf> {
        let folder = self.cache.join(sequence);
        if !self.refresh {
            for file in zips(&folder) {
                let name = file.file_stem().unwrap_or_default().to_string_lossy();
                let date = name.trim_start_matches("bulk-");
                if !is_fresh(date, days_now()) {
                    println!("Oak's lesson data from {date} is too old; fetching it again");
                } else if bulk::check(&file, sequence).is_ok() {
                    println!("Using Oak's lesson data from {date}; --refresh fetches it again");
                    return Ok(file);
                }
            }
        }
        fs::create_dir_all(&self.cache)
            .with_context(|| format!("cannot create {}", self.cache.display()))?;
        let part = self.cache.join(format!("{sequence}-{}.part", std::process::id()));
        let json = serde_json::json!({ "subjects": [sequence] });
        let body = self.ask("/bulk", Some(&json))?.into_body();
        let saved = save(body, &part).context("cannot download Oak's bulk file");
        // Read it completely before it replaces a copy that works.
        let usable = saved
            .and_then(|()| bulk::check(&part, sequence))
            .and_then(|()| bulk::read(&part, sequence, &self.key_stage));
        if let Err(e) = usable {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        fs::create_dir_all(&folder)?;
        let file = folder.join(format!("bulk-{}.zip", date(days_now())));
        fs::rename(&part, &file)?;
        Ok(file)
    }

    /// Reads a list stored next to the bulk file, or fetches and stores it.
    fn stored<T: Serialize + DeserializeOwned>(
        &self,
        bulk: &Path,
        name: &str,
        fetch: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let file = bulk.with_file_name(format!("{}-{name}.json", self.key_stage));
        let found = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok());
        if let Some(known) = found {
            return Ok(known);
        }
        let new = fetch()?;
        let part = file.with_extension("part");
        fs::write(&part, serde_json::to_vec(&new)?)?;
        fs::rename(&part, &file)?;
        Ok(new)
    }

    /// Oak's licence check. It leaves out lessons it does not know.
    fn licences(&self, ids: &[&str]) -> Result<BTreeMap<String, String>> {
        let path = "/v1/lessons/check-restricted";
        let mut all = BTreeMap::new();
        for ids in ids.chunks(CHECK) {
            let json = serde_json::json!({ "lessonSlugs": ids });
            all.extend(parse::<BTreeMap<_, _>>(&mut self.ask(path, Some(&json))?, path)?);
        }
        Ok(all)
    }

    /// What `list` learned about a lesson.
    fn known(&self, entry: &Entry) -> Result<(&Catalogue, &Listed)> {
        let catalogue = self.catalogue.get().context("the lessons were not listed yet")?;
        let listed = catalogue.lessons.get(&entry.id).context("the lesson is not in Oak's list")?;
        Ok((catalogue, listed))
    }

    fn videos(&self) -> Result<BTreeMap<String, Video>> {
        let all: Vec<Assets> = self.pages("assets", "type=video&")?;
        Ok(all
            .into_iter()
            .filter(|l| l.assets.iter().any(|a| a.kind == "video"))
            .map(|l| (l.lesson_slug, Video { attribution: l.attribution.unwrap_or_default() }))
            .collect())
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
                Ok(r) => match save(r.into_body(), &original) {
                    Ok(()) => break,
                    Err(_) if tries < TRIES => sleep(self.oak.pause),
                    Err(e) => return Err(e).context("cannot fetch a quiz picture"),
                },
            }
        }
        let file = format!("q{}.webp", self.images.len() + 1);
        let to = self.folder.join(&file);
        let jpeg = to.with_extension("jpg");
        let made = media::small_picture(&original, &to, PICTURE)
            .and_then(|size| media::jpeg_picture(&original, &jpeg, PICTURE).map(|()| size));
        let _ = fs::remove_file(&original);
        let Ok((w, h)) = made else { return Ok(Err("a picture cannot be read".into())) };
        self.images.push(Image {
            file,
            w,
            h,
            bytes: fs::metadata(&to)?.len(),
            jpeg: fs::metadata(&jpeg)?.len(),
            alt: from["alt"].as_str().unwrap_or_default().trim().to_owned(),
            credit: credit.to_owned(),
        });
        self.places.insert(url.to_owned(), self.images.len() - 1);
        Ok(Ok(self.images.len() - 1))
    }
}

fn parse<T: DeserializeOwned>(response: &mut Response<Body>, path: &str) -> Result<T> {
    response
        .body_mut()
        .with_config()
        .limit(200 << 20)
        .read_json()
        .with_context(|| format!("unexpected answer for {path}"))
}

fn has_next_page(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::LINK)
        .iter()
        .filter_map(|l| l.to_str().ok())
        .any(|l| l.contains("rel=\"next\""))
}

/// Saves a download and checks that it is complete.
fn save(mut body: Body, to: &Path) -> Result<()> {
    let expected = body.content_length();
    let mut file = File::create(to)?;
    let copied = io::copy(&mut body.as_reader().take(20 << 30), &mut file)?;
    if copied == 0 || expected.is_some_and(|e| e != copied) {
        bail!("the download was cut off");
    }
    Ok(())
}

/// Days since 1 January 1970, in UTC.
fn days_now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    now.as_secs() / 86400
}

/// Whether a date is at most `MAX_AGE_DAYS` ago. Anything that is no date or in the future is not.
fn is_fresh(text: &str, today: u64) -> bool {
    (0..=MAX_AGE_DAYS).any(|age| date(today - age) == text)
}

/// The date, such as 2027-01-31, that many days after 1 January 1970.
fn date(mut days: u64) -> String {
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 1;
    for length in [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}", days + 1)
}

/// Time until the request limit starts again, from Oak's headers (milliseconds since 1970).
fn until_reset(headers: &HeaderMap) -> Option<Duration> {
    let reset: u64 = headers.get("x-ratelimit-reset")?.to_str().ok()?.parse().ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let wait = Duration::from_millis(reset).checked_sub(now).unwrap_or_default();
    // The limit is per hour, so a longer wait means the header was misread.
    Some(wait.min(Duration::from_secs(3600)) + Duration::from_millis(500))
}

/// Why a lesson with this answer of the licence check is refused. Only a clear yes counts.
fn problem(status: Option<&String>) -> Option<String> {
    match status.map(String::as_str) {
        Some("ogl-compatible") => None,
        Some(s) => Some(format!("Oak marks it as {s} (third-party content)")),
        None => Some("Oak gives no licence status for it".to_owned()),
    }
}

fn marked_restricted() -> String {
    "Oak's bulk file marks it as restricted (third-party content)".to_owned()
}

fn zips(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten().filter_map(|f| Some(f.ok()?.path()));
    files.filter(|p| p.extension().is_some_and(|e| e == "zip"))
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

    fn brand_colours(&self) -> Option<&'static [Rgb]> {
        // Teal and mint. Most videos have no label, and a label can be wrong.
        Some(&[[0x03, 0x7B, 0x7D], [0xBE, 0xF2, 0xBD]])
    }

    fn list(&self) -> Result<Vec<Entry>> {
        let sequence = self.sequence()?;
        let file = self.bulk(&sequence)?;
        let lessons = bulk::read(&file, &sequence, &self.key_stage)?;
        let ids: Vec<&str> = lessons.iter().map(|l| l.id.as_str()).collect();
        let licences = self.licences(&ids)?;
        let videos = self.stored(&file, "videos", || self.videos())?;
        let entries = lessons
            .iter()
            .map(|l| {
                let blocked =
                    problem(licences.get(&l.id)).or_else(|| l.restricted.then(marked_restricted));
                Entry {
                    id: l.id.clone(),
                    title: l.title.clone(),
                    unit: l.unit.clone(),
                    unit_id: l.unit_id.clone(),
                    blocked,
                }
            })
            .collect();
        let lessons = lessons.into_iter().map(|l| (l.id.clone(), l)).collect();
        let _ = self.catalogue.set(Catalogue { bulk: file, lessons, videos });
        Ok(entries)
    }

    fn withdrawn(&self, ids: &[&str]) -> Result<Vec<(String, String)>> {
        let licences = self.licences(ids)?;
        // The bulk files of all subjects in the cache, however old: this costs no request.
        let mut marked = HashSet::new();
        for folder in fs::read_dir(&self.cache).into_iter().flatten().flatten() {
            let subject = folder.file_name().to_string_lossy().into_owned();
            for file in zips(&folder.path()) {
                marked.extend(bulk::restricted(&file, &subject).unwrap_or_default());
            }
        }
        let reason = |id: &str| problem(licences.get(id)).or_else(|| marked.contains(id).then(marked_restricted));
        Ok(ids.iter().filter_map(|id| Some((id.to_string(), reason(id)?))).collect())
    }

    fn lesson(&self, entry: &Entry) -> Result<Lesson> {
        let (catalogue, listed) = self.known(entry)?;
        let video = catalogue.videos.get(&entry.id).context("the lesson has no video")?;
        let fetched: Details;
        let summary = match &listed.details {
            Some(d) => d,
            None => {
                fetched = self.get(&format!("/v1/lessons/{}/summary", entry.id))?;
                &fetched
            }
        };
        let guidance = summary
            .content_guidance
            .iter()
            .flatten()
            .map(|g| g.content_guidance_label.clone())
            .chain(summary.supervision_level.clone())
            .collect();
        Ok(Lesson {
            id: entry.id.clone(),
            source: self.name().to_owned(),
            title: summary.lesson_title.clone(),
            // The sentence Oak's terms ask for.
            attribution: format!(
                "A {} lesson by Oak National Academy licensed under Open Government Licence (OGL)",
                summary.subject_title
            ),
            subject: summary.subject_title.clone(),
            years: vec![listed.year.clone()],
            unit: entry.unit.clone(),
            source_url: summary.canonical_url.clone(),
            licence: LICENCE.to_owned(),
            licence_url: LICENCE_URL.to_owned(),
            third_party: video.attribution.clone(),
            guidance,
        })
    }

    fn video(&self, entry: &Entry, to: &Path) -> Result<()> {
        let response = self.ask(&format!("/v1/lessons/{}/assets/video", entry.id), None)?;
        let body = if response.status().is_redirection() {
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
        save(body, to).context("cannot download the video")
    }

    fn captions(&self, entry: &Entry) -> Result<Option<String>> {
        // Not every lesson has a transcript, and a lesson is still useful without one.
        let captions = match &self.known(entry)?.1.details {
            Some(d) => d.captions.clone(),
            None => {
                let path = format!("/v1/lessons/{}/transcript", entry.id);
                self.get(&path).ok().map(|t: Transcript| t.vtt)
            }
        };
        Ok(captions.filter(|v| v.starts_with("WEBVTT")))
    }

    fn quiz(&self, entry: &Entry, folder: &Path) -> Result<Option<Quiz>> {
        let (catalogue, listed) = self.known(entry)?;
        let found = {
            // Other lessons wait here, so that the list is fetched only once.
            let mut all = self.questions.lock().expect("not poisoned");
            if all.is_none() {
                let list: Vec<Questions> =
                    self.stored(&catalogue.bulk, "questions", || self.pages("questions", ""))?;
                *all = Some(list.into_iter().map(|q| (q.lesson_slug.clone(), q)).collect());
            }
            all.as_ref().and_then(|a| a.get(&entry.id)).cloned()
        };
        let Some(found) = found else { return Ok(None) };
        let fetched: Details;
        let summary = match &listed.details {
            Some(d) => d,
            None => {
                fetched = self.get(&format!("/v1/lessons/{}/summary", entry.id))?;
                &fetched
            }
        };
        let mut import = Import { oak: self, folder, images: Vec::new(), places: HashMap::new() };
        let mut quiz = Quiz {
            points: summary.key_learning_points.iter().flatten().map(|p| p.key_learning_point.clone()).collect(),
            mistakes: summary
                .misconceptions_and_common_mistakes
                .iter()
                .flatten()
                .map(|m| Mistake { mistake: m.misconception.clone(), help: m.response.clone() })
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

#[cfg(test)]
mod tests {
    use super::{date, is_fresh};

    #[test]
    fn lesson_data_is_used_for_a_week() {
        let today = 20_819;
        assert!(is_fresh("2027-01-01", today) && is_fresh("2026-12-25", today));
        for old in ["2026-12-24", "2025-12-31", "2027-01-02", "", "x"] {
            assert!(!is_fresh(old, today), "{old}");
        }
    }

    #[test]
    fn dates_are_right_in_leap_years_too() {
        for (days, expected) in [
            (0, "1970-01-01"),
            (11_016, "2000-02-29"),
            (11_322, "2000-12-31"),
            (20_453, "2025-12-31"),
            (20_819, "2027-01-01"),
        ] {
            assert_eq!(date(days), expected);
        }
    }
}
