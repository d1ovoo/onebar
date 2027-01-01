//! Converts small generated lessons and checks what a student would see and hear.

use onebar::convert::{compare, Options};
use onebar::media::{self, Ffmpeg, FrameReader, Pipes, Size};
use onebar::report::Report;
use onebar::timeline::{Show, Timeline};
use std::path::{Path, PathBuf};

const SIZE: Size = Size { w: 640, h: 360 };
const FPS: usize = 25;

type Picture = Vec<u8>;

/// White slide with a blue title bar and some lines of "text".
fn slide(lines: usize) -> Picture {
    let mut p = vec![235; SIZE.frame_len()];
    p[SIZE.luma_len()..].fill(128);
    fill(&mut p, 0, 0, 640, 40, 60);
    for l in 0..lines {
        for word in 0..9 {
            for letter in 0..5 {
                digit(&mut p, 40 + word * 58 + letter * 10, 70 + l * 30, (l * 3 + word + letter) % 10);
            }
        }
    }
    p
}

fn fill(p: &mut Picture, x: usize, y: usize, w: usize, h: usize, v: u8) {
    for row in y..y + h {
        p[row * SIZE.w + x..row * SIZE.w + x + w].fill(v);
    }
}

/// A digit of 6x10 pixels, about the smallest text anyone would put on a slide.
fn digit(p: &mut Picture, x: usize, y: usize, n: usize) {
    const FONT: [u16; 10] = [
        0b111101101101111, 0b010110010010111, 0b111001111100111, 0b111001111001111,
        0b101101111001001, 0b111100111001111, 0b111100111101111, 0b111001001001001,
        0b111101111101111, 0b111101111001111,
    ];
    for bit in 0..15 {
        if FONT[n] >> (14 - bit) & 1 == 1 {
            fill(p, x + bit % 3 * 2, y + bit / 3 * 2, 2, 2, 30);
        }
    }
}

struct Lesson {
    dir: PathBuf,
    report: Report,
    timeline: Timeline,
}

const TONE: &str = "sine=frequency=440:sample_rate=48000";

/// Encodes `seconds` of pictures as an ordinary compressed video.
fn write_video(file: &Path, seconds: usize, sound: Option<&str>, picture: impl Fn(f64) -> Picture) {
    let length = seconds.to_string();
    let mut args = vec!["-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", "640x360", "-r", "25", "-i", "-"];
    if let Some(s) = sound {
        args.extend(["-f", "lavfi", "-t", &length, "-i", s, "-c:a", "aac", "-b:a", "96k"]);
    }
    args.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-g", "50"]);
    args.push(file.to_str().unwrap());
    let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: true, read: false }).unwrap();
    for i in 0..seconds * FPS {
        ffmpeg.write(&picture(i as f64 / FPS as f64)).unwrap();
    }
    ffmpeg.finish().unwrap();
}

fn lesson(name: &str, seconds: usize, sound: Option<&str>, picture: impl Fn(f64) -> Picture) -> Lesson {
    convert(name, seconds, sound, picture, None::<fn(f64) -> Picture>)
}

/// Converts a generated video. With a noisy `picture`, `clean` is the same without the noise:
/// comparing with a noisy source would reward A for copying the noise.
fn convert(
    name: &str,
    seconds: usize,
    sound: Option<&str>,
    picture: impl Fn(f64) -> Picture,
    clean: Option<impl Fn(f64) -> Picture>,
) -> Lesson {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.mp4");
    write_video(&source, seconds, sound, picture);
    let reference = clean.map(|c| {
        let file = dir.join("clean.mp4");
        write_video(&file, seconds, None, c);
        file
    });
    let options = Options { preset: "veryfast".into(), reference, ..Options::default() };
    let report = compare(&source, &dir.join("out"), &options).unwrap();
    let timeline = Timeline::load(&dir.join("out/B/timeline.json")).unwrap();
    let lesson = Lesson { dir, report, timeline };
    lesson.check_basics(seconds as f64);
    lesson
}

impl Lesson {
    fn shows(&self) -> Vec<Show> {
        self.timeline.segments.iter().map(|s| s.show).collect()
    }

    /// Things that must hold for every lesson.
    fn check_basics(&self, seconds: f64) {
        let t = &self.timeline;
        assert_eq!(t.segments[0].start, 0.0);
        assert!(t.segments.windows(2).all(|w| w[0].end == w[1].start), "{t:?}");
        assert_eq!(t.segments.last().unwrap().end, t.duration);
        near(t.duration, seconds, 0.15);
        let b = &self.report.b;
        let files: u64 = std::fs::read_dir(self.dir.join("out/B"))
            .unwrap()
            .map(|f| f.unwrap().metadata().unwrap().len())
            .sum();
        assert_eq!(b.total_bytes, files);
        assert_eq!(b.total_bytes, b.voice_bytes + b.image_bytes + b.clip_bytes + b.timeline_bytes);
        // B must not look clearly worse than A, or the sizes cannot be compared.
        let (a, b) = (self.report.a.quality.last().unwrap(), b.quality.last().unwrap());
        assert!(b.average > a.average - 0.01, "A {a:?} B {b:?}");
    }

    /// The first moment at which the voice is loud.
    fn sound_starts(&self) -> f64 {
        let voice = self.dir.join("out/B/voice.m4a");
        let args = ["-i", voice.to_str().unwrap(), "-ac", "1", "-ar", "8000", "-f", "u8", "-"];
        let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: false, read: true }).unwrap();
        let mut sample = [0u8; 1];
        let mut n = 0;
        while ffmpeg.read_frame(&mut sample).unwrap() {
            if sample[0].abs_diff(128) > 8 {
                return n as f64 / 8000.0;
            }
            n += 1;
        }
        panic!("the voice is silent");
    }
}

