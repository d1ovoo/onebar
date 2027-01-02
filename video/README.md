# onebar showcase

A standalone Remotion project. Both compositions are 35 seconds at 60 fps:

| Composition | Frame size | Master command |
| --- | --- | --- |
| `OnebarShowcase16x9` | 1920 × 1080 | `npm run render:wide` |
| `OnebarShowcase9x16` | 1080 × 1920 | `npm run render:vertical` |

From this directory, run `npm ci`, then `npm run typecheck` and `npm run studio`. Master MP4s go in the ignored `out/` directory. To inspect a single frame without rendering the master:

```sh
npx remotion still OnebarShowcase16x9 out/shared-offline.png --frame=1670
```

## Included production assets

- `public/audio-bed.mp3`: original programmatically generated audio; no samples or voiceover.
- `src/world-land.json`: land outlines projected from [Natural Earth 1:110m land polygons, v5.1.2](https://github.com/nvkelso/natural-earth-vector/blob/v5.1.2/geojson/ne_110m_land.geojson), public domain. Antarctica is outside the story map. Beacons and links are illustrative, not measured coverage or deployments.

To regenerate the audio, use `npm run audio` (Python 3 and FFmpeg).
