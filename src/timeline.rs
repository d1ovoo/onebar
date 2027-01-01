//! The file that tells a player what to show while the voice plays.

use crate::media::{Frame, FrameReader, Size};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    /// Show the image in `file`.
    Image,
    /// Play the clip in `file` from its beginning.
    Clip,
    /// Keep showing the last picture of the clip in `file`.
    Hold,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    #[serde(rename = "type")]
    pub show: Show,
    /// Seconds from the start of the voice.
    pub start: f64,
    pub end: f64,
    pub file: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timeline {
    pub version: u32,
    pub duration: f64,
    pub fps: f64,
    pub width: usize,
    pub height: usize,
    /// Missing if the lesson has no sound.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    pub segments: Vec<Segment>,
}

impl Timeline {
    pub fn save(&self, path: &Path) -> Result<()> {
        std::fs::write(path, serde_json::to_vec(self)?)
            .with_context(|| format!("cannot write {}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        Ok(serde_json::from_slice(&text)?)
    }

    /// Plays the lesson the way a student's phone would, using only the files in `dir`, and hands
    /// over one picture for each of the first `frames` frame times.
    pub fn play(
        &self,
        dir: &Path,
        frames: usize,
        mut see: impl FnMut(&Frame) -> Result<()>,
    ) -> Result<()> {
        let mut files = Files::new(self, dir);
        let mut at = 0;
        let mut shown: Option<(&str, Rc<Frame>)> = None;
        for (i, s) in self.segments.iter().enumerate() {
            let last = i + 1 == self.segments.len();
            let end = if last { frames } else { ((s.end * self.fps).round() as usize).min(frames) };
            match s.show {
                Show::Image => {
                    let picture = files.image(&s.file)?;
                    for _ in at..end {
                        see(&picture)?;
                    }
                    shown = Some((&s.file, picture));
                }
                Show::Clip => {
                    let mut clip = files.clip()?;
                    for n in at..end {
                        let Some(picture) = clip.next_frame()? else {
                            bail!("{} is {} pictures too short", s.file, end - n);
                        };
                        see(&picture)?;
                        shown = Some((&s.file, Rc::new(picture)));
                    }
                    if clip.next_frame()?.is_some() {
                        bail!("{} is longer than its place in the timeline", s.file);
                    }
                    clip.finish()?;
                }
                Show::Hold => match &shown {
                    Some((file, picture)) if *file == s.file => {
                        for _ in at..end {
                            see(picture)?;
                        }
                    }
                    _ => bail!("the timeline holds {}, which was not playing", s.file),
                },
            }
            at = end;
        }
        Ok(())
    }
}

/// How many clips are opened before they are needed. Starting ffmpeg is slow.
const CLIPS_AHEAD: usize = 4;

/// Reads images and clips of a timeline in the order in which they are shown.
struct Files<'a> {
    timeline: &'a Timeline,
    dir: &'a Path,
    images: Option<FrameReader>,
    /// Images by number, in order of first use, as the converter names them.
    decoded: Vec<Rc<Frame>>,
    waiting: VecDeque<&'a str>,
    clips: VecDeque<FrameReader>,
}

impl<'a> Files<'a> {
    fn new(timeline: &'a Timeline, dir: &'a Path) -> Self {
        let clips = timeline.segments.iter().filter(|s| s.show == Show::Clip);
        Self {
            timeline,
            dir,
            images: None,
            decoded: Vec::new(),
            waiting: clips.map(|s| s.file.as_str()).collect(),
            clips: VecDeque::new(),
        }
    }

    fn size(&self) -> Size {
        Size { w: self.timeline.width, h: self.timeline.height }
    }

    fn image(&mut self, file: &str) -> Result<Rc<Frame>> {
        let (name, extension) = file.split_once('.').context("an image has no file type")?;
        let number: usize = name
            .strip_prefix("img")
            .and_then(|n| n.parse().ok())
            .filter(|n| *n > 0)
            .with_context(|| format!("unexpected image name {file}"))?;
        let size = self.size();
        while self.decoded.len() < number {
            if self.images.is_none() {
                let pattern = self.dir.join(format!("img%03d.{extension}"));
                self.images = Some(FrameReader::numbered_images(&pattern, size)?);
            }
            let next = self.images.as_mut().expect("just opened").next_frame()?;
            self.decoded.push(Rc::new(next.with_context(|| format!("{file} is missing"))?));
        }
        Ok(self.decoded[number - 1].clone())
    }

    fn clip(&mut self) -> Result<FrameReader> {
        while self.clips.len() < CLIPS_AHEAD {
            let Some(file) = self.waiting.pop_front() else { break };
            self.clips.push_back(FrameReader::video(&self.dir.join(file), self.size())?);
        }
        self.clips.pop_front().context("the timeline has no more clips")
    }
}
