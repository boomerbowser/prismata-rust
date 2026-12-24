"""Rewrites WGSL so that no function takes a texture or a sampler: each such parameter becomes the global that every call
passes, and a function called with different ones is written out once for each. unargue.py IN.rs OUT.rs"""
import re, sys
IDENT = r"[A-Za-z_]\w*"
def match(s, i, o="(", c=")"):
    d = 0
    for j in range(i, len(s)):
        d += (s[j] == o) - (s[j] == c)
        if d == 0: return j
    raise ValueError("unbalanced")
def split(s):
    out, d, a = [], 0, 0
    for i, ch in enumerate(s):
        if ch in "([{<" and not (ch == "<" and not re.search(r"(vec\d|mat\w+|array|ptr|texture\w*|atomic|bitcast)$", s[a:i])): d += 1
        elif ch in ")]}" or (ch == ">" and d and s[i - 1] != "-" and "<" in s[a:i] and s[a:i].count("<") > s[a:i].count(">")): d -= 1
        elif ch == "," and d == 0: out.append(s[a:i]); a = i + 1
    if s[a:].strip(): out.append(s[a:])
    return out
def functions(s):
    f = {}
    for m in re.finditer(rf"\bfn ({IDENT})\(", s):
        e = match(s, m.end() - 1); b = s.index("{", e); f[m[1]] = (m.start(), m.end(), e, b, match(s, b, "{", "}") + 1)
    return f
HANDLE = re.compile(r":\s*(texture_|sampler\b)")
def once(s):
    f = functions(s)
    for name, (a, p, e, b, z) in f.items():
        params = split(s[p:e]); hs = [i for i, x in enumerate(params) if HANDLE.search(x)]
        if not hs: continue
        calls = [m for m in re.finditer(rf"(?<!fn )\b{name}\(", s) if m.start() != a + 3]
        want = {}
        for m in calls:
            args = split(s[m.end():match(s, m.end() - 1)]); key = tuple(args[i].strip() for i in hs)
            # a caller that itself only passes on a parameter has to be written out first
            home = next((n for n, q in f.items() if q[0] < m.start() < q[4]), None)
            theirs = {re.match(IDENT, x.strip())[0] for x in split(s[f[home][1]:f[home][2]]) if HANDLE.search(x)} if home else set()
            if theirs & set(key): want = None; break
            want.setdefault(key, name if not want else f"{name}_{len(want)}")
        if want is None: continue
        edits = []
        for m in calls:
            c = match(s, m.end() - 1); args = split(s[m.end():c]); key = tuple(args[i].strip() for i in hs)
            edits.append((m.start(), c + 1, f"{want[key]}(" + ",".join(x for i, x in enumerate(args) if i not in hs) + ")"))
        copies = ""
        for key, new in want.items():
            body = s[e:z]
            for i, g in zip(hs, key): body = re.sub(rf"(?<![\w.]){re.match(IDENT, params[i].strip())[0]}\b", g, body)
            copies += f"fn {new}(" + ",".join(x for i, x in enumerate(params) if i not in hs) + body
        if any(a <= x[0] < z for x in edits): raise ValueError(name + " calls itself")
        edits.append((a, z, copies))
        for x, y, t in sorted(edits, reverse=True): s = s[:x] + t + s[y:]
        return s, True
    return s, False
def rewrite(s):
    more = True
    while more: s, more = once(s)
    left = [n for n, (a, p, e, b, z) in functions(s).items() if any(HANDLE.search(x) for x in split(s[p:e]))]
    assert not left, left
    return s
if __name__ == "__main__":
    t = open(sys.argv[1]).read(); n = [0]
    def r(m): n[0] += 1; return m[1] + rewrite(m[2]) + '"###'
    open(sys.argv[2], "w").write(re.sub(r'(r###")(.*?)"###', r, t, flags=re.S)); print(n[0], "shaders rewritten")
