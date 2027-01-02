//! Turns one lesson into the files students download. Both are ordinary MP4 videos:
//!
//! * `small.mp4`: AV1 and Opus. About a third of the picture data, but only for newer phones.
//! * `lesson.mp4`: H.264 and AAC, which practically every phone can play.
//!
//! The settings come from measurements on real lessons; see PLAN.md.

use crate::strength::{self, Trial};
use crate::{keyframes, media};
use crate::source::Lesson;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const STANDARD: &str = "lesson.mp4";
pub const SMALL: &str = "small.mp4";

/// * `scm`: treat every lesson as a screen recording. SVT-AV1 does not notice that slides are one, and filmed
///   lessons do not get worse.
/// * `variance-boost`: more bytes where contrast is low. Without it, faint lines such as graph paper disappear.
/// * `fast-decode`: a third less work for a phone, so jumps in the video are shorter, for 2% larger pictures.
pub(crate) const SVT: [&str; 2] =
    ["-svtav1-params", "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2:fast-decode=2"];

/// * `chroma-qp-offset`: better colour. Strong compression makes coloured letters patchy otherwise.
/// * `aq-strength`, `psy-rd`: weaker tricks to make films look sharper. Quite without them faint lines disappear.
pub(crate) const X264: [&str; 2] = ["-x264-params", "chroma-qp-offset=-3:aq-strength=0.8:psy-rd=0.3,0"];

/// One video file as the website needs to know it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoFile {
    pub name: String,
    /// Tells a browser whether it can play the file without downloading it.
    pub mime: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, clap::Args)]
pub struct Settings {
    /// Pictures per second [default: 5, or 10 for subjects about movement]
    #[arg(long)]
    pub fps: Option<f64>,
    /// Use the better sound meant for music in every lesson
    #[arg(long)]
    pub music: bool,
    /// Largest picture height in pixels. Smaller sources are not enlarged
    #[arg(long, default_value_t = 720)]
    pub height: usize,
    /// Quality of the H.264 file: lower is better and larger. Lessons that still look right with stronger
    /// compression, such as slides, get it
    #[arg(long, default_value_t = 32)]
    pub crf: u32,
    /// Quality of the AV1 file: lower is better and larger. Raised in the same way
    #[arg(long, default_value_t = 57)]
    pub av1_crf: u32,
    /// Use the same --crf and --av1-crf for every lesson
    #[arg(long)]
    pub fixed_crf: bool,
    /// Effort for the AV1 file, from 0 (smallest file) to 13 (fastest)
    #[arg(long, default_value_t = 1)]
    pub av1_preset: u32,
    /// Sound of the AV1 file in thousands of bits per second, for lessons without music
    #[arg(long, default_value_t = 12)]
    pub voice: u32,
    /// Longest time between two points a player can jump to, in seconds. They are placed where the
    /// picture changes anyway
    #[arg(long, default_value_t = 120.0)]
    pub keyframe_every: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { fps: None, music: false, height: 720, crf: 32, av1_crf: 57, fixed_crf: false, av1_preset: 1, voice: 12, keyframe_every: 120.0 }
    }
}

/// What a lesson needs beyond a voice and a few pictures per second.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Needs {
    fps: f64,
    music: bool,
}

impl Settings {
    fn needs(&self, subject: &str) -> Needs {
        let subject = subject.to_lowercase();
        let is = |names: &[&str]| names.iter().any(|n| subject.contains(n));
        let music = is(&["music"]);
        // Playing an instrument is also something to watch closely.
        let movement = music || is(&["physical education", "dance", "drama"]);
        Needs {
            fps: self.fps.unwrap_or(if movement { 10.0 } else { 5.0 }),
            music: self.music || music,
        }
    }

    fn check(&self) -> Result<()> {
        if self.fps.is_some_and(|f| !(f > 0.0 && f <= 60.0)) {
            bail!("--fps must be above 0 and at most 60");
        }
        if self.height < 64 || self.crf > 51 || self.av1_crf > 63 {
            bail!("--height must be at least 64, --crf at most 51 and --av1-crf at most 63");
        }
        if self.av1_preset > 13 || !(6..=128).contains(&self.voice) {
            bail!("--av1-preset must be at most 13 and --voice from 6 to 128");
        }
        if !(self.keyframe_every > 0.0 && self.keyframe_every <= 600.0) {
            bail!("--keyframe-every must be above 0 and at most 600");
        }
        Ok(())
    }
}

