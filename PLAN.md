# Plan

Make lesson videos small enough for slow or expensive internet and old phones. A server converts each
lesson once; students only download the small version.

Status: **format decided on real lessons; converter, Oak source, batch runs and website are built and
tested. The first three Oak lessons are converted for the public demo (173 MB -> 7.0 MB with `small.mp4`,
12.1 MB with `lesson.mp4`).** On 2026-12-28 the owner lifted the rule to stop at every checkpoint. The landing
page and the demo are published from `landing/`; see [CONTRIBUTING.md](CONTRIBUTING.md).

## 0. Decision: two ordinary videos per lesson

| File | Format | For |
|---|---|---|
| `small.mp4` | AV1 (CRF 57-62) + Opus 12 kbps | every phone with a current Chrome or Firefox; see "Who can play AV1" |
| `lesson.mp4` | H.264 Main (CRF 32-33) + AAC-LC 20 kbps | everything else, mostly iPhones older than 15 Pro |

Both are 720p, 5 fps, mono. The browser takes the first one it can play. B (images + clips) is dropped, and
so is C (frozen video).

The settings were chosen on real lessons and then improved with a benchmark on the evening of 2026-12-28; see
section 8. The three tables below are from before that and show why these two formats were chosen.

### Six real lessons

Openly licensed videos from Wikimedia Commons, not generated and not from Oak. H.264 CRF 32, percent of A:

| Lesson | Kind | A | B | C | Voice share of A |
|---|---|---|---|---|---|
| adaptive_teaching, 353 s | drawn explanation | 2,442 KB | 127% | 100% | 39% |
| art_perspective, 86 s | hands moving paper figures | 1,607 KB | 89% | 91% | 16% |
| chemistry_practical, 190 s | filmed experiment | 3,852 KB | 99% | 99% | 15% |
| log_plots, 365 s | slides with voice | 1,994 KB | 112% | 95% | 57% |
| maths_architecture, 191 s | hand and drawings | 2,435 KB | 103% | 100% | 24% |
| sem_lecture, 760 s | teacher and tablet writing | 11,690 KB | 102% | 100% | 20% |

- **B is 89-127% of A.** The brief asked for about half. It fails clearly, also on the slide lesson.
- **C saves 1% over all six.** That does not justify a second pass and the risk of losing a faint mark.
- In real lessons pictures, not voice, are the largest part. So the codec matters most.

### Codec and size

60 seconds from each lesson, average KB per minute for pictures only, and VMAF (100 = like the source):

| Setting | KB/min | VMAF |
|---|---|---|
| H.264 720p CRF 32 | 559 | 93.4 |
| H.264 720p CRF 36 | 363 | 89.8 |
| H.264 540p CRF 32 | 358 | 88.7 |
| H.264 480p CRF 30 | 369 | 87.7 |
| VP9 720p CRF 40 | 385 | 93.6 |
| **AV1 720p CRF 50** | **206** | **93.9** |
| AV1 720p CRF 55 | 161 | 92.5 |

- **AV1 needs 37% of H.264's picture data at the same quality.** No difference is visible in enlarged details
  of faces, formulas, a flame and line drawings.
- Fewer pixels do not help: 480p at CRF 30 is worse than 720p at CRF 36 and not smaller.
- VP9 is supported by more old phones but saves only 31%. It would be a third file per lesson; not now.
- A jump point every 20 s instead of 50 s costs 11% more AV1 picture data (47% on slides). Now they are placed
  where the slide changes, at most 120 s apart; see section 8.
- 10 fps instead of 5 costs 41% more in AV1. Only music, PE, dance and drama get it.

### What students download

The same six lessons, complete (32 minutes together), before and after the work in section 8:

| Lesson | Original | `small.mp4` | `lesson.mp4` | small, KB per minute |
|---|---|---|---|---|
| adaptive_teaching | 44.7 MB | 1.37 -> 0.83 MB | 2.59 -> 1.89 MB | 233 -> 141 |
| art_perspective | 28.7 MB | 0.45 -> 0.35 MB | 1.63 -> 1.27 MB | 313 -> 244 |
| chemistry_practical | 25.4 MB | 1.21 -> 1.07 MB | 3.91 -> 3.17 MB | 383 -> 336 |
| log_plots | 24.5 MB | 1.56 -> 0.80 MB | 2.21 -> 1.54 MB | 256 -> 132 |
| maths_architecture | 23.6 MB | 1.57 -> 1.12 MB | 2.45 -> 2.07 MB | 491 -> 350 |
| sem_lecture | 70.8 MB | 5.22 -> 4.40 MB | 11.90 -> 10.45 MB | 412 -> 347 |
| **together** | 217.8 MB | 11.37 -> **8.56 MB** | 24.69 -> **20.39 MB** | 351 -> **264** |

