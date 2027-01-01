#!/bin/sh
# Counts the ARM instructions needed to decode the pictures of an AV1 file on one thread, with QEMU
# acting as a phone. The count does not depend on how busy this computer is.
#
#   bench/decode.sh small.mp4 [dav1d] [qemu]
#
# dav1d: a static ARM build (meson setup --cross-file ... --default-library=static).
# qemu: qemu-aarch64 or qemu-arm from a QEMU source build with --enable-plugins. QEMU_INSN must name its
# build/tests/tcg/plugins/libinsn.so.
set -e
file=$1 dav1d=${2:-dav1d} qemu=${3:-qemu-aarch64}
ivf=$(mktemp --suffix=.ivf)
trap 'rm -f "$ivf"' EXIT
ffmpeg -v error -y -i "$file" -map 0:v:0 -c copy "$ivf"
seconds=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$file")
"$qemu" -plugin "${QEMU_INSN:?}",inline=on -d plugin "$dav1d" -q -i "$ivf" --muxer null -o - --threads 1 2>&1 |
  awk -v s="$seconds" '/total insns/ { printf "%.2f billion instructions, %.1f million per second of video\n", $3 / 1e9, $3 / 1e6 / s }'
