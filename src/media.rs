//! Everything that talks to ffmpeg and ffprobe.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::ffi::{OsStr, OsString};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::JoinHandle;

/// Size of a yuv420p picture. Both sides are always even.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub w: usize,
    pub h: usize,
}

impl Size {
    pub fn luma_len(self) -> usize {
        self.w * self.h
    }
    pub fn frame_len(self) -> usize {
        self.w * self.h * 3 / 2
    }
    pub fn arg(self) -> String {
        format!("{}x{}", self.w, self.h)
    }
}

/// One raw yuv420p picture.
pub type Frame = Vec<u8>;

#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub bytes: u64,
    pub duration: f64,
    pub width: usize,
    pub height: usize,
    /// Display width divided by stored width (1.0 for square pixels).
    pub pixel_aspect: f64,
    pub color_matrix: Option<String>,
    pub has_audio: bool,
}

fn ffprobe_json(path: &Path, args: &[&str]) -> Result<Value> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-of", "json"])
        .args(args)
        .arg(path)
        .output()
        .context("could not start ffprobe. Is FFmpeg installed and on PATH?")?;
    if !out.status.success() {
        bail!(
            "ffprobe could not read {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// Puts a picture on white, at most `side` pixels wide and high.
fn on_white(side: u32) -> String {
    format!(
        "[0]format=rgba,split[a][b];[a]drawbox=c=white:t=fill:replace=1[w];[w][b]overlay=format=auto,\
         scale='min({side},iw)':'min({side},ih)':force_original_aspect_ratio=decrease:flags=lanczos,format=rgb24"
    )
}

/// Saves the picture once more for browsers without WebP, in the size that `small_picture` gives it.
pub fn jpeg_picture(from: &Path, to: &Path, side: u32) -> Result<()> {
    let filter = on_white(side) + ",scale=out_color_matrix=bt601:out_range=pc,format=yuvj420p";
    let mut args: Vec<&OsStr> = vec!["-i".as_ref(), from.as_ref()];
    // As large as other programs make it at quality 70.
    args.extend(
        ["-filter_complex", &filter, "-frames:v", "1", "-c:v", "mjpeg", "-huffman", "optimal", "-q:v", "6"]
            .map(OsStr::new),
    );
    args.push(to.as_ref());
    run(args)
}

/// Saves a picture as a small WebP on white, at most `side` pixels wide and high. Returns its size.
/// Drawings are often smaller without loss and photos never are, so both are tried.
pub fn small_picture(from: &Path, to: &Path, side: u32) -> Result<(u32, u32)> {
    let filter = on_white(side);
    let other = to.with_extension("lossless.webp");
    for (lossless, quality, file) in [("0", "50", to), ("1", "100", other.as_path())] {
        let mut args: Vec<&OsStr> = vec!["-i".as_ref(), from.as_ref()];
        args.extend(
            [
                "-filter_complex", &filter, "-frames:v", "1", "-c:v", "libwebp", "-lossless", lossless,
                "-quality", quality, "-compression_level", "6",
            ]
            .map(OsStr::new),
        );
        args.push(file.as_ref());
        run(args)?;
    }
    if std::fs::metadata(&other)?.len() < std::fs::metadata(to)?.len() {
        std::fs::rename(&other, to)?;
    } else {
        std::fs::remove_file(&other)?;
    }
    let json = ffprobe_json(to, &["-show_streams"])?;
    let side = |name: &str| json["streams"][0][name].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    Ok((side("width").context("empty picture")?, side("height").context("empty picture")?))
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

pub fn probe(path: &Path) -> Result<SourceInfo> {
    let bytes = std::fs::metadata(path)
        .with_context(|| format!("cannot open {}", path.display()))?
        .len();
    let json = ffprobe_json(path, &["-show_format", "-show_streams"])?;
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
        .ok_or_else(|| anyhow!("{} has no video", path.display()))?;
    let mut width = video["width"].as_u64().unwrap_or(0) as usize;
    let mut height = video["height"].as_u64().unwrap_or(0) as usize;
    if width == 0 || height == 0 {
        bail!("{} has a video stream without a size", path.display());
    }
    let mut pixel_aspect = video["sample_aspect_ratio"]
        .as_str()
        .and_then(|s| s.split_once(':'))
        .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?))
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(1.0);
    // ffmpeg turns phone videos upright by itself, so the size has to follow.
    let rotation = video["side_data_list"]
        .as_array()
        .and_then(|l| l.iter().find_map(|d| number(&d["rotation"])))
        .unwrap_or(0.0);
    if (rotation.abs() - 90.0).abs() < 1.0 || (rotation.abs() - 270.0).abs() < 1.0 {
        std::mem::swap(&mut width, &mut height);
        pixel_aspect = 1.0 / pixel_aspect;
    }
    let format = &json["format"];
    let mut duration = number(&format["duration"])
        .or_else(|| number(&video["duration"]))
        .ok_or_else(|| anyhow!("{} has no known duration", path.display()))?;
    // WebM and MKV give the time of the end, and a part cut from a longer video can start late.
    if format["format_name"].as_str().is_some_and(|f| f.contains("matroska")) {
        duration -= number(&format["start_time"]).unwrap_or(0.0).max(0.0);
    }
    Ok(SourceInfo {
        bytes,
        duration,
        width,
        height,
        pixel_aspect,
        color_matrix: video["color_space"]
            .as_str()
            .filter(|s| *s != "unknown")
            .map(str::to_owned),
        has_audio: streams.iter().any(|s| s["codec_type"] == "audio"),
    })
}

pub fn duration(path: &Path) -> Result<f64> {
    let json = ffprobe_json(path, &["-show_entries", "format=duration"])?;
    number(&json["format"]["duration"])
        .ok_or_else(|| anyhow!("{} has no duration", path.display()))
}

/// Bytes of picture data and sound data in a file. The rest of the file is container overhead.
pub fn stream_bytes(path: &Path) -> Result<(u64, u64)> {
    let json = ffprobe_json(path, &["-show_entries", "packet=codec_type,size"])?;
    let (mut video, mut audio) = (0, 0);
    for p in json["packets"].as_array().into_iter().flatten() {
        let size = number(&p["size"]).unwrap_or(0.0) as u64;
        match p["codec_type"].as_str() {
            Some("video") => video += size,
            Some("audio") => audio += size,
            _ => {}
        }
    }
    Ok((video, audio))
}

/// Marks pictures as BT.709, the colours every player expects from HD video.
pub const TAG: &str = "setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv";

/// The size to convert to: square pixels, not larger than the source.
pub fn working_size(info: &SourceInfo, height: usize) -> Size {
    let h = height.min(info.height) / 2 * 2;
    let w = info.width as f64 * info.pixel_aspect * h as f64 / info.height as f64;
    Size { w: ((w / 2.0).round() as usize * 2).max(16), h }
}

/// ffmpeg filters that turn pictures of the source into the working size and colours.
pub fn to_working_format(info: &SourceInfo, size: Size, matrix: Option<&str>) -> String {
    // Players assume BT.709 for HD and BT.601 for smaller videos when a file does not say.
    let matrix = matrix.unwrap_or(match &info.color_matrix {
        Some(_) => "auto",
        None if info.height >= 720 || info.width >= 1280 => "bt709",
        None => "bt601",
    });
    format!(
        "scale={}:{}:in_color_matrix={matrix}:out_color_matrix=bt709:out_range=tv,setsar=1,\
         format=yuv420p,{TAG}",
        size.w, size.h
    )
}

/// A running ffmpeg. Its error text is collected so that failures can be explained.
pub struct Ffmpeg {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
    errors: JoinHandle<String>,
}

pub struct Pipes {
    pub write: bool,
    pub read: bool,
}

impl Ffmpeg {
    pub fn spawn<I, S>(args: I, pipes: Pipes) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let pipe = |on: bool| if on { Stdio::piped() } else { Stdio::null() };
        let mut child = Command::new("ffmpeg")
            .args(["-hide_banner", "-nostats", "-v", "error", "-y"])
            .args(args)
            .stdin(pipe(pipes.write))
            .stdout(pipe(pipes.read))
            .stderr(Stdio::piped())
            .spawn()
            .context("could not start ffmpeg. Is FFmpeg installed and on PATH?")?;
        let mut stderr = child.stderr.take().expect("stderr is piped");
        let errors = std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stderr.read_to_end(&mut text);
            String::from_utf8_lossy(&text).trim().to_owned()
        });
        Ok(Self {
            stdin: child.stdin.take(),
            stdout: child.stdout.take().map(|o| BufReader::with_capacity(1 << 20, o)),
            child,
            errors,
        })
    }

    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.stdin
            .as_mut()
            .expect("ffmpeg was started without an input pipe")
            .write_all(data)
            .context("ffmpeg stopped reading before all pictures were sent")
    }

    /// Fills `frame`. Returns false at a clean end of the stream.
    pub fn read_frame(&mut self, frame: &mut [u8]) -> Result<bool> {
        let out = self
            .stdout
            .as_mut()
            .expect("ffmpeg was started without an output pipe");
        let mut filled = 0;
        while filled < frame.len() {
            match out.read(&mut frame[filled..])? {
                0 if filled == 0 => return Ok(false),
                0 => bail!("ffmpeg stopped in the middle of a picture"),
                n => filled += n,
            }
        }
        Ok(true)
    }

    pub fn finish(mut self) -> Result<()> {
        drop(self.stdin.take());
        drop(self.stdout.take());
        let status = self.child.wait()?;
        let errors = self.errors.join().unwrap_or_default();
        if !status.success() {
            bail!("ffmpeg failed: {errors}");
        }
        Ok(())
    }
}

