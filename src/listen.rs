//! What a student needs to follow a lesson without the video: the sound alone, and the sound with a still
//! picture of every slide.
//!
//! The slides are a video whose picture only changes when the slide does. That takes about a fifth of the
//! bytes of separate WebP images, because a slide with one more line is stored as that line, and the player
//! keeps pictures, sound and captions together by itself.
//!
//! The sound is copied out of the finished videos, so it costs no quality and almost no time, and it also
//! works for lessons whose original is gone.

use crate::keyframes::changed_blocks;
use crate::library::rename;
use crate::media::{self, Encoder, Ffmpeg, Pipes, Size, SourceInfo};
use crate::produce::{VideoFile, SVT};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Only for phones that play AV1. In H.264 the slides are three quarters of the whole video, which is too
/// little to be worth the space.
pub const SLIDES: &str = "slides-small.mp4";
/// Named like the videos: first for newer phones, then for every phone.
pub const SOUND: [&str; 2] = ["sound-small.mp4", "sound.mp4"];

const SLIDE_HEIGHT: usize = 480;
/// Pictures are compared at this size. At half of it, a handwritten number can go unnoticed.
const WIDTH: usize = 320;
const HEIGHT: usize = 176;
/// One picture for each second: the one that is visible then. By default ffmpeg takes one from up to half a
/// second later.
const SECONDS: &str = "fps=1:start_time=0:round=up";
/// A picture is repeated after this many seconds. Each time costs almost nothing, and players then never
/// wait long for the next one.
const REPEAT: usize = 10;
/// Longest way to a full picture in seconds, as in the videos.
const JUMP: usize = 120;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listen {
    pub slides: Option<VideoFile>,
    /// Smallest first. The last one plays on every phone.
    pub sound: Vec<VideoFile>,
}

impl Listen {
    pub fn files(&self) -> impl Iterator<Item = &VideoFile> {
        self.slides.iter().chain(&self.sound)
    }
}

/// Chooses the seconds whose pictures become slides, from grey pictures of `WIDTH` x `HEIGHT`, one for each
/// second. A slide is shown from its own second until the next one, so it is never early, which could give
/// away an answer. Something new waits one second for the rest of its slide, but never longer.
fn pick(seconds: &[Vec<u8>]) -> Vec<usize> {
    let differs = |a: usize, b: usize| changed_blocks(&seconds[a], &seconds[b], WIDTH).contains(&true);
    let mut picks: Vec<usize> = Vec::new();
    let mut waited = false;
    for t in 0..seconds.len() {
        let new = picks.last().is_none_or(|p| differs(*p, t));
        let take = new && (waited || t == 0 || t + 1 == seconds.len() || !differs(t, t + 1));
        if take {
            picks.push(t);
        }
        waited = new && !take;
    }
    picks
}

fn grey_seconds(video: &Path) -> Result<Vec<Vec<u8>>> {
    let filter = format!("{SECONDS},scale={WIDTH}:{HEIGHT}:flags=area,format=gray");
    let args = ["-i", &video.to_string_lossy(), "-map", "0:V:0", "-vf", &filter, "-f", "rawvideo", "-"].map(String::from);
    let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: false, read: true })?;
    let mut seconds = Vec::new();
    let mut now = vec![0; WIDTH * HEIGHT];
    while ffmpeg.read_frame(&mut now)? {
        seconds.push(now.clone());
    }
    ffmpeg.finish()?;
    Ok(seconds)
}

/// The slides that become full pictures: the last one before the way to the previous one gets too long.
fn full_pictures(picks: &[usize], seconds: usize) -> Vec<usize> {
    let mut keys = vec![0];
    let ends = picks.iter().skip(1).copied().chain([seconds]);
    for (&now, next) in picks.iter().zip(ends) {
        let last = keys[keys.len() - 1];
        if now > last && next - last > JUMP {
            keys.push(now);
        }
    }
    keys
}

/// Sends each slide to an ffmpeg with `args`, once for every second in which it is shown.
fn write_slides(
    video: &Path,
    info: &SourceInfo,
    size: Size,
    picks: &[usize],
    seconds: usize,
    matrix: Option<&str>,
    args: Vec<String>,
) -> Result<()> {
    let filter = format!("{SECONDS},{}", media::to_working_format(info, size, matrix));
    let read = ["-i", &video.to_string_lossy(), "-map", "0:V:0", "-vf", &filter, "-f", "rawvideo", "-"].map(String::from);
    let mut reader = Ffmpeg::spawn(read, Pipes { write: false, read: true })?;
    let encoder = Encoder::spawn(args);
    let mut frame = vec![0; size.frame_len()];
    let mut second = 0;
    for (i, &pick) in picks.iter().enumerate() {
        while second <= pick && reader.read_frame(&mut frame)? {
            second += 1;
        }
        for _ in pick..picks.get(i + 1).copied().unwrap_or(seconds) {
            encoder.write(frame.clone());
        }
    }
    while reader.read_frame(&mut frame)? {}
    reader.finish()?;
    encoder.finish()
}

