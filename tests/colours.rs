//! Checks which colour standard is chosen, on short generated videos.

use onebar::colours::{detect, Rgb};
use onebar::media;
use std::fs;
use std::path::{Path, PathBuf};

const BRAND: [Rgb; 2] = [[0x03, 0x7B, 0x7D], [0xBE, 0xF2, 0xBD]];

/// A white slide with a band of `colour`, stored in `matrix`. The label is separate, because it can be wrong.
fn slide(name: &str, colour: &str, matrix: &str, label: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("colours");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let picture = "color=white:s=1280x720:r=5:d=8,format=gbrp";
    let filter = format!(
        "drawbox=c={colour}:h=80:t=fill,scale=out_color_matrix={matrix}:out_range=tv,format=yuv420p,\
         setparams=colorspace={label}"
    );
    let args = ["-f", "lavfi", "-i", picture, "-vf", &filter, "-c:v", "libx264", "-preset", "ultrafast"];
    media::run(args.iter().copied().chain([file.to_str().unwrap()])).unwrap();
    file
}

fn chosen(file: &Path) -> (Option<String>, Option<&'static str>) {
    let info = media::probe(file).unwrap();
    let choice = detect(file, &info, &BRAND).unwrap();
    (info.color_matrix, choice.matrix)
}

#[test]
fn known_colours_show_the_standard_even_if_the_label_is_wrong_or_missing() {
    let wrong = |s: &str| Some(s.to_owned());
    for colour in ["0x037B7D", "0xBEF2BD"] {
        assert_eq!(chosen(&slide("a.mp4", colour, "bt709", "unknown")), (None, Some("bt709")));
        assert_eq!(chosen(&slide("a.mp4", colour, "bt709", "smpte170m")), (wrong("smpte170m"), Some("bt709")));
        assert_eq!(chosen(&slide("a.mp4", colour, "bt601", "unknown")), (None, Some("bt601")));
        assert_eq!(chosen(&slide("a.mp4", colour, "bt601", "bt709")), (wrong("bt709"), Some("bt601")));
    }
}

#[test]
fn without_a_known_colour_the_label_counts_and_then_bt601() {
    assert_eq!(chosen(&slide("b.mp4", "0xCC3311", "bt709", "bt709")), (Some("bt709".into()), None));
    assert_eq!(chosen(&slide("b.mp4", "0xCC3311", "bt709", "unknown")), (None, Some("bt601")));
}