/// Runs ffmpeg to the end without any pipes.
pub fn run<I, S>(args: I) -> Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    Ffmpeg::spawn(args, Pipes { write: false, read: false })?.finish()
}

const FROM_RGB: &str = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p";

/// An ffmpeg that receives pictures in the background, so that several can work at the same time.
pub struct Encoder {
    send: SyncSender<Frame>,
    worker: JoinHandle<Result<()>>,
}

impl Encoder {
    pub fn spawn(args: Vec<String>) -> Self {
        // Pictures waiting for a slow encoder. This limits memory, not speed.
        let (send, receive) = sync_channel::<Frame>(48);
        let worker = std::thread::spawn(move || {
            let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: true, read: false })?;
            for frame in receive {
                if ffmpeg.write(&frame).is_err() {
                    break; // finish() knows the reason
                }
            }
            ffmpeg.finish()
        });
        Self { send, worker }
    }

    pub fn write(&self, frame: Frame) {
        // Fails only if the worker stopped early; finish() reports why.
        let _ = self.send.send(frame);
    }

    pub fn finish(self) -> Result<()> {
        drop(self.send);
        self.worker.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
    }
}

/// Reads any picture or video as raw yuv420p frames in the working colour format.
pub struct FrameReader {
    ffmpeg: Ffmpeg,
    size: Size,
}

