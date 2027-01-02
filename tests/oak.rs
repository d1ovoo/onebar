//! Tests the Oak client against a small fake server, so no key and no network are needed.

use onebar::oak::Oak;
use onebar::source::Source;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const KEY: &str = "test-key-123";

/// One request as the server saw it: path and Authorization header.
type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// Answers every request with `reply(path, how often this path was asked before)`:
/// status, extra headers, body.
fn server(reply: impl Fn(&str, usize) -> (u16, String, Vec<u8>) + Send + 'static) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen = Seen::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let Some(path) = first.split(' ').nth(1).map(str::to_owned) else { continue };
            let mut key = None;
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("authorization") {
                        key = Some(value.trim().to_owned());
                    } else if name.eq_ignore_ascii_case("content-length") {
                        length = value.trim().parse().unwrap();
                    }
                }
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            let before = log.lock().unwrap().iter().filter(|(p, _)| *p == path).count();
            log.lock().unwrap().push((path.clone(), key));
            let (status, headers, body) = reply(&path, before);
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(&body));
        }
    });
    (address, seen)
}

fn ok(json: &str) -> (u16, String, Vec<u8>) {
    (200, "Content-Type: application/json\r\n".into(), json.into())
}

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn oak(api: &str, cache: &Path) -> Oak {
    Oak::at(api, KEY, "ks3", "maths", cache, Duration::from_millis(5))
}

fn paths(seen: &Seen) -> Vec<String> {
    seen.lock().unwrap().iter().map(|(p, _)| p.clone()).collect()
}

const BULK: &str = "/bulk";
const LICENCES: &str = "/v1/lessons/check-restricted";
const ASSETS: &str = "/v1/key-stages/ks3/subject/maths/assets?type=video&limit=300&offset=0";
const ASSETS_2: &str = "/v1/key-stages/ks3/subject/maths/assets?type=video&limit=300&offset=300";
const QUESTIONS: &str = "/v1/key-stages/ks3/subject/maths/questions?limit=300&offset=0";
const QUESTIONS_2: &str = "/v1/key-stages/ks3/subject/maths/questions?limit=300&offset=300";
const VIDEO: &str = "/v1/lessons/good/assets/video";

/// Two units, not in order of teaching. `twice` is in both, `loose` is missing in the curriculum
/// tree, `bare` has no summary, `flagged` is restricted in the bulk file only,
/// and under another unit.
const CURRICULUM: &str = r#"{"sequence":[
    {"unitSlug":"u1","unitTitle":"Area","keyStageSlug":"ks3","year":7,"unitLessons":[
        {"lessonSlug":"bad","lessonTitle":"Bad","lessonOrder":2,"state":"published"},
        {"lessonSlug":"good","lessonTitle":"Good","lessonOrder":1,"state":"published"},
        {"lessonSlug":"draft","lessonTitle":"Draft","lessonOrder":3,"state":"new"},
        {"lessonSlug":"twice","lessonTitle":"Twice","lessonOrder":4,"state":"published"}]},
    {"unitSlug":"u9","unitTitle":"Other","keyStageSlug":"ks4","year":10,"unitLessons":[
        {"lessonSlug":"older","lessonTitle":"Older","lessonOrder":1,"state":"published"}]},
    {"unitSlug":"u2","unitTitle":"More area","keyStageSlug":"ks3","year":"All years","unitLessons":[
        {"lessonSlug":"twice","lessonTitle":"Twice","lessonOrder":1,"state":"published"},
        {"lessonSlug":"unknown","lessonTitle":"?","lessonOrder":2,"state":"published"},
        {"lessonSlug":"flagged","lessonTitle":"Flagged","lessonOrder":3,"state":"published"},
        {"lessonSlug":"bare","lessonTitle":"Bare","lessonOrder":4,"state":"published"}]}],
  "lessons":[
    {"lessonSlug":"good","unitSlug":"u1","keyStageSlug":"ks3","lessonTitle":"Good",
        "canonicalUrl":"https://oak/good","subjectTitle":"Maths",
        "contentGuidance":[{"contentGuidanceLabel":"Uses scissors"}],
        "supervisionLevel":"Adult supervision suggested",
        "keyLearningPoints":[{"keyLearningPoint":"Area is measured in squares."}],
        "misconceptionsAndCommonMistakes":[{"misconception":"Pupils mix up perimeter and area of rectangles.",
            "response":"Draw the squares."}],
        "transcript_vtt":"WEBVTT\n\n00:00.000 --> 00:01.000\nHi"},
    {"lessonSlug":"bad","unitSlug":"u1","keyStageSlug":"ks3","lessonTitle":"Bad",
        "canonicalUrl":"x","subjectTitle":"Maths","restricted":true},
    {"lessonSlug":"twice","unitSlug":"u1","keyStageSlug":"ks3","lessonTitle":"Twice",
        "canonicalUrl":"x","subjectTitle":"Maths","contentGuidance":null,"supervisionLevel":null},
    {"lessonSlug":"unknown","unitSlug":"u2","keyStageSlug":"ks3","lessonTitle":"?",
        "canonicalUrl":"x","subjectTitle":"Maths"},
    {"lessonSlug":"flagged","unitSlug":"u8","keyStageSlug":"ks3","lessonTitle":"Flagged",
        "canonicalUrl":"x","subjectTitle":"Maths","restricted":true},
    {"lessonSlug":"loose","unitSlug":"u1","keyStageSlug":"ks3","lessonTitle":"Loose",
        "canonicalUrl":"x","subjectTitle":"Maths"}]}"#;

