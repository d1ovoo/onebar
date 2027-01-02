//! Writes the student website: plain files that any web server can send, and that also work from an
//! SD card or USB stick.
//!
//! The same pages go into packs ([`crate::pack`]), which are copied from hand to hand.
//!
//! `index.html` (subjects) -> `s/<subject>.html` (years) -> `s/<subject>-<year>.html` (topics and
//! lessons) -> `l/<source>-<id>.html` (one lesson). Videos, sound, slides
//! and the lesson as text are in `media/<source>/<id>/`.
//! In packs the videos are `videos/<subject, year, topic>/<number>-<title>.mp4`, because many phones cannot open
//! a page from a card but every phone can play a video from it.

use crate::convert::fresh_folder;
use crate::library::{self, Record, CAPTIONS};
use crate::listen::Listen;
use crate::produce::{VideoFile, STANDARD};
use crate::quiz::Quiz;
use crate::source::Lesson;
use anyhow::{bail, Result};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

const CSS: &str = include_str!("../web/style.css");
const JS: &str = include_str!("../web/app.js");
const WORKER: &str = include_str!("../web/sw.js");
const PLAYER: &str = include_str!("../web/quiz.js");
const SAVER: &str = include_str!("../web/save.js");
const UPDATER: &str = include_str!("../web/update.js");
const STUDY: &str = include_str!("../web/study.js");
/// Inside lesson pages, so that the first visit does not pay for it.
const STUDY_CSS: &str = include_str!("../web/study.css");
/// The page to read. On the website it lies with the videos, so phones update and remove it with the lesson.
const TEXT: &str = "text.html";
const QUESTIONS: &str = "questions.js";

/// Cover colours, dark enough for white text. Unknown subjects get one of them by name.
const COVERS: [(&str, &str); 14] = [
    ("math", "#b3261e"), ("english", "#1d4e9e"), ("science", "#1b6b3a"), ("history", "#6b2c7a"),
    ("geography", "#8a5a00"), ("art", "#b0246e"), ("music", "#0b6e77"), ("computing", "#3d4663"),
    ("physical", "#b84300"), ("french", "#5b3fa8"), ("spanish", "#a0341a"), ("german", "#75600a"),
    ("religious", "#7a4b2b"), ("design", "#4a6a00"),
];

fn cover(subject: &str) -> &'static str {
    let name = subject.to_lowercase();
    COVERS.iter().find(|(s, _)| name.contains(s)).map_or_else(
        || COVERS[name.bytes().map(usize::from).sum::<usize>() % COVERS.len()].1,
        |c| c.1,
    )
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Only normal web addresses become links; anything else could run code.
fn link(address: &str, text: &str) -> String {
    if address.starts_with("https://") || address.starts_with("http://") {
        format!("<a href=\"{}\">{}</a>", esc(address), esc(text))
    } else {
        esc(text)
    }
}

/// Text as part of a `data:` address.
fn percent(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b' ' | b'-' | b'.' | b',' | b':' | b'/' | b'?' | b'!' => out.push(b.into()),
            _ => { let _ = write!(out, "%{b:02X}"); }
        }
    }
    out
}

pub(crate) fn slug(text: &str) -> String {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    if words.is_empty() { "other".to_owned() } else { words.join("-") }
}

fn mb(bytes: f64) -> String {
    format!("{:.*} MB", usize::from(bytes < 9.95e6), bytes / 1e6)
}

/// The size on phones that need the larger file. The script shows the smaller one where it plays.
fn size_text(small: f64, standard: f64) -> String {
    format!("<span class=\"size\" data-small=\"{}\">{}</span>", mb(small), mb(standard))
}

fn ends(files: &[VideoFile]) -> (f64, f64) {
    let bytes = |f: Option<&VideoFile>| f.map_or(0.0, |f| f.bytes as f64);
    (bytes(files.first()), bytes(files.last()))
}

fn minutes(seconds: f64) -> String {
    match (seconds / 60.0).round() as u32 {
        0 | 1 => "1 minute".to_owned(),
        n => format!("{n} minutes"),
    }
}

fn count(n: usize) -> String {
    if n == 1 { "1 lesson".to_owned() } else { format!("{n} lessons") }
}

/// Orders years as numbers, and texts such as "All years" after them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Year(u32, String);

