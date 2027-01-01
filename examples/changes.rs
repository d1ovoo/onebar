//! Shows how strongly neighbouring samples of a video differ, to choose detection thresholds.
//! Usage: changes <video> <width> <height> [fps]
use onebar::media::{Ffmpeg, Pipes, Size};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let size = Size { w: a[2].parse()?, h: a[3].parse()? };
    let fps = a.get(4).map_or("5", |s| s);
    let filter = format!("fps={fps}:start_time=0,scale={}:{},format=yuv420p", size.w, size.h);
    let args = ["-i", &a[1], "-an", "-vf", &filter, "-f", "rawvideo", "-"];
    let mut ffmpeg = Ffmpeg::spawn(args, Pipes { write: false, read: true })?;
    let (mut now, mut before) = (vec![0u8; size.frame_len()], Vec::<u8>::new());
    let limits = [12u8, 16, 20, 24, 28, 32, 40, 48];
    println!("frame: most pixels over each limit {limits:?} in any 8x8 area (steps of 4)");
    let mut n = 0;
    while ffmpeg.read_frame(&mut now)? {
        if !before.is_empty() {
            let mut most = [0usize; 8];
            for y in (0..=size.h - 8).step_by(4) {
                for x in (0..=size.w - 8).step_by(4) {
                    let mut hits = [0usize; 8];
                    for r in y..y + 8 {
                        for c in x..x + 8 {
                            let d = now[r * size.w + c].abs_diff(before[r * size.w + c]);
                            for (h, l) in hits.iter_mut().zip(limits) {
                                *h += (d > l) as usize;
                            }
                        }
                    }
                    for (m, h) in most.iter_mut().zip(hits) {
                        *m = (*m).max(h);
                    }
                }
            }
            println!("{n:4} {:6.1}s {most:?}", n as f64 / fps.parse::<f64>()?);
        }
        before = now.clone();
        n += 1;
    }
    ffmpeg.finish()
}
