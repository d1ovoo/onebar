//! Finds out how far a lesson can be compressed before a student would see it.
//!
//! The same encoder setting gives very different results: a slide still looks perfect when a filmed
//! experiment already looks blurred. So each lesson is first encoded quickly with stronger compression, and
//! the result is compared with the original. SSIMULACRA2 is a measure made to agree with what people
//! see: 100 is identical, above 80 is hard to tell apart side by side, 70 is good and 50 is medium.

use crate::media::{Ffmpeg, Pipes, Size};
use anyhow::{Context, Result};
use fast_ssim2::{compute_ssimulacra2, PixelFormat, PixelView};
use rayon::prelude::*;
use std::fs;
use std::path::Path;

/// The typical picture must score at least this much, and 9 of 10 pictures at least `WORST`.
const TYPICAL: f64 = 80.0;
const WORST: f64 = 70.0;
/// Pictures compared per lesson. More change the answer very little.
const SAMPLES: usize = 60;

/// How good some pictures of a video are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Score {
    pub typical: f64,
    pub worst: f64,
}

impl Score {
    fn of(mut scores: Vec<f64>) -> Self {
        scores.sort_by(f64::total_cmp);
        Self { typical: scores.iter().sum::<f64>() / scores.len() as f64, worst: scores[scores.len() / 10] }
    }

    /// Above 0 if the quality is higher than needed.
    fn spare(self) -> f64 {
        (self.typical - TYPICAL).min(self.worst - WORST)
    }
}

/// The strongest setting that still looks right. `tried` are settings with their scores, weakest
/// compression first, starting with `normal`. Without room for more compression this is `normal`.
pub fn choose(normal: u32, tried: &[(u32, Score)]) -> u32 {
    let mut best = normal;
    for (i, (crf, score)) in tried.iter().enumerate() {
        if score.spare() >= 0.0 {
            best = *crf;
        } else {
            // Between the last good setting and this one the quality falls about evenly.
            if let Some((good, before)) = i.checked_sub(1).map(|j| tried[j]) {
                let share = before.spare() / (before.spare() - score.spare());
                best = good + (f64::from(crf - good) * share) as u32;
            }
            break;
        }
    }
    best
}

/// An encoder to find the setting for.
pub struct Trial<'a> {
    /// FFmpeg options of a fast version of the encoder.
    pub encoder: &'a [&'a str],
    /// The setting (CRF) for lessons without room for more compression.
    pub normal: u32,
    /// The strongest setting to consider.
    pub strongest: u32,
}

/// Tries stronger compression on the whole lesson and returns the setting to use for every encoder.
/// `pictures` are the FFmpeg filters that prepare the source, and `count` is about how many pictures they give.
pub fn search(source: &Path, work: &Path, pictures: &str, size: Size, count: usize, trials: &[Trial]) -> Result<Vec<u32>> {
    let mut runs = Vec::new();
    for (i, t) in trials.iter().enumerate() {
        let middle = t.normal + t.strongest.saturating_sub(t.normal).div_ceil(2);
        let mut settings = vec![t.normal, middle, t.strongest.max(t.normal)];
        settings.dedup();
        runs.extend(settings.into_iter().map(|crf| (i, crf, work.join(format!("try{i}-{crf}.mkv")))));
    }
    let names: String = (0..runs.len()).map(|i| format!("[v{i}]")).collect();
    let mut args = vec![
        "-i".to_owned(),
        source.to_string_lossy().into_owned(),
        "-filter_complex".to_owned(),
        format!("[0:V:0]{pictures},split={}{names}", runs.len()),
    ];
    for (n, (i, crf, file)) in runs.iter().enumerate() {
        args.extend(["-map", &format!("[v{n}]")].map(String::from));
        args.extend(trials[*i].encoder.iter().map(|s| s.to_string()));
        args.extend(["-crf", &crf.to_string(), "-g", "9999", &file.to_string_lossy()].map(String::from));
    }
    crate::media::run(args)?;

    let every = (count / SAMPLES).max(1);
    let original = samples(source, pictures, size, every)?;
    let mut tried = vec![Vec::new(); trials.len()];
    for (i, crf, file) in &runs {
        let copy = samples(file, "null", size, every)?;
        let scores: Result<Vec<f64>> = original.par_iter().zip(&copy).map(|(a, b)| compare(a, b, size)).collect();
        tried[*i].push((*crf, Score::of(scores?)));
        fs::remove_file(file).with_context(|| format!("cannot remove {}", file.display()))?;
    }
    Ok(trials.iter().zip(&tried).map(|(t, tried)| choose(t.normal, tried)).collect())
}

/// Every `every`-th picture as RGB, starting in the middle of the first group.
fn samples(video: &Path, pictures: &str, size: Size, every: usize) -> Result<Vec<Vec<u8>>> {
    let filter = format!("{pictures},select='eq(mod(n\\,{every})\\,{})'", every / 2);
    let args = ["-i", &video.to_string_lossy(), "-map", "0:V:0", "-vf", &filter, "-fps_mode", "passthrough"];
    let raw = ["-sws_flags", "bicubic", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"];
    let mut ffmpeg = Ffmpeg::spawn(args.into_iter().chain(raw), Pipes { write: false, read: true })?;
    let mut all = Vec::new();
    let mut picture = vec![0; size.w * size.h * 3];
    while ffmpeg.read_frame(&mut picture)? {
        all.push(picture.clone());
    }
    ffmpeg.finish()?;
    Ok(all)
}

fn compare(original: &[u8], copy: &[u8], size: Size) -> Result<f64> {
    let (w, h) = (size.w as u32, size.h as u32);
    let view = |rgb| PixelView::new(rgb, w, h, size.w * 3, PixelFormat::RGB8_SRGB);
    Ok(compute_ssimulacra2(&view(original)?, &view(copy)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(typical: f64, worst: f64) -> Score {
        Score { typical, worst }
    }

    #[test]
    fn picks_the_strongest_setting_that_still_looks_right() {
        // A slide: even the strongest is fine.
        assert_eq!(choose(50, &[(50, score(88.0, 86.0)), (57, score(87.0, 85.0)), (63, score(85.0, 82.0))]), 63);
        // A filmed lesson: no room at all.
        assert_eq!(choose(50, &[(50, score(65.0, 50.0)), (57, score(60.0, 40.0)), (63, score(50.0, 20.0))]), 50);
        // In between: halfway from 57 to 63, because the worst pictures get too bad there.
        assert_eq!(choose(50, &[(50, score(86.0, 78.0)), (57, score(85.0, 74.0)), (63, score(82.0, 66.0))]), 60);
    }

    #[test]
    fn a_damaged_picture_scores_lower() {
        let size = Size { w: 64, h: 64 };
        let sharp: Vec<u8> = (0..64 * 64 * 3).map(|i| if (i / 3 / 4 + i / 192 / 4) % 2 == 0 { 230 } else { 20 }).collect();
        let grey = vec![125; sharp.len()];
        assert!(compare(&sharp, &sharp, size).unwrap() > 99.0);
        assert!(compare(&sharp, &grey, size).unwrap() < 30.0);
    }
}
