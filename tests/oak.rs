//! Tests the Oak client against a small fake server, so no key and no network are needed.

use onebar::oak::Oak;
use onebar::source::Source;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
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
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("authorization") {
                        key = Some(value.trim().to_owned());
                    }
                }
            }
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

fn oak(api: &str) -> Oak {
    Oak::at(api, KEY, "ks3", "maths", Duration::from_millis(5))
}

/// A small Oak with four lessons, one of them in two units.
fn small_oak(path: &str) -> (u16, String, Vec<u8>) {
    let page_two = path.contains("offset=300");
    let route = path.split('?').next().unwrap();
    match route {
        "/key-stages/ks3/subject/maths/check-restricted" if page_two => ok("{}"),
        "/key-stages/ks3/subject/maths/check-restricted" => {
            ok(r#"{"good":"ogl-compatible","bad":"restricted","twice":"ogl-compatible"}"#)
        }
        "/key-stages/ks3/subject/maths/lessons" if page_two => ok("[]"),
        "/key-stages/ks3/subject/maths/lessons" => ok(r#"[
            {"unitSlug":"u1","unitTitle":"Area","lessons":[
                {"lessonSlug":"good","lessonTitle":"Good"},{"lessonSlug":"bad","lessonTitle":"Bad"},
                {"lessonSlug":"twice","lessonTitle":"Twice"}]},
            {"unitSlug":"u2","unitTitle":"More area","lessons":[
                {"lessonSlug":"twice","lessonTitle":"Twice"},{"lessonSlug":"unknown","lessonTitle":"?"}]}]"#),
        "/units/u1/summary" => ok(r#"{"year":7,"unitSlug":"u1"}"#),
        "/lessons/good/summary" => ok(r#"{"lessonTitle":"Good","canonicalUrl":"https://oak/good",
            "subjectTitle":"Maths","units":[],"contentGuidance":[{"contentGuidanceLabel":"Uses scissors"}],
            "supervisionLevel":"Adult supervision suggested","downloadsAvailable":true}"#),
        "/lessons/good/assets" => ok(r#"{"oakUrl":"x","attribution":["Photo by A, CC BY 4.0"],
            "assets":[{"type":"video","label":"Video","url":"x"}]}"#),
        "/lessons/twice/assets" => ok(r#"{"oakUrl":"x","assets":[]}"#),
        "/lessons/twice/summary" => ok(r#"{"lessonTitle":"T","canonicalUrl":"x","subjectTitle":"Maths",
            "contentGuidance":null,"supervisionLevel":null}"#),
        "/lessons/good/transcript" => ok(r#"{"transcript":"Hi","vtt":"WEBVTT\n\n00:00.000 --> 00:01.000\nHi"}"#),
        _ => (404, String::new(), br#"{"message":"not found"}"#.to_vec()),
    }
}

#[test]
fn only_lessons_with_a_clear_licence_are_open() {
    let (api, seen) = server(|p, _| small_oak(p));
    let list = oak(&api).list().unwrap();
    let ids: Vec<_> = list.iter().map(|e| (e.id.as_str(), e.blocked.is_none())).collect();
    assert_eq!(ids, [("good", true), ("bad", false), ("twice", true), ("unknown", false)]);
    let expected = Some(format!("Bearer {KEY}"));
    assert!(seen.lock().unwrap().iter().all(|(_, key)| *key == expected));
}

#[test]
fn a_lesson_keeps_everything_that_must_be_shown() {
    let (api, _) = server(|p, _| small_oak(p));
    let oak = oak(&api);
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
}

#[test]
fn the_key_is_not_sent_to_the_video_server() {
    let (videos, seen) = server(|_, _| (200, String::new(), vec![7; 50_000]));
    let target = format!("{videos}/file.mp4");
    let (api, _) = server(move |p, _| match p {
        "/lessons/good/assets/video" => (302, format!("Location: {target}\r\n"), Vec::new()),
        _ => small_oak(p),
    });
    let oak = oak(&api);
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("oak-video.bin");
    oak.video(&oak.list().unwrap()[0], &file).unwrap();
    let mut saved = Vec::new();
    std::fs::File::open(&file).unwrap().read_to_end(&mut saved).unwrap();
    assert_eq!(saved, vec![7; 50_000]);
    assert_eq!(*seen.lock().unwrap(), [("/file.mp4".to_owned(), None)]);
}

#[test]
fn from_oak_to_a_finished_website() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("oak-site");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("video.mp4");
    let to = file.to_str().unwrap();
    onebar::media::run(["-f", "lavfi", "-i", "testsrc=s=640x360:d=3", "-pix_fmt", "yuv420p", to]).unwrap();
    let video = std::fs::read(&file).unwrap();
    let (api, _) = server(move |p, _| match p {
        "/lessons/good/assets/video" => (200, String::new(), video.clone()),
        _ => small_oak(p),
    });
    let batch = onebar::library::Batch {
        jobs: 2,
        limit: None,
        only: vec!["good".into(), "bad".into()],
        dry_run: false,
        settings: onebar::produce::Settings { av1_preset: 8, ..Default::default() },
    };
    let done = onebar::library::run(&oak(&api), &dir.join("lessons"), &batch).unwrap();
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
    assert_eq!(oak(&api).list().unwrap().len(), 4);
    // Four list pages, three tries each.
    assert_eq!(seen.lock().unwrap().len(), 12);
}

#[test]
fn a_wrong_key_stops_at_once_and_is_not_shown() {
    let (api, seen) = server(|_, _| (401, String::new(), Vec::new()));
    let oak = oak(&api);
    let error = format!("{:?}", oak.list().unwrap_err());
    assert!(error.contains("OAK_API_KEY"));
    assert!(!error.contains(KEY) && !format!("{oak:?}").contains(KEY));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn oak_explains_why_a_lesson_is_blocked() {
    let (api, _) = server(|p, _| match p {
        "/lessons/good/summary" => (
            400,
            String::new(),
            br#"{"message":"Lesson not available","data":{"cause":"Content is blocked for copyright reasons"}}"#
                .to_vec(),
        ),
        _ => small_oak(p),
    });
    let oak = oak(&api);
    let error = oak.lesson(&oak.list().unwrap()[0]).unwrap_err().to_string();
    assert!(error.contains("copyright"), "{error}");
}