impl Year {
    fn new(text: &str) -> Self {
        let text = text.trim();
        match text.parse() {
            Ok(n) => Self(n, format!("Year {n}")),
            Err(_) if text.is_empty() => Self(u32::MAX, "Any year".to_owned()),
            Err(_) => Self(u32::MAX - 1, text.to_owned()),
        }
    }
}

fn years_text(years: &[&Year]) -> String {
    match years {
        [only] => only.1.clone(),
        [first, .., last] if last.0 < u32::MAX - 1 => format!("Years {} to {}", first.0, last.0),
        _ => "Several years".to_owned(),
    }
}

/// The spoken text of WebVTT captions, in readable paragraphs.
fn spoken_text(vtt: &str) -> Vec<String> {
    let mut paragraphs = vec![String::new()];
    for block in vtt.replace("\r\n", "\n").split("\n\n") {
        let mut lines = block.lines().skip_while(|l| !l.contains("-->"));
        if lines.next().is_none() {
            continue; // header or remark
        }
        for line in lines {
            let mut inside_tag = false;
            let text: String = line
                .chars()
                .filter(|c| {
                    let keep = !inside_tag && *c != '<';
                    inside_tag = (inside_tag || *c == '<') && *c != '>';
                    keep
                })
                .collect();
            let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ");
            let last = paragraphs.last_mut().expect("never empty");
            if last.len() > 400 && last.ends_with(['.', '?', '!']) {
                paragraphs.push(text.replace("&amp;", "&").trim().to_owned());
            } else {
                if !last.is_empty() {
                    last.push(' ');
                }
                last.push_str(text.replace("&amp;", "&").trim());
            }
        }
    }
    paragraphs.retain(|p| !p.is_empty());
    paragraphs
}

const BARE: &str = "<b>This device cannot open the pages from here.</b> If this is inside a ZIP file, extract \
    it first. On a phone, open the folder \u{201c}videos\u{201d} and tap a lesson: the videos work without these pages.";

/// A complete page. `root` leads back to the top folder, `colour` is the spine of the subject.
fn page(root: &str, title: &str, colour: Option<&str>, back: Option<(&str, &str)>, body: &str, pack: bool) -> String {
    let spine = colour.map(|c| format!(" class=\"in\" style=\"border-color:{c}\"")).unwrap_or_default();
    // The home page carries its own style: a first visitor sees it one round trip earlier.
    let style = if back.is_none() && !pack {
        format!("<style>{}</style>", short_style(CSS))
    } else {
        format!("<link rel=\"stylesheet\" href=\"{root}style.css\">")
    };
    let back = match back {
        Some((address, text)) => format!("<a href=\"{address}\">Back to {}</a>", esc(text)),
        None => "<span></span>".to_owned(),
    };
    let (title, nl) = (esc(title), "\n");
    // Phones open a page from a card without letting it reach the files next to it, and Windows does the
    // same inside a ZIP. Then the style is missing too, which is what makes this text visible.
    let (mark, saved) = if pack {
        (" data-pack", format!("</header>{nl}<p class=\"bare\">{BARE}</p>"))
    } else {
        ("", format!("<a href=\"{root}saved.html\">Saved lessons</a></header>"))
    };
    format!(
        "<!DOCTYPE html>{nl}<html lang=\"en\" data-root=\"{root}\"{mark}><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{title}</title>{style}\
         <link rel=\"icon\" href=\"data:,\"></head>{nl}<body{spine}>\
         <header>{back}{saved}{nl}\
         <main>{body}</main>{nl}<footer><p>Free to use. This site is not run or endorsed by the \
         makers of the lessons. Each lesson names its maker and licence.</p></footer>{nl}\
         <script src=\"{root}app.js\"></script></body></html>{nl}"
    )
}

/// All lessons of one subject, by year.
type Years<'a> = BTreeMap<Year, Vec<&'a Record>>;

