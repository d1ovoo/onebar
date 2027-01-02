# onebar showcase

A standalone Remotion project. Both compositions are 35 seconds at 60 fps:

| Composition | Frame size | Master command |
| --- | --- | --- |
| `OnebarShowcase16x9` | 1920 × 1080 | `npm run render:wide` |
| `OnebarShowcase9x16` | 1080 × 1920 | `npm run render:vertical` |

From this directory, run `npm ci`, then `npm run typecheck` and `npm run studio`. Master MP4s go in the ignored `out/` directory. To inspect a single frame without rendering the master:

```sh
npx remotion still OnebarShowcase16x9 out/compression.png --frame=451
```

## Included production assets

- `public/demo-capture.mp4`: a recording of the [live demo](https://d1ovoo.github.io/onebar/demo/), including an offline reload followed by playback and quiz access. The portal shows the lesson's attribution to Oak National Academy and links its [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/). The capture uses a lesson excerpt, with its audio muted.
- `public/audio-bed.mp3`: original programmatically generated audio; no samples or voiceover.

To regenerate, use `npm run audio` (Python 3 and FFmpeg) or `npm run capture` (Node 22+, FFmpeg, and a local Chrome DevTools Protocol endpoint). Capture defaults to `http://localhost:29229`; use `CHROME_CDP` to override it. The script uses an isolated browser context. The demo can be overridden with `ONEBAR_DEMO_URL` if the published lesson is also available on a local build.

The video and transcript file sizes shown in the diagrams are totals from the [six-lesson compression benchmark](../README.md#compression-results), not the size of the lesson in the live recording.
