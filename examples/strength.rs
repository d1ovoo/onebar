//! Shows which settings for H.264 and AV1 the converter would choose: cargo run --example strength FOLDER...
use onebar::media;
use onebar::strength::{self, Trial};
use std::path::Path;

fn main() -> anyhow::Result<()> {
    for file in std::env::args().skip(1) {
        let path = Path::new(&file);
        let info = media::probe(path)?;
        let size = media::working_size(&info, 720);
        let pictures = format!("fps=5:start_time=0,{}", media::to_working_format(&info, size, None));
        let began = std::time::Instant::now();
        let h264 = Trial { encoder: &["-c:v", "libx264", "-preset", "medium", "-profile:v", "main", "-x264-params", "chroma-qp-offset=-3:aq-strength=0.8:psy-rd=0.3,0"], normal: 32, strongest: 33 };
        let av1 = Trial { encoder: &["-c:v", "libsvtav1", "-preset", "8", "-svtav1-params", "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2"], normal: 57, strongest: 62 };
        let crf = strength::search(path, &std::env::temp_dir(), &pictures, size, (info.duration * 5.0) as usize, &[h264, av1])?;
        println!("{file}: {crf:?} ({:.0} s for {:.0} s of video)", began.elapsed().as_secs_f64(), info.duration);
    }
    Ok(())
}
