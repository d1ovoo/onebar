//! Packs made from a small made-up library.

use clap::Parser;
use onebar::listen::Listen;
use onebar::library::{Record, CAPTIONS, RECORD};
use onebar::pack::{build, Choice, Pack, Video};
use onebar::produce::VideoFile;
use onebar::quiz::{Answer, Image, Question, Quiz, QUIZ};
use onebar::source::Lesson;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    choice: Choice,
}

fn choice(args: &[&str]) -> Choice {
    Cli::parse_from([&["pack"], args].concat()).choice
}

fn add(library: &Path, id: &str, title: &str, year: &str, unit: &str, position: usize) {
    let dir = library.join("test").join(id);
    fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    for (name, bytes) in [
        ("small.mp4", 1000), ("lesson.mp4", 3000), ("sound-small.mp4", 400), ("sound.mp4", 600), ("slides-small.mp4", 500),
    ] {
        fs::write(dir.join(name), vec![1; bytes]).unwrap();
        files.push(VideoFile { name: name.into(), mime: "video/mp4".into(), bytes: bytes as u64 });
    }
    let listen = Some(Listen { slides: files.pop(), sound: files.split_off(2) });
    fs::write(dir.join(CAPTIONS), "WEBVTT\n\n00:00.000 --> 00:01.000\n50% \"of\" #1\n").unwrap();
    let lesson = Lesson {
        id: id.into(),
        source: "test".into(),
        title: title.into(),
        subject: "Maths".into(),
        years: vec![year.into()],
        unit: unit.into(),
        source_url: "https://example.org/lesson".into(),
        licence: "CC BY 4.0".into(),
        licence_url: "https://example.org/licence".into(),
        attribution: format!("By {id}"),
        third_party: vec![],
        guidance: vec![],
    };
    let record = Record {
        lesson, position, files, original_bytes: 9, duration_s: 600.0, captions: true, listen, withdrawn: None, work_s: 1.0,
    };
    fs::write(dir.join(RECORD), serde_json::to_vec(&record).unwrap()).unwrap();
}

/// A library with three lessons in two units, and a folder for packs.
fn library(name: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lessons");
    add(&library, "a", "Second: caf\u{e9}?", "7", "Area & more", 2);
    add(&library, "b", "First", "7", "Area & more", 1);
    add(&library, "c", "Circles", "10", "Circles", 3);
    (library, dir.join("packs"))
}

fn make(name: &str, args: &[&str]) -> Pack {
    let (library, out) = library(name);
    build(&library, &out, None, &choice(args), true).unwrap()
}

#[test]
fn a_unit_is_complete_and_needs_no_server() {
    let p = make("pack-unit", &["--unit", "area more"]);
    assert_eq!(p.lessons, 2);
    assert!(p.folder.ends_with("area-more"));
    // File managers show the lessons in teaching order.
    let videos = p.folder.join("videos/maths-year-7-area-more");
    for (name, bytes) in [("01-first.mp4", 3000), ("02-second-caf.mp4", 3000)] {
        assert_eq!(fs::metadata(videos.join(name)).unwrap().len(), bytes);
    }
    assert_eq!(fs::read_dir(&videos).unwrap().count(), 2, "only the chosen kind of video");
    let text = fs::read_to_string(p.folder.join("quiz/test-b/text.html")).unwrap();
    assert!(text.contains("50% &quot;of&quot; #1") && text.contains("href=\"../../l/test-b.html\""), "{text}");
    let html = fs::read_to_string(p.folder.join("l/test-b.html")).unwrap();
    assert!(html.contains("src=\"../videos/maths-year-7-area-more/01-first.mp4\""));
    assert!(html.contains("src=\"data:text/vtt,WEBVTT%0A%0A00:00.000 --%3E 00:01.000%0A50%25 %22of%22 %231%0A\""), "{html}");
    assert!(html.contains("href=\"../quiz/test-b/text.html\"") && p.folder.join("study.js").is_file());
    assert!(!html.contains("data-way=\"voice\"") && !html.contains("data-way=\"slides\""), "{html}");
    assert!(html.contains("cannot open the pages") && html.contains("By b"));
    assert!(!html.contains("saved.html") && !html.contains("id=\"save\""), "nothing that needs a server");
    assert!(!p.folder.join("sw.js").exists());
    assert!(!p.folder.join("l/test-c.html").exists());
    let readme = fs::read_to_string(p.folder.join("READ ME FIRST.txt")).unwrap();
    assert!(readme.contains("By a") && readme.contains("CC BY 4.0") && !readme.contains("By c") && !readme.contains("-voice"));
}

#[test]
fn the_zip_has_the_same_files() {
    let p = make("pack-zip", &["--year", "7", "--video", "both", "--listen"]);
    let (path, bytes) = p.zip.unwrap();
    assert_eq!(fs::metadata(&path).unwrap().len(), bytes);
    let mut zip = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let mut videos = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().to_owned();
        let inside = name.strip_prefix("year-7/").expect("everything is in one folder");
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        assert_eq!(data, fs::read(p.folder.join(inside)).unwrap(), "{name}");
        if name.ends_with(".mp4") {
            videos += 1;
            assert_eq!(f.compression(), zip::CompressionMethod::Stored);
        }
    }
    assert_eq!(videos, 10);
    assert!(!path.with_extension("zip.part").exists());
}

#[test]
fn a_wrong_choice_names_the_units() {
    let (library, out) = library("pack-wrong");
    let error = build(&library, &out, None, &choice(&["--unit", "Algebra"]), true).unwrap_err().to_string();
    assert!(error.contains("Maths, year 10: Circles") && error.contains("Area & more"), "{error}");
    assert!(!out.exists());
}

