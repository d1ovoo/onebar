//! Converts a small made-up source with good, broken and forbidden lessons.

use onebar::library::{records, run, Batch, Summary, CAPTIONS, RECORD};
use onebar::media;
use onebar::produce::{Settings, STANDARD};
use onebar::quiz::{Answer, Question, Quiz, QUIZ};
use onebar::source::{Entry, Lesson, Source};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Fake {
    video: PathBuf,
    downloads: AtomicUsize,
    quiz_works: AtomicBool,
}

const IDS: [&str; 6] = ["good-1", "broken", "no-derivatives", "blocked", "../escape", "good-2"];

impl Source for Fake {
    fn name(&self) -> &str {
        "fake"
    }

    fn list(&self) -> anyhow::Result<Vec<Entry>> {
        Ok(IDS
            .iter()
            .map(|id| Entry {
                id: id.to_string(),
                title: id.to_uppercase(),
                unit: String::new(),
                unit_id: String::new(),
                blocked: (*id == "blocked").then(|| "third-party content".to_owned()),
            })
            .collect())
    }

    fn lesson(&self, e: &Entry) -> anyhow::Result<Lesson> {
        let licence = if e.id == "no-derivatives" { "CC BY-ND 4.0" } else { "CC BY 4.0" };
        Ok(Lesson {
            id: e.id.clone(),
            source: "fake".into(),
            title: e.title.clone(),
            subject: "Maths".into(),
            years: vec!["7".into()],
            unit: "Unit".into(),
            source_url: "https://example.org".into(),
            licence: licence.into(),
            licence_url: "https://example.org/licence".into(),
            attribution: "By someone".into(),
            third_party: vec![],
            guidance: vec![],
        })
    }

    fn video(&self, e: &Entry, to: &Path) -> anyhow::Result<()> {
        self.downloads.fetch_add(1, Ordering::Relaxed);
        if e.id == "broken" {
            fs::write(to, "this is not a video")?;
        } else {
            fs::copy(&self.video, to)?;
        }
        Ok(())
    }

    fn captions(&self, e: &Entry) -> anyhow::Result<Option<String>> {
        Ok((e.id == "good-1").then(|| "WEBVTT\n".to_owned()))
    }

    fn quiz(&self, _: &Entry, folder: &Path) -> anyhow::Result<Option<Quiz>> {
        fs::write(folder.join("q1.webp"), "new picture")?;
        anyhow::ensure!(self.quiz_works.load(Ordering::Relaxed), "no internet");
        let question = Question { ask: "1 + 1?".into(), image: None, answer: Answer::Short(vec!["2".into()]) };
        let skipped = vec!["too strange: Why?".into()];
        Ok(Some(Quiz { exit: vec![question], skipped, ..Quiz::default() }))
    }
}

