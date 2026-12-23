#!/usr/bin/env python3
"""Builds each screen five times in turn and keeps the least processor time, since the Mac is shared. Writes out/build.json."""
import json, os, pathlib, re, resource, shutil, subprocess, sys
here = pathlib.Path(__file__).parent.resolve(); out = here / 'out'; out.mkdir(exist_ok=True); rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 5
only = sys.argv[2] if len(sys.argv) > 2 else ''; names = sorted(p.name for p in (here / 'screens').iterdir() if p.name.startswith(only)); res = {n: {} for n in names}
def build(n, profile):
    a = resource.getrusage(resource.RUSAGE_CHILDREN); subprocess.run(['cargo', 'build', '-q', '-p', n] + (['--release'] if profile == 'release' else []), cwd=here, check=True)
    b = resource.getrusage(resource.RUSAGE_CHILDREN); return b.ru_utime + b.ru_stime - a.ru_utime - a.ru_stime
def keep(n, k, v): res[n][k] = round(min(v, res[n].get(k, 1e9)), 3)
def edit(src):
    m = re.search(r'text\("title", s\.words\[0\]\.as_str\(\)\)|bound\("title", &s\.words\[0\], \|w: &String\| w\.clone\(\)\)', src)
    return src.replace(m[0], f'group("edited", ({m[0]}, {m[0].replace("title", "added")}))', 1) if m else src.replace('text("title", s.words[0].as_str())', 'text("heading", s.words[0].as_str())').replace('"nothing"', '"nothing more"')
for n in list(names):
    try: build(n, 'debug'); build(n, 'release')
    except subprocess.CalledProcessError: names.remove(n); res[n] = {'fails': True}
for r in range(rounds):
    for n in names:
        f = here / 'screens' / n / 'src/main.rs'; src = f.read_text()
        for profile in ('debug', 'release'):
            for d in (here / 'target' / profile / 'incremental').glob(n.replace('-', '_') + '-*'): shutil.rmtree(d)
            f.write_text(src + f'// {r}\n'); keep(n, f'{profile} clean', build(n, profile))
        f.write_text(src + '// a\n'); build(n, 'debug'); f.write_text(edit(src)); keep(n, 'debug one component', build(n, 'debug')); f.write_text(src); build(n, 'debug'); build(n, 'release')
        for profile in ('debug', 'release'): res[n][f'{profile} bytes'] = (here / 'target' / profile / n).stat().st_size
    json.dump(res, open(out / 'build.json', 'w'), indent=1); print('round', r + 1, flush=True)
cols = ['debug clean', 'debug one component', 'release clean', 'release bytes']; print('screen', *cols, sep=' | ')
for n in names: print(n, *[res[n].get(c) for c in cols], sep=' | ')
