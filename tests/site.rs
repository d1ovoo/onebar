//! Builds the website from a small made-up library.

use onebar::listen::Listen;
use onebar::library::{Record, CAPTIONS, RECORD};
use onebar::produce::VideoFile;
use onebar::quiz::{Answer, Image, Question, Quiz, QUIZ};
use onebar::site;
use onebar::source::Lesson;
use std::fs;
use std::path::{Path, PathBuf};

fn add(library: &Path, id: &str, title: &str, subject: &str, year: &str, unit: &str, position: usize) {
    let dir = library.join("test").join(id);
    fs::create_dir_all(&dir).unwrap();
    let made = |files: &[(&str, usize)]| -> Vec<VideoFile> {
        let one = |&(name, bytes): &(&str, usize)| {
            fs::write(dir.join(name), vec![1; bytes]).unwrap();
            VideoFile { name: name.into(), mime: "video/mp4; codecs=\"x\"".into(), bytes: bytes as u64 }
        };
        files.iter().map(one).collect()
    };
    let files = made(&[("small.mp4", 100_000), ("lesson.mp4", 300_000)]);
    // One lesson stays as it was before listening existed.
    let listen = (id != "e").then(|| Listen {
        slides: made(&[("slides-small.mp4", 60_000)]).pop(),
        sound: made(&[("sound-small.mp4", 50_000), ("sound.mp4", 150_000)]),
    });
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
        lesson, position, files, original_bytes: 9, duration_s: 600.0, captions: true, listen, withdrawn: None, work_s: 1.0,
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
    // Home, saved, two subjects, three years, five lessons and their texts.
    assert_eq!(all.len(), 17);
    for page in all {
        let html = fs::read_to_string(&page).unwrap();
        assert!(html.len() < 4000, "{} has {} bytes", page.display(), html.len());
        assert!(!html.contains("<script>alert") && !html.contains("javascript:"), "{html}");
        for attribute in ["href=\"", "src=\""] {
            for rest in html.split(attribute).skip(1) {
                let link = rest.split(['"', '?']).next().unwrap();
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
    let home = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(home.contains("<style>") && !home.contains("stylesheet"), "the home page waits for no other file");
    // The script for studying is fetched with the first lesson, not before.
    for f in ["index.html", "saved.html", "sw.js"] {
        assert!(!fs::read_to_string(out.join(f)).unwrap().contains("'study.js'"));
        assert!(!fs::read_to_string(out.join(f)).unwrap().contains("src=\"study.js\""));
    }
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
    for part in ["preload=\"none\"", "By &lt;a&gt;", "CC BY 4.0", "https://example.org/lesson", "10 minutes"] {
        assert!(lesson.contains(part), "{part} is missing");
    }
    // Corrected captions get a new address, because phones keep the old one.
    assert!(lesson.contains("captions.vtt?"), "{lesson}");
    // The small file comes first, because browsers take the first one they can play.
    let player = &lesson[lesson.find("<video").unwrap()..];
    assert!(player.find("small.mp4").unwrap() < player.find("lesson.mp4").unwrap());
    // Lessons in the same unit link to their neighbours in teaching order, with sizes; other units do not.
    assert!(lesson.contains("href=\"test-b.html\"><span>Previous: Second &amp; ") && !lesson.contains("Next:"));
    let second = fs::read_to_string(out.join("l/test-b.html")).unwrap();
    assert!(second.contains("href=\"test-a.html\"><span>Next: Third</span>") && !second.contains("Previous:"));
    let alone = fs::read_to_string(out.join("l/test-c.html")).unwrap();
    assert!(!alone.contains("aria-label=\"Unit lessons\""));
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
    // Phones keep the lists they opened, so a change that only a list shows needs a new version too.
    let before = version(&out);
    add(&library, "f", "Newer", "Science", "3", "Plants", 6);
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

#[test]
fn a_quiz_costs_nothing_until_it_is_opened() {
    let (library, out) = website("site-quiz");
    let page = |id: &str| fs::read_to_string(out.join(format!("l/test-{id}.html"))).unwrap();
    let without = page("a");
    assert!(!without.contains("id=\"quiz\""));
    let folder = library.join("test/a");
    fs::write(folder.join("q1.webp"), vec![1; 4000]).unwrap();
    let image = Image {
        file: "q1.webp".into(), w: 480, h: 320, bytes: 4000, jpeg: 0, alt: String::new(), credit: "By <B>".into(),
    };
    let question = Question {
        ask: "</script>\u{2028}?".into(), image: Some(0), answer: Answer::Short(vec!["yes".into()]),
    };
    let mut quiz = Quiz { exit: vec![question], images: vec![image], ..Quiz::default() };
    fs::write(folder.join(QUIZ), serde_json::to_vec(&quiz).unwrap()).unwrap();
    site::build(&library, &out).unwrap();
    let with = page("a");
    // One button. Neither the questions nor the script that shows them are on the page.
    assert!(with.len() - without.len() < 220, "{}", with.len() - without.len());
    assert!(with.contains("(1 question, "), "{with}");
    assert!(!with.contains("update.js") && out.join("update.js").is_file());
    assert!(!with.contains("save.js") && out.join("save.js").is_file());
    assert!(!with.contains("quiz.js") && !with.contains("questions.js"));
    assert!(out.join("quiz.js").is_file() && out.join("media/test/a/q1.webp").is_file());
    let script = fs::read_to_string(out.join("media/test/a/questions.js")).unwrap();
    assert!(script.starts_with("onebarQuiz.data({") && !script.contains("</script>"), "{script}");
    assert!(!script.contains('\u{2028}'));
    // A corrected picture or question gets a new address, because phones keep the old one.
    let version = |page: &str| page.split("data-version=\"").nth(1).unwrap()[..8].to_owned();
    fs::write(folder.join("q1.webp"), vec![2; 4000]).unwrap();
    site::build(&library, &out).unwrap();
    assert_ne!(version(&page("a")), version(&with));
    // Browsers without WebP get JPEG copies, and are told their size.
    assert!(!with.contains("data-jpeg") && !script.contains("\"j\":1"));
    fs::write(folder.join("q1.jpg"), vec![3; 9000]).unwrap();
    quiz.images[0].jpeg = 9000;
    fs::write(folder.join(QUIZ), serde_json::to_vec(&quiz).unwrap()).unwrap();
    site::build(&library, &out).unwrap();
    let kb = |page: &str, mark: &str| page.split(mark).nth(1).unwrap().split(['"', ' ']).next().unwrap().parse::<u32>().unwrap();
    assert_eq!(kb(&page("a"), "data-jpeg=\""), kb(&page("a"), "(1 question, ") + 5);
    assert!(out.join("media/test/a/q1.jpg").is_file());
    assert!(fs::read_to_string(out.join("media/test/a/questions.js")).unwrap().contains("\"j\":1"));
    let before = version(&page("a"));
    fs::write(folder.join("q1.jpg"), vec![4; 9000]).unwrap();
    site::build(&library, &out).unwrap();
    assert_ne!(version(&page("a")), before);
    // A lesson whose pictures are incomplete is shown without its quiz.
    fs::remove_file(folder.join("q1.jpg")).unwrap();
    site::build(&library, &out).unwrap();
    assert_eq!(page("a"), without);
}

/// The rules for answers and reviews, in the real script. Needs Node.js, which the tool itself does not.
#[test]
fn answers_and_review_dates() {
    let test = r#"
        var assert = require('assert'), fs = require('fs');
        global.window = {};
        global.document = {
            documentElement: { getAttribute: function () { return ''; } },
            createElement: function () { return { appendChild: function () {} }; },
            createTextNode: function () {},
            getElementsByTagName: function () { return [{ appendChild: function () {} }]; },
            getElementById: function () { return null; }
        };
        (0, eval)(fs.readFileSync('web/quiz.js', 'utf8'));
        var q = window.onebarQuiz;
        [['  Paris. ', 'paris', 2], ['1,000', '1000', 2], ['27 783', '27783', 2], ['3', '3.0', 2], ['x\u00b2 + 1', 'x^2+1', 2],
         ['\u22125', '-5', 2], ['54\u00b0', '54', 2], ['photosynthesys', 'photosynthesis', 1], ['freind', 'friend', 1],
         ['cat', 'car', 0], ['1001', '1000', 0], ['4', '5', 0], ['1/2', '1/3', 0], ['evaporation', 'condensation', 0]
        ].forEach(function (t) { assert.strictEqual(q.same(t[0], ['zzz', t[1]]), t[2], t[0]); });
        var one = ['q1.webp', 9, 9, '', 500], two = ['q2.webp', 9, 9, '', 600];
        function name(right, picture, pictures) { return q.name({ q: 'a', c: ['x', [1, 'y']], r: [right], i: picture }, pictures); }
        assert.notStrictEqual(name(0, 0, [one, two]), name(1, 0, [one, two]));
        assert.notStrictEqual(name(0, 0, [one, two]), name(0, 1, [one, two]));
        assert.strictEqual(q.name({ q: 'a', s: ['x'], i: 0 }, [two]), q.name({ q: 'a', s: ['x'], i: 1 }, [one, two]));
        var card = q.move(null, true, 100);
        assert.deepStrictEqual(card, [1, 103]);
        assert.deepStrictEqual(q.move(card, true, 101), card, 'practising early changes nothing');
        assert.deepStrictEqual(q.move(card, false, 101), [0, 102]);
        for (var i = 0, days = []; i < 5; i++) { var day = card[1]; card = q.move(card, true, day); days.push(card[1] - day); }
        assert.deepStrictEqual(days, [7, 16, 35, 35, 35]);
        assert(q.due([1, 100], 100) && !q.due([1, 101], 100) && q.due([1, 9000], 100));
    "#;
    match std::process::Command::new("node").args(["-e", test]).current_dir(env!("CARGO_MANIFEST_DIR")).output() {
        Ok(o) => assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr)),
        Err(_) => eprintln!("SKIPPED: Node.js is not installed"),
    }
}

#[test]
fn every_way_to_study_shows_its_size_and_reading_needs_no_media() {
    let (_, out) = website("site-ways");
    let lesson = fs::read_to_string(out.join("l/test-a.html")).unwrap();
    for part in [
        "<a hidden data-way=\"slides\" href=\"../media/test/a/slides-small.mp4\"",
        "data-way=\"voice\" href=\"../media/test/a/sound.mp4\" data-many=\"150000\"",
        "Voice only <span>0.1 MB</span>", "data-few=\"50000\"", "../media/test/a/text.html?", "kind=\"captions\"",
    ] {
        assert!(lesson.contains(part), "{part} is missing in {lesson}");
    }
    let text = fs::read_to_string(out.join("media/test/a/text.html")).unwrap();
    assert!(text.contains("Hello class") && text.contains("By &lt;a&gt;") && text.contains("CC BY 4.0"));
    for media in ["<video", "<audio", "<img", ".mp4", ".vtt"] {
        assert!(!text.contains(media), "reading must not need {media}");
    }
    // Many lessons can be saved as voices only, if all of them have one.
    let lists: String = fs::read_dir(out.join("s")).unwrap().map(|f| fs::read_to_string(f.unwrap().path()).unwrap()).collect();
    assert!(lists.contains("l/test-a.html\" data-voice=\"50000 150000\""), "{lists}");
    // A lesson converted before listening existed keeps watching and reading.
    let old = fs::read_to_string(out.join("l/test-e.html")).unwrap();
    assert!(!old.contains("data-way=\"voice\"") && old.contains("../media/test/e/text.html?"));
}
