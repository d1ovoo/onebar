//! Packs: chosen lessons with their pages in one folder and one ZIP, to pass on without internet.
//!
//! The pages open from a card or stick on a computer. Most phones refuse to, so the videos also have
//! names and folders that make sense in a file manager.

use crate::library::{self, Record};
use crate::listen::SOUND;
use crate::produce::{VideoFile, SMALL, STANDARD};
use crate::site::{self, slug};
use anyhow::{bail, Context, Result};
use clap::{Args, ValueEnum};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Video {
    /// H.264, plays on every phone
    #[default]
    #[value(alias = "h264")]
    Standard,
    /// AV1, much smaller, only for newer phones
    Small,
    /// Both files of every lesson
    Both,
}

/// Which lessons go into a pack. Everything given has to match; nothing given means all lessons.
#[derive(Args, Clone, Debug, Default)]
pub struct Choice {
    /// Only this subject, for example "Maths"
    #[arg(long)]
    pub subject: Option<String>,
    /// Only this year, for example 7
    #[arg(long)]
    pub year: Option<String>,
    /// Only this unit (topic), for example "Plotting coordinates"
    #[arg(long)]
    pub unit: Option<String>,
    /// Only the lesson with this id. Can be repeated
    #[arg(long)]
    pub only: Vec<String>,
    /// Which video files to include
    #[arg(long, value_enum, default_value_t)]
    pub video: Video,
    /// Also include the voice alone and, with the AV1 videos, the voice with slides
    #[arg(long)]
    pub listen: bool,
}

/// Whether anything is left of this in a file name.
fn latin(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_alphanumeric())
}

impl Choice {
    fn takes(&self, r: &Record) -> bool {
        // Not `slug`: that drops all letters that are not Latin.
        let words = |text: &str| -> Vec<String> {
            let text = text.to_lowercase();
            text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
        };
        let same = |wanted: &Option<String>, is: &str| wanted.as_ref().is_none_or(|w| words(w) == words(is));
        same(&self.subject, &r.lesson.subject)
            && same(&self.unit, &r.lesson.unit)
            && (self.year.is_none() || r.lesson.years.iter().any(|y| same(&self.year, y)))
            && (self.only.is_empty() || self.only.contains(&r.lesson.id))
    }

    /// Nothing if two different choices would get the same name.
    fn name(&self) -> Option<String> {
        let year = self.year.as_ref().map(|y| format!("year {y}"));
        let parts: Vec<&str> = match &self.only[..] {
            [] => [&self.subject, &year, &self.unit].into_iter().flatten().map(String::as_str).collect(),
            [id] => vec![id],
            _ => return None,
        };
        // `slug` drops other letters, so "Algebra 1" and "Geometry 1" in Cyrillic would both be "1".
        let kept = |p: &&str| latin(p) && !p.chars().any(|c| c.is_alphanumeric() && !c.is_ascii());
        if !parts.iter().all(kept) {
            return None;
        }
        Some(if parts.is_empty() { "lessons".to_owned() } else { slug(&parts.join(" ")) })
    }
}

#[derive(Debug)]
pub struct Pack {
    pub lessons: usize,
    pub folder: PathBuf,
    pub bytes: u64,
    pub zip: Option<(PathBuf, u64)>,
}

/// For teachers. Windows line ends, because old Notepad shows everything in one line otherwise.
const README: &str = "HOW TO USE THESE LESSONS WITHOUT INTERNET

1. If you got a ZIP file, extract (unzip) it first.
2. Computer: open index.html.
3. Phone or tablet: open the folder \"videos\" with a file manager (Files, My Files) and tap a lesson.
4. To pass lessons on: copy this folder to an SD card or USB stick, or send single files from \"videos\"
   with Quick Share or Bluetooth. None of this uses mobile data.

You may copy and share these lessons. The maker and licence of each are below and on its page.
";