fn zip(name: &str, text: &str) -> (u16, String, Vec<u8>) {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(text.as_bytes()).unwrap();
    (200, "Content-Type: application/zip\r\n".into(), zip.finish().unwrap().into_inner())
}

/// A small Oak. Its first page of assets is short, but not the last one.
fn small_oak(path: &str) -> (u16, String, Vec<u8>) {
    match path {
        BULK => zip("maths-secondary.json", CURRICULUM),
        LICENCES => ok(r#"{"good":"ogl-compatible","bad":"restricted","twice":"ogl-compatible",
            "flagged":"ogl-compatible","loose":"ogl-compatible","bare":"ogl-compatible"}"#),
        ASSETS => {
            let (status, headers, body) = ok(r#"[
                {"lessonSlug":"good","lessonTitle":"Good","attribution":["Photo by A, CC BY 4.0"],
                    "assets":[{"type":"video","label":"Video","url":"x"}]},
                {"lessonSlug":"twice","lessonTitle":"Twice","assets":[]}]"#);
            (status, format!("{headers}Link: <x?offset=300>; rel=\"next\"\r\n"), body)
        }
        ASSETS_2 => ok(r#"[{"lessonSlug":"bare","lessonTitle":"Bare",
            "assets":[{"type":"video","label":"Video","url":"x"}]}]"#),
        "/v1/lessons/bare/summary" => ok(r#"{"lessonTitle":"Bare","canonicalUrl":"https://oak/bare",
            "subjectTitle":"Maths","contentGuidance":null,"supervisionLevel":null}"#),
        "/v1/lessons/bare/transcript" => ok(r#"{"transcript":"Hi","vtt":"WEBVTT\n\nbare"}"#),
        _ => (404, String::new(), br#"{"message":"not found"}"#.to_vec()),
    }
}

#[test]
fn only_lessons_with_a_clear_licence_are_open() {
    let (api, seen) = server(|p, _| small_oak(p));
    let list = oak(&api, &folder("oak-licence")).list().unwrap();
    let ids: Vec<_> = list.iter().map(|e| (e.id.as_str(), e.blocked.is_none())).collect();
    assert_eq!(
        ids,
        [
            ("good", true), ("bad", false), ("twice", true), ("loose", true),
            ("unknown", false), ("flagged", false), ("bare", true),
        ]
    );
    let expected = Some(format!("Bearer {KEY}"));
    assert!(seen.lock().unwrap().iter().all(|(_, key)| *key == expected));
}

#[test]
fn a_lesson_keeps_everything_that_must_be_shown() {
    let (api, _) = server(|p, _| small_oak(p));
    let oak = oak(&api, &folder("oak-lesson"));
    let list = oak.list().unwrap();
    let lesson = oak.lesson(&list[0]).unwrap();
    assert_eq!(
        lesson.attribution,
        "A Maths lesson by Oak National Academy licensed under Open Government Licence (OGL)"
    );
    assert_eq!((lesson.years, lesson.unit.as_str()), (vec!["7".to_owned()], "Area"));
    assert_eq!(lesson.third_party, ["Photo by A, CC BY 4.0"]);
    assert_eq!(lesson.guidance, ["Uses scissors", "Adult supervision suggested"]);
    assert!(oak.captions(&list[0]).unwrap().unwrap().starts_with("WEBVTT"));
    // A lesson without a video, and one without a transcript.
    assert!(oak.lesson(&list[2]).unwrap_err().to_string().contains("no video"));
    assert_eq!(oak.captions(&list[2]).unwrap(), None);
    // A lesson that the bulk file only names.
    let bare = oak.lesson(&list[6]).unwrap();
    assert_eq!((bare.source_url.as_str(), bare.years), ("https://oak/bare", vec!["All years".to_owned()]));
    assert_eq!(oak.captions(&list[6]).unwrap().unwrap(), "WEBVTT\n\nbare");
}

#[test]
fn the_key_is_not_sent_to_the_video_server() {
    let (videos, seen) = server(|_, _| (200, String::new(), vec![7; 50_000]));
    let target = format!("{videos}/file.mp4");
    let (api, _) = server(move |p, _| match p {
        VIDEO => (302, format!("Location: {target}\r\n"), Vec::new()),
        _ => small_oak(p),
    });
    let oak = oak(&api, &folder("oak-key"));
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("oak-video.bin");
    oak.video(&oak.list().unwrap()[0], &file).unwrap();
    let mut saved = Vec::new();
    std::fs::File::open(&file).unwrap().read_to_end(&mut saved).unwrap();
    assert_eq!(saved, vec![7; 50_000]);
    assert_eq!(*seen.lock().unwrap(), [("/file.mp4".to_owned(), None)]);
}

#[test]
fn from_oak_to_a_finished_website() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("oak-site");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("video.mp4");
    let to = file.to_str().unwrap();
    onebar::media::run(["-f", "lavfi", "-i", "testsrc=s=640x360:d=3", "-pix_fmt", "yuv420p", to]).unwrap();
    let video = std::fs::read(&file).unwrap();
    let (api, _) = server(move |p, _| match p {
        VIDEO => (200, String::new(), video.clone()),
        _ => small_oak(p),
    });
    let batch = onebar::library::Batch {
        jobs: 2,
        limit: None,
        only: vec!["good".into(), "bad".into()],
        dry_run: false,
        settings: onebar::produce::Settings { av1_preset: 8, ..Default::default() },
    };
    let done = onebar::library::run(&oak(&api, &dir.join("lessons/.cache/oak")), &dir.join("lessons"), &batch).unwrap();
    assert_eq!((done.converted, done.refused, done.failed), (1, 1, 0));
    assert_eq!(onebar::site::build(&dir.join("lessons"), &dir.join("site")).unwrap(), 1);
    let page = std::fs::read_to_string(dir.join("site/l/oak-good.html")).unwrap();
    for part in [
        "A Maths lesson by Oak National Academy licensed under Open Government Licence (OGL)",
        "https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/",
        "href=\"https://oak/good\"", "Photo by A, CC BY 4.0", "Uses scissors", "captions.vtt",
    ] {
        assert!(page.contains(part), "{part} is missing");
    }
    assert!(dir.join("site/s/maths-year-7.html").exists());
}

