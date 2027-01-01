//! Numbers for people: the size table and the contact sheet.

use crate::quality::summary;
use crate::timeline::{Show, Timeline};
use anyhow::Result;
use serde::Serialize;
use std::fmt;
use std::fs;
use std::path::Path;

/// SSIM of a whole variant, average and worst 5% of pictures.
#[derive(Clone, Debug, Serialize)]
pub struct Quality {
    pub average: f64,
    pub worst: f64,
}

impl Quality {
    /// First against the source, then against the clean original if there is one.
    pub fn all(scores: &[Vec<f64>]) -> Vec<Self> {
        scores
            .iter()
            .map(|s| summary(s))
            .map(|(average, worst)| Self { average, worst })
            .collect()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Video {
    pub total_bytes: u64,
    pub picture_bytes: u64,
    pub voice_bytes: u64,
    pub container_bytes: u64,
    pub quality: Vec<Quality>,
}

impl Video {
    pub fn new(path: &Path, picture: u64, voice: u64, scores: &[Vec<f64>]) -> Result<Self> {
        let total_bytes = fs::metadata(path)?.len();
        Ok(Self {
            total_bytes,
            picture_bytes: picture,
            voice_bytes: voice,
            container_bytes: total_bytes - picture - voice,
            quality: Quality::all(scores),
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Mix {
    pub total_bytes: u64,
    pub voice_bytes: u64,
    pub image_bytes: u64,
    pub clip_bytes: u64,
    pub timeline_bytes: u64,
    pub images: usize,
    pub clips: usize,
    pub image_format: String,
    /// What the images would cost in the other format at the same quality.
    pub other_format: String,
    pub other_format_bytes: u64,
    pub quality: Vec<Quality>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Time {
    pub prepare_s: f64,
    pub encode_a_s: f64,
    /// A, C and the clips of B together.
    pub encode_s: f64,
    pub images_s: f64,
    /// Measuring and preview. Not needed in production.
    pub check_s: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub source: String,
    pub duration_s: f64,
    pub size: String,
    pub fps: f64,
    pub crf: f64,
    pub still_share: f64,
    pub original_bytes: u64,
    pub a: Video,
    pub b: Mix,
    pub c: Video,
    pub time: Time,
}

fn kb(bytes: u64) -> String {
    format!("{:.1} KB", bytes as f64 / 1000.0)
}

impl Report {
    fn of_a(&self, bytes: u64) -> f64 {
        100.0 * bytes as f64 / self.a.total_bytes as f64
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (a, b, c, t) = (&self.a, &self.b, &self.c, &self.time);
        writeln!(
            f,
            "{}  {:.0} s, {} at {} fps, CRF {}, {:.0}% still",
            self.source, self.duration_s, self.size, self.fps, self.crf, 100.0 * self.still_share
        )?;
        writeln!(f, "Original            {:>11}", kb(self.original_bytes))?;
        let row = |f: &mut fmt::Formatter, name: &str, bytes: u64, q: &[Quality]| {
            let quality: Vec<String> = q
                .iter()
                .zip(["source", "clean original"])
                .map(|(q, name)| format!("{:.4} / {:.4} vs {name}", q.average, q.worst))
                .collect();
            writeln!(
                f,
                "{name:<20}{:>11}  {:>5.1}% of A  {:>5.0} KB/min  SSIM avg/worst 5%: {}",
                kb(bytes),
                self.of_a(bytes),
                bytes as f64 / 1000.0 / (self.duration_s / 60.0),
                quality.join(", ")
            )
        };
        let video = |f: &mut fmt::Formatter, v: &Video| {
            writeln!(
                f,
                "    voice {}, pictures {}, container {}",
                kb(v.voice_bytes), kb(v.picture_bytes), kb(v.container_bytes)
            )
        };
        row(f, "A plain video", a.total_bytes, &a.quality)?;
        video(f, a)?;
        row(f, "B images + clips", b.total_bytes, &b.quality)?;
        writeln!(
            f,
            "    voice {}, {} images {}, {} clips {}, timeline {}",
            kb(b.voice_bytes), b.images, kb(b.image_bytes), b.clips, kb(b.clip_bytes),
            kb(b.timeline_bytes)
        )?;
        writeln!(
            f,
            "    images are {}; as {} they would be {}",
            b.image_format, b.other_format, kb(b.other_format_bytes)
        )?;
        row(f, "C frozen video", c.total_bytes, &c.quality)?;
        video(f, c)?;
        writeln!(
            f,
            "Voice alone is {:.1}% of A. No version of B can be smaller than that.",
            self.of_a(b.voice_bytes)
        )?;
        writeln!(
            f,
            "Time: prepare {:.1} s, encode {:.1} s (A alone {:.1} s), images {:.1} s; checking {:.1} s extra",
            t.prepare_s, t.encode_s, t.encode_a_s, t.images_s, t.check_s
        )
    }
}

fn clock(seconds: f64) -> String {
    format!("{}:{:04.1}", (seconds / 60.0) as u32, seconds % 60.0)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// One HTML page with everything B shows, in order, with times.
pub fn contact_sheet(timeline: &Timeline, report: &Report, out: &Path) -> Result<()> {
    let mut cards = String::new();
    for s in &timeline.segments {
        let bytes = fs::metadata(out.join("B").join(&s.file))?.len();
        let (what, media) = match s.show {
            Show::Image => (
                format!("image, {}", kb(bytes)),
                format!("<img loading=lazy src=\"B/{}\">", s.file),
            ),
            Show::Clip => (
                format!("clip, {}", kb(bytes)),
                format!("<video controls muted loop preload=metadata src=\"B/{}\"></video>", s.file),
            ),
            Show::Hold => (
                "last picture of the clip stays".to_owned(),
                format!("<video muted preload=metadata src=\"B/{}#t=99999\"></video>", s.file),
            ),
        };
        cards += &format!(
            "<figure>{media}<figcaption><b>{} - {}</b> {what}</figcaption></figure>\n",
            clock(s.start), clock(s.end)
        );
    }
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>{name}</title><style>\
         body{{font:15px system-ui,sans-serif;margin:20px;background:#f3f3f3;color:#111}}\
         .grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,300px),1fr));gap:14px}}\
         .big{{grid-template-columns:repeat(auto-fill,minmax(min(100%,420px),1fr));margin-bottom:20px}}\
         figure{{margin:0;background:#fff;border:1px solid #ccc;padding:8px}}\
         img,video{{width:100%;display:block}}figcaption{{padding-top:6px}}\
         pre{{background:#fff;border:1px solid #ccc;padding:12px;overflow:auto}}</style>\
         <h1>{name}</h1><pre>{report}</pre><div class=\"grid big\">\
         <figure><video controls preload=metadata src=A.mp4></video><figcaption>A plain video</figcaption></figure>\
         <figure><video controls preload=metadata src=preview_B.mp4></video><figcaption>B rebuilt from its images, clips and voice</figcaption></figure>\
         <figure><video controls preload=metadata src=C.mp4></video><figcaption>C frozen video</figcaption></figure>\
         </div><h2>Everything B shows</h2><div class=grid>\n{cards}</div>\n",
        name = escape(&report.source),
        report = escape(&report.to_string()),
    );
    fs::write(out.join("review.html"), page)?;
    Ok(())
}
