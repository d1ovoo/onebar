//! Finds out how a video stores its colours, by looking for colours that are known to be in it.
//!
//! The same stored numbers give slightly different colours in BT.601 and BT.709, and the label in a video can
//! be missing or wrong.

use crate::media::{Ffmpeg, Pipes, SourceInfo};
use anyhow::Result;
use std::path::Path;

pub type Rgb = [u8; 3];

const MATRICES: [&str; 2] = ["bt601", "bt709"];
/// Red and blue share of the brightness, in the order of `MATRICES`.
const SHARES: [(f64, f64); 2] = [(0.299, 0.114), (0.2126, 0.0722)];
const SAMPLES: usize = 16;
const WIDTH: usize = 320;
const HEIGHT: usize = 180;
/// How far a stored colour may be from the expected one. Compression moves flat areas by 1 or 2.
const NEAR: f64 = 3.0;
/// A picture counts only if this share of it has a known colour.
const AREA: f64 = 0.005;
/// One standard must win in this many pictures, and this many times as often as the other.
const MIN_WINS: usize = 2;
const CLEARLY: usize = 3;

#[derive(Debug, PartialEq)]
pub struct Choice {
    /// Nothing means: as the video's own label says.
    pub matrix: Option<&'static str>,
    pub why: String,
}

fn stored([r, g, b]: Rgb, (red, blue): (f64, f64)) -> [f64; 3] {
    let [r, g, b] = [r, g, b].map(|c| f64::from(c) / 255.0);
    let y = red * r + (1.0 - red - blue) * g + blue * b;
    [16.0 + 219.0 * y, 128.0 + 112.0 * (b - y) / (1.0 - blue), 128.0 + 112.0 * (r - y) / (1.0 - red)]
}

fn near(a: [f64; 3], b: [f64; 3], limit: f64) -> bool {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>() <= limit * limit
}

/// Which standard explains the known colours in this yuv420p picture, as a place in `MATRICES`.
fn winner(frame: &[u8], known: &[[[f64; 3]; 2]]) -> Option<usize> {
    let (luma, chroma) = frame.split_at(WIDTH * HEIGHT);
    let (cb, cr) = chroma.split_at(chroma.len() / 2);
    let mut found = [0; 2];
    for i in 0..cb.len() {
        let y = luma[i / (WIDTH / 2) * 2 * WIDTH + i % (WIDTH / 2) * 2];
        let pixel = [y, cb[i], cr[i]].map(f64::from);
        match [0, 1].map(|m| known.iter().any(|k| near(pixel, k[m], NEAR))) {
            [true, false] => found[0] += 1,
            [false, true] => found[1] += 1,
            _ => {}
        }
    }
    let best = usize::from(found[1] > found[0]);
    let enough = found[best] as f64 >= AREA * cb.len() as f64 && found[best] >= CLEARLY * found[1 - best];
    enough.then_some(best)
}

fn decide(wins: [usize; 2], label: Option<&str>) -> Choice {
    let best = usize::from(wins[1] > wins[0]);
    let counts = format!("known colours fit BT.601 in {} and BT.709 in {} of {SAMPLES} pictures", wins[0], wins[1]);
    if wins[best] >= MIN_WINS && wins[best] >= CLEARLY * wins[1 - best] {
        return Choice { matrix: Some(MATRICES[best]), why: counts };
    }
    match label {
        Some(label) => Choice { matrix: None, why: format!("unsure, so the label {label} is used: {counts}") },
        None => Choice { matrix: Some("bt601"), why: format!("unsure and no label, so BT.601 is used: {counts}") },
    }
}

/// Chooses the colour standard for the whole video from a few of its pictures. `brand` are colours that its
/// slides usually have.
pub fn detect(video: &Path, info: &SourceInfo, brand: &[Rgb]) -> Result<Choice> {
    let known: Vec<_> = brand
        .iter()
        .map(|c| SHARES.map(|s| stored(*c, s)))
        // Greys, for example, are stored the same way in both.
        .filter(|[a, b]| !near(*a, *b, 2.0 * NEAR))
        .collect();
    // The same standard on both sides keeps the stored numbers.
    let filter = format!(
        "scale={WIDTH}:{HEIGHT}:flags=neighbor:in_color_matrix=bt709:out_color_matrix=bt709:out_range=tv,format=yuv420p"
    );
    let mut wins = [0; 2];
    for i in 0..SAMPLES {
        let at = format!("{:.3}", info.duration * (i as f64 + 0.5) / SAMPLES as f64);
        let args = [
            "-ss", &at, "-i", &video.to_string_lossy(), "-map", "0:V:0", "-frames:v", "1", "-vf", &filter,
            "-f", "rawvideo", "-",
        ]
        .map(String::from);
        let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: false, read: true })?;
        let mut frame = vec![0; WIDTH * HEIGHT * 3 / 2];
        let read = ffmpeg.read_frame(&mut frame)?;
        ffmpeg.finish()?;
        if let Some(m) = winner(&frame, &known).filter(|_| read) {
            wins[m] += 1;
        }
    }
    Ok(decide(wins, info.color_matrix.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_winner_beats_the_label() {
        let matrix = |wins, label| decide(wins, label).matrix;
        assert_eq!(matrix([7, 1], Some("bt709")), Some("bt601"));
        assert_eq!(matrix([0, 2], None), Some("bt709"));
        for unsure in [[0, 0], [0, 1], [5, 3], [4, 4]] {
            assert_eq!(matrix(unsure, Some("bt709")), None);
            assert_eq!(matrix(unsure, None), Some("bt601"));
        }
    }
}
