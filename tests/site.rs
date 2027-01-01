//! Builds the website from a small made-up library.

use onebar::library::{Record, CAPTIONS, RECORD};
use onebar::produce::VideoFile;
use onebar::site;
use onebar::source::Lesson;
use std::fs;
use std::path::{Path, PathBuf};

fn add(library: &Path, id: &str, title: &str, subject: &str, year: &str, unit: &str, position: usize) {
    let dir = library.join("test").join(id);
    fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    for (name, bytes) in [("small.mp4", 100_000), ("lesson.mp4", 300_000)] {
        fs::write(dir.join(name), vec![1; bytes]).unwrap();
        let mime = "video/mp4; codecs=\"x\"".to_owned();
        files.push(VideoFile { name: name.into(), mime, bytes: bytes as u64 });
    }
    fs::write(dir.join(CAPTIONS), "WEBVTT\n\n00:00.000 --> 00:01.000\nHello <b>class</b>\n").unwrap();
    let lesson = Lesson {
        id: id.into(),
        source: "test".into(),
        title: title.into(),
        subject: subject.into(),
        years: if year.is_empty() { vec![] } else { vec![year.into()] },
        unit: unit.into(),
        source_url: "https://example.org/lesson".into(),
        licence: "CC BY 4.0".into(),
        licence_url: "javascript:alert(1)".into(),
        attribution: format!("By <{id}>"),
        third_party: vec![],
        guidance: vec![],
    };
    let record = Record {
        lesson, position, files, original_bytes: 9, duration_s: 600.0, captions: true, work_s: 1.0,
    };
    fs::write(dir.join(RECORD), serde_json::to_vec(&record).unwrap()).unwrap();
}

fn pages(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for f in fs::read_dir(dir).unwrap() {
        let path = f.unwrap().path();
        if path.is_dir() {
            found.extend(pages(&path));
        } else if path.extension().is_some_and(|e| e == "html") {
            found.push(path);
        }
    }
    found
}

fn website(name: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    let (library, out) = (dir.join("lessons"), dir.join("site"));
    add(&library, "b", "Second & <script>alert(1)</script>", "Maths", "7", "Area", 2);
    add(&library, "a", "Third", "Maths", "7", "Area", 3);
    add(&library, "c", "First", "Maths", "7", "Shapes", 1);
    add(&library, "d", "Old", "Maths", "10", "Circles", 4);
    add(&library, "e", "Only", "Religious Education", "", "", 5);
    assert_eq!(site::build(&library, &out).unwrap(), 5);
    (library, out)
}

#[test]
fn every_link_leads_somewhere_and_pages_stay_small() {
    let (_, out) = website("site-links");
    let all = pages(&out);
    // Home, saved, two subjects, three years, five lessons.
    assert_eq!(all.len(), 12);
    for page in all {
        let html = fs::read_to_string(&page).unwrap();
        assert!(html.len() < 4000, "{} has {} bytes", page.display(), html.len());
        assert!(!html.contains("<script>alert") && !html.contains("javascript:"), "{html}");
        for attribute in ["href=\"", "src=\""] {
            for rest in html.split(attribute).skip(1) {
                let link = rest.split('"').next().unwrap();
                if link.starts_with("https://") || link.starts_with("data:") {
                    continue;
                }
                assert!(page.parent().unwrap().join(link).is_file(), "{}: {link}", page.display());
            }
        }
    }
    // What a first visitor downloads before choosing a lesson.
    let first: u64 = ["index.html", "style.css", "app.js", "sw.js", "saved.html"]
        .iter()
        .map(|f| fs::metadata(out.join(f)).unwrap().len())
        .sum();
    assert!(first < 20_000, "{first}");
}

#[test]
fn lessons_are_in_teaching_order_with_size_and_credit() {
    let (_, out) = website("site-order");
    let year = fs::read_to_string(out.join("s/maths-year-7.html")).unwrap();
    let place = |t: &str| year.find(t).unwrap_or_else(|| panic!("{t} is missing"));
    assert!(place("Shapes") < place("First") && place("First") < place("Area"));
    assert!(place("Second &amp; ") < place("Third"));
    assert!(year.contains("data-small=\"0.1 MB\">0.3 MB"));
    let lesson = fs::read_to_string(out.join("l/test-a.html")).unwrap();
    for part in ["preload=\"none\"", "By &lt;a&gt;", "CC BY 4.0", "https://example.org/lesson", "Hello class", "10 minutes"] {
        assert!(lesson.contains(part), "{part} is missing");
    }
    // The small file comes first, because browsers take the first one they can play.
    assert!(lesson.find("small.mp4") < lesson.find("lesson.mp4"));
}

#[test]
fn rebuilding_is_safe() {
    let (library, out) = website("site-again");
    let version = |out: &Path| fs::read_to_string(out.join("sw.js")).unwrap();
    let before = version(&out);
    site::build(&library, &out).unwrap();
    assert_eq!(before, version(&out), "phones would fetch everything again without a reason");
    add(&library, "f", "New", "Science", "3", "Plants", 6);
    site::build(&library, &out).unwrap();
    assert_ne!(before, version(&out));
    // The converted lessons are untouched, and foreign folders are never emptied.
    assert_eq!(fs::metadata(library.join("test/a/lesson.mp4")).unwrap().len(), 300_000);
    let foreign = library.parent().unwrap().join("foreign");
    fs::create_dir_all(&foreign).unwrap();
    fs::write(foreign.join("homework.txt"), "keep").unwrap();
    assert!(site::build(&library, &foreign).is_err());
    assert!(foreign.join("homework.txt").exists());
}
