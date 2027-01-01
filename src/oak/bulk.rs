//! Oak's bulk file: a ZIP with one large JSON file per subject and phase, holding the curriculum
//! tree, the lesson summaries and the transcripts.
//! Its format: <https://open-api.thenational.academy/api/bulk/schema.json>

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use zip::ZipArchive;

/// What is known about a lesson. `/lessons/{lesson}/summary` uses the same names.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub lesson_title: String,
    pub canonical_url: String,
    pub subject_title: String,
    pub content_guidance: Option<Vec<Guidance>>,
    pub supervision_level: Option<String>,
    #[serde(rename = "transcript_vtt")]
    pub captions: Option<String>,
    pub key_learning_points: Option<Vec<KeyPoint>>,
    pub misconceptions_and_common_mistakes: Option<Vec<Misconception>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyPoint {
    pub key_learning_point: String,
}

#[derive(Debug, Deserialize)]
pub struct Misconception {
    pub misconception: String,
    #[serde(default)]
    pub response: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guidance {
    pub content_guidance_label: String,
}

#[derive(Deserialize)]
struct Content {
    sequence: Vec<Unit>,
    lessons: Vec<Lesson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Unit {
    unit_slug: String,
    unit_title: String,
    key_stage_slug: String,
    /// A number, or text such as "All years".
    year: serde_json::Value,
    unit_lessons: Vec<Place>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    lesson_slug: String,
    lesson_title: String,
    lesson_order: i64,
    state: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lesson {
    lesson_slug: String,
    unit_slug: String,
    key_stage_slug: String,
    /// Only ever `true` or missing, so a missing one is not a permission.
    #[serde(default)]
    restricted: bool,
    #[serde(flatten)]
    details: Details,
}

#[derive(Debug)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub unit: String,
    pub unit_id: String,
    pub year: String,
    /// Marked as restricted anywhere in the file, also as part of another unit.
    pub restricted: bool,
    /// A few published lessons are in the curriculum tree only.
    pub details: Option<Details>,
}

/// Whether the file is complete and holds this subject. Oak answers an unknown subject with a ZIP
/// that lacks it.
pub fn check(file: &Path, subject: &str) -> Result<()> {
    open(file)?
        .by_name(&format!("{subject}.json"))
        .with_context(|| format!("Oak's bulk file has no {subject}; is the subject right?"))?;
    Ok(())
}

fn open(file: &Path) -> Result<ZipArchive<BufReader<File>>> {
    ZipArchive::new(BufReader::new(File::open(file)?)).context("Oak's bulk file is damaged")
}

fn parse(file: &Path, subject: &str) -> Result<Content> {
    let mut zip = open(file)?;
    let json = zip.by_name(&format!("{subject}.json"))?;
    serde_json::from_reader(BufReader::new(json))
        .with_context(|| format!("unexpected content in {}", file.display()))
}

fn marked(content: &Content) -> HashSet<String> {
    content.lessons.iter().filter(|l| l.restricted).map(|l| l.lesson_slug.clone()).collect()
}

/// All lessons that the file marks as restricted, of every key stage.
pub fn restricted(file: &Path, subject: &str) -> Result<HashSet<String>> {
    Ok(marked(&parse(file, subject)?))
}

/// All published lessons of a key stage, each once. Lessons are in the order of teaching within their
/// unit; Oak gives no order for the units.
pub fn read(file: &Path, subject: &str, key_stage: &str) -> Result<Vec<Listed>> {
    let content = parse(file, subject)?;
    let restricted = marked(&content);

    // At KS4 a unit is there once per tier and exam board, with mostly the same lessons.
    let mut units: Vec<Unit> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    for unit in content.sequence.into_iter().filter(|u| u.key_stage_slug == key_stage) {
        if let Some(&n) = known.get(&unit.unit_slug) {
            units[n].unit_lessons.extend(unit.unit_lessons);
        } else {
            known.insert(unit.unit_slug.clone(), units.len());
            units.push(unit);
        }
    }

    let mut details: HashMap<(String, String), Details> = HashMap::new();
    for lesson in content.lessons.into_iter().filter(|l| l.key_stage_slug == key_stage) {
        // Some lessons name a unit that does not name them. They go to its end.
        if let Some(&n) = known.get(&lesson.unit_slug) {
            units[n].unit_lessons.push(Place {
                lesson_slug: lesson.lesson_slug.clone(),
                lesson_title: lesson.details.lesson_title.clone(),
                lesson_order: i64::MAX,
                state: "published".to_owned(),
            });
        }
        details.insert((lesson.unit_slug, lesson.lesson_slug), lesson.details);
    }

    // A lesson can be part of several units. The first one names it.
    let mut seen = HashSet::new();
    let mut listed = Vec::new();
    for mut unit in units {
        unit.unit_lessons.sort_by_key(|l| l.lesson_order);
        let year = match unit.year {
            serde_json::Value::String(s) => s,
            other => other.to_string(),
        };
        for lesson in unit.unit_lessons {
            if lesson.state != "published" || !seen.insert(lesson.lesson_slug.clone()) {
                continue;
            }
            listed.push(Listed {
                restricted: restricted.contains(&lesson.lesson_slug),
                details: details.remove(&(unit.unit_slug.clone(), lesson.lesson_slug.clone())),
                id: lesson.lesson_slug,
                title: lesson.lesson_title,
                unit: unit.unit_title.clone(),
                unit_id: unit.unit_slug.clone(),
                year: year.clone(),
            });
        }
    }
    Ok(listed)
}
