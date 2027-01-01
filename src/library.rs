//! Converts many lessons, each exactly once, into a folder the website is made from:
//! `<library>/<source>/<lesson id>/` with the videos, `lesson.json` and maybe `captions.vtt`
//! and `quiz.json` with its pictures.
//!
//! A run can be stopped at any time and started again. Lessons that fail are written to
//! `failures.jsonl` and tried again in the next run; the others go on.

use crate::produce::{produce, Settings, VideoFile};
use crate::quiz::{self, Quiz, QUIZ};
use crate::source::{check_licence, Entry, Lesson, Source};
use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

pub const RECORD: &str = "lesson.json";
pub const CAPTIONS: &str = "captions.vtt";

/// One finished lesson.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    #[serde(flatten)]
    pub lesson: Lesson,
    /// Place in the list of its source, which is the order of teaching.
    pub position: usize,
    /// Smallest first. The last one plays on every phone.
    pub files: Vec<VideoFile>,
    pub original_bytes: u64,
    pub duration_s: f64,
    pub captions: bool,
    /// Download and conversion together, to predict the time of larger runs.
    pub work_s: f64,
}

impl Record {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.bytes).sum()
    }
}

#[derive(Clone, Debug)]
pub struct Batch {
    /// Lessons at the same time.
    pub jobs: usize,
    /// Stop after this many new lessons.
    pub limit: Option<usize>,
    /// Only lessons with these ids. Empty means all.
    pub only: Vec<String>,
    /// Show what would be done, but convert nothing.
    pub dry_run: bool,
    pub settings: Settings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub converted: usize,
    pub already_done: usize,
    pub refused: usize,
    pub failed: usize,
}

#[derive(Serialize)]
struct Problem<'a> {
    id: &'a str,
    title: &'a str,
    reason: String,
}

