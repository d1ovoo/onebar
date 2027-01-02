import math
import os
from pathlib import Path
import subprocess
import sys
import wave
from array import array
from tempfile import TemporaryDirectory

RATE = 48000
DURATION = 35
BEATS = (0, 4, 9, 15, 21, 26, 30)
COMMANDS = ((4.62, "onebar oak ks3 maths"), (5.77, "onebar site"))
PUBLIC = Path(__file__).resolve().parents[1] / "public"


def synthesize(path):
    samples = [[0.0] * (RATE * DURATION) for _ in range(2)]

    def note(at, length, pitch, level, decay, pan, kind):
        gains = (math.sqrt((1 - pan) / 2), math.sqrt((1 + pan) / 2))
        for n in range(min(round(length * RATE), RATE * DURATION - round(at * RATE))):
            t = n / RATE
            phase = math.tau * pitch * t
            attack = min(t / (0.012 if kind == "key" else 0.06), 1)
            tail = min(1, (length - t) / 0.12) if kind != "key" else 1
            signal = math.sin(phase) + 0.18 * math.sin(phase * 2.003)
            if kind == "key":
                signal += 0.34 * math.sin(phase * 2.67) + 0.12 * math.sin(phase * 4.61)
            value = level * attack * tail * math.exp(-t * decay) * signal
            for channel, gain in zip(samples, gains):
                channel[round(at * RATE) + n] += value * gain

    chords = ((110, 164.81, 246.94), (98, 146.83, 220), (82.41, 123.47, 196), (98, 146.83, 246.94))
    for bar in range(11):
        chord = chords[bar % len(chords)]
        for i, freq in enumerate(chord):
            note(bar * 3.2 + 0.2 + i * 0.23, 3.2, freq, 0.038 - i * 0.006, 1.05, i * 0.38 - 0.32, "string")
        for delta in (0, 1.6):
            note(bar * 3.2 + delta, 0.9, chord[0] / 2, 0.056, 4.5, 0, "pulse")
    for i, at in enumerate(BEATS):
        note(at, 0.18, 358 + (i % 3) * 47, 0.07, 25, 0, "key")
        note(at + 0.015, 0.12, 745, 0.022, 52, 0.27, "key")
    for at, command in COMMANDS:
        for i, letter in enumerate(command):
            if letter != " ":
                note(at + i / 20, 0.076, 480 + (ord(letter) % 9) * 39, 0.036, 67, (i % 3 - 1) * 0.28, "key")

    pcm = array("h")
    for i, (left, right) in enumerate(zip(*samples)):
        t = i / RATE
        fade = min(1, t / 0.04, (DURATION - t) / 1.2)
        pcm.extend(int(value * fade * 32767) for value in (left, right))
    if sys.byteorder != "little":
        pcm.byteswap()
    with wave.open(str(path), "wb") as audio:
        audio.setparams((2, 2, RATE, 0, "NONE", "not compressed"))
        audio.writeframes(pcm.tobytes())


if __name__ == "__main__":
    PUBLIC.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as directory:
        wav = Path(directory) / "bed.wav"
        synthesize(wav)
        subprocess.run([
            os.getenv("FFMPEG", "ffmpeg"), "-hide_banner", "-loglevel", "error", "-y", "-i", str(wav),
            "-codec:a", "libmp3lame", "-b:a", "128k", str(PUBLIC / "audio-bed.mp3")
        ], check=True)