impl FrameReader {
    /// For files that are already in the working format (our own videos).
    pub fn video(path: &Path, size: Size) -> Result<Self> {
        Self::open(path, size, "format=yuv420p")
    }

    /// For numbered WebP or JPEG files such as `img%03d.webp`, starting at 1. These formats use
    /// BT.601 colours; going through RGB keeps the colours the same as in the clips.
    pub fn numbered_images(pattern: &Path, size: Size) -> Result<Self> {
        Self::open(pattern, size, &format!("format=rgb24,{FROM_RGB}"))
    }

    /// Any image files, one after the other. Starting ffmpeg once for many files matters: a start
    /// can take over a second on Windows.
    pub fn images(paths: &[PathBuf], size: Size) -> Result<Self> {
        let mut args: Vec<OsString> = Vec::new();
        let mut graph = String::new();
        for (i, p) in paths.iter().enumerate() {
            args.extend(["-i".into(), p.into()]);
            graph += &format!("[{i}:v]format=rgb24,setsar=1[i{i}];");
        }
        (0..paths.len()).for_each(|i| graph += &format!("[i{i}]"));
        graph += &format!("concat=n={},{FROM_RGB}[out]", paths.len());
        args.extend(["-filter_complex".into(), graph.into()]);
        args.extend(["-map", "[out]", "-fps_mode", "passthrough", "-f", "rawvideo", "-"].map(Into::into));
        Ok(Self { ffmpeg: Ffmpeg::spawn(args, Pipes { write: false, read: true })?, size })
    }

    fn open(path: &Path, size: Size, filter: &str) -> Result<Self> {
        let args: Vec<&OsStr> = vec![
            "-i".as_ref(),
            path.as_os_str(),
            "-map".as_ref(),
            "0:v:0".as_ref(),
            "-vf".as_ref(),
            filter.as_ref(),
            "-fps_mode".as_ref(),
            "passthrough".as_ref(),
            "-f".as_ref(),
            "rawvideo".as_ref(),
            "-".as_ref(),
        ];
        Ok(Self {
            ffmpeg: Ffmpeg::spawn(args, Pipes { write: false, read: true })?,
            size,
        })
    }

    pub fn next_frame(&mut self) -> Result<Option<Frame>> {
        let mut frame = vec![0; self.size.frame_len()];
        Ok(self.ffmpeg.read_frame(&mut frame)?.then_some(frame))
    }

    pub fn finish(self) -> Result<()> {
        self.ffmpeg.finish()
    }
}

/// ffmpeg input arguments for raw working-format frames on stdin.
pub fn raw_input(size: Size, fps: f64) -> Vec<String> {
    [
        "-f", "rawvideo", "-pix_fmt", "yuv420p", "-color_range", "tv", "-colorspace", "bt709",
        "-s", &size.arg(), "-r", &fps.to_string(), "-i", "-",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_colour_matrix_overrides_labels_and_size_guess() {
        let mut info = SourceInfo {
            bytes: 0,
            duration: 0.0,
            width: 1280,
            height: 720,
            pixel_aspect: 1.0,
            color_matrix: Some("bt709".into()),
            has_audio: false,
        };
        let size = Size { w: 1280, h: 720 };

        assert!(to_working_format(&info, size, Some("bt601")).contains("in_color_matrix=bt601"));
        assert!(to_working_format(&info, size, None).contains("in_color_matrix=auto"));

        info.color_matrix = None;
        assert!(to_working_format(&info, size, None).contains("in_color_matrix=bt709"));
        info.width = 640;
        info.height = 360;
        assert!(to_working_format(&info, Size { w: 640, h: 360 }, None).contains("in_color_matrix=bt601"));
    }
}