fn home(subjects: &BTreeMap<String, Years>, records: &[&Record], pack: bool) -> String {
    let time: f64 = records.iter().map(|r| r.duration_s).sum();
    let bytes = |pick: fn((f64, f64)) -> f64| {
        records.iter().map(|r| pick(ends(&r.files))).sum::<f64>() / time * 600.0
    };
    let mut b = format!(
        "<h1>School lessons that use very little data</h1><p>Ten minutes of video use about {}. \
         {}</p><h2>Choose a subject</h2><div class=\"books\">",
        size_text(bytes(|e| e.0), bytes(|e| e.1)),
        if pack { "Everything here works without internet." } else { "You can save lessons and watch them without internet." }
    );
    for (subject, years) in subjects {
        let names: Vec<&Year> = years.keys().collect();
        let total = records.iter().filter(|r| r.lesson.subject == *subject).count();
        // With a single year there is nothing to choose, so go straight to its lessons.
        let target = match names[..] {
            [only] => format!("{}-{}", slug(subject), slug(&only.1)),
            _ => slug(subject),
        };
        let _ = write!(
            b,
            "<a class=\"book\" href=\"s/{target}.html\"><span class=\"cover\" \
             style=\"background-color:{}\"><span class=\"label\"><b>{}</b><span>{}</span>\
             <span>{}</span></span></span></a>",
            cover(subject), esc(subject), esc(&years_text(&names)), count(total)
        );
    }
    b + "</div><div id=\"review\"></div>"
}

fn subject_page(subject: &str, years: &Years) -> String {
    let mut b = format!("<h1>{}</h1><ul class=\"rows\">", esc(subject));
    for (year, lessons) in years {
        let _ = write!(
            b,
            "<li><a href=\"{}-{}.html\"><span>{}</span><span class=\"size\">{}</span></a></li>",
            slug(subject), slug(&year.1), esc(&year.1), count(lessons.len())
        );
    }
    b + "</ul>"
}

fn address(r: &Record) -> String {
    format!("{}-{}", r.lesson.source, r.lesson.id)
}

/// The sizes of the voice files for the script that saves many lessons.
fn voice(r: &Record) -> Option<String> {
    let sound = &r.listen.as_ref()?.sound;
    Some(format!(" data-voice=\"{} {}\"", sound.first()?.bytes, sound.last()?.bytes))
}

fn year_page(subject: &str, year: &Year, lessons: &[&Record], pack: bool) -> String {
    let mut b = format!("<h1>{}, {}</h1>", esc(subject), esc(&year.1.to_lowercase()));
    let mut topics: Vec<(&str, Vec<&Record>)> = Vec::new();
    for r in lessons {
        match topics.iter_mut().find(|t| t.0 == r.lesson.unit) {
            Some(t) => t.1.push(r),
            None => topics.push((&r.lesson.unit, vec![r])),
        }
    }
    for (topic, lessons) in topics {
        if !topic.is_empty() {
            let _ = write!(b, "<h2>{}</h2>", esc(topic));
        }
        if !pack && lessons.len() > 1 {
            let (small, standard) = lessons.iter().map(|r| ends(&r.files)).fold((0.0, 0.0), |a, e| (a.0 + e.0, a.1 + e.1));
            let _ = write!(
                b,
                "<p class=\"unit\" hidden><button class=\"plain\">Save all {} (<span data-small=\"{}\">{}</span>)\
                 </button>{}<span role=\"status\"></span></p>",
                count(lessons.len()), mb(small), mb(standard),
                if lessons.iter().all(|r| voice(r).is_some()) {
                    "<select><option value=\"\">Videos<option value=\"voice\">Voice only</select>"
                } else {
                    ""
                }
            );
        }
        b += "<ul class=\"rows\">";
        for r in lessons {
            let (small, standard) = ends(&r.files);
            let _ = write!(
                b,
                "<li><a href=\"../l/{}.html\"{}><span>{}</span>{}</a></li>",
                address(r), voice(r).filter(|_| !pack).unwrap_or_default(), esc(&r.lesson.title), size_text(small, standard)
            );
        }
        b += "</ul>";
    }
    b
}

/// Students need neither the comments nor the indentation of our scripts. Line breaks stay: they can matter.
fn short(script: &str) -> String {
    let lines = script.lines().map(str::trim_start).filter(|l| !l.is_empty() && !l.starts_with("//"));
    lines.flat_map(|l| [l, "\n"]).collect()
}

fn short_style(css: &str) -> String {
    let code = css.split("/*").enumerate().map(|(n, part)| if n == 0 { part } else { part.split_once("*/").map_or("", |p| p.1) });
    code.flat_map(str::lines).map(str::trim).filter(|l| !l.is_empty()).flat_map(|l| [l, "\n"]).collect()
}

/// For the address of a file that can change: phones keep what they have under the old one.
fn version(content: impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    format!("{:08x}", hasher.finish() as u32)
}

/// Where the files of a lesson are, seen from the top folder.
struct Media {
    folder: String,
    /// What the files in a pack are called: number and title. On the website they keep their names.
    title: Option<String>,
    /// The questions and their pictures, and the page to read.
    quiz: String,
}

