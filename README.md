<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/logo-light.svg">
  <img alt="onebar" src="docs/assets/logo-light.svg" width="280">
</picture>

**School lessons that work on one bar of signal.**

[Website](https://d1ovoo.github.io/onebar/) &middot; [Live demo](https://d1ovoo.github.io/onebar/demo/) &middot; [Get started](#get-started) &middot; [Benchmarks](PLAN.md) &middot; [Contributing](CONTRIBUTING.md)

[![CI](https://github.com/d1ovoo/onebar/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/d1ovoo/onebar/actions/workflows/ci.yml)
[![Website](https://github.com/d1ovoo/onebar/actions/workflows/pages.yml/badge.svg?branch=main)](https://d1ovoo.github.io/onebar/)
[![Code licence: MIT](https://img.shields.io/badge/code%20licence-MIT-14286e)](LICENSE)

<br>

<a href="https://d1ovoo.github.io/onebar/demo/">
  <img src="docs/assets/hero-showcase.png" alt="onebar's six-lesson benchmark: 217.8 MB of video compressed to 8.56 MB for an offline-capable student site" width="100%">
</a>

</div>

---

Lesson videos are often too large for students whose internet is slow or paid for by the megabyte. In the [six-lesson benchmark](PLAN.md#what-students-download), **onebar** made the videos **about 25&times; smaller** with `small.mp4`. It also builds a featherweight static website (under 6 KB gzipped) where students can save lessons and quizzes to watch offline. It is free, open source, and not for profit.

## See it in action

**[Try the live student demo &rarr;](https://d1ovoo.github.io/onebar/demo/)**

<p align="center">
  <a href="https://d1ovoo.github.io/onebar/demo/">
    <img src="docs/assets/demo-walkthrough.png" alt="Live demo screenshots: Subject library, Lesson player with four data modes, and Offline spaced-review quiz" width="100%">
  </a>
</p>

- **Shows the exact size first** &mdash; nothing autoplays or downloads until the student taps it.
- **Four ways to study** &mdash; switch between Video (`small.mp4`), Slides + voice, Voice only, or a zero-media text transcript.
- **Offline by default** &mdash; save lessons inside the browser (resuming cleanly if signal drops), or export self-contained packs for SD cards, USB sticks, Quick Share, Bluetooth, and [Kiwix](https://kiwix.org).
- **Offline quizzes with spaced review** &mdash; starter and exit quizzes load only when opened and bring questions back after 1 to 35 days; all progress stays on the device.

## Compression results

Six real, openly licensed lessons (32 minutes total). The video totals come from the [benchmark in PLAN.md](PLAN.md#what-students-download):

| Format | Total size | Reduction | Plays on |
|---|---:|---:|---|
| Original lesson videos | 217.8 MB | 1&times; | &mdash; |
| `lesson.mp4` (H.264 + AAC) | 20.39 MB | **~11&times;** | Every phone and browser (~6.3 MB per 10 min) |
| `small.mp4` (AV1 + Opus) | **8.56 MB** | **~25&times;** | Modern phones (~2.6 MB per 10 min) |
| Read-only transcript | 0.06 MB | **3,600&times;** | Any browser, zero media loaded |

Every lesson with audio also gets `slides-small.mp4` (voice + crisp slide stills, never early and at most 2 s late) and `sound-small.mp4` / `sound.mp4` (voice alone). See [PLAN.md](PLAN.md#what-students-download) and [bench/README.md](bench/README.md) for every measurement and quality score (SSIMULACRA2 / VMAF NEG).

## Get started

### Requirements

- [Rust](https://rustup.rs) 1.89 or newer
- [FFmpeg](https://ffmpeg.org) (`ffmpeg` and `ffprobe` on `PATH`) with `libx264`, `libsvtav1`, `libopus`, and `libwebp`:
  - **Linux:** use the [CI build](CONTRIBUTING.md#build-and-test); see the Ubuntu 22.04 steps below.
  - **macOS:** `brew install ffmpeg-full` and put `$(brew --prefix ffmpeg-full)/bin` first on `PATH`
  - **Windows:** `winget install Gyan.FFmpeg`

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

### Build and run

```bash
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 1. Fetch and compress lessons from Oak National Academy (needs OAK_API_KEY)
onebar oak ks3 maths --limit 3

# 2. Build the offline-capable static website in site/
onebar site

# 3. Export an offline pack for SD cards, USB sticks, or Kiwix
onebar pack --subject maths --year 7
```

## Commands at a glance

| Command | What it does |
|---|---|
| `onebar oak <ks> <subject>` | Fetch and convert open-licensed lessons and quizzes from Oak National Academy |
| `onebar folder <path>` | Convert a local folder of lesson videos (`source.<ext>` + `source.json`) |
| `onebar listen` | Add voice-only and slides+voice tracks to lessons converted earlier |
| `onebar site` | Build the static, offline-capable student website in `site/` |
| `onebar pack` | Export chosen lessons as a self-contained folder + ZIP for SD cards, USB sticks, or Kiwix |
| `onebar compare <video>` | Benchmark format A/B/C compression and quality on one video |

<details>
<summary><strong>Lessons from Oak National Academy &amp; quizzes</strong></summary>

1. Request a key at <https://open-api.thenational.academy/> and put it in the environment variable `OAK_API_KEY`. Never write it into a file of this project.
2. See what is available: `onebar oak ks3 maths --dry-run`
3. Try a few: `onebar oak ks3 maths --limit 3`, or pick specific lessons with `--only <lesson-slug>`
4. Convert the rest: `onebar oak ks3 maths`

Results go to `lessons/oak/<lesson>/`. Runs can be stopped at any time; the same command resumes. Failed lessons are logged in `failures.jsonl` and lessons with an unsuitable licence in `refused.jsonl`.

Oak metadata is cached in `lessons/.cache/oak/` for a week (`--refresh` fetches sooner). Every run re-checks sharing permissions; withdrawn lessons are flagged in `refused.jsonl` without deleting local files.

Oak lessons also fetch starter and exit quizzes with small WebP + JPEG images (for older browsers like iOS 13). Questions that cannot be asked on a phone are logged in `quiz-skipped.jsonl`.

</details>

<details>
<summary><strong>Converting local lesson folders</strong></summary>

Give each lesson a folder with the video as `source.<ext>` and a `source.json`, then run `onebar folder <path>`:

```json
{
  "title": "Plant cells",
  "subject": "Science",
  "years": ["7"],
  "unit": "Cells",
  "author": "A. Person",
  "licence": "CC BY 4.0",
  "licence_url": "https://creativecommons.org/licenses/by/4.0/",
  "source_url": "https://example.org/plant-cells"
}
```

Licences that forbid derivative copies (ND) or are unclear are refused. Add a `captions.vtt` file to generate captions and the zero-media reading page.

</details>

<details>
<summary><strong>Encoding speed, quality flags &amp; hosting</strong></summary>

- Every lesson produces `small.mp4` (AV1 + Opus) and `lesson.mp4` (H.264 + AAC). Converting takes ~40 s per minute of lesson on a 6-core CPU.
- `--av1-preset 3` encodes much faster, at ~12% larger video size.
- `--av1-crf` and `--crf` tune quality (higher = smaller); `--voice` sets `small.mp4` audio bitrate; `--fixed-crf` disables adaptive slide compression.
- `onebar site` writes plain static files to `site/`. Host on any HTTPS server with range requests; compress `.html`, `.css`, `.js`, and `.vtt`, and do not re-compress `.mp4`.
- Saved lessons auto-update their HTML, captions, and quizzes when online, without re-downloading video unless asked.

</details>

<details>
<summary><strong>Offline packs &amp; Kiwix (.zim)</strong></summary>

`onebar pack` bundles chosen lessons into `packs/<name>/` and `packs/<name>.zip`:

```bash
onebar pack --subject maths --year 7
onebar pack --unit "Plotting coordinates"
onebar pack --only <lesson-id> --only <lesson-id> --name for-tuesday
```

Use `--video small` for AV1-only packs, `--video both` for AV1 + H.264, and `--listen` to include voice-only and slides+voice tracks.

To build a [Kiwix](https://kiwix.org) `.zim` archive for Android search or a classroom Raspberry Pi Wi-Fi box:

```bash
pip install libzim==3.13.1
onebar pack --unit "Plotting coordinates" --video both
python3 export/zim.py packs/plotting-coordinates plotting-coordinates.zim \
  --title "Plotting coordinates" \
  --creator "Oak National Academy" \
  --licence "Open Government Licence v3.0"
```

</details>

## Testing

```bash
cargo test
```

Tests generate their own small videos and run against a local mock Oak server &mdash; no API key or internet required. To generate larger sample lessons locally:

```bash
cargo run --release --example gen_samples -- samples 120
```

## Partner with us

Do you run a learning site, school website, or education channel? Your lessons can reach students who cannot load them today. It costs nothing, and every lesson page credits you, your licence, and your original link.

**[Suggest your lessons &rarr;](https://github.com/d1ovoo/onebar/issues/new?template=partner.yml)**

onebar is an independent project. It is not run or endorsed by Oak National Academy or any other maker of lessons. See [CONTENT-LICENSING.md](CONTENT-LICENSING.md) for ownership details.

## Licence

Code is licensed under the [MIT licence](LICENSE). Lessons and videos retain the licences of their original creators.
