//! Makes sample lessons that behave like real ones, for measuring until real lessons are available.
//!
//! Each lesson is written twice: `<name>.mp4`, compressed like a normal web video (1080p, 25 fps),
//! and `<name>.clean.mkv`, the lossless original at 5 fps for judging quality.
//!
//! Usage: gen_samples <folder> [seconds] [lesson names...]
//! Needs a sans-serif system font and an ffmpeg built with libflite for the voice.

use anyhow::{Context, Result};
use fontdue::{Font, FontSettings};
use onebar::media::{self, Encoder, Frame, Size};
use std::path::Path;

const SIZE: Size = Size { w: 1920, h: 1080 };
const FPS: usize = 25;

type Draw = fn(&Pen, f64) -> Canvas;

const LESSONS: [(&str, Draw); 7] = [
    ("few_slides", few_slides),
    ("bullets", bullets),
    ("animation", animation),
    ("board", board),
    ("teacher", teacher),
    ("mouse", mouse),
    ("photos", photos),
];

const FONTS: [&str; 4] = [
    "C:/Windows/Fonts/arial.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];

const SPEECH: &str = "Hello everyone, and welcome back. Today we are going to learn how to add \
fractions. Remember that a fraction has two parts. The number on the bottom is called the \
denominator. It tells us how many equal parts the whole is cut into. The number on the top is the \
numerator. It tells us how many of those parts we have. When two fractions have the same \
denominator, adding them is easy. We only add the numbers on the top. One fifth plus two fifths is \
three fifths. But what happens when the denominators are different? Then we first have to change \
the fractions, so that the parts have the same size. Look at the example on the slide. We want to \
add one quarter and two thirds. Both four and three divide into twelve. So we change one quarter \
into three twelfths, and two thirds into eight twelfths. Now we can add them. Three plus eight is \
eleven, so the answer is eleven twelfths. Pause the video here and try the next question by \
yourself. When you are ready, press play and we will check the answer together. ";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(args.first().map_or("samples", |s| s));
    let seconds: usize = args.get(1).map_or(Ok(120), |s| s.parse())?;
    std::fs::create_dir_all(dir)?;
    let path = FONTS.iter().find(|f| Path::new(f).exists()).context("no known font found")?;
    let font = Font::from_bytes(std::fs::read(path)?, FontSettings::default())
        .map_err(anyhow::Error::msg)?;
    let voice = dir.join("voice.wav");
    let speech = format!("flite=voice=slt:text='{}'", SPEECH.replace(',', "\\,"));
    media::run(["-f", "lavfi", "-i", &speech, &voice.to_string_lossy()])?;
    let photo = make_photo();

    std::thread::scope(|s| {
        let running: Vec<_> = LESSONS
            .iter()
            .filter(|l| args.len() < 3 || args[2..].iter().any(|n| n == l.0))
            .map(|(name, draw)| {
                let pen = Pen { font: &font, photo: &photo };
                let voice = &voice;
                s.spawn(move || {
                    write_lesson(dir, name, seconds, voice, |t| draw(&pen, t))
                        .with_context(|| format!("lesson {name}"))
                })
            })
            .collect();
        running.into_iter().try_for_each(|r| r.join().expect("generator crashed"))
    })
}

fn write_lesson(
    dir: &Path,
    name: &str,
    seconds: usize,
    voice: &Path,
    draw: impl Fn(f64) -> Canvas,
) -> Result<()> {
    let args = |fps: usize, rest: &[&str]| -> Vec<String> {
        let mut a = media::raw_input(SIZE, fps as f64);
        a.extend(rest.iter().map(|s| s.to_string()));
        a
    };
    let file = |ext: &str| dir.join(format!("{name}.{ext}")).to_string_lossy().into_owned();
    let source = Encoder::spawn(args(
        FPS,
        &[
            "-stream_loop", "-1", "-i", &voice.to_string_lossy(), "-t", &seconds.to_string(),
            "-ac", "2", "-ar", "48000", "-c:a", "aac", "-b:a", "128k",
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-g", "50", "-threads", "2",
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
            "-pix_fmt", "yuv420p", &file("mp4"),
        ],
    ));
    let clean = Encoder::spawn(args(
        5,
        &["-c:v", "libx264", "-qp", "0", "-preset", "ultrafast", "-threads", "2",
          "-colorspace", "bt709", &file("clean.mkv")],
    ));
    for i in 0..seconds * FPS {
        let frame = draw(i as f64 / FPS as f64).0;
        // The converter samples at 5 fps and takes the last source frame nearest to each sample.
        if i % 5 == 2 {
            clean.write(frame.clone());
        }
        source.write(frame);
    }
    source.finish()?;
    clean.finish()
}