impl Media {
    /// `files` are the ones of the same kind, such as all videos.
    fn name(&self, file: &VideoFile, files: &[VideoFile]) -> String {
        let Some(title) = &self.title else { return file.name.clone() };
        let kind = ["sound", "slides"].into_iter().find(|k| file.name.starts_with(k));
        let kind = kind.map_or("", |k| if k == "sound" { "-voice" } else { "-slides" });
        let newer = kind == "-slides" || files.len() > 1 && file.name != files[files.len() - 1].name;
        format!("{title}{kind}{}.mp4", if newer { "-newer-phones" } else { "" })
    }
}

/// `records` are in teaching order, which gives the files in a pack their numbers.
fn media(records: &[&Record], pack: bool) -> HashMap<String, Media> {
    let mut numbers: HashMap<String, usize> = HashMap::new();
    let brief = |text: &str| slug(text).chars().take(60).collect::<String>().trim_end_matches('-').to_owned();
    records
        .iter()
        .map(|r| {
            let l = &r.lesson;
            if !pack {
                let folder = format!("media/{}/{}/", l.source, l.id);
                return (address(r), Media { quiz: folder.clone(), folder, title: None });
            }
            let year = Year::new(l.years.first().map_or("", String::as_str)).1;
            let folder = format!("videos/{}/", brief(&format!("{} {year} {}", l.subject, l.unit)));
            let number = numbers.entry(folder.clone()).or_default();
            *number += 1;
            let title = Some(format!("{number:02}-{}", brief(&l.title)));
            // Lessons share a folder here, and students look in it for videos and voices only.
            (address(r), Media { quiz: format!("quiz/{}/", address(r)), folder, title })
        })
        .collect()
}

fn notes(l: &Lesson) -> String {
    let notes: Vec<String> = l.guidance.iter().map(|g| esc(g)).collect();
    if notes.is_empty() {
        return String::new();
    }
    format!("<p class=\"note\">Before you start: {}</p>", notes.join(". "))
}

/// The lesson as text, without any media.
fn read_page(r: &Record, captions: &str) -> String {
    let mut b = format!("<h1>{}</h1>{}", esc(&r.lesson.title), notes(&r.lesson));
    for p in spoken_text(captions) {
        let _ = write!(b, "<p>{}</p>", esc(&p));
    }
    b + &credit(&r.lesson, "This is what the teacher says in the video.")
}

/// One way to study the lesson. The link opens the file that plays everywhere; the script uses the player of
/// the page and the smaller file where that plays.
fn way(name: &str, text: &str, at: &Media, files: &[VideoFile]) -> String {
    let (Some(small), Some(standard)) = (files.first(), files.last()) else { return String::new() };
    format!(
        "<a data-way=\"{name}\" href=\"../{}{}\" data-many=\"{}\" data-file=\"{}\" data-type=\"{}\" data-few=\"{}\">\
         {text} <span>{}</span></a>",
        at.folder, at.name(standard, files), standard.bytes, at.name(small, files), esc(&small.mime), small.bytes,
        mb(standard.bytes as f64)
    )
}

/// Previous and next lessons in the same subject, year and unit, in teaching order.
fn neighbours<'a>(records: &[&'a Record]) -> HashMap<String, (Option<&'a Record>, Option<&'a Record>)> {
    let mut groups: HashMap<(&str, Year, &str), Vec<&'a Record>> = HashMap::new();
    for &r in records {
        let year = Year::new(r.lesson.years.first().map_or("", String::as_str));
        groups.entry((&r.lesson.subject, year, &r.lesson.unit)).or_default().push(r);
    }
    let mut around = HashMap::new();
    for lessons in groups.values() {
        for (i, r) in lessons.iter().enumerate() {
            let prev = i.checked_sub(1).map(|j| lessons[j]);
            let next = lessons.get(i + 1).copied();
            around.insert(address(r), (prev, next));
        }
    }
    around
}

fn pager(around: (Option<&Record>, Option<&Record>)) -> String {
    if around.0.is_none() && around.1.is_none() {
        return String::new();
    }
    let mut b = "<nav aria-label=\"Unit lessons\"><ul class=\"rows\">".to_owned();
    for (label, target) in [("Previous", around.0), ("Next", around.1)] {
        if let Some(r) = target {
            let (small, standard) = ends(&r.files);
            let _ = write!(
                b,
                "<li><a href=\"{}.html\"><span>{label}: {}</span>{}</a></li>",
                address(r), esc(&r.lesson.title), size_text(small, standard)
            );
        }
    }
    b + "</ul></nav>"
}

