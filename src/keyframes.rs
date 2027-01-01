//! Chooses where full pictures (keyframes) go in a video.
//!
//! A player can only jump to a full picture, but on a slide that stays still each one costs as much as
//! the whole minute around it. When the slide changes, most of the picture has to be sent anyway, so a full
//! picture there is almost free. This finds the cheapest places that are never too far apart.

use crate::media::{Ffmpeg, Pipes};
use anyhow::Result;
use std::path::Path;

/// Pictures are compared at this size. Small enough to be fast, large enough to notice a new slide.
const WIDTH: usize = 160;
const HEIGHT: usize = 88;
const BLOCK: usize = 8;

/// Which blocks clearly differ between two grey pictures of the same size.
pub fn changed_blocks(before: &[u8], now: &[u8], width: usize) -> Vec<bool> {
    let (columns, rows) = (width / BLOCK, before.len() / width / BLOCK);
    let mut sums = vec![0u32; columns * rows];
    for (i, (a, b)) in before.iter().zip(now).enumerate() {
        sums[i / width / BLOCK * columns + i % width / BLOCK] += u32::from(a.abs_diff(*b));
    }
    let limit = 6 * (BLOCK * BLOCK) as u32;
    sums.iter().map(|s| *s > limit).collect()
}

/// The share of the picture that clearly differs from the one before, from 0 to 1.
pub fn change(before: &[u8], now: &[u8]) -> f64 {
    let blocks = changed_blocks(before, now, WIDTH);
    blocks.iter().filter(|b| **b).count() as f64 / blocks.len() as f64
}

/// Reads a whole video at `fps` pictures per second and returns how much each picture changed.
pub fn scan(video: &Path, fps: f64) -> Result<Vec<f64>> {
    let filter = format!("fps={fps}:start_time=0,scale={WIDTH}:{HEIGHT}:flags=area,format=gray");
    let args = ["-i", &video.to_string_lossy(), "-map", "0:V:0", "-vf", &filter, "-f", "rawvideo", "-"].map(String::from);
    let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: false, read: true })?;
    let (mut before, mut now) = (vec![0; WIDTH * HEIGHT], vec![0; WIDTH * HEIGHT]);
    let mut changes = Vec::new();
    while ffmpeg.read_frame(&mut now)? {
        changes.push(if changes.is_empty() { 1.0 } else { change(&before, &now) });
        std::mem::swap(&mut before, &mut now);
    }
    ffmpeg.finish()?;
    Ok(changes)
}

/// Picks the pictures that become keyframes. `changes[i]` is the change from picture `i - 1` to `i`.
/// Two keyframes are at most `max_gap` pictures apart. The first picture is always one.
pub fn plan(changes: &[f64], max_gap: usize) -> Vec<usize> {
    let n = changes.len();
    if n == 0 {
        return Vec::new();
    }
    let max_gap = max_gap.max(1);
    // Every keyframe costs a little, so that two do not follow each other without need.
    let price = |i: usize| 1.0 - changes[i] + 0.03;
    // best[i]: lowest total price with a keyframe at i; best[n]: the end of the video.
    let mut best = vec![f64::INFINITY; n + 1];
    let mut from = vec![0; n + 1];
    best[0] = 0.0;
    for i in 1..=n {
        let (first, last) = (i.saturating_sub(max_gap), i - 1);
        // On a tie the earlier one wins, which gives fewer keyframes.
        let before = (first..=last).fold(first, |b, j| if best[j] < best[b] { j } else { b });
        best[i] = best[before] + if i < n { price(i) } else { 0.0 };
        from[i] = before;
    }
    let mut keys = Vec::new();
    let mut i = from[n];
    while i > 0 {
        keys.push(i);
        i = from[i];
    }
    keys.push(0);
    keys.reverse();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_go_where_the_slide_changes() {
        let mut changes = vec![0.0; 1000];
        changes[380] = 0.9;
        changes[700] = 0.8;
        assert_eq!(plan(&changes, 700), [0, 380]);
        assert_eq!(plan(&changes, 400), [0, 380, 700]);
    }

    #[test]
    fn a_player_can_always_jump_close_enough() {
        let keys = plan(&vec![0.0; 1501], 300);
        assert_eq!(keys.len(), 6);
        assert!(keys.windows(2).all(|w| w[1] - w[0] <= 300) && 1501 - keys[5] <= 300, "{keys:?}");
    }

    #[test]
    fn very_short_videos_work() {
        assert_eq!(plan(&[], 100), [0; 0]);
        assert_eq!(plan(&[0.0], 100), [0]);
        assert_eq!(plan(&[0.0, 0.0, 1.0], 1), [0, 1, 2]);
    }

    #[test]
    fn noise_is_not_a_change_but_a_new_slide_is() {
        let slide = vec![200u8; WIDTH * HEIGHT];
        let noisy: Vec<u8> = slide.iter().enumerate().map(|(i, v)| v + (i % 5) as u8).collect();
        let other = vec![90u8; WIDTH * HEIGHT];
        assert_eq!(change(&slide, &noisy), 0.0);
        assert_eq!(change(&slide, &other), 1.0);
    }
}
