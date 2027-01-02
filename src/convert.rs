//! Turns one lesson into three variants that share the same voice:
//!
//! A: one plain low-frame-rate video.
//! B: voice, images, short clips and a timeline.
//! C: one plain video like A, but still parts are perfectly frozen before encoding.

use crate::detect::{differs, Detector, Kind, Part, Rules, Sensitivity};
use crate::media::{
    self, raw_input, working_size, Encoder, Ffmpeg, Frame, FrameReader, Pipes, Size, SourceInfo, TAG,
};
use crate::quality::{ssim, summary};
use crate::report::{self, Report};
use crate::timeline::{Segment, Show, Timeline};
use anyhow::{bail, Context, Result};
use clap::ValueEnum;
use rayon::prelude::*;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Level {
    /// Ignores more noise, may miss small writing.
    Low,
    Normal,
    /// Notices smaller changes, may react to noise.
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum VoiceCodec {
    /// Plays practically everywhere.
    Aac,
    /// Better sound per byte, but unreliable on old phones.
    Opus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ImageFormat {
    /// Android 4 and newer, iOS 14 and newer.
    Webp,
    /// Works everywhere, but larger.
    Jpeg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Webp => "webp",
            Self::Jpeg => "jpg",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum AfterClip {
    /// Keep the last picture of the clip on screen. Costs nothing.
    Hold,
    /// Save a separate image.
    Image,
}

#[derive(Clone, Debug, clap::Args)]
pub struct Options {
    /// Pictures per second in videos and clips
    #[arg(long, default_value_t = 5.0)]
    pub fps: f64,
    /// Picture height in pixels. Smaller sources are not enlarged
    #[arg(long, default_value_t = 720)]
    pub height: usize,
    /// H.264 quality: lower is better and larger. Below about 32, noise in filmed lessons takes
    /// most of the space
    #[arg(long, default_value_t = 32.0)]
    pub crf: f64,
    /// x264 speed preset
    #[arg(long, default_value = "slow")]
    pub preset: String,
    /// H.264 profile: baseline, main or high
    #[arg(long, default_value = "main")]
    pub profile: String,
    /// Longest time between two points a player can jump to, in seconds
    #[arg(long, default_value_t = 50.0)]
    pub keyframe_every: f64,
    /// How easily something counts as a change
    #[arg(long, value_enum, default_value_t = Level::Normal)]
    pub sensitivity: Level,
    /// Seconds without change before a picture counts as still
    #[arg(long, default_value_t = 2.0)]
    pub settle: f64,
    /// Movement shorter than this many seconds becomes a plain cut
    #[arg(long, default_value_t = 1.0)]
    pub min_clip: f64,
    /// What B shows after a clip ends
    #[arg(long, value_enum, default_value_t = AfterClip::Hold)]
    pub after_clip: AfterClip,
    /// Image format for B
    #[arg(long, value_enum, default_value_t = ImageFormat::Webp)]
    pub image_format: ImageFormat,
    /// Images aim for the quality (SSIM) of A, but never higher than this. Above it no difference
    /// is visible
    #[arg(long, default_value_t = 0.998)]
    pub image_goal: f64,
    #[arg(long, value_enum, default_value_t = VoiceCodec::Aac)]
    pub voice_codec: VoiceCodec,
    /// Voice bitrate in kbit/s
    #[arg(long, default_value_t = 24)]
    pub voice_kbps: u32,
    /// Voice sample rate in Hz
    #[arg(long, default_value_t = 24000)]
    pub voice_rate: u32,
    /// Clean original to judge quality against, for generated test videos
    #[arg(long)]
    pub reference: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        #[derive(clap::Parser)]
        struct Defaults {
            #[command(flatten)]
            options: Options,
        }
        <Defaults as clap::Parser>::parse_from(["onebar"]).options
    }
}

impl Options {
    fn check(&self) -> Result<()> {
        if !(self.fps > 0.0 && self.fps <= 60.0) {
            bail!("--fps must be above 0 and at most 60");
        }
        if self.height < 64 {
            bail!("--height must be at least 64");
        }
        if !(0.0..=51.0).contains(&self.crf) {
            bail!("--crf must be between 0 and 51");
        }
        for (name, v) in [
            ("--settle", self.settle),
            ("--min-clip", self.min_clip),
            ("--keyframe-every", self.keyframe_every),
        ] {
            if !(v.is_finite() && v >= 0.0) {
                bail!("{name} must be a positive number of seconds");
            }
        }
        Ok(())
    }

    fn rules(&self) -> Rules {
        Rules {
            sensitivity: self.thresholds(),
            settle: ((self.settle * self.fps).round() as usize).max(1),
            max_cut: (self.min_clip * self.fps).round() as usize,
        }
    }

    fn thresholds(&self) -> Sensitivity {
        match self.sensitivity {
            Level::Low => Sensitivity::LOW,
            Level::Normal => Sensitivity::NORMAL,
            Level::High => Sensitivity::HIGH,
        }
    }

    /// The same for A, for C and for every clip in B.
    fn x264(&self) -> Vec<String> {
        let keyint = ((self.keyframe_every * self.fps).round() as usize).max(1);
        [
            "-c:v", "libx264", "-preset", &self.preset, "-profile:v", &self.profile,
            "-crf", &self.crf.to_string(), "-g", &keyint.to_string(), "-pix_fmt", "yuv420p",
            // x264 writes its settings as text into every file; that is waste in short clips.
            "-bsf:v", "filter_units=remove_types=6",
            "-map_metadata", "-1", "-movflags", "+faststart",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }
}

/// Frames of the still picture added to a clip that stays on screen, so that it can sharpen.
const HOLD_EXTRA: usize = 3;

/// The average of all frames of a still part. This removes camera and compression noise, which
/// would cost bytes in every variant that stores the picture.
struct Average {
    sum: Vec<u32>,
    frames: u32,
}

impl Average {
    fn new(size: Size) -> Self {
        Self { sum: vec![0; size.frame_len()], frames: 0 }
    }

    fn add(&mut self, frame: &Frame) {
        self.sum.iter_mut().zip(frame).for_each(|(s, p)| *s += *p as u32);
        self.frames += 1;
    }

    fn picture(&self) -> Frame {
        let half = self.frames / 2;
        self.sum.iter().map(|s| ((s + half) / self.frames) as u8).collect()
    }
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Source -> lossless file in the working size, frame rate and colours. Every frame is also passed
/// to `see`.
fn normalise(
    source: &Path,
    info: &SourceInfo,
    size: Size,
    fps: f64,
    out: &Path,
    mut see: impl FnMut(&Frame),
) -> Result<()> {
    let graph = format!(
        "[0:V:0]fps={fps}:start_time=0,{},split[file][raw]",
        media::to_working_format(info, size, None)
    );
    let mut args = strings(&["-i", &text(source), "-filter_complex", &graph, "-map", "[file]"]);
    args.extend(strings(&["-c:v", "libx264", "-qp", "0", "-preset", "ultrafast", &text(out)]));
    args.extend(strings(&["-map", "[raw]", "-f", "rawvideo", "-"]));
    let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: false, read: true })?;
    let mut frame = vec![0; size.frame_len()];
    while ffmpeg.read_frame(&mut frame)? {
        see(&frame);
    }
    ffmpeg.finish()
}

fn encode_voice(source: &Path, out: &Path, o: &Options) -> Result<()> {
    let codec = match o.voice_codec {
        VoiceCodec::Aac => "aac",
        VoiceCodec::Opus => "libopus",
    };
    media::run(strings(&[
        "-i", &text(source), "-map", "0:a:0", "-vn",
        // Fills silence if the sound starts late, so that times count from the start of the video.
        "-af", "aresample=async=1:first_pts=0",
        "-ac", "1", "-ar", &o.voice_rate.to_string(),
        "-c:a", codec, "-b:a", &format!("{}k", o.voice_kbps),
        "-map_metadata", "-1", "-movflags", "+faststart", &text(out),
    ]))
}

/// ffmpeg arguments that take pictures from `input`, add the voice and write one normal MP4.
fn full_video(input: Vec<String>, voice: Option<&Path>, o: &Options, out: &Path) -> Vec<String> {
    let mut args = input;
    if let Some(v) = voice {
        args.extend(strings(&["-i", &text(v), "-map", "0:v", "-map", "1:a", "-c:a", "copy"]));
    }
    args.extend(strings(&["-vf", TAG]));
    args.extend(o.x264());
    // Pictures and sound alternate every 2 seconds instead of every picture. This makes the index
    // of the file smaller.
    args.extend(strings(&["-chunk_duration", "2000000"]));
    args.push(text(out));
    args
}

/// A still picture waiting to be saved, stored raw in the work folder.
struct Picture {
    part: Part,
    raw: PathBuf,
    /// Average brightness of each 16x16 area, to rule out most earlier pictures quickly.
    thumb: Vec<u8>,
}

fn thumbnail(frame: &Frame, size: Size) -> Vec<u8> {
    let mut out = Vec::new();
    for y in (0..size.h).step_by(16) {
        for x in (0..size.w).step_by(16) {
            let (w, h) = (16.min(size.w - x), 16.min(size.h - y));
            let sum: usize = (y..y + h)
                .flat_map(|r| &frame[r * size.w + x..r * size.w + x + w])
                .map(|p| *p as usize)
                .sum();
            out.push((sum / (w * h)) as u8);
        }
    }
    out
}

/// Files of one variant B while it is being made.
struct Pieces {
    pictures: Vec<Picture>,
    /// What to show, with `pictures` indexes instead of names for images.
    plan: Vec<(Show, usize, usize, usize)>,
}

fn clip_name(n: usize) -> String {
    format!("clip{:03}.mp4", n + 1)
}

/// Where the results of one lesson go.
struct Places {
    b: PathBuf,
    c: PathBuf,
    work: PathBuf,
}

/// Reads the lesson once and makes the clips of B, collects the pictures of B, and encodes C.
fn split(
    lossless: &Path,
    size: Size,
    parts: &[Part],
    voice: Option<&Path>,
    o: &Options,
    to: &Places,
) -> Result<Pieces> {
    let mut reader = FrameReader::video(lossless, size)?;
    let c_args = full_video(raw_input(size, o.fps), voice, o, &to.c);
    let c = Encoder::spawn(c_args);
    let mut pieces = Pieces { pictures: Vec::new(), plan: Vec::new() };
    let mut clips = 0;
    // The clip being written.
    let mut open_clip: Option<Encoder> = None;
    // Clips that have all their pictures but are still being encoded.
    let mut busy: VecDeque<Encoder> = VecDeque::new();

    for (n, part) in parts.iter().enumerate() {
        if part.kind == Kind::Moving {
            let mut args = raw_input(size, o.fps);
            args.extend(strings(&["-vf", TAG]));
            args.extend(o.x264());
            args.push(text(&to.b.join(clip_name(clips))));
            let clip = Encoder::spawn(args);
            for _ in part.start..part.end {
                let frame = reader.next_frame()?.context("the working file ended early")?;
                c.write(frame.clone());
                clip.write(frame);
            }
            open_clip = Some(clip);
            let hold = o.after_clip == AfterClip::Hold;
            let extra = match parts.get(n + 1) {
                Some(still) if hold => HOLD_EXTRA.min(still.len()),
                _ => 0,
            };
            pieces.plan.push((Show::Clip, part.start, part.end + extra, clips));
            clips += 1;
            if extra > 0 {
                continue; // The still part that follows finishes this clip.
            }
        } else {
            let mut average = Average::new(size);
            for i in part.start..part.end {
                let frame = reader.next_frame()?.context("the working file ended early")?;
                if i >= part.settled() {
                    average.add(&frame);
                }
            }
            let picture = average.picture();
            for _ in part.start..part.end {
                c.write(picture.clone());
            }
            if let Some(clip) = &open_clip {
                let extra = HOLD_EXTRA.min(part.len());
                for _ in 0..extra {
                    clip.write(picture.clone());
                }
                if part.len() > extra {
                    pieces.plan.push((Show::Hold, part.start + extra, part.end, clips - 1));
                }
            } else {
                let n = keep_picture(&mut pieces.pictures, picture, *part, size, o, &to.work)?;
                pieces.plan.push((Show::Image, part.start, part.end, n));
            }
        }
        if let Some(clip) = open_clip.take() {
            busy.push_back(clip);
            if busy.len() > 3 {
                busy.pop_front().expect("not empty").finish()?;
            }
        }
    }
    reader.finish()?;
    busy.into_iter().try_for_each(Encoder::finish)?;
    c.finish()?;
    Ok(pieces)
}

/// Stores a picture, or finds an earlier one that looks the same.
fn keep_picture(
    pictures: &mut Vec<Picture>,
    frame: Frame,
    part: Part,
    size: Size,
    o: &Options,
    work: &Path,
) -> Result<usize> {
    let thumb = thumbnail(&frame, size);
    for (n, p) in pictures.iter().enumerate() {
        if p.thumb.iter().zip(&thumb).all(|(a, b)| a.abs_diff(*b) <= 8)
            && !differs(&fs::read(&p.raw)?, &frame, size, &o.thresholds())
        {
            return Ok(n);
        }
    }
    let raw = work.join(format!("picture{}.yuv", part.start));
    fs::write(&raw, &frame)?;
    pictures.push(Picture { part, raw, thumb });
    Ok(pictures.len() - 1)
}

/// One image to save, at the lowest quality that still reaches `target`.
struct ImageJob {
    raw: PathBuf,
    format: ImageFormat,
    target: f64,
    out: PathBuf,
}

impl ImageFormat {
    /// The highest quality step. Step 1 is the worst.
    fn steps(self) -> u32 {
        match self {
            Self::Webp => 100,
            Self::Jpeg => 30,
        }
    }

    fn encoder(self, step: u32) -> Vec<String> {
        match self {
            Self::Webp => strings(&[
                "-vf", "scale=in_color_matrix=bt709:in_range=tv,format=bgra",
                "-c:v", "libwebp", "-compression_level", "6", "-quality", &step.to_string(),
            ]),
            Self::Jpeg => strings(&[
                "-vf",
                "scale=in_color_matrix=bt709:in_range=tv,format=rgb24,\
                 scale=out_color_matrix=bt601:out_range=pc,format=yuvj420p",
                "-c:v", "mjpeg", "-huffman", "optimal", "-q:v", &(32 - step).to_string(),
            ]),
        }
    }
}

/// Saves all images. Every job tries about ten qualities at once and then the steps in between, so
/// ffmpeg starts only a few times, however many images there are.
fn save_images(jobs: &[ImageJob], size: Size, work: &Path) -> Result<()> {
    jobs.par_chunks(6).enumerate().try_for_each(|(chunk, jobs)| {
        let coarse: Vec<Vec<u32>> = jobs
            .iter()
            .map(|j| {
                let top = j.format.steps();
                let gap = top.isqrt();
                (1..=top / gap).map(|k| k * gap).collect()
            })
            .collect();
        let first = try_qualities(jobs, &coarse, size, work, chunk)?;
        let fine: Vec<Vec<u32>> = jobs
            .iter()
            .zip(&first)
            .map(|(j, best)| {
                let gap = j.format.steps().isqrt();
                (best.saturating_sub(gap) + 1..=*best).collect()
            })
            .collect();
        try_qualities(jobs, &fine, size, work, chunk)?;
        Ok(())
    })
}

/// Encodes every job at every given quality, keeps the lowest that is good enough (or the highest
/// if none is) as the job's file, and returns the chosen steps.
fn try_qualities(
    jobs: &[ImageJob],
    steps: &[Vec<u32>],
    size: Size,
    work: &Path,
    chunk: usize,
) -> Result<Vec<u32>> {
    let mut args = Vec::new();
    for j in jobs {
        args.extend(strings(&["-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", &size.arg()]));
        args.extend(strings(&["-i", &text(&j.raw)]));
    }
    let mut tries = Vec::new();
    for (n, (j, steps)) in jobs.iter().zip(steps).enumerate() {
        for step in steps {
            let file = work.join(format!("{chunk}-{n}-{step}.{}", j.format.extension()));
            args.extend(strings(&["-map", &format!("{n}:v")]));
            args.extend(j.format.encoder(*step));
            args.extend(strings(&["-frames:v", "1", "-update", "1", &text(&file)]));
            tries.push(file);
        }
    }
    media::run(args)?;
    let mut decoded = FrameReader::images(&tries, size)?;
    let mut files = tries.iter();
    let mut chosen = Vec::new();
    for (j, steps) in jobs.iter().zip(steps) {
        let original = fs::read(&j.raw)?;
        let mut best: Option<u32> = None;
        for step in steps {
            let picture = decoded.next_frame()?.context("an image could not be read back")?;
            let file = files.next().expect("one file per try");
            if best.is_none() && (ssim(&picture, &original, size) >= j.target || Some(step) == steps.last())
            {
                fs::copy(file, &j.out)?;
                best = Some(*step);
            }
        }
        chosen.push(best.expect("there is at least one step"));
    }
    decoded.finish()?;
    Ok(chosen)
}

/// Compares pictures, in order, with the working file and with the clean original if there is one.
struct Judge {
    size: Size,
    references: Vec<FrameReader>,
    scores: Vec<Vec<f64>>,
}

impl Judge {
    fn new(references: &[PathBuf], size: Size) -> Result<Self> {
        Ok(Self {
            size,
            references: references
                .iter()
                .map(|r| FrameReader::video(r, size))
                .collect::<Result<_>>()?,
            scores: vec![Vec::new(); references.len()],
        })
    }

    fn see(&mut self, picture: &Frame) -> Result<()> {
        for (r, s) in self.references.iter_mut().zip(&mut self.scores) {
            if let Some(original) = r.next_frame()? {
                s.push(ssim(picture, &original, self.size));
            }
        }
        Ok(())
    }

    fn video(path: &Path, references: &[PathBuf], size: Size) -> Result<Vec<Vec<f64>>> {
        let mut judge = Self::new(references, size)?;
        let mut reader = FrameReader::video(path, size)?;
        while let Some(picture) = reader.next_frame()? {
            judge.see(&picture)?;
        }
        reader.finish()?;
        Ok(judge.scores)
    }
}

fn join<T>(handle: thread::ScopedJoinHandle<'_, Result<T>>) -> Result<T> {
    handle.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
}

/// Empties a folder made by an earlier run. Refuses to touch anything else.
pub(crate) fn fresh_folder(dir: &Path, marker: &str) -> Result<()> {
    if dir.exists() {
        let ours = dir.join(marker).exists() || fs::read_dir(dir)?.next().is_none();
        if !ours {
            bail!("{} exists and was not made by this tool", dir.display());
        }
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    // Written first, so that the folder is recognised even if this run fails halfway.
    Ok(fs::write(dir.join(marker), "")?)
}

fn folder_bytes(dir: &Path, prefix: &str) -> Result<u64> {
    let mut sum = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(prefix) {
            sum += entry.metadata()?.len();
        }
    }
    Ok(sum)
}

/// Makes A, B and C in `out`, measures them and writes the report.
pub fn compare(source: &Path, out: &Path, o: &Options) -> Result<Report> {
    o.check()?;
    let info = media::probe(source)?;
    let size = working_size(&info, o.height);
    let dir_b = out.join("B");
    let work = out.join("work");
    fresh_folder(&dir_b, "timeline.json")?;
    fresh_folder(&work, "lossless.mkv")?;
    let lossless = work.join("lossless.mkv");
    let voice_name = match o.voice_codec {
        VoiceCodec::Aac => "voice.m4a",
        VoiceCodec::Opus => "voice.ogg",
    };
    let voice_path = dir_b.join(voice_name);
    let voice = info.has_audio.then_some(voice_path.as_path());
    let (out_a, out_c) = (out.join("A.mp4"), out.join("C.mp4"));

    // 1. Normalise and detect; voice at the same time.
    let begin = Instant::now();
    let mut detector = Detector::new(size, o.rules());
    thread::scope(|s| {
        let v = voice.map(|v| s.spawn(move || encode_voice(source, v, o)));
        normalise(source, &info, size, o.fps, &lossless, |f| detector.push(f))?;
        v.map_or(Ok(()), join)
    })?;
    let parts = detector.finish();
    let frames = parts.last().map_or(0, |p| p.end);
    if frames == 0 {
        bail!("{} has no pictures", source.display());
    }
    let prepare_s = begin.elapsed().as_secs_f64();

    // 2. Encode A, and C together with the clips of B.
    let stage = Instant::now();
    let places = Places { b: dir_b.clone(), c: out_c.clone(), work: work.clone() };
    let pieces = thread::scope(|s| {
        let a = s.spawn(|| {
            let started = Instant::now();
            media::run(full_video(strings(&["-i", &text(&lossless)]), voice, o, &out_a))?;
            Ok(started.elapsed().as_secs_f64())
        });
        let pieces = split(&lossless, size, &parts, voice, o, &places)?;
        join(a).map(|a_s| (pieces, a_s))
    })?;
    let (pieces, encode_a_s) = pieces;
    let encode_s = stage.elapsed().as_secs_f64();

    // 3. Images for B, each at least as good as A on the same frames.
    let mut references = vec![lossless.clone()];
    if let Some(clean) = &o.reference {
        let path = work.join("reference.mkv");
        normalise(clean, &media::probe(clean)?, size, o.fps, &path, |_| ())?;
        references.push(path);
    }
    let stage = Instant::now();
    let scores_a = Judge::video(&out_a, &references, size)?;
    let judge_a_s = stage.elapsed().as_secs_f64();
    let stage = Instant::now();
    let other = match o.image_format {
        ImageFormat::Webp => ImageFormat::Jpeg,
        ImageFormat::Jpeg => ImageFormat::Webp,
    };
    let image_name = |n: usize| format!("img{:03}.{}", n + 1, o.image_format.extension());
    let mut jobs = Vec::new();
    for (n, p) in pieces.pictures.iter().enumerate() {
        // The same loss as A has on the same frames, but no better than anyone can see.
        let (average, _) = summary(&scores_a[0][p.part.settled()..p.part.end.min(scores_a[0].len())]);
        let target = average.min(o.image_goal);
        let spare = work.join(format!("spare{n}.{}", other.extension()));
        for (format, out) in [(o.image_format, dir_b.join(image_name(n))), (other, spare)] {
            jobs.push(ImageJob { raw: p.raw.clone(), format, target, out });
        }
    }
    save_images(&jobs, size, &work)?;
    let other_images = folder_bytes(&work, "spare")?;
    let images_s = stage.elapsed().as_secs_f64();

    // 4. Timeline.
    let video_end = frames as f64 / o.fps;
    let length = voice.map(media::duration).transpose()?.unwrap_or(0.0).max(video_end);
    let mut segments: Vec<Segment> = pieces
        .plan
        .iter()
        .map(|&(show, start, end, n)| Segment {
            show,
            start: start as f64 / o.fps,
            end: end as f64 / o.fps,
            file: if show == Show::Image { image_name(n) } else { clip_name(n) },
        })
        .collect();
    let last = segments.last_mut().expect("there is at least one part");
    if last.show == Show::Clip && length > last.end {
        let file = last.file.clone();
        let start = last.end;
        segments.push(Segment { show: Show::Hold, start, end: length, file });
    } else {
        last.end = length;
    }
    Timeline {
        version: 1,
        duration: length,
        fps: o.fps,
        width: size.w,
        height: size.h,
        voice: voice.map(|_| voice_name.to_owned()),
        segments,
    }
    .save(&dir_b.join("timeline.json"))?;

    // 5. Play B back from its own files, make the preview and measure B and C.
    let stage = Instant::now();
    let timeline = Timeline::load(&dir_b.join("timeline.json"))?;
    let (scores_b, scores_c) = thread::scope(|s| {
        let c = s.spawn(|| Judge::video(&out_c, &references, size));
        let mut judge = Judge::new(&references, size)?;
        let mut args = raw_input(size, o.fps);
        if let Some(v) = voice {
            args.extend(strings(&["-i", &text(v), "-map", "0:v", "-map", "1:a", "-c:a", "copy"]));
        }
        args.extend(strings(&["-vf", TAG, "-c:v", "libx264", "-preset", "veryfast", "-crf", "14"]));
        args.extend(strings(&["-pix_fmt", "yuv420p", "-g", "25", "-movflags", "+faststart"]));
        args.push(text(&out.join("preview_B.mp4")));
        let preview = Encoder::spawn(args);
        timeline.play(&dir_b, frames, |picture| {
            preview.write(picture.clone());
            judge.see(picture)
        })?;
        preview.finish()?;
        Ok::<_, anyhow::Error>((judge.scores, join(c)?))
    })?;
    let check_s = judge_a_s + stage.elapsed().as_secs_f64();

    let (video_a, voice_bytes) = media::stream_bytes(&out_a)?;
    let (video_c, _) = media::stream_bytes(&out_c)?;
    let still: usize = parts.iter().filter(|p| p.kind == Kind::Still).map(Part::len).sum();
    let report = Report {
        source: source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        duration_s: length,
        size: size.arg(),
        fps: o.fps,
        crf: o.crf,
        still_share: still as f64 / frames as f64,
        original_bytes: info.bytes,
        a: report::Video::new(&out_a, video_a, voice_bytes, &scores_a)?,
        b: report::Mix {
            total_bytes: folder_bytes(&dir_b, "")?,
            voice_bytes: folder_bytes(&dir_b, "voice")?,
            image_bytes: folder_bytes(&dir_b, "img")?,
            clip_bytes: folder_bytes(&dir_b, "clip")?,
            timeline_bytes: folder_bytes(&dir_b, "timeline")?,
            images: pieces.pictures.len(),
            clips: pieces.plan.iter().filter(|p| p.0 == Show::Clip).count(),
            image_format: o.image_format.extension().to_owned(),
            other_format: other.extension().to_owned(),
            other_format_bytes: other_images,
            quality: report::Quality::all(&scores_b),
        },
        c: report::Video::new(&out_c, video_c, voice_bytes, &scores_c)?,
        time: report::Time { prepare_s, encode_a_s, encode_s, images_s, check_s },
    };
    fs::write(out.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    fs::write(out.join("report.txt"), report.to_string())?;
    report::contact_sheet(&timeline, &report, out)?;
    fs::remove_dir_all(&work)?;
    Ok(report)
}