#[track_caller]
fn near(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value} is not near {expected}");
}

use Show::*;

#[test]
fn still_slide_is_one_image() {
    let l = lesson("still", 10, Some(TONE), |_| slide(6));
    assert_eq!(l.shows(), [Image]);
}

#[test]
fn slide_change_is_two_images() {
    let l = lesson("change", 12, Some(TONE), |t| slide(if t < 5.0 { 3 } else { 8 }));
    assert_eq!(l.shows(), [Image, Image]);
    near(l.timeline.segments[1].start, 5.0, 0.2);
}

#[test]
fn small_text_change_is_noticed() {
    let l = lesson("small", 12, Some(TONE), |t| {
        let mut p = slide(4);
        digit(&mut p, 500, 300, if t < 6.0 { 3 } else { 8 });
        p
    });
    assert_eq!(l.shows(), [Image, Image]);
    near(l.timeline.segments[1].start, 6.0, 0.2);
}

#[test]
fn short_animation_is_a_clip_that_stays_on_screen() {
    let l = lesson("animation", 14, Some(TONE), |t| {
        let mut p = slide(3);
        let x = 40 + ((t - 4.0).clamp(0.0, 3.0) * 150.0) as usize;
        fill(&mut p, x, 220, 60, 60, 90);
        p
    });
    assert_eq!(l.shows(), [Image, Clip, Hold]);
    near(l.timeline.segments[1].start, 4.0, 0.2);
    near(l.timeline.segments[1].end, 7.0, 0.8);
}

#[test]
fn fade_is_a_plain_cut() {
    let l = lesson("fade", 12, Some(TONE), |t| {
        let k = ((t - 5.0) / 0.6).clamp(0.0, 1.0);
        let (a, b) = (slide(3), slide(9));
        a.iter().zip(&b).map(|(a, b)| (*a as f64 * (1.0 - k) + *b as f64 * k) as u8).collect()
    });
    assert_eq!(l.shows(), [Image, Image]);
    near(l.timeline.segments[1].start, 5.2, 0.3);
}

#[test]
fn camera_noise_on_a_still_picture_is_ignored() {
    let noisy = |t: f64| {
        let mut p = slide(6);
        let mut seed = ((t * 1000.0) as u32).wrapping_mul(2654435761) + 1;
        for v in &mut p[..SIZE.luma_len()] {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            *v = v.saturating_add_signed((seed >> 28) as i8 - 8);
        }
        p
    };
    let l = convert("noise", 10, Some(TONE), noisy, Some(|_| slide(6)));
    assert_eq!(l.shows(), [Image]);
}

#[test]
fn going_back_to_a_slide_reuses_its_image() {
    let l = lesson("back", 15, Some(TONE), |t| slide(if (5.0..10.0).contains(&t) { 8 } else { 3 }));
    assert_eq!(l.shows(), [Image, Image, Image]);
    assert_eq!(l.report.b.images, 2);
    assert_eq!(l.timeline.segments[0].file, l.timeline.segments[2].file);
}

#[test]
fn flash_and_beep_stay_together() {
    let beep = "aevalsrc='if(gte(t,6),0.5*sin(2*PI*600*t),0)':s=48000";
    let l = lesson("sync", 12, Some(beep), |t| slide(if t < 6.0 { 0 } else { 9 }));
    near(l.sound_starts(), 6.0, 0.06);
    near(l.timeline.segments[1].start, l.sound_starts(), 0.2);
    // The same check on the finished plain video: the picture changes at the same time.
    let mut a = FrameReader::video(&l.dir.join("out/A.mp4"), SIZE).unwrap();
    let mut changed = None;
    let mut n = 0;
    while let Some(p) = a.next_frame().unwrap() {
        if changed.is_none() && p[75 * SIZE.w..85 * SIZE.w].iter().any(|v| *v < 90) {
            changed = Some(n as f64 / 5.0);
        }
        n += 1;
    }
    assert_eq!(changed, Some(l.timeline.segments[1].start));
}

#[test]
fn sound_that_starts_late_stays_late() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("late");
    std::fs::create_dir_all(&dir).unwrap();
    let (silent, source) = (dir.join("silent.mp4"), dir.join("source.mp4"));
    write_video(&silent, 8, None, |t| slide(if t < 3.0 { 2 } else { 7 }));
    let (from, to) = (silent.to_str().unwrap(), source.to_str().unwrap());
    media::run([
        "-i", from, "-itsoffset", "3", "-f", "lavfi", "-t", "5", "-i", TONE, "-c:v", "copy",
        "-c:a", "aac", to,
    ])
    .unwrap();
    let report = compare(&source, &dir.join("out"), &Options::default()).unwrap();
    let timeline = Timeline::load(&dir.join("out/B/timeline.json")).unwrap();
    let l = Lesson { dir, report, timeline };
    l.check_basics(8.0);
    near(l.sound_starts(), 3.0, 0.06);
    near(l.timeline.segments[1].start, 3.0, 0.2);
}

#[test]
fn lesson_without_sound_works() {
    let l = lesson("silent", 6, None, |_| slide(4));
    assert_eq!(l.timeline.voice, None);
    assert_eq!(l.report.b.voice_bytes, 0);
}