pub fn build(library: &Path, out: &Path, name: Option<&str>, choice: &Choice, zip: bool) -> Result<Pack> {
    let all = library::records(library)?;
    let mut found: Vec<(PathBuf, Record)> = all.iter().filter(|(_, r)| choice.takes(r)).cloned().collect();
    if found.is_empty() {
        let units: BTreeSet<String> = all
            .iter()
            .map(|(_, r)| format!("  {}, year {}: {}", r.lesson.subject, r.lesson.years.join("/"), r.lesson.unit))
            .collect();
        let units: Vec<String> = units.into_iter().collect();
        bail!("no finished lesson in {} fits. There are:\n{}", library.display(), units.join("\n"));
    }
    for (_, r) in &mut found {
        // Lessons from elsewhere might have only one file, and that is better than none.
        let keep = |files: &mut Vec<VideoFile>, small, standard| match choice.video {
            Video::Both => {}
            _ if files.len() == 1 => {}
            Video::Standard => files.retain(|f| f.name == standard),
            Video::Small => files.retain(|f| f.name == small),
        };
        keep(&mut r.files, SMALL, STANDARD);
        // The video is on the card already, so these would mostly cost space.
        r.listen = r.listen.take().filter(|_| choice.listen);
        if let Some(listen) = &mut r.listen {
            keep(&mut listen.sound, SOUND[0], SOUND[1]);
            if choice.video == Video::Standard {
                listen.slides = None; // they play on newer phones only
            }
        }
        if r.files.is_empty() {
            bail!("{} does not have the chosen kind of video", r.lesson.id);
        }
    }
    let name = name.map_or_else(|| choice.name(), |n| latin(n).then(|| slug(n)));
    let Some(name) = name else { bail!("give the pack a name with Latin letters or digits: --name for-tuesday") };
    let folder = out.join(&name);
    site::write(&found, &folder, true)?;
    let mut text = README.to_owned();
    let listen = || found.iter().filter_map(|(_, r)| r.listen.as_ref());
    if listen().next().is_some() {
        text += "\nFiles with \"-voice\" in their name have only the sound.\n";
    }
    if listen().any(|l| l.slides.is_some()) {
        text += "Files with \"-slides\" in their name have the sound and a still picture of each slide.\n";
    }
    for (_, r) in &found {
        let l = &r.lesson;
        text += &format!("\n{}\n  {}\n  {} {}\n  {}\n", l.title, l.attribution, l.licence, l.licence_url, l.source_url);
    }
    // The byte order mark tells old Windows programs that this is UTF-8.
    fs::write(folder.join("READ ME FIRST.txt"), format!("\u{feff}{}", text.replace('\n', "\r\n")))?;

    let files = files(&folder)?;
    let bytes = files.iter().map(|f| f.1).sum();
    let zip = zip.then(|| -> Result<_> {
        let to = out.join(format!("{name}.zip"));
        let size = write_zip(&folder, &name, &files, &to).with_context(|| format!("cannot write {}", to.display()))?;
        Ok((to, size))
    });
    Ok(Pack { lessons: found.len(), folder, bytes, zip: zip.transpose()? })
}

/// All files below a folder with their sizes, in a fixed order.
fn files(folder: &Path) -> Result<Vec<(PathBuf, u64)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(files(&path)?);
        } else {
            let bytes = fs::metadata(&path)?.len();
            found.push((path, bytes));
        }
    }
    found.sort();
    Ok(found)
}

fn write_zip(folder: &Path, name: &str, files: &[(PathBuf, u64)], to: &Path) -> Result<u64> {
    // Under another name until it is complete, so that nobody passes on half a pack.
    let part = to.with_extension("zip.part");
    let mut zip = ZipWriter::new(io::BufWriter::new(File::create(&part)?));
    for (path, bytes) in files {
        let inside = path.strip_prefix(folder)?;
        let parts: Vec<_> = inside.iter().map(|p| p.to_string_lossy()).collect();
        // Videos do not get any smaller.
        let method = if path.extension().is_some_and(|e| e == "mp4") {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        };
        let options = SimpleFileOptions::default().compression_method(method).large_file(*bytes >= u64::from(u32::MAX));
        zip.start_file(format!("{name}/{}", parts.join("/")), options)?;
        io::copy(&mut File::open(path)?, &mut zip)?;
    }
    zip.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    fs::rename(&part, to)?;
    Ok(fs::metadata(to)?.len())
}