#[test]
fn a_batch_survives_bad_lessons_and_continues_where_it_stopped() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("library");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let video = dir.join("source.mp4");
    let to = video.to_str().unwrap();
    media::run([
        "-f", "lavfi", "-i", "color=white:s=320x180:r=25:d=4", "-f", "lavfi", "-i", "sine=d=4",
        "-pix_fmt", "yuv420p", to,
    ])
    .unwrap();
    let source = Fake { video, downloads: AtomicUsize::new(0), quiz_works: AtomicBool::new(false) };
    let library = dir.join("lessons");
    let batch = Batch {
        jobs: 3,
        limit: None,
        only: vec![],
        dry_run: false,
        settings: Settings { av1_preset: 8, ..Settings::default() },
    };

    let first = run(&source, &library, &batch).unwrap();
    assert_eq!(first, Summary { converted: 2, already_done: 0, refused: 2, failed: 2 });
    let done = records(&library).unwrap();
    assert_eq!(done.iter().map(|d| d.1.lesson.id.as_str()).collect::<Vec<_>>(), ["good-1", "good-2"]);
    let folder = library.join("fake/good-1");
    assert!(folder.join(CAPTIONS).exists() && done[0].1.captions && !done[1].1.captions);
    // Two files, smallest first, and the attribution travels inside them.
    let files = &done[0].1.files;
    assert_eq!(files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["small.mp4", "lesson.mp4"]);
    assert!(files[0].bytes < files[1].bytes);
    for f in files {
        let inside = fs::read(folder.join(&f.name)).unwrap();
        assert_eq!(inside.len() as u64, f.bytes);
        assert!(inside.windows(10).any(|w| w == b"By someone"), "{}", f.name);
    }
    assert_eq!(done[0].1.lesson.attribution, "By someone");
    // The sound alone and with slides, as long as the lesson and with the attribution inside.
    let listen = done[0].1.listen.as_ref().unwrap();
    let names: Vec<&str> = listen.files().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["slides-small.mp4", "sound-small.mp4", "sound.mp4"]);
    for f in listen.files() {
        let inside = fs::read(folder.join(&f.name)).unwrap();
        assert_eq!(inside.len() as u64, f.bytes);
        assert!(inside.windows(10).any(|w| w == b"By someone"), "{}", f.name);
        let long = media::duration(&folder.join(&f.name)).unwrap();
        assert!((3.5..5.5).contains(&long), "{} takes {long} s", f.name);
    }
    // Lessons converted before listening existed get the same files later.
    let mut old = done[0].1.clone();
    old.listen = None;
    fs::write(folder.join(RECORD), serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(onebar::library::add_listening(&library).unwrap(), 1);
    assert_eq!(onebar::library::add_listening(&library).unwrap(), 0);
    // A damaged one does not hide the lesson, and is made again.
    fs::remove_file(folder.join("sound.mp4")).unwrap();
    // A website shares the other files on disk, and must not notice.
    let shared = library.join("shared.mp4");
    fs::hard_link(folder.join("sound-small.mp4"), &shared).unwrap();
    fs::write(&shared, "as it was").unwrap();
    let left = onebar::library::records(&library).unwrap();
    assert!(left.iter().any(|(f, r)| *f == folder && r.listen.is_none()));
    assert_eq!(onebar::library::add_listening(&library).unwrap(), 1);
    assert!(folder.join("sound.mp4").is_file() && !folder.join("listen.part").exists());
    assert_eq!(fs::read_to_string(&shared).unwrap(), "as it was");
    fs::remove_file(&shared).unwrap();
    // Nothing half-finished stays behind, and nothing was written outside the library.
    let mut names: Vec<_> = fs::read_dir(library.join("fake"))
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["failures.jsonl", "good-1", "good-2", "refused.jsonl"]);
    assert!(!library.join("escape").exists() && !library.join("escape.part").exists());
    let failures = fs::read_to_string(library.join("fake/failures.jsonl")).unwrap();
    assert!(failures.contains("broken") && failures.contains("escape"), "{failures}");

    // As if the computer had been switched off: one lesson half copied, one half converted.
    fs::write(library.join("fake/good-2").join(STANDARD), "cut off").unwrap();
    fs::create_dir_all(library.join("fake/good-1.part/work")).unwrap();
    // The source had another order when this one was converted.
    let mut moved = done[0].1.clone();
    moved.position = 99;
    fs::write(folder.join(RECORD), serde_json::to_vec(&moved).unwrap()).unwrap();
    // Lessons that were not chosen get their new place too.
    let other = Batch { only: vec!["blocked".into()], ..batch.clone() };
    run(&source, &library, &other).unwrap();
    assert_eq!(records(&library).unwrap()[0].1.position, 0);
    source.downloads.store(0, Ordering::Relaxed);
    let second = run(&source, &library, &batch).unwrap();
    assert_eq!(second, Summary { converted: 1, already_done: 1, refused: 2, failed: 2 });
    // Only the damaged and the broken lesson are fetched again.
    assert_eq!(source.downloads.load(Ordering::Relaxed), 2);
    let positions: Vec<_> = records(&library).unwrap().iter().map(|d| d.1.position).collect();
    assert_eq!(positions, [0, 5]);
    assert!(library.join("fake/good-2").join(RECORD).exists());

    // Quizzes that could not be fetched never stopped a lesson, and are added without its video.
    assert!(!folder.join(QUIZ).exists());
    source.quiz_works.store(true, Ordering::Relaxed);
    source.downloads.store(0, Ordering::Relaxed);
    let third = run(&source, &library, &batch).unwrap();
    assert_eq!((third.converted, third.already_done), (0, 2));
    assert_eq!(source.downloads.load(Ordering::Relaxed), 1, "only the broken lesson");
    assert_eq!(Quiz::read(&folder).unwrap().exit.len(), 1);
    let left_out = fs::read_to_string(library.join("fake/quiz-skipped.jsonl")).unwrap();
    assert_eq!(left_out.lines().count(), 2, "{left_out}");
    fs::write(folder.join(QUIZ), "{\"exit\":[").unwrap();
    run(&source, &library, &batch).unwrap();
    assert_eq!(Quiz::read(&folder).unwrap().exit.len(), 1, "a damaged quiz is fetched again");
    // So is one from before there were JPEG copies, which stays until then.
    fs::write(folder.join("q1.webp"), "picture").unwrap();
    let old = r#"{"starter":[],"exit":[],"points":[],"mistakes":[],"images":[{"file":"q1.webp","w":9,"h":9,"bytes":7}]}"#;
    fs::write(folder.join(QUIZ), old).unwrap();
    assert!(Quiz::read(&folder).is_some_and(|q| !q.jpegs()));
    source.quiz_works.store(false, Ordering::Relaxed);
    run(&source, &library, &batch).unwrap();
    assert!(Quiz::read(&folder).is_some_and(|q| q.exit.is_empty()));
    assert_eq!(fs::read_to_string(folder.join("q1.webp")).unwrap(), "picture", "the old quiz keeps its pictures");
    // An interrupted run of an earlier version left this file.
    fs::write(folder.join("quiz.part"), "{").unwrap();
    source.quiz_works.store(true, Ordering::Relaxed);
    run(&source, &library, &batch).unwrap();
    assert_eq!(Quiz::read(&folder).unwrap().exit.len(), 1);
    assert!(!folder.join("quiz.new").exists());
}