/// Reads all finished lessons of all sources.
pub fn records(library: &Path) -> Result<Vec<(PathBuf, Record)>> {
    let mut found = Vec::new();
    if !library.exists() {
        return Ok(found);
    }
    for source in fs::read_dir(library)? {
        let source = source?.path();
        if !source.is_dir() {
            continue;
        }
        for lesson in fs::read_dir(source)? {
            let folder = lesson?.path();
            if let Some(record) = finished(&folder) {
                found.push((folder, record));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// A lesson counts as finished only if its videos are complete.
fn finished(folder: &Path) -> Option<Record> {
    let record: Record = serde_json::from_slice(&fs::read(folder.join(RECORD)).ok()?).ok()?;
    let complete = |f: &VideoFile| {
        fs::metadata(folder.join(&f.name)).is_ok_and(|on_disk| on_disk.len() == f.bytes)
    };
    (!record.files.is_empty() && record.files.iter().all(complete)).then_some(record)
}

/// Ids become folder names and web addresses, so only harmless characters are allowed.
fn safe_id(id: &str) -> Result<()> {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if id.is_empty() || id.len() > 200 || !id.chars().all(ok) {
        bail!("the lesson id contains unusual characters");
    }
    Ok(())
}

pub fn run(source: &dyn Source, library: &Path, batch: &Batch) -> Result<Summary> {
    let root = library.join(source.name());
    fs::create_dir_all(&root).with_context(|| format!("cannot create {}", root.display()))?;
    let log = |file: &str, entry: &Entry, reason: String| -> Result<()> {
        let line = serde_json::to_string(&Problem { id: &entry.id, title: &entry.title, reason })?;
        let mut f = OpenOptions::new().create(true).append(true).open(root.join(file))?;
        Ok(writeln!(f, "{line}")?)
    };
    // These describe the latest run only.
    for file in ["failures.jsonl", "refused.jsonl", "quiz-skipped.jsonl"] {
        let _ = fs::remove_file(root.join(file));
    }

    let mut summary = Summary::default();
    let mut todo = Vec::new();
    let mut without_quiz = Vec::new();
    for (position, entry) in source.list()?.into_iter().enumerate() {
        if !batch.only.is_empty() && !batch.only.contains(&entry.id) {
            continue;
        }
        if let Some(reason) = &entry.blocked {
            summary.refused += 1;
            log("refused.jsonl", &entry, reason.clone())?;
        } else if safe_id(&entry.id).is_ok() && finished(&root.join(&entry.id)).is_some() {
            summary.already_done += 1;
            if !root.join(&entry.id).join(QUIZ).exists() {
                without_quiz.push(entry);
            }
        } else {
            todo.push((position, entry));
        }
    }
    todo.truncate(batch.limit.unwrap_or(usize::MAX));
    println!(
        "{}: {} to convert, {} already done, {} refused because of their licence",
        source.name(), todo.len(), summary.already_done, summary.refused
    );
    if let Some(text) = estimate(&records(library)?, todo.len(), batch.jobs) {
        println!("{text}");
    }

    if batch.dry_run {
        return Ok(summary);
    }

    // Lessons from before there were quizzes. Their videos are not touched.
    without_quiz.par_iter().for_each(|e| add_quiz(source, e, &root.join(&e.id)));

    let next = AtomicUsize::new(0);
    let shared = Mutex::new(summary);
    let total = todo.len();
    thread::scope(|s| {
        for _ in 0..batch.jobs.max(1) {
            s.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some((position, entry)) = todo.get(n) else { break };
                let result = one(source, entry, *position, &root, &batch.settings);
                let mut summary = shared.lock().expect("not poisoned");
                let place = format!("[{}/{total}] {}", n + 1, entry.id);
                match result {
                    Ok(Ok(r)) => {
                        summary.converted += 1;
                        println!(
                            "{place}: {:.1} MB -> {}, {:.0} s",
                            r.original_bytes as f64 / 1e6,
                            r.files.iter().map(|f| format!("{:.2} MB", f.bytes as f64 / 1e6))
                                .collect::<Vec<_>>().join(" and "),
                            r.work_s
                        );
                    }
                    Ok(Err(Refused(reason))) => {
                        summary.refused += 1;
                        println!("{place}: refused, {reason}");
                        let _ = log("refused.jsonl", entry, reason);
                    }
                    Err(e) => {
                        summary.failed += 1;
                        println!("{place}: FAILED, {e:#}");
                        let _ = log("failures.jsonl", entry, format!("{e:#}"));
                    }
                }
            });
        }
    });
    let mut skipped = Vec::new();
    for entry in without_quiz.iter().chain(todo.iter().map(|t| &t.1)) {
        for reason in Quiz::read(&root.join(&entry.id)).map(|q| q.skipped).unwrap_or_default() {
            log("quiz-skipped.jsonl", entry, reason.clone())?;
            skipped.push(reason);
        }
    }
    for (reason, n) in quiz::reasons(&skipped) {
        println!("{n} quiz questions left out: {reason}");
    }
    Ok(shared.into_inner().expect("not poisoned"))
}

/// A lesson is useful without its quiz, so problems here never stop it. The next run tries again.
fn add_quiz(source: &dyn Source, entry: &Entry, folder: &Path) {
    let result = source.quiz(entry, folder).and_then(|quiz| {
        if let Some(q) = quiz {
            // Written last: it means that all pictures are there.
            fs::write(folder.join(QUIZ), serde_json::to_vec(&q)?)?;
        }
        Ok(())
    });
    if let Err(e) = result {
        println!("{}: no quiz yet, {e:#}", entry.id);
    }
}

/// The licence does not allow using this lesson. Trying again would not help.
struct Refused(String);

/// Fetches and converts one lesson. The folder gets its final name only when everything is in it.
fn one(
    source: &dyn Source,
    entry: &Entry,
    position: usize,
    root: &Path,
    settings: &Settings,
) -> Result<Result<Record, Refused>> {
    safe_id(&entry.id)?;
    let started = Instant::now();
    let lesson = source.lesson(entry)?;
    if let Err(e) = check_licence(&lesson.licence) {
        return Ok(Err(Refused(format!("{e:#}"))));
    }
    // A folder left behind by a stopped run has the same name, so it is always ours.
    let part = root.join(format!("{}.part", entry.id));
    if part.exists() {
        fs::remove_dir_all(&part)?;
    }
    let work = part.join("work");
    fs::create_dir_all(&work)?;
    let result = (|| {
        let original = work.join("original");
        source.video(entry, &original)?;
        let (files, duration_s) = produce(&original, &part, &lesson, settings)?;
        let captions = source.captions(entry)?;
        if let Some(text) = &captions {
            fs::write(part.join(CAPTIONS), text)?;
        }
        add_quiz(source, entry, &part);
        let record = Record {
            lesson,
            position,
            files,
            original_bytes: fs::metadata(&original)?.len(),
            duration_s,
            captions: captions.is_some(),
            work_s: started.elapsed().as_secs_f64(),
        };
        fs::remove_dir_all(&work)?;
        fs::write(part.join(RECORD), serde_json::to_vec_pretty(&record)?)?;
        let folder = root.join(&entry.id);
        if folder.exists() {
            fs::remove_dir_all(&folder)?; // incomplete, or it would have been skipped
        }
        rename(&part, &folder)?;
        Ok(record)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&part);
    }
    result.map(Ok)
}

/// On Windows a virus scanner can hold new files for a moment.
fn rename(from: &Path, to: &Path) -> Result<()> {
    for _ in 0..20 {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
    }
    fs::rename(from, to).with_context(|| format!("cannot create {}", to.display()))
}

/// Time and storage for `lessons` more lessons, from what earlier lessons really took.
pub fn estimate(done: &[(PathBuf, Record)], lessons: usize, jobs: usize) -> Option<String> {
    if done.is_empty() || lessons == 0 {
        return None;
    }
    let mean = |f: fn(&Record) -> f64| done.iter().map(|d| f(&d.1)).sum::<f64>() / done.len() as f64;
    let n = lessons as f64;
    Some(format!(
        "Estimate from {} finished lessons: {:.1} hours with {jobs} at a time, {:.2} GB",
        done.len(),
        mean(|r| r.work_s) * n / jobs.max(1) as f64 / 3600.0,
        mean(|r| r.bytes() as f64) * n / 1e9
    ))
}
