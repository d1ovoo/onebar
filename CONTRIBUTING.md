# Contributing

Thank you for helping students with slow or expensive internet. Code, bug reports, tests on old phones, and
new lessons are all welcome. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Build and test

You need [Rust](https://rustup.rs) 1.89 or newer, and FFmpeg with libx264, libsvtav1, libopus and libwebp.
See what yours has with `ffmpeg -hide_banner -encoders`. If one is missing:

- **Linux:** use the [static build that CI uses](https://github.com/BtbN/FFmpeg-Builds/releases/tag/latest)
  (`ffmpeg-master-latest-linux64-gpl.tar.xz`) and put its `bin` folder on PATH.
- **macOS:** `brew install ffmpeg-full`, then put `$(brew --prefix ffmpeg-full)/bin` first on PATH.
- **Windows:** `choco install ffmpeg-full`.

```
cargo build --release
cargo test
cargo clippy --all-targets
```

The tests need no API key and no internet.

## Open a pull request

1. For anything large, open an issue first so that we can agree on the idea.
2. Make a branch and keep the change small. Add a test if behaviour changes.
3. Please do not run `cargo fmt`: the code is formatted by hand, and it would change every file.
4. Describe what changes for students: download size, quality, and which phones work.

Two rules keep the project useful:

- **Every byte counts.** `web/app.js`, `web/style.css` and `web/sw.js` have a size budget that CI checks. It counts
  what `onebar site` publishes, so comment lines in the scripts are free. Try it with `bash .github/scripts/web-size.sh`.
- **Old phones count.** The student website uses no framework, web fonts or trackers, and must work in old browsers.

Never commit API keys, lesson videos or other large files. Your code is shared under the [MIT licence](LICENSE).

## Suggest lessons

Use the [partner form](https://github.com/d1ovoo/onebar/issues/new?template=partner.yml).
[CONTENT-LICENSING.md](CONTENT-LICENSING.md) explains which licences work.

## How the landing page is published

`landing/` is the public website. When it changes on `main`, `.github/workflows/pages.yml` publishes it together with the
demo. The demo is an ordinary `onebar site` folder, stored as a zip file in a
[release](https://github.com/d1ovoo/onebar/releases) so that no videos are in the repository. To replace it, upload a new
release and change the address and checksum in the workflow.
