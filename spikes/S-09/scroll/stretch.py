"""Finds the black bars (100 px apart in the view) in each held stretch, and holds the model's map against them."""
import struct, subprocess, sys
sys.path.insert(0, "."); from fit_android import damp
def column(p, across=0.375):
    """One column of the picture, as darkness, through the system's own converter."""
    subprocess.run(["sips", "-s", "format", "bmp", p, "--out", p + ".bmp"], check=True, capture_output=True)
    b = open(p + ".bmp", "rb").read(); at = struct.unpack_from("<I", b, 10)[0]
    w, h, _, bits = struct.unpack_from("<iiHH", b, 18); row = (w * bits + 31) // 32 * 4; x = int(w * across) * bits // 8
    return [255 - b[at + (y if h < 0 else abs(h) - 1 - y) * row + x] for y in range(abs(h))]
def bars(p):
    """The centre of every bar, weighted by how dark each pixel is."""
    c = column(p); out, y = [], 0
    while y < len(c):
        if c[y] > 8:
            m = n = 0
            while y < len(c) and c[y] > 8: m += c[y]; n += c[y] * (y + 0.5); y += 1
            out.append(n / m)
        y += 1
    return out, len(c)
def source(p, o, strength=0.7):
    """Where the pixel at p (0 to 1 of the view) reads from, when the top is stretched by o."""
    off = 1 - p; return 1 / (1 + o) - off / (1 + o * (1 - strength + strength * off))
if __name__ == "__main__":
    rest, H = bars("android/out/hold-0.png")
    for d in (100, 300, 600, 1000):
        o = damp(d / 1000); b = bars(f"android/out/hold-{d}.png")[0][:-2]      # the last ones meet the system's own bar
        e = [abs(source(y / H, o) * H - r) for y, r in zip(b, rest)]
        print(f"pulled {d / 1000}: stretch {o:.4f}, {len(b)} bars, worst {max(e):.2f} px, moved up to {max(y - r for y, r in zip(b, rest)):.0f} px")
