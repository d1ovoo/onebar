//! Where lessons come from. Every source hands over the same description of a lesson, and every
//! lesson passes the same licence check before anything is downloaded.

use crate::quiz::Quiz;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Everything that has to stay with a lesson, whatever happens to its video.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lesson {
    /// Unique within its source; also the folder name.
    pub id: String,
    pub source: String,
    pub title: String,
    pub subject: String,
    /// School years, for example `["7"]`. Empty if the source does not say.
    #[serde(default)]
    pub years: Vec<String>,
    #[serde(default)]
    pub unit: String,
    pub source_url: String,
    pub licence: String,
    pub licence_url: String,
    /// The sentence that must be shown with the lesson.
    pub attribution: String,
    /// Credits for third-party material inside the lesson. Not empty means: flagged.
    #[serde(default)]
    pub third_party: Vec<String>,
    /// What a teacher or parent should know first, such as "contains physical activity".
    #[serde(default)]
    pub guidance: Vec<String>,
}

/// One lesson in a source's list, before its details are fetched.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub unit: String,
    /// Used by the source to look up more about the unit.
    pub unit_id: String,
    /// Why the source itself says this lesson must not be used.
    pub blocked: Option<String>,
}

pub trait Source: Sync {
    fn name(&self) -> &str;
    fn list(&self) -> Result<Vec<Entry>>;
    fn lesson(&self, entry: &Entry) -> Result<Lesson>;
    /// Which of these finished lessons, all missing in `list`, may no longer be shared: id and reason.
    fn withdrawn(&self, _ids: &[&str]) -> Result<Vec<(String, String)>> {
        Ok(Vec::new())
    }
    /// Saves the original video.
    fn video(&self, entry: &Entry, to: &Path) -> Result<()>;
    /// Timed captions (WebVTT), if the source has them.
    fn captions(&self, _entry: &Entry) -> Result<Option<String>> {
        Ok(None)
    }
    /// Practice questions, if the source has them. Saves their pictures in `folder`.
    fn quiz(&self, _entry: &Entry, _folder: &Path) -> Result<Option<Quiz>> {
        Ok(None)
    }
}

/// Converting a video makes an adapted copy, and the website shares it. So the licence must allow
/// both. Anything unclear is refused.
pub fn check_licence(licence: &str) -> Result<()> {
    let name = licence.to_lowercase().replace(['-', '_'], " ");
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |w: &str| words.contains(&w);
    if has("nd") || name.contains("no deriv") || name.contains("noderiv") {
        bail!("licence \"{licence}\" does not allow changed copies");
    }
    let open_government = has("ogl") || name.contains("open government licence");
    let creative_commons = (has("cc") || name.contains("creative commons"))
        && (has("by") || name.contains("attribution"));
    let free = has("cc0") || name.contains("public domain");
    if open_government || creative_commons || free {
        return Ok(());
    }
    bail!("licence \"{licence}\" is unknown or unclear");
}

/// A folder with one sub-folder per lesson, each holding `source.json` and one video called
/// `source.<ext>`. For lessons collected by hand, and for testing without any network.
pub struct Folder {
    root: PathBuf,
}

/// `source.json` in such a folder.
#[derive(Deserialize)]
struct Note {
    title: String,
    subject: String,
    #[serde(default)]
    years: Vec<String>,
    #[serde(default)]
    unit: String,
    author: String,
    licence: String,
    licence_url: String,
    source_url: String,
}

impl Folder {
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_owned() }
    }

    fn note(&self, id: &str) -> Result<Note> {
        let path = self.root.join(id).join("source.json");
        let text = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
        serde_json::from_slice(&text).with_context(|| format!("mistake in {}", path.display()))
    }
}

impl Source for Folder {
    fn name(&self) -> &str {
        "folder"
    }

    fn list(&self) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for item in fs::read_dir(&self.root)
            .with_context(|| format!("cannot open {}", self.root.display()))?
        {
            let item = item?;
            let id = item.file_name().to_string_lossy().into_owned();
            if !item.path().join("source.json").exists() {
                continue;
            }
            let note = self.note(&id)?;
            entries.push(Entry {
                id,
                title: note.title,
                unit: note.unit,
                unit_id: String::new(),
                blocked: None,
            });
        }
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(entries)
    }

    fn lesson(&self, entry: &Entry) -> Result<Lesson> {
        let n = self.note(&entry.id)?;
        Ok(Lesson {
            id: entry.id.clone(),
            source: self.name().to_owned(),
            attribution: format!(
                "\"{}\" by {}, licensed under {}",
                n.title, n.author, n.licence
            ),
            title: n.title,
            subject: n.subject,
            years: n.years,
            unit: n.unit,
            source_url: n.source_url,
            licence: n.licence,
            licence_url: n.licence_url,
            third_party: Vec::new(),
            guidance: Vec::new(),
        })
    }

    fn video(&self, entry: &Entry, to: &Path) -> Result<()> {
        let folder = self.root.join(&entry.id);
        let video = fs::read_dir(&folder)?
            .filter_map(|f| Some(f.ok()?.path()))
            .find(|p| {
                p.file_stem().is_some_and(|s| s == "source")
                    && p.extension().is_some_and(|e| e != "json" && e != "part")
            })
            .with_context(|| format!("no video in {}", folder.display()))?;
        fs::copy(video, to)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licences_that_allow_sharing_changed_copies_pass() {
        for ok in [
            "Open Government Licence v3.0",
            "OGL",
            "CC BY 4.0",
            "CC-BY-SA-3.0",
            "CC BY-NC-SA 4.0",
            "Creative Commons Attribution Example 4.0",
            "CC0",
            "Public domain",
        ] {
            assert!(check_licence(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn no_derivatives_and_unclear_licences_are_refused() {
        for bad in [
            "CC BY-ND 4.0",
            "CC BY-NC-ND 4.0",
            "cc_by_nd",
            "Creative Commons Attribution-NoDerivatives 4.0",
            "Creative Commons Attribution - No Derivatives",
            "All rights reserved",
            "Standard YouTube License",
            "free to use",
            "",
        ] {
            assert!(check_licence(bad).is_err(), "{bad}");
        }
    }
}