- Ten minutes cost about 2.6 MB with `small.mp4` and 6.3 MB with `lesson.mp4`. Before: 3.5 and 7.6 MB.
- **Converting is about 11 times slower than before:** 39 s per minute of lesson instead of 3.6 s, with three lessons at a time on the
  development computer (12 threads). 100 hours of lessons need about 65 hours, once. `--av1-preset 3` needs much less time for
  12% larger pictures.

## 1. Phase 1: generated lessons

Measured before any code was written, on one generated text slide at 720p, 5 fps, x264 CRF 26:

| Thing | Cost |
|---|---|
| Voice at 24 kbps | 3,000 bytes per second |
| One frozen second in H.264, clean source | about 200 bytes |
| One frozen second in H.264, source already compressed once | about 310 bytes |
| One H.264 keyframe of the slide | about 26-28 KB |
| The same slide as WebP / JPEG | 16-28 KB / 35-55 KB |

Three consequences:

1. **Voice is the floor.** B can never be smaller than its voice track. If voice is already more than half
   of A, no version of B can reach "half the size of A", however clever it is. The report prints this limit.
2. **A new image must stay on screen for about a minute to pay for itself.** H.264 stores a new line of
   text as a small update. B stores the whole slide again.
3. **Each clip pays for a full keyframe**, even when only one number moves on a slide already shown.

B can still win in two places: A spends bits re-encoding source noise in still parts, and A repeats a
keyframe every so often so that seeking works.

### Phase 1 results

Seven generated lessons of 2 minutes, 720p, 5 fps, CRF 32, voice 24 kbps AAC. Sizes in KB, percentages of A.

| Lesson | Original | A | B | C | Voice alone | B images / clips | SSIM vs clean original A / B / C |
|---|---|---|---|---|---|---|---|
| few_slides | 5,439 | 501 | 451 (90%) | 499 (100%) | 74% | 3 / 0 | 0.9992 / 0.9981 / 0.9992 |
| bullets | 4,336 | 497 | 609 (123%) | 496 (100%) | 75% | 15 / 0 | 0.9994 / 0.9981 / 0.9994 |
| animation | 4,634 | 515 | 607 (118%) | 514 (100%) | 72% | 2 / 8 | 0.9993 / 0.9990 / 0.9993 |
| mouse | 5,583 | 519 | 726 (140%) | 519 (100%) | 71% | 0 / 12 | 0.9992 / 0.9987 / 0.9992 |
| teacher | 6,960 | 616 | 615 (100%) | 616 (100%) | 60% | 0 / 1 | 0.9986 / 0.9986 / 0.9986 |
| photos | 6,652 | 770 | 727 (94%) | 662 (86%) | 48% | 7 / 0 | 0.9936 / 0.9924 / 0.9938 |
| board | 64,430 | 570 | 651 (114%) | 557 (98%) | 65% | 0 / 10 | 0.9370 / 0.9368 / 0.9376 |

- **B is never near half of A.** It is larger than A on four of seven lessons. Its images were even allowed
  lower quality than A; at equal quality (CRF 38) `few_slides` goes from 90% to 95% and `bullets` is 128%.
- **Merging B's clips and images makes it better until it is one single clip, which is A** (`--settle 20`:
  within 0.1% of A on `bullets` and `mouse`, measured at CRF 26).
- **C is never larger than A.** At CRF 32 it saves 0-14%. At CRF 26 it saved 33% on the noisy board and 22%
  on photos, so it matters when a lesson needs high quality.
- **Noise is expensive.** Going from CRF 26 to 32 cut A on the noisy board from 2,028 to 570 KB with no loss
  against the clean original.
- **Voice is now the largest part.** On `bullets`, 16 kbps instead of 24 saves 21% (Opus) or 25% (AAC). That
  is more than B or C save there. Nobody has listened to the result yet.
- Detection found every slide, line of text, animation, pointer movement and fade in the samples. In the
  parts that stay still, compression noise puts at most 2 pixels of an 8x8 area over the limit of 32.

