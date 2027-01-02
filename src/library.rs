//! Converts many lessons, each exactly once, into a folder the website is made from:
//! `<library>/<source>/<lesson id>/` with the videos, `lesson.json` and maybe `captions.vtt`
//! and `quiz.json` with its pictures.
//!
//! A run can be stopped at any time and started again. Lessons that fail are written to
//! `failures.jsonl` and tried again in the next run; the others go on.

use crate::colours;
use crate::listen::{self, Listen};
use crate::media;
use crate::produce::{produce, Settings, VideoFile};
use crate::quiz::{self, Quiz, QUIZ};
use crate::source::{check_licence, Entry, Lesson, Source};
use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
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
    /// Missing in lessons without sound and in those converted before it existed; see `add_listening`.
    #[serde(default)]
    pub listen: Option<Listen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<String>,
    /// Download and conversion together, to predict the time of larger runs.
    pub work_s: f64,
}

impl Record {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.bytes).sum::<u64>() + self.listen.iter().flat_map(Listen::files).map(|f| f.bytes).sum::<u64>()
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

/// Reads all finished lessons that can still be shared.
pub fn records(library: &Path) -> Result<Vec<(PathBuf, Record)>> {
    Ok(all_records(library)?
        .into_iter()
        .filter(|(folder, r)| r.withdrawn.is_none() && finished(folder, r))
        .map(|(folder, mut r)| {
            r.listen = r.listen.filter(|l| l.files().all(|f| complete(&folder, f)));
            (folder, r)
        })
        .collect())
}

