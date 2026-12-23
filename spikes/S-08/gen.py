#!/usr/bin/env python3
"""Writes `screens/`: the same screen in each style, from core's component model. Every component is one function, as an
application would write it, with its own parts nested as the model nests them. Run after `cargo xtask fetch`."""
import json, pathlib, shutil
here = pathlib.Path(__file__).parent; root = here / '../../target/core/5.4.0/package/tokens/components'
model = [c for f in json.load(open(root / 'index.json'))['files'] for c in json.load(open(root / f))['components']] if 'files' in json.load(open(root / 'index.json')) else [c for p in sorted(root.glob('*.json')) for c in json.load(open(p)).get('components', [])]
STYLES = ['generic', 'closures', 'messages', 'signals']

class Write:
    def __init__(s, style, want): s.style, s.want, s.views, s.words, s.taps, s.fns, s.names = style, want, 0, [], [], [], []
    def text(s, kind, words):
        s.views += 1; i = len(s.words); s.words.append(words)
        return f'bound({kind!r}, &s.words[{i}], |w: &String| w.clone())'.replace("'", '"') if s.style == 'signals' else f'text("{kind}", s.words[{i}].as_str())'
    def press(s, words):
        s.views += 1; i = len(s.taps); s.taps.append(words); name = f'Tap{i}'
        if s.style == 'messages': return f'button_msg::<Screen, Msg>("{words}", Msg::{name})'
        if s.style == 'signals': return f'button("{words}", |s: &mut Screen| s.taps[{i}] += 1)'
        return f'button("{words}", |s: &mut Screen| {{ s.taps[{i}] += 1; s.words[{len(s.words) - 1}] = format!("{words} {{}}", s.taps[{i}]); }})'
    def group(s, kind, items):
        while len(items) > 8: items = [s.group('group', items[k:k + 8]) if len(items[k:k + 8]) > 1 else items[k] for k in range(0, len(items), 8)]
        s.views += 1; return f'group("{kind}", ({", ".join(items)},))'
    def part(s, p):
        kind = p.get('kind') or p.get('pattern') or p.get('component') or 'part'
        if p.get('parts'): return s.group(kind, [s.part(q) for q in p['parts']])
        if p.get('pattern') == 'button' or p.get('role') == 'action': return s.press(p['name'])
        return s.text(kind, p['name'])
    def component(s, c, i):
        body = s.group(c['layout']['direction'], [s.text('title', c['name'])] + [s.part(p) for p in c['parts']] + ([s.press(c['name'])] if c['role'] == 'action' else []))
        name = f"{c['id'].replace('-', '_')}_{i}"; s.names.append(name)
        s.fns.append(f'fn {name}(s: &Screen) -> impl View<Screen> + use<> {{ {body} }}' if s.style == 'generic' else f'fn {name}(s: &Screen) -> AnyView<Screen> {{ {body}.any() }}')
    def out(s):
        i = 0
        while s.views < s.want: c = model[(i * 7) % len(model)]; s.component(c, i); i += 1
        body = s.group('screen', [f'{n}(s)' for n in s.names]); word = 'Signal<String>' if s.style == 'signals' else 'String'
        head = {'generic': 'use views::{App, View, button, group, text};', 'closures': 'use views::{AnyView, App, View, button, group, text};', 'messages': 'use views::{AnyView, App, Update, View, button_msg, group, text};', 'signals': 'use views::{AnyView, App, Signal, View, bound, button, group};'}[s.style]
        t = ['//! Written by gen.py. Do not edit.', head, '', f'struct Screen {{ words: Vec<{word}>, taps: Vec<u32> }}']
        if s.style == 'messages':
            t += ['#[derive(Clone)]', f'enum Msg {{ {", ".join(f"Tap{k}" for k in range(len(s.taps)))} }}', 'impl Update<Msg> for Screen { fn update(&mut self, m: Msg) { match m {'] + [f'    Msg::Tap{k} => {{ self.taps[{k}] += 1; self.words[0] = format!("{w} {{}}", self.taps[{k}]); }}' for k, w in enumerate(s.taps)] + ['} } }']
        t += s.fns + [f'const WORDS: [&str; {len(s.words)}] = {json.dumps(s.words, ensure_ascii=False)};', f'fn screen(s: &Screen) -> impl View<Screen> + use<> {{ {body} }}']
        make = 'Signal::new(w.to_string())' if s.style == 'signals' else 'w.to_string()'
        t += [f'fn main() {{ let mut a = App::new(Screen {{ words: WORDS.iter().map(|w| {make}).collect(), taps: vec![0; {len(s.taps)}] }}, screen); let b = a.tree.find("action")[0]; let hit = a.{"press_only" if s.style == "signals" else "press"}(b); println!("{{}} {{}} {{}}", a.tree.live(), hit, a.state.taps.iter().sum::<u32>()); }}']
        return '\n'.join(t) + '\n'

def crate(name, source):
    d = here / 'screens' / name; (d / 'src').mkdir(parents=True); (d / 'src/main.rs').write_text(source)
    (d / 'Cargo.toml').write_text(f'[package]\nname = "{name}"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\npublish.workspace = true\n\n[dependencies]\nviews = {{ path = "../../views" }}\n')
shutil.rmtree(here / 'screens', ignore_errors=True)
crate('screen-none', '//! Written by gen.py: a screen of one word, for what everything else costs.\nuse views::{App, text};\nfn main() { let a = App::new((), |(): &()| text("label", "nothing")); println!("{}", a.tree.live()); }\n')
for want in (200, 800):
    for style in STYLES:
        w = Write(style, want); src = w.out(); crate(f'screen-{style}-{want}', src); print(style, want, 'views', w.views, 'components', len(w.names), 'buttons', len(w.taps), 'lines', src.count('\n'))

# Depth: each component holds a title, a button and the next component, as a page holds a panel that holds a card.
for deep in (12, 24, 48, 96):
    for style in ('generic', 'closures'):
        ret, end = ('impl View<Screen> + use<>', '') if style == 'generic' else ('AnyView<Screen>', '.any()')
        t = ['//! Written by gen.py. Do not edit.', 'use views::{AnyView, App, View, button, group, text};' if style == 'closures' else 'use views::{App, View, button, group, text};', 'struct Screen { words: Vec<String>, taps: Vec<u32> }']
        for i in range(deep):
            inner = f'level_{i + 1}(s)' if i + 1 < deep else 'text("label", "end")'
            t.append(f'fn level_{i}(s: &Screen) -> {ret} {{ group("column", (text("title", s.words[{i}].as_str()), button("Press {i}", |s: &mut Screen| s.taps[{i}] += 1), {inner})){end} }}')
        t.append(f'fn main() {{ let mut a = App::new(Screen {{ words: (0..{deep}).map(|i| format!("Level {{i}}")).collect(), taps: vec![0; {deep}] }}, level_0); let b = a.tree.find("action")[0]; println!("{{}} {{}}", a.tree.live(), a.press(b)); }}')
        crate(f'deep-{style}-{deep:03}', '\n'.join(t) + '\n')