/// Makes the files for listening in `out`, where the finished `videos` already are. `pictures` is the best
/// available version of the video. Returns nothing for a lesson without sound.
pub fn make(pictures: &Path, out: &Path, videos: &[VideoFile], matrix: Option<&str>) -> Result<Option<Listen>> {
    if !media::probe(&out.join(&videos[0].name))?.has_audio {
        return Ok(None);
    }
    let info = media::probe(pictures)?;
    let seconds = grey_seconds(pictures)?;
    let picks = pick(&seconds);
    let size = media::working_size(&info, SLIDE_HEIGHT);
    let keys: Vec<String> = full_pictures(&picks, seconds.len()).iter().map(usize::to_string).collect();
    let keys = keys.join(",");

    // Websites and packs can share the old files on disk, so those are replaced and never written to.
    let part = out.join("listen.part");
    let _ = fs::remove_dir_all(&part);
    fs::create_dir(&part)?;
    let mut args = media::raw_input(size, 1.0);
    for video in videos {
        args.extend(["-i".into(), out.join(&video.name).to_string_lossy().into()]);
    }
    let filter = format!("{},mpdecimate=max={}:hi=1:lo=1:frac=0", media::TAG, REPEAT - 1);
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| s.to_string()));
    let (mut slides, mut sound) = (None, Vec::new());
    for (i, video) in videos.iter().enumerate() {
        let small = video.mime.contains("av01");
        let (from, voice) = ((i + 1).to_string(), format!("{}:a:0", i + 1));
        // The names and licence inside the video are copied as well.
        let finish = ["-map", &voice, "-c:a", "copy", "-map_metadata", &from, "-movflags", "+faststart"];
        if small {
            add(&["-map", "0:v", "-vf", &filter]);
            add(&["-c:v", "libsvtav1", "-preset", "1", "-crf", "57", SVT[0], &format!("{}:pred-struct=1", SVT[1])]);
            add(&["-force_key_frames", &keys, "-g", "9999", "-fps_mode", "passthrough"]);
            add(&finish);
            add(&["-chunk_duration", "6000000", &part.join(SLIDES).to_string_lossy()]);
            slides = Some(VideoFile { name: SLIDES.to_owned(), ..video.clone() });
        }
        let name = SOUND[usize::from(!small)];
        add(&finish);
        add(&["-chunk_duration", "60000000", &part.join(name).to_string_lossy()]);
        let codec = if video.mime.contains("opus") { "opus" } else { "mp4a.40.2" };
        sound.push(VideoFile { name: name.to_owned(), mime: format!("audio/mp4; codecs=\"{codec}\""), bytes: 0 });
    }
    write_slides(pictures, &info, size, &picks, seconds.len(), matrix, args)?;
    for file in slides.iter_mut().chain(&mut sound) {
        file.bytes = fs::metadata(part.join(&file.name))?.len();
    }
    for file in slides.iter().chain(&sound) {
        rename(&part.join(&file.name), &out.join(&file.name))?;
    }
    fs::remove_dir(&part)?;
    Ok(Some(Listen { slides, sound }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white slide with `lines` dark lines of text and a teacher in the top right corner.
    fn slide(lines: usize, moves: bool) -> Vec<u8> {
        let mut p = vec![250; WIDTH * HEIGHT];
        for y in 0..lines * 8 {
            p[(y + 32) * WIDTH..][..160].fill(if y % 8 < 5 { 90 } else { 250 });
        }
        for y in 0..32 {
            p[y * WIDTH + 256..][..64].fill(if moves { 60 } else { 120 });
        }
        p
    }

    #[test]
    fn slides_are_never_early_and_at_most_two_seconds_late() {
        // Lines appear between two pictures: at 10, 11 and 12 seconds, and one more at 30.
        let lines = |t| [10, 11, 12, 30].iter().filter(|x| t >= **x).count();
        let still: Vec<_> = (0..50).map(|t| slide(lines(t), false)).collect();
        assert_eq!(pick(&still), [0, 11, 12, 30]);
        // The same while the teacher moves all the time.
        let moving: Vec<_> = (0..50).map(|t| slide(lines(t), t % 2 == 0)).collect();
        let picks = pick(&moving);
        for t in 1..50 {
            let shown = picks.iter().rev().find(|p| **p <= t).unwrap();
            assert!(lines(*shown) >= lines(t - 1), "{t}: {picks:?}");
        }
    }

    #[test]
    fn a_small_handwritten_number_is_noticed() {
        let before = slide(3, false);
        let mut after = before.clone();
        for y in 100..106 {
            after[y * WIDTH + 200..][..2].fill(20);
        }
        assert_eq!(pick(&[before.clone(), before, after.clone(), after]), [0, 2]);
    }

    #[test]
    fn very_short_lessons_get_a_picture_too() {
        assert!(pick(&[]).is_empty());
        assert_eq!(pick(&[slide(1, false)]), [0]);
    }

    #[test]
    fn jumping_never_needs_a_long_way_back() {
        assert_eq!(full_pictures(&[0, 50, 100, 130, 240], 300), [0, 100, 130, 240]);
    }
}