/// `read` is the page with the text and the captions it comes from, if there are any.
fn lesson_page(
    r: &Record, read: Option<(&str, &str)>, quiz: Option<(&Quiz, String)>, at: &Media,
    around: (Option<&Record>, Option<&Record>), pack: bool,
) -> String {
    let l = &r.lesson;
    let media = format!("../{}", at.folder);
    let mut b = format!("<h1>{}</h1>", esc(&l.title));
    b += &notes(l);
    if r.listen.is_some() || read.is_some() {
        let _ = write!(b, "<style>{STUDY_CSS}</style><p class=\"ways\">");
        b += &way("watch", "Watch", at, &r.files).replace("<a ", "<a class=\"on\" ");
        if let Some(listen) = &r.listen {
            // The script shows this where it plays. Old phones have no smaller file to fall back on.
            b += &way("slides", "Slides and voice", at, listen.slides.as_slice()).replace("<a ", "<a hidden ");
            b += &way("voice", "Voice only", at, &listen.sound);
        }
        if let Some((html, _)) = read {
            let version = if pack { String::new() } else { format!("?{}", version(html)) };
            let _ = write!(
                b,
                "<a id=\"read\" href=\"../{}{TEXT}{version}\">Read <span>{:.2} MB</span></a>",
                at.quiz, html.len() as f64 / 1e6
            );
        }
        b += "</p>";
    }
    // Nothing is downloaded until the student presses play.
    b += "<video id=\"video\" controls preload=\"none\" width=\"1280\" height=\"720\">";
    for f in &r.files {
        let name = at.name(f, &r.files);
        let _ = write!(
            b,
            "<source src=\"{media}{name}\" type=\"{}\" data-bytes=\"{}\">",
            esc(&f.mime), f.bytes
        );
    }
    if let Some((_, vtt)) = read {
        // Chrome refuses caption files from a card or stick, so a pack has them inside the page.
        let from = if pack { format!("data:text/vtt,{}", percent(vtt)) } else { format!("{media}{CAPTIONS}?{}", version(vtt)) };
        let _ = write!(
            b,
            "<track kind=\"captions\" src=\"{from}\" srclang=\"en\" label=\"English\">"
        );
    }
    let (small, standard) = ends(&r.files);
    let (uses, buttons) = if pack {
        ("Size:", "")
    } else {
        ("Uses", "<p><button id=\"save\" hidden>Save to this phone</button>\
         <button id=\"remove\" class=\"plain\" hidden>Remove from this phone</button>\
         <button id=\"share\" class=\"plain\" hidden>Share</button>\
         </p><p id=\"state\" role=\"status\"></p>")
    };
    let _ = write!(
        b,
        "</video><p id=\"tools\" hidden></p><p><span id=\"data\" class=\"data\" data-small=\"{uses} {}\">{uses} {}</span>, {}</p>{buttons}\
         <details id=\"other\" hidden><summary>The video does not play well</summary>\
         <p>The older format is larger but easier for a phone to play.</p>\
         <p><button class=\"plain\">Use the older format ({})</button></p></details>",
        mb(small), mb(standard), minutes(r.duration_s), mb(standard)
    );
    if let Some((q, version)) = quiz {
        let script = (PLAYER.len() + q.script().len()) as u64;
        let bytes = script + q.images.iter().map(|i| i.bytes).sum::<u64>();
        // Only if there are copies of the pictures for browsers without WebP: the size with those.
        let jpeg = script + q.images.iter().map(|i| i.jpeg).sum::<u64>();
        let jpeg = if q.jpegs() && !q.images.is_empty() {
            format!(" data-jpeg=\"{}\"", jpeg.div_ceil(1000))
        } else {
            String::new()
        };
        let _ = write!(
            b,
            "<div id=\"quiz\" data-media=\"../{}\" data-pictures=\"{}\" data-version=\"{version}\"{jpeg} hidden><p><button>Open the quiz \
             ({} question{}, {} KB)</button></p></div>",
            at.quiz, q.images.len(), q.questions(), if q.questions() == 1 { "" } else { "s" }, bytes.div_ceil(1000)
        );
    }
    b += "<details><summary>Download the video file</summary>";
    for f in &r.files {
        let name = at.name(f, &r.files);
        let who = if f.name == STANDARD { "For any phone" } else { "For newer phones" };
        let _ = write!(
            b,
            "<p><a href=\"{media}{name}\" download=\"{}.mp4\">{who} ({})</a></p>",
            slug(&l.title), mb(f.bytes as f64)
        );
    }
    b += "</details>";
    b += &pager(around);
    b += &credit(l, "The video was made smaller for slow internet.");
    b + "<script src=\"../study.js\"></script>"
}