// ---------------------------------------------------------------- lessons

/// A new full slide every 40 seconds and nothing else.
fn few_slides(pen: &Pen, t: f64) -> Canvas {
    pen.slide((t / 40.0) as usize, 5)
}

/// A new slide every 40 seconds, with one more line of text every 8 seconds.
fn bullets(pen: &Pen, t: f64) -> Canvas {
    pen.slide((t / 40.0) as usize, 1 + (t % 40.0 / 8.0) as usize)
}

/// A slide with a counter and a bar that move for 4 of every 15 seconds.
fn animation(pen: &Pen, t: f64) -> Canvas {
    let mut c = pen.slide((t / 60.0) as usize, 3);
    let round = (t / 15.0).floor();
    let progress = round + ((t % 15.0 - 5.0) / 4.0).clamp(0.0, 1.0);
    c.rect(140, 860, 1600, 90, [215, 128, 128]);
    c.rect(140, 860, (progress / 12.0 * 1600.0) as usize % 1600, 90, [120, 90, 170]);
    pen.text(&mut c, 1240, 700, 110.0, &format!("{:.0} / 100", progress * 11.0), [40, 128, 128]);
    c
}

/// A filmed whiteboard: camera noise, and handwriting for 6 of every 12 seconds.
fn board(_: &Pen, t: f64) -> Canvas {
    let mut c = Canvas::new([200, 126, 130]);
    for y in (0..SIZE.h).step_by(8) {
        // Uneven room light.
        c.rect(0, y, SIZE.w, 8, [212 - (y / 40) as u8, 126, 130]);
    }
    let written = (t / 12.0).floor() * 6.0 + (t % 12.0).min(6.0);
    for i in 0..(written * 120.0) as usize {
        let s = i as f64 / 120.0;
        let (line, along) = ((s / 9.0) as usize, s % 9.0);
        let x = 150.0 + along * 175.0 + 16.0 * (s * 19.0).cos();
        let y = 150.0 + line as f64 * 120.0 + 30.0 * (s * 14.0).sin() * (0.6 + 0.4 * (s * 3.0).sin());
        if along % 1.5 < 1.25 {
            c.rect(x as usize, y as usize, 7, 7, [45, 140, 118]);
        }
    }
    c.noise(t, 5)
}

/// Slides with a small moving teacher in the corner.
fn teacher(pen: &Pen, t: f64) -> Canvas {
    let mut c = pen.slide((t / 30.0) as usize, 5);
    let (x0, y0, w, h) = (1500, 700, 380, 340);
    c.rect(x0, y0, w, h, [110, 120, 136]);
    let (hx, hy) = (190.0 + 14.0 * (t * 1.3).sin(), 130.0 + 6.0 * (t * 2.1).sin());
    let mouth = 3.0 + 9.0 * (t * 11.0).sin().abs();
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 - hx, y as f64 - hy);
            let shade = ((x * 7 + y * 13) % 9) as u8;
            let head = (dx / 70.0).powi(2) + (dy / 90.0).powi(2) < 1.0;
            let body = (dx / 150.0).powi(2) + ((dy - 230.0) / 140.0).powi(2) < 1.0;
            let lips = (dx / 26.0).powi(2) + ((dy - 45.0) / mouth).powi(2) < 1.0;
            let eyes = (dx.abs() - 26.0).powi(2) + (dy + 15.0).powi(2) < 60.0;
            if lips || eyes {
                c.dot(x0 + x, y0 + y, [50, 125, 140]);
            } else if head {
                c.dot(x0 + x, y0 + y, [165 + shade, 112, 150]);
            } else if body {
                c.dot(x0 + x, y0 + y, [70 + shade, 150, 115]);
            }
        }
    }
    c
}