#[test]
fn waits_for_the_request_limit_and_repeats_after_server_errors() {
    let (api, seen) = server(|p, before| match before {
        0 => (429, "X-RateLimit-Reset: 1000\r\n".into(), Vec::new()),
        1 => (503, String::new(), Vec::new()),
        _ => small_oak(p),
    });
    assert_eq!(oak(&api, &folder("oak-limit")).list().unwrap().len(), 7);
    // Bulk file, licence check and two pages of assets, three tries each.
    assert_eq!(seen.lock().unwrap().len(), 12);
}

#[test]
fn a_wrong_key_stops_at_once_and_is_not_shown() {
    let (api, seen) = server(|_, _| (401, String::new(), Vec::new()));
    let oak = oak(&api, &folder("oak-wrong-key"));
    let error = format!("{:?}", oak.list().unwrap_err());
    assert!(error.contains("OAK_API_KEY"));
    assert!(!error.contains(KEY) && !format!("{oak:?}").contains(KEY));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn oak_explains_why_a_lesson_is_blocked() {
    let (api, _) = server(|p, _| match p {
        VIDEO => (
            400,
            String::new(),
            br#"{"message":"Lesson not available","data":{"cause":"Content is blocked for copyright reasons"}}"#
                .to_vec(),
        ),
        _ => small_oak(p),
    });
    let oak = oak(&api, &folder("oak-explains"));
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("oak-blocked.bin");
    let error = oak.video(&oak.list().unwrap()[0], &file).unwrap_err().to_string();
    assert!(error.contains("copyright"), "{error}");
}

#[test]
fn a_second_run_asks_only_for_licences_and_videos() {
    let (api, seen) = server(|p, _| match p {
        VIDEO => (200, String::new(), vec![7; 100]),
        _ => small_oak(p),
    });
    let cache = folder("oak-cache");
    oak(&api, &cache).list().unwrap();
    assert_eq!(paths(&seen), [BULK, LICENCES, ASSETS, ASSETS_2]);

    seen.lock().unwrap().clear();
    let again = oak(&api, &cache);
    let good = &again.list().unwrap()[0];
    again.lesson(good).unwrap();
    again.captions(good).unwrap().unwrap();
    again.video(good, &cache.join("video.bin")).unwrap();
    assert_eq!(paths(&seen), [LICENCES, VIDEO]);

    seen.lock().unwrap().clear();
    oak(&api, &cache).refresh(true).list().unwrap();
    assert_eq!(paths(&seen), [BULK, LICENCES, ASSETS, ASSETS_2]);
    let files = std::fs::read_dir(cache.join("maths-secondary")).unwrap();
    assert_eq!(files.count(), 2);
}

#[test]
fn a_failed_refresh_keeps_the_old_copy() {
    let (api, _) = server(|p, before| match (p, before) {
        // Oak's answer for an unknown subject.
        (BULK, 1) => zip("schema.json", "{}"),
        (BULK, 2) => zip("maths-secondary.json", "{\"sequence\":"),
        _ => small_oak(p),
    });
    let cache = folder("oak-refresh");
    oak(&api, &cache).list().unwrap();
    let error = oak(&api, &cache).refresh(true).list().unwrap_err().to_string();
    assert!(error.contains("maths-secondary"), "{error}");
    assert!(oak(&api, &cache).refresh(true).list().is_err());
    assert_eq!(oak(&api, &cache).list().unwrap().len(), 7);
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
}

#[test]
fn the_bulk_request_is_not_redirected_with_the_key() {
    let (other, seen) = server(|_, _| zip("maths-secondary.json", CURRICULUM));
    let (api, _) = server(move |_, _| (307, format!("Location: {other}/bulk\r\n"), Vec::new()));
    assert!(oak(&api, &folder("oak-redirect")).list().is_err());
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn refuses_names_that_do_not_belong_in_a_path() {
    let (api, seen) = server(|p, _| small_oak(p));
    for (key_stage, subject) in [("ks3", "../maths"), ("ks3", ""), ("ks9", "maths")] {
        let oak = Oak::at(&api, KEY, key_stage, subject, &folder("oak-names"), Duration::ZERO);
        assert!(oak.list().is_err());
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn old_lesson_data_is_fetched_again() {
    let (api, seen) = server(|p, _| small_oak(p));
    let cache = folder("oak-old");
    oak(&api, &cache).list().unwrap();
    let dir = cache.join("maths-secondary");
    let bulk = || {
        let files = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path());
        files.filter(|p| p.extension().unwrap() == "zip").collect::<Vec<_>>()
    };
    let new = bulk();
    std::fs::rename(&new[0], dir.join("bulk-2026-01-01.zip")).unwrap();
    seen.lock().unwrap().clear();
    oak(&api, &cache).list().unwrap();
    assert_eq!(paths(&seen), [BULK, LICENCES, ASSETS, ASSETS_2]);
    assert_eq!(bulk().len(), 1);
    assert!(!dir.join("bulk-2026-01-01.zip").exists());
}

#[test]
fn a_cached_run_notices_lessons_that_oak_restricts_or_withdraws() {
    let dir = folder("oak-changed");
    std::fs::create_dir_all(&dir).unwrap();
    let (api, _) = server(|p, before| match (p, before) {
        // Oak's answer leaves out `gone`, a converted lesson of another subject.
        (LICENCES, 1..) => ok(r#"{"good":"restricted","bare":"ogl-compatible","fine":"ogl-compatible"}"#),
        _ => small_oak(p),
    });
    let cache = dir.join(".cache/oak");
    let first = oak(&api, &cache);
    let good = first.lesson(&first.list().unwrap()[0]).unwrap();
    for id in ["good", "gone", "fine"] {
        let lesson = onebar::source::Lesson { id: id.into(), ..good.clone() };
        let record = onebar::library::Record {
            lesson,
            position: 0,
            files: vec![onebar::produce::VideoFile { name: "small.mp4".into(), mime: String::new(), bytes: 1 }],
            original_bytes: 1,
            duration_s: 1.0,
            captions: false,
            listen: None,
            withdrawn: None,
            work_s: 1.0,
        };
        let to = dir.join("oak").join(id);
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("small.mp4"), "x").unwrap();
        std::fs::write(to.join("lesson.json"), serde_json::to_vec(&record).unwrap()).unwrap();
    }
    let staged = dir.join("oak/good.part");
    std::fs::create_dir_all(&staged).unwrap();
    for name in ["lesson.json", "small.mp4"] {
        std::fs::copy(dir.join("oak/good").join(name), staged.join(name)).unwrap();
    }
    let batch = onebar::library::Batch {
        jobs: 1,
        limit: Some(0),
        only: vec!["bare".into()],
        dry_run: false,
        settings: Default::default(),
    };
    let out = dir.join("out");
    let site = out.join("site");
    let packs = out.join("packs");
    let build_pack = |choice: &onebar::pack::Choice| onebar::pack::build(&dir, &packs, Some("maths"), choice, true);
    assert_eq!(onebar::site::build(&dir, &site).unwrap(), 3);
    assert_eq!(build_pack(&Default::default()).unwrap().lessons, 3);
    assert!(site.join("l/oak-good.html").is_file());
    let dry = onebar::library::Batch { dry_run: true, ..batch.clone() };
    assert_eq!(onebar::library::run(&oak(&api, &cache), &dir, &dry).unwrap().refused, 2);
    assert_eq!(onebar::library::records(&dir).unwrap().len(), 3);

    let done = onebar::library::run(&oak(&api, &cache), &dir, &batch).unwrap();
    assert_eq!(done.refused, 2);
    let refused = std::fs::read_to_string(dir.join("oak/refused.jsonl")).unwrap();
    let ids: Vec<String> = refused
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|l| l["reason"].as_str().unwrap().starts_with("already converted"))
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, ["gone", "good"]);
    let records = onebar::library::records(&dir).unwrap();
    assert_eq!(records.iter().map(|(_, r)| r.lesson.id.as_str()).collect::<Vec<_>>(), ["fine"]);
    assert_eq!(onebar::site::build(&dir, &site).unwrap(), 1);
    let pack = build_pack(&Default::default()).unwrap();
    assert_eq!(pack.lessons, 1);
    let mut zip = zip::ZipArchive::new(std::fs::File::open(pack.zip.unwrap().0).unwrap()).unwrap();
    assert!(zip.by_name("maths/l/oak-fine.html").is_ok());
    for id in ["gone", "good"] {
        let html = format!("l/oak-{id}.html");
        assert!(!site.join(&html).exists() && !pack.folder.join(&html).exists());
        assert!(zip.by_name(&format!("maths/{html}")).is_err());
        let local = dir.join("oak").join(id);
        assert_eq!(std::fs::read(local.join("small.mp4")).unwrap(), b"x");
        let record: onebar::library::Record =
            serde_json::from_slice(&std::fs::read(local.join("lesson.json")).unwrap()).unwrap();
        assert!(record.withdrawn.is_some());
    }
    let withdrawn_only = onebar::pack::Choice { only: vec!["gone".into()], ..Default::default() };
    assert!(build_pack(&withdrawn_only).unwrap_err().to_string().contains("no finished lesson"));

    // The list stays when Oak cannot be asked.
    let (broken, _) = server(|_, _| (401, String::new(), Vec::new()));
    assert!(onebar::library::run(&oak(&broken, &cache), &dir, &batch).is_err());
    assert_eq!(std::fs::read_to_string(dir.join("oak/refused.jsonl")).unwrap(), refused);
    assert_eq!(onebar::library::records(&dir).unwrap().len(), 1);

    let (restored, _) = server(|p, _| match p {
        LICENCES => ok(r#"{"good":"ogl-compatible","bare":"ogl-compatible","fine":"ogl-compatible"}"#),
        _ => small_oak(p),
    });
    onebar::library::run(&oak(&restored, &cache), &dir, &dry).unwrap();
    assert_eq!(onebar::library::records(&dir).unwrap().len(), 1);
    let done = onebar::library::run(&oak(&restored, &cache), &dir, &batch).unwrap();
    assert_eq!(done.refused, 1);
    assert_eq!(done.converted, 0);
    let records = onebar::library::records(&dir).unwrap();
    assert_eq!(records.iter().map(|(_, r)| r.lesson.id.as_str()).collect::<Vec<_>>(), ["fine", "good"]);

    let (other_restored, _) = server(|p, _| match p {
        LICENCES => ok(r#"{"good":"ogl-compatible","bare":"ogl-compatible","fine":"ogl-compatible","gone":"ogl-compatible"}"#),
        _ => small_oak(p),
    });
    let other = oak(&other_restored, &cache);
    assert!(other.list().unwrap().iter().all(|entry| entry.id != "gone"));
    onebar::library::run(&other, &dir, &dry).unwrap();
    assert_eq!(onebar::library::records(&dir).unwrap().len(), 2);
    let done = onebar::library::run(&other, &dir, &batch).unwrap();
    assert_eq!((done.refused, done.converted), (0, 0));
    let records = onebar::library::records(&dir).unwrap();
    assert_eq!(records.iter().map(|(_, r)| r.lesson.id.as_str()).collect::<Vec<_>>(), ["fine", "gone", "good"]);
}

#[test]
fn a_run_for_another_subject_knows_what_the_bulk_files_restrict() {
    let (api, seen) = server(|p, _| small_oak(p));
    let cache = folder("oak-subjects");
    oak(&api, &cache).list().unwrap();
    seen.lock().unwrap().clear();
    let science = Oak::at(&api, KEY, "ks3", "science", &cache, Duration::from_millis(5));
    let withdrawn = science.withdrawn(&["good", "flagged"]).unwrap();
    assert_eq!(withdrawn.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["flagged"]);
    assert_eq!(paths(&seen), [LICENCES]);
}

/// Questions of every type for the lesson "good". `pictures` is the address of the picture server.
fn questions(pictures: &str) -> String {
    let text = |t: &str| format!(r#"{{"type":"text","content":"{t}"}}"#);
    let pair = |a: &str, b: &str| format!(r#"{{"matchOption":{},"correctChoice":{}}}"#, text(a), text(b));
    let picture = |name: &str, more: &str| {
        format!(r#"{{"url":"{pictures}/{name}.png","width":900,"height":600,"alt":"A shape"{more}}}"#)
    };
    let q = |kind: &str, ask: &str, more: &str, answers: &[String]| {
        format!(
            r#"{{"question":"{ask}","questionType":"{kind}"{more},"answers":[{}]}}"#, answers.join(",")
        )
    };
    let option = |content: &str, wrong: bool, kind: &str| {
        format!(r#"{{"type":"{kind}","content":{content},"distractor":{wrong}}}"#)
    };
    let shape = picture("shape", r#","attribution":"Shape by B, CC BY 2.0""#);
    let locked = picture("locked", r#","attribution":"By C, CC BY-ND 2.0""#);
    let starter = [
        q("multiple-choice", "Which rectangles have the same area and perimeter?",
            &format!(r#","questionImage":{shape}"#),
            &[option("\"<b>Area</b> in squares\"", false, "text"), option(&shape, true, "image")]),
        q("short-answer", "Half is {{ }}", "", &[text("$$1 \\\\over 2$$"), text("0.5")]),
        q("drawing", "Draw it", "", &[]),
    ];
    let exit = [
        q("match", "Match", "", &[pair("a", "1"), pair("b", "2")]),
        q("order", "Sort", "", &[
            r#"{"order":2,"type":"text","content":"last"}"#.into(),
            r#"{"order":1,"type":"text","content":"first"}"#.into(),
        ]),
        q("multiple-choice", "Locked?", &format!(r#","questionImage":{locked}"#), &[option("\"x\"", false, "text")]),
        q("multiple-choice", "Gone?", &format!(r#","questionImage":{}"#, picture("gone", "")), &[]),
        q("multiple-choice", "None right?", "", &[option("\"x\"", true, "text"), option("\"y\"", true, "text")]),
    ];
    format!(
        r#"[{{"lessonSlug":"good","lessonTitle":"Good","starterQuiz":[{}],"exitQuiz":[{}]}}]"#,
        starter.join(","), exit.join(",")
    )
}

#[test]
fn quizzes_are_kept_small_with_their_pictures_and_credits() {
    let dir = folder("oak-quiz");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("shape.png");
    onebar::media::run([
        "-f", "lavfi", "-i", "testsrc=s=900x600:d=1", "-frames:v", "1", file.to_str().unwrap(),
    ])
    .unwrap();
    let shape = std::fs::read(&file).unwrap();
    let (pictures, fetched) = server(move |p, _| match p {
        "/shape.png" => (200, String::new(), shape.clone()),
        _ => (404, String::new(), Vec::new()),
    });
    let (api, seen) = server(move |p, _| match p {
        QUESTIONS => {
            let (status, headers, body) = ok("[]");
            (status, format!("{headers}Link: <x?offset=300>; rel=\"next\"\r\n"), body)
        }
        QUESTIONS_2 => ok(&questions(&pictures)),
        _ => small_oak(p),
    });
    let cache = dir.join("cache");
    let first = oak(&api, &cache);
    let list = first.list().unwrap();
    seen.lock().unwrap().clear();
    let quiz = first.quiz(&list[0], &dir).unwrap().unwrap();
    assert_eq!(first.quiz(&list[2], &dir).unwrap(), None);
    // Key points and mistakes are in the bulk file.
    assert_eq!(paths(&seen), [QUESTIONS, QUESTIONS_2]);
    assert_eq!((quiz.starter.len(), quiz.exit.len()), (2, 2));
    assert_eq!(quiz.exit[1].answer, onebar::quiz::Answer::Order(vec!["first".into(), "last".into()]));
    assert_eq!(quiz.images.len(), 1, "the same picture is kept once");
    let image = &quiz.images[0];
    assert_eq!((image.w, image.h, image.credit.as_str()), (480, 320, "Shape by B, CC BY 2.0"));
    assert!(std::fs::read(dir.join("q1.webp")).unwrap().starts_with(b"RIFF"));
    let jpeg = std::fs::read(dir.join("q1.jpg")).unwrap();
    assert!(jpeg.starts_with(b"\xff\xd8") && jpeg.len() as u64 == image.jpeg);
    let size = onebar::media::probe(&dir.join("q1.jpg")).unwrap();
    assert_eq!((size.width, size.height), (480, 320));
    let reasons = ["unknown question type", "does not allow changed copies", "missing at Oak", "no right answer"];
    assert_eq!(quiz.skipped.len(), 4);
    for (skipped, reason) in quiz.skipped.iter().zip(reasons) {
        assert!(skipped.contains(reason), "{skipped}");
    }
    // Pictures come without the key, and forbidden ones are not even fetched.
    assert_eq!(*fetched.lock().unwrap(), [("/shape.png".to_owned(), None), ("/gone.png".to_owned(), None)]);

    let script = quiz.script();
    for part in ["&lt;b&gt;Area", "\"1/2\",\"0.5\"", "\"n\":0", "Shape by B", "Draw the squares"] {
        assert!(script.contains(part), "{part} is missing in {script}");
    }

    // A second run has the questions already. They go when the bulk file is replaced.
    seen.lock().unwrap().clear();
    let again = oak(&api, &cache);
    again.list().unwrap();
    assert_eq!(again.quiz(&list[0], &dir).unwrap().unwrap(), quiz);
    assert_eq!(paths(&seen), [LICENCES]);
    seen.lock().unwrap().clear();
    let fresh = oak(&api, &cache).refresh(true);
    fresh.list().unwrap();
    fresh.quiz(&list[0], &dir).unwrap();
    assert!(paths(&seen).contains(&QUESTIONS.to_owned()));
}
