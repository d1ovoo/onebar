# onebar

[![CI](https://github.com/d1ovoo/onebar/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/d1ovoo/onebar/actions/workflows/ci.yml)
[![Website](https://github.com/d1ovoo/onebar/actions/workflows/pages.yml/badge.svg?branch=main)](https://d1ovoo.github.io/onebar/)
[![Code licence: MIT](https://img.shields.io/badge/code%20licence-MIT-14286e)](LICENSE)

**School lessons that work on one bar of signal.**

Lesson videos are often too big for students whose internet is slow or paid for by the megabyte. onebar makes the
videos much smaller and puts them on a very light website, where students can also save them and watch
without internet. It is free, open source and not for profit.

**In the [six-lesson benchmark](PLAN.md#what-students-download), 32 minutes of openly licensed lessons shrank from
217.8 MB to 8.56 MB with `small.mp4` (about 25 times smaller).** The fallback `lesson.mp4` files totalled 20.39 MB.
On this set, ten minutes needed about 2.6 MB in the smaller format or 6.3 MB in the fallback format.

[Website and demo](https://d1ovoo.github.io/onebar/) · [Measurements and decisions](PLAN.md) ·
[Contributing](CONTRIBUTING.md) · [Who owns what](CONTENT-LICENSING.md)

## Partner with us / add your content

Do you run a learning site or app, a school website or an education channel? Your lessons can reach students who
cannot load them today. It costs nothing, and every lesson page names you, your licence and your original.

**[Tell us about your lessons](https://github.com/d1ovoo/onebar/issues/new?template=partner.yml)**

onebar is an independent project. It is not run or endorsed by Oak National Academy or any other maker of lessons.

## Needs

- [Rust](https://rustup.rs) 1.89 or newer
- [FFmpeg](https://ffmpeg.org) with `ffmpeg` and `ffprobe` on PATH, including libx264, libsvtav1, libopus and
  libwebp (Windows: `winget install Gyan.FFmpeg`, macOS:
  `brew install ffmpeg-full` and put `$(brew --prefix ffmpeg-full)/bin` first on PATH)

### Ubuntu 22.04 (x86-64)

Ubuntu 22.04's `apt install ffmpeg` does not support `-svtav1-params`. Use the same FFmpeg build as CI instead:

```sh
sudo apt update
sudo apt install -y build-essential ca-certificates curl xz-utils
archive=$(mktemp)
curl -fL https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz -o "$archive"
mkdir -p "$HOME/.local/onebar-ffmpeg"
tar -xJf "$archive" -C "$HOME/.local/onebar-ffmpeg" --strip-components=1
rm "$archive"
export PATH="$HOME/.local/onebar-ffmpeg/bin:$PATH"
```

Keep that `PATH` setting in any shell where you run onebar.

### Build

Build with `cargo build --release`. The program is then `target/release/onebar`.

### Commands at a glance

| Command | What it does |
|---|---|
| `onebar oak <ks> <subject>` | Fetch and convert open-licensed lessons and quizzes from Oak National Academy |
| `onebar folder <path>` | Convert a local folder of lesson videos (`source.<ext>` + `source.json`) |
| `onebar listen` | Add voice-only and slides+voice tracks to lessons converted earlier |
| `onebar site` | Build the static, offline-capable student website in `site/` |
| `onebar pack` | Export chosen lessons as a self-contained folder + ZIP for SD cards, USB sticks, or Kiwix |
| `onebar compare <video>` | Benchmark format A/B/C compression and quality on one video |

## Lessons from Oak National Academy

1. Request a key at <https://open-api.thenational.academy/> and put it in the environment variable
   `OAK_API_KEY`. Never write it into a file of this project.
2. See what there is: `onebar oak ks3 maths --dry-run`
3. Try a few: `onebar oak ks3 maths --limit 3`, or pick them with `--only <lesson-slug>`
4. Convert the rest: `onebar oak ks3 maths`

Results go to `lessons/oak/<lesson>/`. Runs can be stopped at any time; the same command continues. Failed
lessons are in `failures.jsonl` and lessons with an unsuitable licence in `refused.jsonl`.

Oak's lesson data is kept in `lessons/.cache/oak/` for a week; `--refresh` fetches it sooner. Every run asks
Oak again which lessons may be shared. If a converted lesson no longer may, there is a warning and a line in
`refused.jsonl`. Nothing is deleted: remove its folder and build the website again.

### Quizzes

Lessons from Oak get their starter and exit quiz, with small copies of the pictures. Lessons converted earlier
get theirs in the next run, without their video being fetched again. Pictures are kept as WebP, and as
JPEG for browsers without WebP (iOS 13 and older). Questions that cannot be asked on a phone
are listed in `quiz-skipped.jsonl`.

The website loads a quiz only when a student opens it, or saves the lesson. Questions come back for review
after 1 to 35 days. Results and names of learners stay in the browser.

## Other lessons

Give each lesson a folder with the video as `source.<ext>` and a `source.json`, then run
`onebar folder <path>`:

```json
{"title": "Plant cells", "subject": "Science", "years": ["7"], "unit": "Cells", "author": "A. Person",
 "licence": "CC BY 4.0", "licence_url": "https://creativecommons.org/licenses/by/4.0/",
 "source_url": "https://example.org/plant-cells"}
```

Licences that forbid changed copies (ND) or are unclear are refused.

If there is a transcript with times, add it as `captions.vtt`. It becomes the captions and the page for reading.

## Size, quality and time

Every lesson becomes `small.mp4` (AV1 and Opus) and `lesson.mp4` (H.264 and AAC, plays everywhere). Converting takes about 40
seconds per minute of lesson on a computer with 6 cores.

- `--av1-preset 3` is much faster, but the pictures of `small.mp4` get 12% larger.
- `--av1-crf` and `--crf` set the quality; a higher number gives smaller files. `--voice` sets the sound of `small.mp4`.
- Slides are compressed more than films as long as they still look right. `--fixed-crf` turns that off.

How the settings were found: [PLAN.md](PLAN.md), section 8, and [bench/README.md](bench/README.md).

## Studying with less data

Every lesson with sound also gets `sound-small.mp4` and `sound.mp4` (the voice alone) and, for phones that play AV1,
`slides-small.mp4` (the voice with a still picture of each slide, never early and at most 2 s late). The lesson page offers
them next to the video, each with its size, and a page with the transcript that loads no media. `onebar listen` adds these
files to lessons that were converted before.

## Website

`onebar site` makes the folder `site/` from everything in `lessons/`. Open `site/index.html` to look at
it. For students, copy the folder to any web host with `https` that supports partial downloads (range
requests). Saving lessons inside the browser works only there or on `localhost`. The host should compress
`.html`, `.css`, `.js` and `.vtt` files, and must not compress `.mp4` files.

Saved lessons update themselves when the student is online: the page, captions and quiz, but never the video
without asking. To withdraw a lesson, build the website without it, so that its page answers 404 or 410. Students
keep their saved copy, with a note.

## Packs: lessons without internet

`onebar pack` puts chosen lessons and their pages into `packs/<name>/` and `packs/<name>.zip`:

```
onebar pack --subject maths --year 7
onebar pack --unit "Plotting coordinates"
onebar pack --only <lesson-id> --only <lesson-id> --name for-tuesday
```

A pack has the files that play on every phone. `--video small` takes the much smaller AV1 files, which only
newer phones play, and `--video both` takes both. The page to read is always there.

`--listen` adds the voice alone (`-voice`) and, with `small` or `both`, the voice with slides (`-slides`). They are left
out otherwise, because the video is on the card already: the voice alone makes a pack about 56% larger.

To give a pack to students:

1. Computer: extract the ZIP and open `index.html`, also straight from an SD card or USB stick.
2. Phone: copy the folder to an SD card, a USB stick with a phone plug, or over a cable. In the file manager, open
   `videos` and tap a lesson. Android does not let a browser open the pages from there; the page then says so.
3. Phone to phone: select the files in `videos` and send them with Quick Share or Bluetooth.

For the pages and search on Android, or for a whole class over the Wi-Fi of a Raspberry Pi, make a file for
[Kiwix](https://kiwix.org):

```
pip install libzim==3.13.1
onebar pack --unit "Plotting coordinates" --video both
python3 export/zim.py packs/plotting-coordinates plotting-coordinates.zim --title "Plotting coordinates" \
    --creator "Oak National Academy" --licence "Open Government Licence v3.0"
```

The `.zim` has what the pack has, so add `--listen` to `onebar pack` if it should have the voices and slides too.

Keep `--video both` here: Kiwix for Linux computers cannot play `lesson.mp4` (H.264), and older phones cannot play `small.mp4`.

A pack does not update itself. If a lesson is withdrawn, make the pack again and ask for the old one to be deleted.

## Comparing formats

`onebar compare lesson.mp4` writes to `out/lesson/` what Phase 1 compared: `A.mp4` (plain video), `B/`
(voice, images, clips), `C.mp4` (still parts frozen), `review.html` and `report.txt`.

## Test

```
cargo test
```

The tests make their own small videos and use a fake Oak server, so they need no key and no internet.
`cargo run --release --example gen_samples -- samples 120` makes larger sample lessons.

## Licence

The code is under the [MIT licence](LICENSE). Lessons and videos keep the licences of their makers.
