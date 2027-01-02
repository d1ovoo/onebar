//! Checks the files students download, on short generated videos.

use onebar::media::{self, FrameReader, Size};
use onebar::produce::{produce, Settings, SMALL, STANDARD};
use onebar::source::Lesson;
use onebar::strength;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn lesson(subject: &str) -> Lesson {
    Lesson {
        id: "x".into(),
        source: "test".into(),
        title: "Fractions & \"parts\" = 1".into(),
        subject: subject.into(),
        years: vec![],
        unit: String::new(),
        source_url: "https://example.org/lesson".into(),
        licence: "CC BY 4.0".into(),
        licence_url: "https://example.org/licence".into(),
        attribution: "Made by someone".into(),
        third_party: vec![],
        guidance: vec![],
    }
}

/// The usual settings with much less effort for the AV1 file, which makes it larger but not different in kind.
fn quick() -> Settings {
    Settings { av1_preset: 8, ..Settings::default() }
}

/// `seconds` of a moving test picture with a tone.
fn source(file: &Path, seconds: u32, more: &[&str]) {
    let (picture, tone) = (format!("testsrc2=s=960x540:r=25:d={seconds}"), format!("sine=d={seconds}"));
    let mut args = vec!["-f", "lavfi", "-i", &picture, "-f", "lavfi", "-i", &tone];
    args.extend(["-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "ultrafast"]);
    args.extend(more);
    args.push(file.to_str().unwrap());
    media::run(args).unwrap();
}

fn ask(file: &Path, entries: &str) -> String {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-of", "compact=p=0", "-show_entries", entries])
        .arg(file)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn both_files_hold_the_whole_lesson_in_the_promised_formats() {
    let dir = folder("produce-both");
    source(&dir.join("in.mp4"), 6, &[]);
    let s = Settings::default();
    let (files, seconds) = produce(&dir.join("in.mp4"), &dir, &lesson("Maths"), &s, None).unwrap();
    assert_eq!(files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), [SMALL, STANDARD]);
    assert!((seconds - 6.0).abs() < 0.3, "{seconds}");
    for (name, video, sound) in [(SMALL, "av1", "opus"), (STANDARD, "h264", "aac")] {
        let streams = ask(&dir.join(name), "stream=codec_name,profile,channels,r_frame_rate,height,pix_fmt");
        for part in [video, sound, "channels=1", "r_frame_rate=5/1", "height=540", "yuv420p"] {
            assert!(streams.contains(part), "{name}: no {part} in {streams}");
        }
        let tags = ask(&dir.join(name), "format_tags=title,copyright,comment");
        assert!(tags.contains("Fractions & ") && tags.contains("Made by someone"), "{tags}");
        // Every picture can be decoded, and the last one is not the first one.
        let mut reader = FrameReader::video(&dir.join(name), Size { w: 960, h: 540 }).unwrap();
        let mut pictures = Vec::new();
        while let Some(p) = reader.next_frame().unwrap() {
            pictures.push(p);
        }
        assert_eq!(pictures.len(), 30, "{name}");
        assert_ne!(pictures[0], pictures[29]);
    }
    let head = fs::read(dir.join(STANDARD)).unwrap();
    let find = |w: &[u8]| head.windows(4).position(|x| x == w).unwrap();
    assert!(find(b"moov") < find(b"mdat"), "playback could not start before the end of the download");
}

#[test]
fn music_gets_more_pictures_and_better_sound() {
    let dir = folder("produce-music");
    source(&dir.join("in.mp4"), 4, &[]);
    produce(&dir.join("in.mp4"), &dir, &lesson("Music"), &quick(), None).unwrap();
    let streams = ask(&dir.join(STANDARD), "stream=r_frame_rate,sample_rate");
    assert!(streams.contains("10/1") && streams.contains("44100"), "{streams}");
}

#[test]
fn players_can_jump_to_the_moment_the_slide_changes() {
    let dir = folder("produce-slides");
    // One slide for 7.4 seconds, then another one.
    let slide = |name: &str, seconds: &str| {
        let picture = format!("{name}=s=640x360:r=25:d={seconds}");
        let file = dir.join(format!("{name}.mkv"));
        media::run(["-f", "lavfi", "-i", &picture, "-vf", "trim=end_frame=1,loop=-1:1,setpts=N/25/TB", "-t", seconds,
            "-pix_fmt", "yuv420p", "-c:v", "ffv1", file.to_str().unwrap()]).unwrap();
        file.to_str().unwrap().to_owned()
    };
    let (one, two) = (slide("testsrc2", "7.4"), slide("smptehdbars", "12.6"));
    let whole = dir.join("in.mkv");
    media::run(["-i", &one, "-i", &two, "-filter_complex", "[0:v][1:v]concat=n=2", "-c:v", "ffv1", whole.to_str().unwrap()]).unwrap();
    let s = Settings { keyframe_every: 15.0, ..quick() };
    let (files, _) = produce(&whole, &dir, &lesson("Maths"), &s, None).unwrap();
    for f in files {
        let packets = ask(&dir.join(&f.name), "packet=pts_time,flags");
        let keys: Vec<&str> = packets.lines().filter(|l| l.contains("flags=K")).collect();
        assert_eq!(keys.len(), 2, "{}: {keys:?}", f.name);
        assert!(keys[1].contains("pts_time=7.4"), "{}: {keys:?}", f.name);
    }
}

#[test]
fn only_lessons_that_still_look_right_are_compressed_more() {
    let dir = folder("produce-strength");
    let size = Size { w: 640, h: 360 };
    let av1 = ["-c:v", "libsvtav1", "-preset", "8"];
    let mut found = Vec::new();
    // A slide that stays still, and the same slide behind heavy noise that is different in every picture.
    for (name, filter) in [("slide", "null"), ("noise", "noise=alls=60:allf=t")] {
        let file = dir.join(format!("{name}.mkv"));
        media::run(["-f", "lavfi", "-i", "smptehdbars=s=640x360:r=5:d=6", "-vf", filter, "-pix_fmt", "yuv420p", "-c:v", "ffv1",
            file.to_str().unwrap()]).unwrap();
        let trial = strength::Trial { encoder: &av1, normal: 50, strongest: 63 };
        found.push(strength::search(&file, &dir, "format=yuv420p", size, 30, &[trial]).unwrap()[0]);
    }
    assert!(found[0] > 55 && found[1] == 50, "{found:?}");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2, "the trial files are still there");
}

#[test]
fn a_lesson_without_sound_works() {
    let dir = folder("produce-silent");
    source(&dir.join("in.mp4"), 3, &["-an"]);
    let (files, _) = produce(&dir.join("in.mp4"), &dir, &lesson("Art"), &quick(), None).unwrap();
    assert!(files.iter().all(|f| !f.mime.contains(',')), "{files:?}");
}

#[test]
fn a_late_start_is_fine_but_a_cut_off_download_is_not() {
    let dir = folder("produce-length");
    // Like a part taken from a longer video: its first picture is at 40 seconds.
    source(&dir.join("late.mkv"), 4, &["-output_ts_offset", "40"]);
    let s = quick();
    let (_, seconds) = produce(&dir.join("late.mkv"), &dir, &lesson("Maths"), &s, None).unwrap();
    assert!((seconds - 4.0).abs() < 0.3, "{seconds}");

    source(&dir.join("whole.mp4"), 20, &["-movflags", "+faststart"]);
    let whole = fs::read(dir.join("whole.mp4")).unwrap();
    fs::write(dir.join("half.mp4"), &whole[..whole.len() / 2]).unwrap();
    assert!(produce(&dir.join("half.mp4"), &dir, &lesson("Maths"), &s, None).is_err());
}
