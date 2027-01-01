# onebar

School lessons that work on one bar of signal.

Turns lesson videos into much smaller versions for places with slow or expensive internet, and makes a very
light website from them. See [PLAN.md](PLAN.md) for measurements, decisions and open questions.

## Needs

- [Rust](https://rustup.rs) 1.89 or newer
- [FFmpeg](https://ffmpeg.org) with `ffmpeg` and `ffprobe` on PATH, including libx264, libsvtav1, libopus and
  libwebp (Windows: `winget install Gyan.FFmpeg`, Ubuntu: `sudo apt install ffmpeg`, macOS:
  `brew install ffmpeg`)

Build with `cargo build --release`. The program is then `target/release/onebar`.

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
get theirs in the next run, without their video being fetched again. Questions that cannot be asked on a phone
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

## Size, quality and time

Every lesson becomes `small.mp4` (AV1 and Opus) and `lesson.mp4` (H.264 and AAC, plays everywhere). Converting takes about 40
seconds per minute of lesson on a computer with 6 cores.

- `--av1-preset 3` is much faster, but the pictures of `small.mp4` get 12% larger.
- `--av1-crf` and `--crf` set the quality; a higher number gives smaller files. `--voice` sets the sound of `small.mp4`.
- Slides are compressed more than films as long as they still look right. `--fixed-crf` turns that off.

How the settings were found: [PLAN.md](PLAN.md), section 8, and [bench/README.md](bench/README.md).

## Website

`onebar site` makes the folder `site/` from everything in `lessons/`. Open `site/index.html` to look at
it. For students, copy the folder to any web host with `https` that supports partial downloads (range
requests). Saving lessons inside the browser works only there or on `localhost`.

Saved lessons update themselves when the student is online: the page, captions and quiz, but never the video
without asking. To withdraw a lesson, build the website without it, so that its page answers 404 or 410. Students
keep their saved copy, with a note.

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