#[test]
fn names_in_other_scripts_are_told_apart() {
    let (library, out) = library("pack-script");
    add(&library, "d", "One", "7", "\u{434}\u{440}\u{43e}\u{431}\u{438}", 4);
    add(&library, "e", "Two", "7", "\u{443}\u{433}\u{43b}\u{44b}", 5);
    let unit = choice(&["--unit", "\u{414}\u{440}\u{43e}\u{431}\u{438}"]);
    assert_eq!(build(&library, &out, Some("fractions"), &unit, false).unwrap().lessons, 1);
    assert!(build(&library, &out, None, &unit, false).unwrap_err().to_string().contains("--name"));
}

#[test]
fn another_choice_does_not_replace_a_pack() {
    let (library, out) = library("pack-names");
    let name = |args: &[&str]| build(&library, &out, None, &choice(args), false).map(|p| p.folder);
    assert!(name(&["--only", "a"]).unwrap().ends_with("a"));
    assert!(name(&["--only", "b"]).unwrap().ends_with("b"));
    assert!(name(&["--only", "a", "--only", "b"]).unwrap_err().to_string().contains("--name"));
    add(&library, "d", "One", "7", "\u{430}\u{43b}\u{433}\u{435}\u{431}\u{440}\u{430} 1", 4);
    assert!(name(&["--unit", "\u{430}\u{43b}\u{433}\u{435}\u{431}\u{440}\u{430} 1"]).unwrap_err().to_string().contains("--name"));
    add(&library, "e", "Two", "7", "Other", 5);
    assert!(name(&["--unit", "Other"]).unwrap().ends_with("other"));
    assert!(build(&library, &out, Some("Other"), &choice(&["--only", "a"]), false).unwrap().folder.ends_with("other"));
    assert!(build(&library, &out, Some("!"), &Choice::default(), false).is_err());
}

#[test]
fn one_kind_of_video_is_enough() {
    let (library, out) = library("pack-kind");
    let only = Choice { video: Video::Small, only: vec!["c".into()], ..Choice::default() };
    let p = build(&library, &out, Some("For Ana / Tom"), &only, false).unwrap();
    assert!(p.zip.is_none() && p.folder.ends_with("for-ana-tom"));
    let videos = p.folder.join("videos/maths-year-10-circles");
    assert_eq!(fs::metadata(videos.join("01-circles.mp4")).unwrap().len(), 1000);
    assert_eq!(fs::read_dir(videos).unwrap().count(), 1);
    // Converted lessons stay as they are.
    assert_eq!(fs::metadata(library.join("test/c/lesson.mp4")).unwrap().len(), 3000);
}

#[test]
fn voices_and_slides_come_only_when_asked_for() {
    for (kind, expected) in [
        ("standard", &[("01-circles", 3000), ("01-circles-voice", 600)][..]),
        ("h264", &[("01-circles", 3000), ("01-circles-voice", 600)]),
        ("small", &[("01-circles", 1000), ("01-circles-slides-newer-phones", 500), ("01-circles-voice", 400)]),
    ] {
        let p = make(&format!("pack-listen-{kind}"), &["--unit", "circles", "--listen", "--video", kind]);
        let videos = p.folder.join("videos/maths-year-10-circles");
        assert_eq!(fs::read_dir(&videos).unwrap().count(), expected.len());
        let html = fs::read_to_string(p.folder.join("l/test-c.html")).unwrap();
        for (name, bytes) in expected {
            assert_eq!(fs::metadata(videos.join(format!("{name}.mp4"))).unwrap().len(), *bytes);
            assert!(html.contains(&format!("/{name}.mp4\"")), "{html}");
        }
        let readme = fs::read_to_string(p.folder.join("READ ME FIRST.txt")).unwrap();
        assert!(readme.contains("\"-voice\""));
        assert_eq!(readme.contains("\"-slides\""), kind == "small");
    }
}

#[test]
fn quizzes_come_along_without_mixing_up_their_pictures() {
    let (library, packs) = library("pack-quiz");
    for (id, picture) in [("a", 1), ("b", 2)] {
        let folder = library.join("test").join(id);
        fs::write(folder.join("q1.webp"), [picture; 50]).unwrap();
        fs::write(folder.join("q1.jpg"), [picture; 70]).unwrap();
        let image = Image { file: "q1.webp".into(), w: 9, h: 9, bytes: 50, jpeg: 70, alt: String::new(), credit: String::new() };
        let question = Question { ask: "?".into(), image: Some(0), answer: Answer::Short(vec!["yes".into()]) };
        let quiz = Quiz { exit: vec![question], images: vec![image], ..Quiz::default() };
        fs::write(folder.join(QUIZ), serde_json::to_vec(&quiz).unwrap()).unwrap();
    }
    let p = build(&library, &packs, None, &choice(&["--unit", "area-more"]), false).unwrap();
    for (id, picture) in [("a", 1), ("b", 2)] {
        let page = fs::read_to_string(p.folder.join(format!("l/test-{id}.html"))).unwrap();
        assert!(page.contains(&format!("data-media=\"../quiz/test-{id}/\"")), "{page}");
        assert_eq!(fs::read(p.folder.join(format!("quiz/test-{id}/q1.webp"))).unwrap(), [picture; 50]);
        assert_eq!(fs::read(p.folder.join(format!("quiz/test-{id}/q1.jpg"))).unwrap(), [picture; 70]);
        assert!(p.folder.join(format!("quiz/test-{id}/questions.js")).is_file());
    }
    assert!(p.folder.join("quiz.js").is_file());
    let without = build(&library, &packs, None, &choice(&["--unit", "circles"]), false).unwrap();
    assert!(!without.folder.join("quiz.js").exists());
}
