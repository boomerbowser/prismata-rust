"""How far each picture is from the baseline's Combinations board, by pane, in levels of 255: the mean over 4pt cells of
the difference in the worst channel, S-04's measure. uv run --with numpy --with pillow compare.py REFERENCE PICTURE..."""
import io, os, sys, numpy as np
from PIL import Image, ImageCms
W, H = 1300, 700
def load(p, scale=2):
    im = Image.open(p); prof = im.info.get("icc_profile"); im = im.convert("RGB")
    if prof: im = ImageCms.profileToProfile(im, ImageCms.ImageCmsProfile(io.BytesIO(prof)), ImageCms.createProfile("sRGB"), renderingIntent=1)
    if im.height > im.width: im = im.rotate(90, expand=True)
    if im.width == 1920: x, y = (1920 - W) // 2, (1080 - H) // 2; im = im.crop((x, y, x + W, y + H)).resize((W * 2, H * 2), Image.NEAREST)   # a television at one pixel a point
    if im.width == 5200: im = im.crop((0, 0, 5200, 2800)).resize((W * 2, H * 2), Image.BOX)
    elif im.width != W * scale:                                   # a screen, with the board in its middle
        x, y = (im.width - W * scale) // 2, (im.height - H * scale) // 2; im = im.crop((x, y, x + W * scale, y + H * scale))
    return np.asarray(im.crop((0, 0, W * scale, H * scale)), dtype=float)
PAIRS = [("frost on plastic", 1, 0), ("resin on plastic", 2, 0), ("resin on frost", 2, 1), ("frost on resin", 1, 2)]
def sdf(x, y, r, rad):
    qx, qy = abs(x - r[0] - r[2] / 2) - (r[2] / 2 - rad), abs(y - r[1] - r[3] / 2) - (r[3] / 2 - rad)
    return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - rad
def cells(d, m, k):
    h, w = (d.shape[0] // k) * k, (d.shape[1] // k) * k
    n = m[:h, :w].reshape(h // k, k, w // k, k).sum((1, 3)); s = (d * m[..., None])[:h, :w].reshape(h // k, k, w // k, k, 3).sum((1, 3))
    ok = n > k * k / 4; return np.abs(s[ok] / n[ok][:, None]).max(1).mean()
def table(a, b, scale=2):
    y, x = (np.mgrid[0:H * scale, 0:W * scale] + 0.5) / scale; out = {}
    for name, c, r in PAIRS:
        u = sdf(x, y, (96 + c * 236 + 96, 96 + r * 196 + 78, 124, 84), 34)
        for part, m in (("inside", u < -10), ("outer 10", (u < 0) & (u > -10)), ("around", (u > 0) & (u < 8))):
            sl = np.s_[96 + 0:0]; ys, xs = np.where(m); box = np.s_[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
            out[name, part] = (cells((b - a)[box], m[box], 4 * scale), (b - a)[m].mean(0), b[m].std(0).mean() / max(1e-6, a[m].std(0).mean()))
    return out
if __name__ == "__main__":
    a = load(sys.argv[1])
    print(f"{'':34}" + "".join(f"{n:>22}" for n, _, _ in PAIRS) + "    (inside / outer 10 / around; then contrast kept inside)")
    for p in sys.argv[2:]:
        t = table(a, load(p)); name = os.path.basename(p)[:-4]
        print(f"{name:34}" + "".join(f"{t[n, 'inside'][0]:6.1f}{t[n, 'outer 10'][0]:6.1f}{t[n, 'around'][0]:5.1f} {t[n, 'inside'][2]:4.2f}" for n, _, _ in PAIRS))