/// Who made the lesson, its licence, and what was changed.
fn credit(l: &Lesson, changed: &str) -> String {
    let mut b = format!(
        "<div class=\"credit\"><p>{}</p><p>{}. {}. {changed}</p>",
        esc(&l.attribution), link(&l.licence_url, &l.licence), link(&l.source_url, "Original lesson")
    );
    if !l.third_party.is_empty() {
        b += "<p>Parts of this lesson belong to others and keep their own licence:</p><ul>";
        for t in &l.third_party {
            let _ = write!(b, "<li>{}</li>", esc(t));
        }
        b += "</ul>";
    }
    b + "</div>"
}

const SAVED: &str = "<h1>Saved lessons</h1>\
    <p id=\"offline\" class=\"note\" hidden>There is no internet right now. These lessons still work.</p>\
    <p id=\"empty\">No lessons are saved yet. Open a lesson and choose \u{201c}Save to this phone\u{201d}.</p>\
    <ul id=\"saved\" class=\"rows\"></ul>";

/// Makes the whole website in `out` from everything in `library`. Returns the number of lessons.
pub fn build(library: &Path, out: &Path) -> Result<usize> {
    let found = library::records(library)?;
    if found.is_empty() {
        bail!("there are no finished lessons in {}", library.display());
    }
    write(&found, out, false)?;
    Ok(found.len())
}

/// A second name for the same data on disk; a copy only where that is impossible.
fn link_file(from: &Path, to: &Path) -> Result<()> {
    if fs::hard_link(from, to).is_err() {
        fs::copy(from, to)?;
    }
    Ok(())
}

