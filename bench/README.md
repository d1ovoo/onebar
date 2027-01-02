# Compression benchmark

Everything here is for finding the best settings. The converter itself (`src/`) does not need it.

The settings in use against the ones before, on all clips, with one command:

```
python bench/bench.py run today new_small h264_today h264_new_main --anchor today --set all
```

Finished measurements come from `results.jsonl`; move that file away to measure everything again. Lossless copies of the clips
are made when needed (about 2 GB in `target/bench/ref`, can be deleted at any time).

```
python bench/fetch.py                              # once: the extra test videos, with maker and licence
python bench/bench.py run long p1                  # encode, measure, cache; prints a table at the end
python bench/bench.py rank --anchor long --clips   # only the table, with every clip
python bench/bench.py run long p1 --set hold       # the clips that were not used for tuning
bash bench/sweep.sh NAME CONFIG [CONFIG...]        # many configurations, one after the other
python bench/at.py hold today:50 new_small:57      # size and quality at exact settings
python bench/faint.py                              # do faint lines such as graph paper survive?
python bench/gop.py                                # keyframe distance on whole lessons
python bench/keygap.py 120 60 30                  # bytes and jump length for keyframe limits, on whole Oak lessons
python bench/split.py OLD_FOLDER NEW_FOLDER        # finished lessons: KB per minute for pictures, voice and index
python bench/table.py                              # writes RESULTS.md with everything that was tried
python bench/colour.py OLD_FOLDER NEW_FOLDER       # finished lessons: brightness and colour of every picture
python bench/blind.py OLD_FOLDER NEW_FOLDER        # page to compare old and new by eye and ear, in out/blind/
python bench/serve.py out/blind                    # shows it at http://127.0.0.1:8770 where files from the disk do not play
```

Voice needs a few extra packages, kept in their own folder:

```
python -m venv --system-site-packages target/bench/venv
target/bench/venv/Scripts/python -m pip install pystoi pesq visqol-python faster-whisper nvidia-cublas-cu12 nvidia-cudnn-cu12
target/bench/venv/Scripts/python bench/voice.py run today opus12
```

- `configs.py` and `voice_configs.py`: every configuration that was tried. `clips.json` and `voice_clips.json`: the test clips.
- Sets `oak_tune` and `oak_hold`: 60 s from each of 10 Oak lessons. Put each source in `samples/oak/<lesson id>/source.mp4`.
- `results.jsonl` and `voice_results.jsonl`: all results with exact settings. Finished work is never repeated.
- **Percentages compare size at equal quality** (BD-rate): -10 means 10% fewer bytes for the same quality.
- Pictures are judged by VMAF NEG (cannot be improved by sharpening), XPSNR and SSIMULACRA2. A trailing 5 is the mean of the
  worst 5% of pictures. NEG looks at every 3rd picture and SSIMULACRA2 at every 13th; checked against all pictures.
- Voice is judged by ViSQOL (`full` includes tones above 8 kHz), PESQ, ESTOI and the words a speech recogniser gets wrong.
- SSIMULACRA2 is a small Rust program: `cargo build --release --manifest-path bench/ssimu2/Cargo.toml --target-dir target/ssimu2`.
- `build_fdk.sh`, `loasdec.c`: only for the HE-AAC and xHE-AAC experiment, in Linux or WSL.
