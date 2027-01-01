//! Picture similarity (SSIM) on brightness: 1.0 means identical.

use crate::media::Size;
use rayon::prelude::*;

const WINDOW: usize = 8;
const STEP: usize = 4;

/// Mean SSIM over 8x8 windows placed every 4 pixels, the same layout ffmpeg uses.
pub fn ssim(a: &[u8], b: &[u8], size: Size) -> f64 {
    let rows: Vec<usize> = (0..=size.h - WINDOW).step_by(STEP).collect();
    let (sum, n) = rows
        .par_iter()
        .map(|&y| {
            let mut sum = 0.0;
            let mut n = 0usize;
            for x in (0..=size.w - WINDOW).step_by(STEP) {
                sum += window(a, b, y * size.w + x, size.w);
                n += 1;
            }
            (sum, n)
        })
        .reduce(|| (0.0, 0), |p, q| (p.0 + q.0, p.1 + q.1));
    sum / n as f64
}

fn window(a: &[u8], b: &[u8], start: usize, stride: usize) -> f64 {
    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for row in 0..WINDOW {
        let at = start + row * stride;
        for (&p, &q) in a[at..at + WINDOW].iter().zip(&b[at..at + WINDOW]) {
            let (p, q) = (p as u32, q as u32);
            sa += p;
            sb += q;
            saa += p * p;
            sbb += q * q;
            sab += p * q;
        }
    }
    let n = (WINDOW * WINDOW) as f64;
    let (ma, mb) = (sa as f64 / n, sb as f64 / n);
    let (va, vb) = (saa as f64 / n - ma * ma, sbb as f64 / n - mb * mb);
    let cov = sab as f64 / n - ma * mb;
    let (c1, c2) = (6.5025, 58.5225); // (0.01*255)^2 and (0.03*255)^2
    ((2.0 * ma * mb + c1) * (2.0 * cov + c2)) / ((ma * ma + mb * mb + c1) * (va + vb + c2))
}

/// Average, and the average of the worst 5% of frames.
pub fn summary(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    (mean(&sorted), mean(&sorted[..sorted.len().div_ceil(20)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_is_one_and_damage_lowers_it() {
        let size = Size { w: 64, h: 32 };
        let a: Vec<u8> = (0..size.frame_len()).map(|i| (i * 31 % 256) as u8).collect();
        let light: Vec<u8> = a.iter().map(|p| p.saturating_add(6)).collect();
        let heavy: Vec<u8> = a.iter().rev().copied().collect();
        assert!((ssim(&a, &a, size) - 1.0).abs() < 1e-9);
        assert!(ssim(&a, &light, size) > ssim(&a, &heavy, size));
    }

    #[test]
    fn summary_reports_the_worst_frames() {
        let mut v = vec![1.0; 95];
        v.extend([0.5; 5]);
        assert_eq!(summary(&v), (0.975, 0.5));
    }
}