These lessons are generated. They show how the methods behave, not how much noise and movement real lessons
have.

## 2. Challenge to the design: variant C

*Kept for the record: real lessons showed too little gain, see section 0.*

Both of B's advantages can be had in an ordinary video. **C uses the same change detection as B, but feeds
the held (perfectly frozen) pictures to H.264 and writes one normal MP4.** Each held picture is the average
of its still part, which removes noise. Freezing a single noisy frame made files larger instead.

- Plays in any phone's built-in player: no custom player, no timeline, no audio sync work, one file.
- Noise in still parts costs nothing, because the encoder sees identical frames.

So Phase 1 measures **A, B and C**. Decision rule from the brief: B at about half of A is worth its
complexity, B at about 10% less is not. C has almost no complexity, so even a modest gain is worth having.

## 3. Pipeline of the comparison (`compare`)

1. **Normalise once.** Source -> 720p, 5 fps, BT.709, lossless temporary file. Never upscale. A, B, C and
   the quality measurement all start from this same file, so clip cuts are frame-exact.
2. **Voice once.** One mono AAC-LC file. The same bytes go into A, B and C.
3. **Detect** still and moving parts.
4. **Encode** A, B and C with the same x264 settings.
5. **Rebuild** B from its real output files and timeline, then measure it like A and C.

### Detection

- Compare 16x16 blocks that overlap, so that a small mark is never split between two blocks that each miss it
  (a test with "3" changing to "8" failed without this). A block changed if enough pixels differ by more than a threshold. Counting strong
  pixel differences separates new writing (few pixels, big difference) from noise (many pixels, small
  difference). An average over the frame would hide small writing. Colour is checked too.
- **Compare with the picture being shown, not only with the previous frame.** Comparing neighbours misses
  slow changes: a slow fade or careful handwriting can stay under the threshold at every step and never be
  noticed. Comparing with the held picture guarantees the picture on screen is never far from the source.
- A still part starts once nothing has changed for `settle` seconds (default 2). Quick repeated changes,
  such as a counter ticking every second, therefore become one clip and not a pile of images.
- The saved picture is the average of the still part without its first third, because video is often blurry
  right after a cut.

### Difficult cases

| Case | Handling |
|---|---|
| Fades | A change shorter than `min-clip` (default 1 s) that ends still becomes a plain cut |
| Many tiny clips | Joined by `settle`. Each clip's cost is reported |
| Still part after a clip | The clip's last frame stays on screen (`hold`), so no extra image is needed |
| Going back to an earlier slide | The earlier image is reused |
| Teacher moving on camera | Always moving, so one long clip. B is then the same as A; no saving is possible |
| Mouse movement | Kept as motion, since teachers point with it. Expected to hurt B. Measured |
| Source noise | Thresholds. `--sensitivity` adjusts them |

### Audio sync

- The voice is the clock. All times count from the start of the source, and both streams are padded to
  start at zero, so a late-starting audio track stays in place.
- Sampling at 5 fps can place a change up to 0.1 s early or late, the same for A, B and C.
- A test with a flash and a beep at a known time checks this.

### Fair comparison

- Voice: identical bytes.
- Clips: same encoder, preset and CRF as A.
- Images: for each one, the lowest quality whose SSIM is at least what A reaches **on the same frames**, but
  never above 0.998. Beyond that no difference is visible even at 3x zoom, and WebP grows quickly. This limit
  favours B.
- The report then gives SSIM of complete A, B and C against the same normalised source, average and worst 5%.
- SSIM against a noisy source rewards copying noise, which favours A. For generated videos the clean
  original exists, so quality is also measured against that (`--reference`).

## 4. Technical choices

*These describe `compare`. Section 0 has the settings for students.*

- H.264 Main profile, level 3.1, `yuv420p`, `faststart`.
- Voice default: AAC-LC, mono, 24 kHz, 24 kbps. It plays practically everywhere. Opus sounds better at this
  rate but is unreliable on old phones; available as `--voice-codec opus`.
