"""The contrast of Prismata's text and quiet text on each pane over black and over white: the least of the two, by pane."""
import json, sys, numpy as np
from sizes import load, P, x, y
from compare import sdf
lum = lambda c: (np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4) * [.2126, .7152, .0722]).sum(-1)
ratio = lambda a, b: (np.maximum(a, b) + .05) / (np.minimum(a, b) + .05)
v = json.load(open("build/iphonesimulator-prism/S14.app/values.json"))["modes"]
for m in ("light", "dark"):
    c = v[m]["colours"]; quiet = next(k for k in ("muted", "text-muted", "textMuted", "quiet") if k in c)
    for f in ("own", "thin-paint", "glass-paint", "glass"):
        im = {g: load(f"out/text-{g}-{m}-{f}.png") / 255 for g in ("black", "white")}
        print(f"{m:6}{f:12}", *(f"{n}: " + " / ".join(f"{min(ratio(lum(np.array(c[k][:3])), lum(im[g][sdf(x, y, r, q) < -10])).min() for g in im):.1f}" for k in ("text", quiet)) for n, r, q in P), sep="  ")