/// Makes the pages for these lessons and puts their videos next to them.
pub(crate) fn write(found: &[(PathBuf, Record)], out: &Path, pack: bool) -> Result<()> {
    fresh_folder(out, ".onebar-site")?;
    for dir in ["s", "l"] {
        fs::create_dir_all(out.join(dir))?;
    }
    let mut records: Vec<&Record> = found.iter().map(|(_, r)| r).collect();
    records.sort_by_key(|r| r.position); // the order in which the source teaches them
    let mut subjects: BTreeMap<String, Years> = BTreeMap::new();
    for r in &records {
        let years = subjects.entry(r.lesson.subject.clone()).or_default();
        let named: Vec<&str> = r.lesson.years.iter().map(String::as_str).collect();
        for y in if named.is_empty() { vec![""] } else { named } {
            years.entry(Year::new(y)).or_default().push(r);
        }
    }

    let media = media(&records, pack);
    let around = neighbours(&records);
    for (folder, r) in found {
        let at = &media[&address(r)];
        let to = out.join(&at.folder);
        fs::create_dir_all(&to)?;
        let captions = r.captions.then(|| fs::read_to_string(folder.join(CAPTIONS))).transpose()?;
        let quiz = Quiz::read(folder).filter(|q| q.questions() > 0);
        let mut quiz_version = String::new();
        if let Some(q) = &quiz {
            let to = out.join(&at.quiz);
            fs::create_dir_all(&to)?;
            let script = q.script();
            let pictures = q.pictures().into_iter().map(|f| fs::read(folder.join(f)));
            quiz_version = version((&script, pictures.collect::<std::io::Result<Vec<_>>>()?));
            for picture in q.pictures() {
                link_file(&folder.join(&picture), &to.join(&picture))?;
            }
            fs::write(to.join(QUESTIONS), script)?;
            fs::write(out.join("quiz.js"), short(PLAYER))?;
        }
        let listen = r.listen.iter().flat_map(|l: &Listen| [l.slides.as_slice(), &l.sound]);
        for files in listen.chain([r.files.as_slice()]) {
            for f in files {
                link_file(&folder.join(&f.name), &to.join(at.name(f, files)))?;
            }
        }
        if captions.is_some() && !pack {
            link_file(&folder.join(CAPTIONS), &to.join(CAPTIONS))?;
        }
        let l = &r.lesson;
        let year = Year::new(l.years.first().map_or("", String::as_str));
        let back = format!("../s/{}-{}.html", slug(&l.subject), slug(&year.1));
        let file = format!("{}.html", address(r));
        let read = captions.as_ref().map(|vtt| {
            let root = "../".repeat(at.quiz.matches('/').count());
            let (title, back) = (format!("{} (text)", l.title), format!("{root}l/{file}"));
            page(&root, &title, Some(cover(&l.subject)), Some((&back, "the lesson")), &read_page(r, vtt), pack)
        });
        if let Some(html) = &read {
            fs::create_dir_all(out.join(&at.quiz))?;
            fs::write(out.join(&at.quiz).join(TEXT), html)?;
        }
        let html = page(
            "../", &l.title, Some(cover(&l.subject)), Some((&back, &l.subject)),
            &lesson_page(
                r, read.as_deref().zip(captions.as_deref()), quiz.as_ref().map(|q| (q, quiz_version)),
                at, around.get(&address(r)).copied().unwrap_or((None, None)), pack,
            ),
            pack,
        );
        fs::write(out.join("l").join(file), html)?;
    }
    // A new version number makes phones fetch the new home page, lists and scripts.
    let mut version = DefaultHasher::new();
    for (subject, years) in &subjects {
        let (name, colour) = (slug(subject), Some(cover(subject)));
        let html = page("../", subject, colour, Some(("../index.html", "subjects")), &subject_page(subject, years), pack);
        html.hash(&mut version);
        fs::write(out.join("s").join(format!("{name}.html")), html)?;
        let own = format!("{name}.html");
        let back = if years.len() == 1 { ("../index.html", "subjects") } else { (own.as_str(), subject.as_str()) };
        for (year, lessons) in years {
            let title = format!("{subject}, {}", year.1);
            let html = page("../", &title, colour, Some(back), &year_page(subject, year, lessons, pack), pack);
            html.hash(&mut version);
            fs::write(out.join("s").join(format!("{name}-{}.html", slug(&year.1))), html)?;
        }
    }
    let home = page("", "School lessons that use very little data", None, None, &home(&subjects, &records, pack), pack);
    fs::write(out.join("style.css"), short_style(CSS))?;
    fs::write(out.join("app.js"), short(JS))?;
    fs::write(out.join("study.js"), short(STUDY))?;
    if pack {
        fs::write(out.join("index.html"), home)?;
        return Ok(());
    }
    let saved = page("", "Saved lessons", None, Some(("index.html", "subjects")), SAVED, pack);
    (&home, &saved, CSS, JS, WORKER, PLAYER, SAVER, UPDATER, STUDY).hash(&mut version);
    fs::write(out.join("index.html"), home)?;
    fs::write(out.join("saved.html"), saved)?;
    fs::write(out.join("quiz.js"), short(PLAYER))?;
    fs::write(out.join("save.js"), short(SAVER))?;
    fs::write(out.join("update.js"), short(UPDATER))?;
    fs::write(out.join("sw.js"), short(WORKER).replace("VERSION", &format!("{:x}", version.finish())))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_become_readable_text() {
        let vtt = "WEBVTT\n\nNOTE made by x\n\n1\n00:00.000 --> 00:02.000 align:start\n<v Ms Lee>Hello,\n\
                   everyone.</v>\n\n00:02.000 --> 00:03.000\n3 &lt; 5 &amp; true\n";
        assert_eq!(spoken_text(vtt), ["Hello, everyone. 3 < 5 & true"]);
    }

    #[test]
    fn years_are_ordered_and_named() {
        let mut years: Vec<Year> = ["10", "All years", "", "9"].map(Year::new).to_vec();
        years.sort();
        let names: Vec<&str> = years.iter().map(|y| y.1.as_str()).collect();
        assert_eq!(names, ["Year 9", "Year 10", "All years", "Any year"]);
        assert_eq!(years_text(&[&years[0], &years[1]]), "Years 9 to 10");
        assert_eq!(years_text(&[&years[3]]), "Any year");
    }

    #[test]
    fn only_web_addresses_become_links() {
        assert_eq!(link("javascript:alert(1)", "x"), "x");
        assert!(link("https://a.org/?a=1&b=\"", "<b>").contains("a=1&amp;b=&quot;\">&lt;b&gt;</a>"));
    }
}
