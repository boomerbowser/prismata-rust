"""The gap between the native pane's edge and the bar the library drew to meet it, in every frame of a recording."""
import subprocess, sys, numpy as np
for p in sys.argv[1:]:
    w, h = map(int, subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=width,height", "-of", "csv=p=0", p]).decode().strip().strip(",").split(",")[:2])
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", p, "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    f = np.frombuffer(raw, np.uint8).reshape(-1, h, w, 3).astype(int); gaps = []; speed = []; last = None
    if h > w: f = np.rot90(f, 1, (1, 2))
    row = f[:, int(f.shape[1] * 400 / 1032)]
    for r in row:
        bar = np.where((r[:, 0] > 180) & (r[:, 2] > 180) & (r[:, 1] < 90))[0]; pane = np.where((r[:, 1] > 150) & (r[:, 0] < 90) & (r[:, 2] < 90))[0]
        if len(bar) and len(pane):
            left = pane.min(); gaps.append((left - bar.max() - 1) / 2); speed.append(0 if last is None else (left - last) / 2); last = left
    g, s = np.array(gaps), np.array(speed); m = abs(s) > 2
    print(f"{p}: {len(g)} frames, {m.sum()} moving; apart by more than 1pt in {(abs(g[m]) > 1).sum()}, worst {abs(g[m]).max():.1f} pt; at rest {abs(g[~m]).max():.1f}; fastest step {abs(s).max():.0f} pt")