- Images: WebP (Android 4+, iOS 14+) or JPEG (everything). The report shows the cost of both.
- Seeking: a keyframe at least every 50 s (x264's default of 250 frames). Configurable.
- Few dependencies: `clap`, `serde`, `serde_json`, `anyhow`, `rayon`. FFmpeg does all decoding and encoding.

## 5. Phase 2: lessons from Oak National Academy

### Terms (read 2026-12-28, version of 8 September 2026)

- Lesson content, including video, may be copied, adapted, published and distributed under the
  [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/)
  "except where otherwise stated". Source:
  [API terms](https://www.thenational.academy/legal/terms-and-conditions-api-version). So Phase 2 may go on.
- Every lesson must show: "A [subject] lesson by Oak National Academy licensed under Open Government Licence
  (OGL)" with a link to the licence.
- Not allowed: suggesting that Oak endorses this project, or using its name or logo for promotion.
- Oak does not promise that everything is free of third-party rights. That risk stays with us.
- 1000 requests per hour. Each lesson takes one, for the video. Everything else comes in a few requests per
  subject. The bulk file (curriculum, summaries, transcripts), the credits and the quizzes are kept for a week in
  `<library>/.cache/oak/`. The licence check is never kept.

### How lessons get in

- `Source` is a small interface. Oak and a folder of hand-collected lessons exist; DIKSHA or MIT BLOSSOMS
  can be added without touching the rest.
- One licence check for all sources: OGL, Creative Commons without ND, CC0 and public domain pass. Anything
  with NoDerivatives, unknown or unclear is refused and logged.
- Oak's own check comes first: only lessons it marks `ogl-compatible` are used. `restricted` ones (in the
  check or in the bulk file), and those without any status, are refused.
- **The API gives no lesson date**, so "nothing from before September 2022" cannot be checked directly. It
  relies on Oak's `ogl-compatible` mark.
- Credits for third-party material are stored and shown on the lesson page.
- The key is read from `OAK_API_KEY`, never printed, and never sent to the server that holds the videos.
- A lesson appears under its final name only when complete. Finished ones are never converted again,
  failures are logged and tried in the next run. A video that ends too early counts as a failure.

### Next steps, once the key is there

1. Ten varied lessons, among them a science practical and PE, art and music. Check by eye and ear.
2. One full subject. `--dry-run` first shows the number of lessons and an estimate from measured results.
3. Everything.

## 6. Phase 3: student website

- Static files without framework, fonts or pictures. The first visit costs under 20 KB before compression.
- Subject -> year -> topic -> lesson. The size is shown next to every lesson before anything is downloaded.
- Lessons can be saved for use without internet. The file comes in pieces of 256 KB that are kept, so a
  broken connection does not lose what was already paid for.
- A saved lesson is compared with the website when it is opened, and all of them once a day from the home page.
  Changed small files have new addresses, and the page that names them is replaced last, in one step. A changed
  video is recognised by its size in bytes; `ETag`s also change when a host only copies the same file again.
- Captions and the lesson as text, if the source has them.
- The home page carries its own style, so a first visitor sees it one round trip earlier. Other pages share
  `style.css`. Lists of lessons that were opened are kept until the website changes; lesson pages are not.
- Saving a video uses what the browser still has from watching it.
- Attribution, licence, original link and third-party credits on every lesson page; title, maker and licence
  also inside the video files, for when they are passed on.
- All links are relative and name a file. `onebar pack` makes a folder for SD cards and USB sticks: captions are
  inside the pages, because Chrome does not load caption files from disk, and nothing in it needs a server.
  Android (emulator, version 14) opens the pages without their style and script, so they point to the folder `videos`.
- Saving needs `https`, which every normal web host provides.

## 7. Open questions

- **Nobody has listened to the voice yet.** Is 12 kbps Opus and 20 kbps AAC clear enough for children,
  second-language listeners and cheap speakers? The page from `bench/blind.py` makes that a five-minute job.
- **No old phone has been tried.** Does AV1 at 5 fps play smoothly on a cheap phone with Android 5-9, how long does a
  jump take there, and which share of students can use it?
- Real Oak lessons may behave differently from the six measured here.
- Is 5 fps enough for science practicals? They cannot be recognised by their subject.
- Year 12, and packaging for Kolibri. Its importer (Ricecooker 0.8.0, dry run) keeps `lesson.mp4` as it is.

## 8. Compression (benchmark of 2026-12-28)

How to run it: [bench/README.md](bench/README.md). Every idea with its gain or loss: [bench/RESULTS.md](bench/RESULTS.md).
Percentages compare size **at equal quality**. "Held out" are lessons that were never used to choose anything.

### What changed

| Change | Gain | Notes |
|---|---|---|
| Full pictures where the slide changes, at most 120 s apart, instead of every 30 s | -15% of all picture data, up to half on slides | `src/keyframes.rs`. A jump lands at most 120 s of 5 fps video away; one core of the development computer decodes that in 0.3-0.7 s, a phone has not been timed |
| SVT-AV1 preset 1 instead of 5 | -15% pictures | about 13-18 times more computing for this file |
| Screen mode for every lesson (`scm=1`) | -2% more, -11% on slides | the encoder does not notice by itself that slides are a screen |
| Variance boost 2, curve 2 | -3.6% on the tuning clips, only -0.9% held out | chosen for faint lines such as graph paper: of five options tried it was the only kind that kept clearly more of them |
| x264 veryslow, 5 references, better colour, weaker "make it look sharp" tricks | together with the full pictures -24% in `lesson.mp4`, held out -19% | still Main profile, level 3.1. High would save 3% more, but [Android promises only Baseline and Main](https://developer.android.com/media/platform/supported-formats), and this file is for the phones that cannot play the other one |
| Stronger compression for lessons that can take it | up to -30% of the pictures on slides | `src/strength.rs`: tries three settings, compares with the original by SSIMULACRA2, stops at a score of 80 |
| Opus 12 instead of 16 kbps | -21% voice | ViSQOL and PESQ a little better, words understood by a speech recogniser about equal; with a loud room added worse on the tuning lessons and better on the held-out ones. **Tones above 8 kHz are gone, so it sounds less bright** |
| AAC 20 kbps up to 7 kHz instead of 24 kbps | -15% voice in `lesson.mp4` | the same trade: ViSQOL, PESQ about equal, nothing above 7 kHz |
| Index of the file: 6 s parts | -3 kB per minute in `small.mp4` | |

60-second clips, average, with the final settings against the ones before. Higher is better for all but size:

| | Pictures, kB/min | NEG / worst | XPSNR / worst | SSIMULACRA2 | At equal quality |
|---|---|---|---|---|---|
| Tuning, `small.mp4` | 236 -> 191 | 92.4 / 87.1 -> 92.6 / 88.4 | 43.5 / 40.0 -> 43.6 / 40.3 | 75.2 -> 76.3 | -30% |
| Held out, `small.mp4` | 656 -> 542 | 90.6 / 84.0 -> 91.0 / 85.0 | 41.1 / 38.7 -> 41.4 / 39.3 | 61.2 -> 63.8 | -33% |
| Tuning, `lesson.mp4` | 635 -> 512 | 91.6 / 88.4 -> 91.9 / 88.6 | 42.4 / 39.8 -> 42.6 / 40.0 | 77.3 -> 77.7 | -24% |
| Held out, `lesson.mp4` | 1,488 -> 1,305 | 90.3 / 85.8 -> 90.6 / 86.3 | 40.5 / 38.6 -> 40.7 / 39.0 | 68.0 -> 68.2 | -19% |

NEG = VMAF that cannot be fooled by sharpening; "worst" = the worst 5% of pictures.

### Whole lessons

All 12 test lessons (55 minutes), both files made by the converter. KB per minute, before -> after:

| | `small.mp4` | pictures | voice | `lesson.mp4` |
|---|---|---|---|---|
| Tuning lessons (7) | 352 -> **259 (-26%)** | 233 -> 170 | 110 -> 84 | 745 -> 611 (-18%) |
| Held-out lessons (5) | 613 -> **506 (-17%)** | 457 -> 378 | 147 -> 122 | 1,226 -> 1,067 (-13%) |
| All | 446 -> **348 (-22%)** | 313 -> 244 | 123 -> 97 | 917 -> 774 (-16%) |

- **The target of half the size was not reached.** Slides with voice came close (`log_plots` -49%), the piano lesson hardly changed
  (-3%, a third of it is music at an unchanged rate).
- Files shrink less than the "equal quality" column says, because part of the gain went into better pictures. An earlier candidate
  (no variance boost, CRF 52) made files 27% smaller (held out 25%), with quality equal to before, but lost faint lines.
- `--av1-crf 58` saves about 8% more picture data. On average that equals the old quality on the held-out lessons, but the
  kettlebell lesson becomes about 1 VMAF point worse than before, so 57 is the default.
- **Slides are measurably worse than before, on purpose.** Lessons that still score 80 in SSIMULACRA2 are compressed more. `log_plots`
  lost 4 dB of brightness PSNR (50.5 -> 46.3) and `adaptive_teaching` 2 dB; neither shows in enlarged pictures. `--fixed-crf` turns it off.
- Colour, checked on every picture: `lesson.mp4` is better in all 12 lessons. `small.mp4` is better in 6 and up to 0.9 dB worse in the
  others, apart from the two slide lessons above.
- Oak videos use BT.601 or BT.709, and their labels can be missing or wrong. So 16 pictures of each video are compared with Oak's teal
  and mint. Without a clear result the label counts, and BT.601 if there is none. A few videos mix both; they get the more common one.
- Pictures and sound are still in step: every file fits the original best at an offset of 0 pictures (checked on three lessons).

### Tried and not used

- **Preset 3 instead of 1:** a fifth of the encoder's computing time, but pictures 12% larger. Useful if the server is too slow
  (`--av1-preset 3`).
- **Preset 0 instead of 1:** pictures another 3% smaller (tuning clips, not checked on held-out ones), about 2% of the file, for
  twice the encoder time. Possible with `--av1-preset 0` if the server has time to spare.
- **Pictures:** 10 bits per colour (+3%), removing noise first (+22%), 540p (+10%), three other tuning modes (+2 to +11%), leaving
  out equal pictures (-0.6%, better on drawings, worse on screen recordings), libaom at speed 3 with its
  screen mode (12% larger than the settings in use; about equal to preset 3, which takes half the time; slower speeds were not
  tried), VP9 (12% smaller than the new `lesson.mp4`: not enough for a third file per lesson).
- **Voice:** 120 ms packets, sending nothing in pauses, quieter pauses, removing noise, equal loudness. All save a little and
  lose more on the measures than simply using a lower rate.
- **Smaller index (`stz2`):** would save 3.6 kB per minute, but Firefox cannot read it.
- **HE-AAC and xHE-AAC**, with encoders built from Fraunhofer's code: xHE-AAC at 12 kbps keeps the bright
  tones, with equal ViSQOL but lower PESQ than Opus 12 (3.4 against 3.8), and is
  larger (93 instead of 84 kB per minute). Not every browser plays it and FFmpeg cannot make it, so it is an experiment for a
  future app, not for the website.
- **Where it stopped:** the last two rounds were 14 different ideas (super-resolution, more bits for dark areas, other filters,
  sizes and picture groups). On top of the settings in use, the best three give 0.7-1.0%, which is within the noise of this benchmark.

### Bigger ideas that need more than a browser

Not measured, only thought through. Each needs an app or program code on the phone, so none is a default.

- **A neural voice codec** (3-6 kbps) would save roughly another 50 kB per minute (bit rate only), but the phone has to run a neural network all
  the time, and it can invent sounds. Bad for language lessons.
- **AV1 decoder as WebAssembly** for old iPhones: they would get `small.mp4` instead of `lesson.mp4`, for a one-time download of
  a few hundred kB. The most promising of these; battery and speed are unknown.
- **Slides as text and shapes** instead of video: far smaller, but needs Oak's original slides, not the video.
- **Text plus the phone's own voice**: almost nothing to download, but no longer the teacher.

### Who can play AV1

Correction: not only Android 12 and newer. Chrome for Android has its own AV1 decoder since version 90 (seen in Chromium's
source, `media/media_options.gni`), and Android 5 still got version 95. So a phone with an updated Chrome plays
`small.mp4` from Android 5 on. Not tried on a real phone. Safari needs a chip with AV1 (iPhone 15 Pro and newer).

### Known weak points

- `small.mp4` smooths away fine moving grain (animated film `active_learner`), as before.
- Lines only 5 of 255 steps away from the background keep very roughly 40-80% of their contrast, about as before. From 10 steps
  on they are clear. `bench/faint.py` looks at one picture each of two lessons, so single numbers jump by 20 points.
- Not quite everything improved. On the held-out lessons the worst pictures of `lesson.mp4` score 58.7 instead of 59.2 in
  SSIMULACRA2, and colour steps in smooth areas (CAMBI, lower is better) went from 1.72 to 1.82 in `small.mp4`. Both are
  small steps.
- Nobody has compared old and new by eye and ear yet, and no measure replaces that. `python bench/blind.py OLD NEW`
  makes a page that hides which is which. One is ready in `out/blind/small/index.html`.