fn all_records(library: &Path) -> Result<Vec<(PathBuf, Record)>> {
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
            if folder.extension().is_some_and(|ext| ext == "part") {
                continue;
            }
            if let Some(record) = read_record(&folder) {
                found.push((folder, record));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

fn read_record(folder: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(folder.join(RECORD)).ok()?).ok()
}

fn complete(folder: &Path, file: &VideoFile) -> bool {
    fs::metadata(folder.join(&file.name)).is_ok_and(|on_disk| on_disk.len() == file.bytes)
}

/// A lesson counts as finished only if its videos are complete.
fn finished(folder: &Path, record: &Record) -> bool {
    !record.files.is_empty() && record.files.iter().all(|f| complete(folder, f))
}

fn write_record(folder: &Path, record: &Record) -> Result<()> {
    let part = folder.join("lesson.json.part");
    fs::write(&part, serde_json::to_vec_pretty(record)?)?;
    rename(&part, &folder.join(RECORD))
}

/// Adds the files for listening to lessons that were converted without them. Returns how many got them.
pub fn add_listening(library: &Path) -> Result<usize> {
    let mut added = 0;
    for (folder, mut record) in records(library)? {
        if record.listen.is_some() {
            continue;
        }
        let best = &record.files[record.files.len() - 1].name;
        record.listen = listen::make(&folder.join(best), &folder, &record.files, None)?;
        if record.listen.is_some() {
            // Replaced in one step, so that a stopped run never leaves half a record.
            write_record(&folder, &record)?;
            added += 1;
        }
    }
    Ok(added)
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
    let entries = source.list()?;
    let listed: HashSet<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    let mut others: Vec<_> = all_records(library)?
        .into_iter()
        .filter(|(folder, r)| folder.starts_with(&root) && !listed.contains(r.lesson.id.as_str()))
        .collect();
    let ids: Vec<&str> = others.iter().map(|(_, r)| r.lesson.id.as_str()).collect();
    let withdrawn = if ids.is_empty() { Vec::new() } else { source.withdrawn(&ids)? };

    // These describe the latest run only. They stay if the source could not be asked.
    for file in ["failures.jsonl", "refused.jsonl", "quiz-skipped.jsonl"] {
        let _ = fs::remove_file(root.join(file));
    }

    let mut summary = Summary::default();
    let mut todo = Vec::new();
    let mut without_quiz = Vec::new();
    let mut outdated = 0;
    let mut warn = |id: &str, reason: &str| -> String {
        outdated += 1;
        println!("WARNING: {id} is already converted, but may no longer be shared: {reason}");
        format!("already converted, no longer shareable: {reason}")
    };
    for (id, reason) in &withdrawn {
        let Some((folder, r)) = others.iter_mut().find(|(_, r)| r.lesson.id == *id) else { continue };
        summary.refused += 1;
        let entry = Entry {
            id: id.clone(),
            title: r.lesson.title.clone(),
            unit: r.lesson.unit.clone(),
            unit_id: String::new(),
            blocked: None,
        };
        if !batch.dry_run && r.withdrawn.as_ref() != Some(reason) {
            r.withdrawn = Some(reason.clone());
            write_record(folder, r)?;
        }
        log("refused.jsonl", &entry, warn(id, reason))?;
    }
    if !batch.dry_run {
        let withdrawn_ids: HashSet<&str> = withdrawn.iter().map(|(id, _)| id.as_str()).collect();
        for (folder, r) in &mut others {
            if r.withdrawn.is_some() && !withdrawn_ids.contains(r.lesson.id.as_str()) {
                r.withdrawn = None;
                write_record(folder, r)?;
            }
        }
    }
    for (position, entry) in entries.into_iter().enumerate() {
        let folder = root.join(&entry.id);
        let record = safe_id(&entry.id).ok().and_then(|()| read_record(&folder));
        let converted = record.is_some();
        let done = record.as_ref().is_some_and(|r| finished(&folder, r));
        // New lessons or a new order at the source move the finished ones, chosen or not.
        if let Some(mut record) = record.filter(|r| {
            !batch.dry_run && ((done && r.position != position) || r.withdrawn != entry.blocked)
        }) {
            record.position = position;
            record.withdrawn.clone_from(&entry.blocked);
            write_record(&folder, &record)?;
        }
        let chosen = batch.only.is_empty() || batch.only.contains(&entry.id);
        if let Some(reason) = entry.blocked.as_ref().filter(|_| chosen || converted) {
            summary.refused += 1;
            let reason = if converted { warn(&entry.id, reason) } else { reason.clone() };
            log("refused.jsonl", &entry, reason)?;
        } else if !chosen {
            continue;
        } else if done {
            summary.already_done += 1;
            if Quiz::read(&folder).is_none_or(|q| !q.jpegs()) {
                without_quiz.push(entry);
            }
        } else {
            todo.push((position, entry));
        }
    }
    if outdated > 0 {
        let status = if batch.dry_run { "A non-dry run will mark them" } else { "They are marked" };
        println!(
            "WARNING: {outdated} converted lessons may no longer be shared. {status} for automatic exclusion \
             from rebuilt sites and packs. Local files are kept; see {}",
            root.join("refused.jsonl").display()
        );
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

    // Lessons from before there were quizzes, or JPEG copies of their pictures. Their videos are not touched.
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
    // Apart from an older quiz, whose pictures have the same names.
    let new = folder.join("quiz.new");
    let add = || -> Result<()> {
        let _ = fs::remove_dir_all(&new);
        fs::create_dir(&new)?;
        let Some(quiz) = source.quiz(entry, &new)? else { return Ok(()) };
        fs::write(new.join(QUIZ), serde_json::to_vec(&quiz)?)?;
        if folder.join(QUIZ).exists() {
            fs::remove_file(folder.join(QUIZ))?;
        }
        for picture in quiz.pictures() {
            rename(&new.join(&picture), &folder.join(&picture))?;
        }
        // Last: it means that all pictures are there.
        rename(&new.join(QUIZ), &folder.join(QUIZ))
    };
    let result = add();
    let _ = fs::remove_dir_all(&new);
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
        let matrix = match source.brand_colours() {
            Some(brand) => {
                let choice = colours::detect(&original, &media::probe(&original)?, brand)?;
                println!("{}: colours read as {}, {}", entry.id, choice.matrix.unwrap_or("labelled"), choice.why);
                choice.matrix
            }
            None => None,
        };
        let (files, duration_s) = produce(&original, &part, &lesson, settings, matrix)?;
        let listen = listen::make(&original, &part, &files, matrix)?;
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
            listen,
            withdrawn: None,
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
pub(crate) fn rename(from: &Path, to: &Path) -> Result<()> {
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
