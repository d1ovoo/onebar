//! Decides which parts of a lesson are still and which are moving.
//!
//! Every frame is compared with the picture the student would be looking at, not only with the
//! frame before it. Slow changes therefore add up until they are noticed.

use crate::media::{Frame, Size};

/// Differing pixels are counted in cells of 8x8, and judged in blocks of 2x2 cells. Blocks overlap,
/// so a small mark is never split between two blocks that each miss it.
const CELL: usize = 8;

/// What counts as a change between two pictures.
#[derive(Clone, Copy, Debug)]
pub struct Sensitivity {
    /// How different a pixel must be (0-255) to count. Compression noise stays below this.
    pub pixel: u8,
    /// The same for the two colour channels, which are smoother.
    pub colour: u8,
    /// How many such pixels one 16x16 block needs before it counts as changed.
    pub pixels_per_block: usize,
    /// The same for colour, where one sample covers four pixels.
    pub colours_per_block: usize,
}

impl Sensitivity {
    pub const LOW: Self =
        Self { pixel: 48, colour: 32, pixels_per_block: 12, colours_per_block: 4 };
    pub const NORMAL: Self =
        Self { pixel: 32, colour: 20, pixels_per_block: 4, colours_per_block: 3 };
    pub const HIGH: Self =
        Self { pixel: 20, colour: 12, pixels_per_block: 4, colours_per_block: 2 };
}

/// Would a student notice that `b` is not the same picture as `a`?
pub fn differs(a: &[u8], b: &[u8], size: Size, s: &Sensitivity) -> bool {
    let (y, c) = (size.luma_len(), size.luma_len() / 4);
    let half = Size { w: size.w / 2, h: size.h / 2 };
    plane_differs(&a[..y], &b[..y], size, CELL, s.pixel, s.pixels_per_block)
        || [y, y + c].iter().any(|&at| {
            let (a, b) = (&a[at..at + c], &b[at..at + c]);
            plane_differs(a, b, half, CELL / 2, s.colour, s.colours_per_block)
        })
}