/// Slides with a mouse pointer that moves for 3 of every 10 seconds.
fn mouse(pen: &Pen, t: f64) -> Canvas {
    let mut c = pen.slide((t / 40.0) as usize, 5);
    let s = (t / 10.0).floor() * 3.0 + (t % 10.0).min(3.0);
    let x = 900.0 + 600.0 * (s * 0.9).sin();
    let y = 520.0 + 300.0 * (s * 1.3).cos();
    for r in 0..34usize {
        c.rect(x as usize, y as usize + r, 1 + r * 2 / 3, 1, [20, 128, 128]);
        c.rect(x as usize + 2, y as usize + r, (r * 2 / 3).saturating_sub(3), 1, [250, 128, 128]);
    }
    c
}

/// Detailed photographs that fade into each other every 20 seconds.
fn photos(pen: &Pen, t: f64) -> Canvas {
    let shot = |n: usize| {
        let mut c = pen.slide(n, 1);
        for y in 0..720 {
            for x in 0..1400 {
                c.dot(260 + x, 300 + y, pen.photo[(y + n * 170) % 1024 * 2048 + (x + n * 390) % 2048]);
            }
        }
        c
    };
    let n = (t / 20.0) as usize;
    let fade = (t % 20.0 - 19.2) / 0.8;
    if fade <= 0.0 {
        return shot(n);
    }
    let (a, b) = (shot(n).0, shot(n + 1).0);
    Canvas(a.iter().zip(&b).map(|(a, b)| (*a as f64 + (*b as f64 - *a as f64) * fade) as u8).collect())
}

// ---------------------------------------------------------------- drawing

type Colour = [u8; 3];

struct Canvas(Frame);

impl Canvas {
    fn new([y, u, v]: Colour) -> Self {
        let (l, q) = (SIZE.luma_len(), SIZE.luma_len() / 4);
        let mut f = vec![y; SIZE.frame_len()];
        f[l..l + q].fill(u);
        f[l + q..].fill(v);
        Self(f)
    }

    fn dot(&mut self, x: usize, y: usize, colour: Colour) {
        self.blend(x, y, colour, 255);
    }

    fn blend(&mut self, x: usize, y: usize, c: Colour, alpha: u32) {
        if x >= SIZE.w || y >= SIZE.h {
            return;
        }
        let mix = |old: u8, new: u8| ((old as u32 * (255 - alpha) + new as u32 * alpha) / 255) as u8;
        let (l, q) = (SIZE.luma_len(), SIZE.luma_len() / 4);
        let at = y * SIZE.w + x;
        self.0[at] = mix(self.0[at], c[0]);
        if x.is_multiple_of(2) && y.is_multiple_of(2) {
            let at = l + y / 2 * (SIZE.w / 2) + x / 2;
            self.0[at] = mix(self.0[at], c[1]);
            self.0[at + q] = mix(self.0[at + q], c[2]);
        }
    }

    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: Colour) {
        let (l, q) = (SIZE.luma_len(), SIZE.luma_len() / 4);
        let (x, right) = (x.min(SIZE.w), (x + w).min(SIZE.w));
        for row in y..(y + h).min(SIZE.h) {
            self.0[row * SIZE.w + x..row * SIZE.w + right].fill(c[0]);
            if row % 2 == 0 {
                let at = l + row / 2 * (SIZE.w / 2);
                self.0[at + x.div_ceil(2)..at + right.div_ceil(2)].fill(c[1]);
                self.0[at + q + x.div_ceil(2)..at + q + right.div_ceil(2)].fill(c[2]);
            }
        }
    }

    /// Camera noise, different in every frame.
    fn noise(mut self, t: f64, strength: i32) -> Self {
        let mut seed = (t * 1000.0) as u32 ^ 0x9E37_79B9;
        for p in &mut self.0[..SIZE.luma_len()] {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            // Two draws added together are close to the bell shape of real sensor noise.
            let n = (seed & 0xFF) as i32 + (seed >> 8 & 0xFF) as i32 - 255;
            *p = (*p as i32 + n * strength / 128).clamp(0, 255) as u8;
        }
        self
    }
}