/// Writes the videos into the existing folder `out` and returns them, smallest first, with the
/// length of the lesson in seconds.
pub fn produce(
    source: &Path,
    out: &Path,
    lesson: &Lesson,
    settings: &Settings,
    matrix: Option<&str>,
) -> Result<(Vec<VideoFile>, f64)> {
    settings.check()?;
    let info = media::probe(source)?;
    let needs = settings.needs(&lesson.subject);
    let furthest = ((settings.keyframe_every * needs.fps).round() as usize).max(1);
    let changes = keyframes::scan(source, needs.fps)?;
    let keys = keyframes::plan(&changes, furthest);
    let keys: Vec<String> = keys.iter().map(|k| format!("{:.3}", *k as f64 / needs.fps)).collect();
    let keys = ["-force_key_frames", &keys.join(","), "-g", &furthest.to_string()].map(String::from);
    let keys = keys.each_ref().map(String::as_str);
    let (standard, small) = (out.join(STANDARD), out.join(SMALL));

    let size = media::working_size(&info, settings.height);
    let pictures = format!("fps={}:start_time=0,{}", needs.fps, media::to_working_format(&info, size, matrix));
    // The fast versions of both encoders look at most as good as the slow ones used for the lesson.
    // Beyond 33 and 62 faint lines become weaker than they were, which the score does not notice.
    let crfs = if settings.fixed_crf {
        vec![settings.crf, settings.av1_crf]
    } else {
        let h264 = ["-c:v", "libx264", "-preset", "medium", "-profile:v", "main", X264[0], X264[1]];
        let h264 = Trial { encoder: &h264, normal: settings.crf, strongest: settings.crf.max(33) };
        let av1 = ["-c:v", "libsvtav1", "-preset", "8", SVT[0], SVT[1]];
        let av1 = Trial { encoder: &av1, normal: settings.av1_crf, strongest: settings.av1_crf.max(62) };
        strength::search(source, out, &pictures, size, changes.len(), &[h264, av1])?
    };

    // The source is read only once for both files.
    let mut graph = format!("[0:V:0]{pictures},split[v1][v2]");
    if info.has_audio {
        // Fills silence if the sound starts late, so that voice and pictures stay together.
        graph += ";[0:a:0]aresample=async=1:first_pts=0,asplit[a1][a2]";
    }
    let mut args: Vec<String> = Vec::new();
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| s.to_string()));
    add(&["-i", &source.to_string_lossy(), "-filter_complex", &graph]);
    let finish = [
        // Who made it and under which licence stays inside the file when it is passed on.
        "-map_metadata".to_owned(), "-1".to_owned(),
        "-metadata".to_owned(), format!("title={}", lesson.title),
        "-metadata".to_owned(), format!("copyright={}", lesson.attribution),
        "-metadata".to_owned(), format!("comment={} {}", lesson.source_url, lesson.licence_url),
        // Playback can start before the whole file has arrived.
        "-movflags".to_owned(), "+faststart".to_owned(),
        // Alternate pictures and sound every 6 seconds. That is a whole number of sound packets, so all
        // parts are equally long and the index can describe them in one line.
        "-chunk_duration".to_owned(), "6000000".to_owned(),
    ];
    let finish: Vec<&str> = finish.iter().map(String::as_str).collect();

    // High profile would save 3% more, but Android promises only Baseline and Main, and this file is for the
    // phones that cannot play the other one.
    add(&["-map", "[v1]", "-c:v", "libx264", "-preset", "veryslow", "-profile:v", "main"]);
    // More than 5 earlier pictures to copy from would need more than level 3.1, which old phones may lack.
    add(&["-refs", "5", "-crf", &crfs[0].to_string()]);
    add(&X264);
    add(&keys);
    if info.has_audio {
        let (rate, bits) = if needs.music { ("44100", "64k") } else { ("24000", "20k") };
        add(&["-map", "[a1]", "-ac", "1", "-c:a", "aac", "-ar", rate, "-b:a", bits]);
        if !needs.music {
            // At this rate, tones above 7 kHz would take bytes that the voice needs more.
            add(&["-cutoff", "7000"]);
        }
    }
    add(&finish);
    add(&[&standard.to_string_lossy()]);

    add(&["-map", "[v2]", "-c:v", "libsvtav1", "-preset", &settings.av1_preset.to_string()]);
    add(&["-crf", &crfs[1].to_string()]);
    add(&SVT);
    add(&keys);
    if info.has_audio {
        let voice = format!("{}k", settings.voice);
        let (kind, bits) = if needs.music { ("audio", "48k") } else { ("voip", voice.as_str()) };
        add(&["-map", "[a2]", "-ac", "1", "-c:a", "libopus", "-application", kind, "-b:a", bits]);
        add(&["-ar", "48000", "-frame_duration", "60"]);
    }
    add(&finish);
    add(&[&small.to_string_lossy()]);
    media::run(args)?;

    // A damaged source can end early without an error.
    let mut seconds = 0.0;
    for file in [&standard, &small] {
        seconds = media::duration(file)?;
        if (seconds - info.duration).abs() > (info.duration * 0.01).max(2.0) {
            bail!("only {seconds:.0} of {:.0} seconds could be converted", info.duration);
        }
    }
    let describe = |name: &str, path: &Path, video: &str, sound: &str| -> Result<VideoFile> {
        let codecs = if info.has_audio { format!("{video}, {sound}") } else { video.to_owned() };
        Ok(VideoFile {
            name: name.to_owned(),
            mime: format!("video/mp4; codecs=\"{codecs}\""),
            bytes: fs::metadata(path)?.len(),
        })
    };
    let mut files = vec![
        describe(SMALL, &small, "av01.0.05M.08", "opus")?,
        describe(STANDARD, &standard, "avc1.4D401F", "mp4a.40.2")?,
    ];
    if files[0].bytes >= files[1].bytes {
        fs::remove_file(&small)?;
        files.remove(0);
    }
    Ok((files, seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subjects_with_movement_or_music_get_more() {
        let s = Settings::default();
        assert_eq!(s.needs("Maths"), Needs { fps: 5.0, music: false });
        assert_eq!(s.needs("Physical Education"), Needs { fps: 10.0, music: false });
        assert_eq!(s.needs("Music"), Needs { fps: 10.0, music: true });
        let own = Settings { fps: Some(3.0), music: true, ..s };
        assert_eq!(own.needs("Dance"), Needs { fps: 3.0, music: true });
    }
}
