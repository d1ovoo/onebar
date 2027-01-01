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
            "supervisionLevel":"Adult supervision suggested","downloadsAvailable":true,
            "keyLearningPoints":[{"keyLearningPoint":"Area is measured in squares."}],
            "misconceptionsAndCommonMistakes":[{"misconception":"Pupils mix up perimeter and area of rectangles.",
            "response":"Draw the squares."}]}"#),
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
            &[option("\"<b>4</b>\"", false, "text"), option(&shape, true, "image")]),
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
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("oak-quiz");
    let _ = std::fs::remove_dir_all(&dir);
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
        p if p.contains("/questions") && p.contains("offset=300") => ok("[]"),
        p if p.contains("/questions") => ok(&questions(&pictures)),
        _ => small_oak(p),
    });
    let oak = oak(&api);
    let list = oak.list().unwrap();
    oak.lesson(&list[0]).unwrap();
    let before = seen.lock().unwrap().len();
    let quiz = oak.quiz(&list[0], &dir).unwrap().unwrap();
    assert_eq!(oak.quiz(&list[2], &dir).unwrap(), None);
    // Two pages for the whole subject; the summary was already there.
    assert_eq!(seen.lock().unwrap().len(), before + 2);

    assert_eq!((quiz.starter.len(), quiz.exit.len()), (2, 2));
    assert_eq!(quiz.exit[1].answer, onebar::quiz::Answer::Order(vec!["first".into(), "last".into()]));
    assert_eq!(quiz.images.len(), 1, "the same picture is kept once");
    let image = &quiz.images[0];
    assert_eq!((image.w, image.h, image.credit.as_str()), (480, 320, "Shape by B, CC BY 2.0"));
    assert!(std::fs::read(dir.join("q1.webp")).unwrap().starts_with(b"RIFF"));
    let reasons = ["unknown question type", "does not allow changed copies", "missing at Oak", "no right answer"];
    assert_eq!(quiz.skipped.len(), 4);
    for (skipped, reason) in quiz.skipped.iter().zip(reasons) {
        assert!(skipped.contains(reason), "{skipped}");
    }
    // Pictures come without the key, and forbidden ones are not even fetched.
    let fetched = fetched.lock().unwrap();
    assert_eq!(*fetched, [("/shape.png".to_owned(), None), ("/gone.png".to_owned(), None)]);

    let script = quiz.script();
    for part in ["&lt;b&gt;4", "\"1/2\",\"0.5\"", "\"n\":0", "Shape by B", "Draw the squares"] {
        assert!(script.contains(part), "{part} is missing in {script}");
    }
}