struct Pen<'a> {
    font: &'a Font,
    photo: &'a [Colour],
}

impl Pen<'_> {
    fn text(&self, c: &mut Canvas, x: usize, y: usize, px: f32, text: &str, colour: Colour) {
        let mut at = x as f32;
        for ch in text.chars() {
            let (m, bitmap) = self.font.rasterize(ch, px);
            let top = y as i32 - m.height as i32 - m.ymin;
            for (i, a) in bitmap.iter().enumerate().filter(|(_, a)| **a > 0) {
                let px = at as i32 + m.xmin + (i % m.width) as i32;
                c.blend(px as usize, (top + (i / m.width) as i32) as usize, colour, *a as u32);
            }
            at += m.advance_width;
        }
    }

    fn slide(&self, number: usize, lines: usize) -> Canvas {
        const TITLES: [&str; 4] =
            ["Adding fractions", "Finding a common denominator", "Worked example", "Your turn"];
        const LINES: [&str; 7] = [
            "A fraction shows equal parts of a whole: 1/4 means one of four parts.",
            "The denominators must be the same before you add: 1/4 + 2/3 = ?",
            "4 and 3 both divide into 12, so use 12 as the common denominator.",
            "1/4 = 3/12 and 2/3 = 8/12. Change both fractions first.",
            "3/12 + 8/12 = 11/12. Add the top numbers only!",
            "Check: is 11/12 smaller than one whole? Yes, so it makes sense.",
            "Question 2: What is 2/5 + 1/2? Pause the video and try it.",
        ];
        const BARS: [Colour; 3] = [[88, 170, 110], [110, 100, 90], [95, 120, 175]];
        let mut c = Canvas::new([240, 126, 129]);
        c.rect(0, 0, SIZE.w, 130, BARS[number % 3]);
        self.text(&mut c, 90, 90, 64.0, TITLES[number % 4], [235, 128, 128]);
        for l in 0..lines {
            let words = LINES[(l + number * 3) % 7];
            c.rect(100, 232 + l * 105, 16, 16, BARS[number % 3]);
            self.text(&mut c, 140, 255 + l * 105, 44.0, words, [35, 128, 128]);
        }
        c
    }
}

/// A 2048x1024 landscape-like texture with detail at every scale.
fn make_photo() -> Vec<Colour> {
    let hash = |x: usize, y: usize, o: usize| {
        let mut h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ o.wrapping_mul(974711)) as u32;
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        ((h ^ (h >> 16)) & 0xFFFF) as f64 / 65535.0
    };
    let value = |x: usize, y: usize| {
        let (mut sum, mut weight) = (0.0, 0.5);
        for o in 0..7 {
            let cell = 256 >> o;
            let (cx, cy) = (x / cell, y / cell);
            let smooth = |v: f64| v * v * (3.0 - 2.0 * v);
            let (fx, fy) = (
                smooth((x % cell) as f64 / cell as f64),
                smooth((y % cell) as f64 / cell as f64),
            );
            let top = hash(cx, cy, o) * (1.0 - fx) + hash(cx + 1, cy, o) * fx;
            let bottom = hash(cx, cy + 1, o) * (1.0 - fx) + hash(cx + 1, cy + 1, o) * fx;
            sum += weight * (top * (1.0 - fy) + bottom * fy);
            weight *= 0.55;
        }
        sum
    };
    (0..2048 * 1024)
        .map(|i| {
            let v = value(i % 2048, i / 2048).clamp(0.0, 1.0);
            [(20.0 + 210.0 * v) as u8, (150.0 - 50.0 * v) as u8, (110.0 + 45.0 * v) as u8]
        })
        .collect()
}
