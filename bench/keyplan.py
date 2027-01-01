"""Chooses where full pictures (keyframes) go: at moments when most of the picture changes anyway."""
import subprocess
import numpy as np

W, H = 160, 90


def change_scores(video):
    """For each picture, the share of 8x8 areas that differ clearly from the picture before (0 to 1)."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(video), "-vf", f"scale={W}:{H}:flags=area,format=gray", "-fps_mode", "passthrough",
                          "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    f = np.frombuffer(raw, np.uint8).reshape(-1, H, W).astype(np.int16)[:, : H // 8 * 8, :]
    d = np.abs(np.diff(f, axis=0)).reshape(len(f) - 1, H // 8, 8, W // 8, 8).mean((2, 4))
    return np.r_[1.0, (d > 6).mean((1, 2))]


def plan(scores, max_gap, min_gap=10, fixed=0.03):
    """Keyframe positions with the smallest total extra cost: cost of one = 1 - share that changes anyway."""
    n = len(scores); cost = np.full(n + 1, np.inf); back = np.zeros(n + 1, int)
    price = 1 - scores + fixed
    cost[0] = 0
    for t in range(1, n + 1):
        lo, hi = max(0, t - max_gap), max(0, t - min_gap)
        if t == n:
            hi = n - 1
        if hi < lo:
            continue
        prev = lo + int(np.argmin(cost[lo : hi + 1]))
        cost[t] = cost[prev] + (0 if t == n else price[t]); back[t] = prev
    keys, t = [], back[n]
    while t > 0:
        keys.append(int(t)); t = back[t]
    return keys[::-1]
