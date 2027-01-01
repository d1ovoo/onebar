//! ssimu2 WIDTH HEIGHT VIDEO VIDEO_FILTER REFERENCE REFERENCE_FILTER
//! Prints one SSIMULACRA2 score per picture (100 = identical, 70 = high quality, 50 = medium).
use fast_ssim2::{compute_ssimulacra2, PixelFormat, PixelView};
use std::io::Read;
use std::process::{Child, Command, Stdio};

fn open(path: &str, filter: &str) -> Child {
    Command::new("ffmpeg")
        .args(["-v", "error", "-i", path, "-vf", filter, "-fps_mode", "passthrough"])
        .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .stdout(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .expect("ffmpeg")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (w, h): (u32, u32) = (a[0].parse()?, a[1].parse()?);
    let len = (w * h * 3) as usize;
    let (mut one, mut two) = (open(&a[2], &a[3]), open(&a[4], &a[5]));
    let (mut o1, mut o2) = (one.stdout.take().unwrap(), two.stdout.take().unwrap());
    let (mut b1, mut b2) = (vec![0u8; len], vec![0u8; len]);
    loop {
        let (r1, r2) = (o1.read_exact(&mut b1), o2.read_exact(&mut b2));
        if r1.is_err() && r2.is_err() {
            return Ok(());
        }
        r1?;
        r2?;
        let view = |b| PixelView::new(b, w, h, w as usize * 3, PixelFormat::RGB8_SRGB);
        println!("{}", compute_ssimulacra2(&view(&b2)?, &view(&b1)?)?);
    }
}