fn plane_differs(a: &[u8], b: &[u8], size: Size, cell: usize, over: u8, need: usize) -> bool {
    let columns = size.w.div_ceil(cell);
    // Counts for the row of cells above and the current one.
    let (mut above, mut now) = (vec![0usize; columns + 1], vec![0usize; columns + 1]);
    for top in (0..size.h).step_by(cell) {
        now.fill(0);
        for row in top..(top + cell).min(size.h) {
            let line = row * size.w..(row + 1) * size.w;
            let pairs = a[line.clone()].chunks(cell).zip(b[line].chunks(cell));
            for (count, (a, b)) in now.iter_mut().zip(pairs) {
                let hits: u8 = a.iter().zip(b).map(|(a, b)| (a.abs_diff(*b) > over) as u8).sum();
                *count += hits as usize;
            }
        }
        if (0..columns).any(|i| above[i] + above[i + 1] + now[i] + now[i + 1] >= need) {
            return true;
        }
        std::mem::swap(&mut above, &mut now);
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Still,
    Moving,
}

/// Frames `start..end` (end not included).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

impl Part {
    pub fn len(&self) -> usize {
        self.end - self.start
    }
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
    /// The first frame used for the saved picture. Right after a cut, or at the end of a fade,
    /// compressed video is often still blurry.
    pub fn settled(&self) -> usize {
        self.start + self.len() / 3
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub sensitivity: Sensitivity,
    /// Frames without change before a picture counts as still.
    pub settle: usize,
    /// Movement of at most this many frames between two stills becomes a plain cut.
    pub max_cut: usize,
}

/// Feed it every frame in order, then call `finish`.
pub struct Detector {
    size: Size,
    rules: Rules,
    frames: usize,
    parts: Vec<Part>,
    /// First frame of the movement being followed, if any.
    moving_since: Option<usize>,
    /// The picture everything is compared with, and the frame it came from.
    shown: Frame,
    shown_at: usize,
}

impl Detector {
    pub fn new(size: Size, rules: Rules) -> Self {
        Self {
            size,
            rules,
            frames: 0,
            parts: Vec::new(),
            moving_since: Some(0),
            shown: Vec::new(),
            shown_at: 0,
        }
    }

    pub fn push(&mut self, frame: &Frame) {
        let now = self.frames;
        self.frames += 1;
        if now == 0 {
            self.shown = frame.clone();
        } else if differs(&self.shown, frame, self.size, &self.rules.sensitivity) {
            if self.moving_since.is_none() {
                self.add(Kind::Still, self.shown_at, now);
                self.moving_since = Some(now);
            }
            self.shown.copy_from_slice(frame);
            self.shown_at = now;
        }
        if let Some(since) = self.moving_since {
            if now + 1 - self.shown_at >= self.rules.settle {
                self.add(Kind::Moving, since, self.shown_at);
                self.moving_since = None;
            }
        }
    }

    fn add(&mut self, kind: Kind, start: usize, end: usize) {
        if start < end {
            self.parts.push(Part { kind, start, end });
        }
    }

    pub fn finish(mut self) -> Vec<Part> {
        match self.moving_since {
            // A lesson may end shortly after its last change. If that change was only a cut, the
            // rest is a still picture and not a clip.
            Some(since) if self.shown_at - since <= self.rules.max_cut => {
                self.add(Kind::Moving, since, self.shown_at);
                self.add(Kind::Still, self.shown_at, self.frames);
            }
            Some(since) => self.add(Kind::Moving, since, self.frames),
            None => self.add(Kind::Still, self.shown_at, self.frames),
        }
        cut_short_movement(self.parts, self.rules.max_cut)
    }
}

/// Fades and blurry cuts: short movement that ends in a still picture is replaced by that picture.
fn cut_short_movement(parts: Vec<Part>, max_cut: usize) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut from = None;
    for (i, part) in parts.iter().enumerate() {
        let before_still = parts.get(i + 1).is_some_and(|p| p.kind == Kind::Still);
        if part.kind == Kind::Moving && part.len() <= max_cut && before_still {
            from = Some(part.start);
        } else {
            out.push(Part { start: from.take().unwrap_or(part.start), ..*part });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { w: 64, h: 48 };

    fn grey(v: u8) -> Frame {
        let mut f = vec![v; SIZE.frame_len()];
        f[SIZE.luma_len()..].fill(128);
        f
    }

    fn detect(frames: impl IntoIterator<Item = Frame>) -> Vec<(Kind, usize, usize)> {
        let rules = Rules { sensitivity: Sensitivity::NORMAL, settle: 10, max_cut: 5 };
        let mut d = Detector::new(SIZE, rules);
        frames.into_iter().for_each(|f| d.push(&f));
        d.finish().iter().map(|p| (p.kind, p.start, p.end)).collect()
    }

    use Kind::*;

    #[test]
    fn still_picture_is_one_part() {
        assert_eq!(detect((0..50).map(|_| grey(90))), [(Still, 0, 50)]);
    }

    #[test]
    fn one_change_is_two_stills_that_touch() {
        let frames = (0..60).map(|i| grey(if i < 25 { 50 } else { 200 }));
        assert_eq!(detect(frames), [(Still, 0, 25), (Still, 25, 60)]);
    }

    #[test]
    fn continuing_change_is_a_moving_part() {
        let frames = (0..80).map(|i| grey(if (20..40).contains(&i) { 40 + (i as u8 % 2) * 99 } else { 40 }));
        // The last changed frame is 39 or 40; the settled picture starts there.
        let parts = detect(frames);
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [Still, Moving, Still]);
        assert_eq!((parts[1].1, parts[1].2), (21, 40));
    }

    #[test]
    fn short_fade_becomes_a_cut_at_its_start() {
        let frames = (0..60).map(|i| grey(match i {
            0..=19 => 0,
            20..=23 => 40 * (i as u8 - 19),
            _ => 200,
        }));
        assert_eq!(detect(frames), [(Still, 0, 20), (Still, 20, 60)]);
    }

    #[test]
    fn slow_drift_is_noticed_although_neighbours_look_equal() {
        // One grey level per frame is far below the threshold between neighbours.
        let frames: Vec<Frame> = (0..200).map(|i| grey(i as u8)).collect();
        let s = Sensitivity::NORMAL;
        assert!(frames.windows(2).all(|w| !differs(&w[0], &w[1], SIZE, &s)));
        let parts = detect(frames.clone());
        assert!(parts.len() >= 5, "{parts:?}");
        for (_, start, end) in parts {
            let shown = &frames[(start + end) / 2];
            assert!(frames[start..end].iter().all(|f| f[0].abs_diff(shown[0]) <= s.pixel));
        }
    }

    #[test]
    fn ticking_counter_is_one_clip_and_not_many_images() {
        let frames = (0..120).map(|i| grey(if i < 100 { (i / 5 * 37 % 200) as u8 } else { 255 }));
        let moving = detect(frames).iter().filter(|p| p.0 == Moving).count();
        assert_eq!(moving, 1);
    }

    #[test]
    fn small_mark_counts_but_spread_noise_does_not() {
        let clean = grey(230);
        let mut mark = clean.clone();
        for y in 20..24 {
            for x in 30..33 {
                mark[y * SIZE.w + x] = 20;
            }
        }
        let mut noisy = clean.clone();
        for (i, p) in noisy.iter_mut().enumerate() {
            *p = p.saturating_add_signed(((i * 7919) % 25) as i8 - 12);
        }
        assert!(differs(&clean, &mark, SIZE, &Sensitivity::NORMAL));
        assert!(!differs(&clean, &noisy, SIZE, &Sensitivity::NORMAL));
    }

    #[test]
    fn a_dot_is_noticed_wherever_it_is() {
        let clean = grey(230);
        for y in 0..SIZE.h - 2 {
            for x in 0..SIZE.w - 2 {
                let mut dot = clean.clone();
                for r in y..y + 2 {
                    dot[r * SIZE.w + x..r * SIZE.w + x + 2].fill(20);
                }
                assert!(differs(&clean, &dot, SIZE, &Sensitivity::NORMAL), "dot at {x},{y}");
            }
        }
    }

    #[test]
    fn colour_change_without_brightness_change_counts() {
        let a = grey(120);
        let mut b = a.clone();
        b[SIZE.luma_len()..SIZE.luma_len() + 40].fill(180);
        assert!(differs(&a, &b, SIZE, &Sensitivity::NORMAL));
    }

    #[test]
    fn parts_cover_every_frame_once() {
        let frames = (0..300).map(|i| grey(((i / 23) * (i / 7) * 31 % 251) as u8));
        let parts = detect(frames);
        assert_eq!(parts[0].1, 0);
        assert_eq!(parts.last().unwrap().2, 300);
        assert!(parts.windows(2).all(|w| w[0].2 == w[1].1));
    }
}
