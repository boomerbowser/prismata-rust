// Spike S-06: conformance vectors generated from @prismata/core's own JavaScript.
//
// Throwaway spike code (handoff-entries.md, S phase). It requires core's modules
// read-only from the design-system checkout beside this folder, feeds them
// seeded, deliberately hostile inputs, and writes what they return. The files it
// writes are the proposed shape of export need X-2: core would run this (or its
// successor) in its own build and publish `tokens/conformance/*.json`.
//
//   node crates/prismata-core/vectors/gen-core-vectors.mjs <unpacked @prismata/core package> <out dir> <npm integrity>
//
// Run by `cargo xtask verify-conformance`, never by hand. Brought into
// prismata-core by plan entry F-03 from the throwaway spikes S-06 and S-07.
//
// Encoding. JSON cannot carry every JavaScript value, and the hostile inputs are
// exactly the ones it cannot carry, so four values are tagged:
//   {"$undefined": true}      undefined (a missing key is simply absent)
//   {"$f64": "NaN" | "Infinity" | "-Infinity" | "-0"}
// Every other number is written by JSON.stringify, which emits the shortest
// decimal that round-trips to the same double, so a reader that parses
// correctly recovers the exact bits.
// A call that throws is recorded as {"$throws": "<ErrorName>", "message": "..."}.

import { createRequire } from 'node:module';
import { writeFileSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const corePackageDir = resolve(process.argv[2]);
const outDir = resolve(process.argv[3]);
const integrity = process.argv[4] || 'unknown';
const require = createRequire(join(corePackageDir, 'package.json'));

const preferences = require('./assets/core/preferences.js');
const palette = require('./assets/core/palette.js');
const state = require('./assets/core/state.js');
const modality = require('./assets/core/modality.js');
const presets = require('./assets/core/presets.js');
const fidelity = require('./assets/core/fidelity.js');
const resolver = require('./assets/prismata.js');
const flat = require('./tokens/prismata.json');
const corePackage = JSON.parse(readFileSync(join(corePackageDir, 'package.json'), 'utf8'));

// ---------- seeded randomness (mulberry32) ----------
let seedState = 0x5eed0006;
function rand() {
  seedState |= 0; seedState = (seedState + 0x6d2b79f5) | 0;
  let t = Math.imul(seedState ^ (seedState >>> 15), 1 | seedState);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const pick = (xs) => xs[Math.floor(rand() * xs.length)];
const between = (lo, hi) => lo + rand() * (hi - lo);
const hex6 = () => '#' + Math.floor(rand() * 0x1000000).toString(16).padStart(6, '0').toUpperCase();

// ---------- encoding ----------
function enc(v) {
  if (v === undefined) return { $undefined: true };
  if (typeof v === 'number') {
    if (Number.isNaN(v)) return { $f64: 'NaN' };
    if (v === Infinity) return { $f64: 'Infinity' };
    if (v === -Infinity) return { $f64: '-Infinity' };
    if (Object.is(v, -0)) return { $f64: '-0' };
    return v;
  }
  if (Array.isArray(v)) return v.map(enc);
  if (v && typeof v === 'object') {
    const out = {};
    for (const [k, x] of Object.entries(v)) out[k] = enc(x);
    return out;
  }
  return v;
}
function call(fn) {
  try { return enc(fn()); } catch (e) { return { $throws: e.constructor.name, message: e.message }; }
}

// ---------- hostile value pools ----------
const junk = [undefined, null, true, false, NaN, Infinity, -Infinity, -0, 0, '', ' ', 'abc', '12', ' 12 ',
  '0x10', '1e2', '-5', 'Infinity', '\n7\t', [], [5], ['5'], {}, { valueOf: undefined }];
// A value for a ranged preference: its own boundaries, just past them, inside, far outside, or junk.
function rangedValue([lo, hi]) {
  return pick([
    lo, hi, lo - 1e-9, hi + 1e-9, lo - 1, hi + 1, between(lo, hi), between(lo, hi),
    between(-1000, 1000), -between(0, 1e6), between(hi, 1e9), String(between(lo, hi)),
    String(Math.round(between(lo, hi))), Number.MAX_VALUE, -Number.MAX_VALUE, Number.MIN_VALUE, pick(junk),
  ]);
}
const generatedEntry = palette.generatePalette({ seed: '#2A7F62', name: 'Vector' });
function preferenceInput() {
  if (rand() < 0.06) return pick([undefined, null, 0, 'light', [], true]);
  const out = {};
  for (const [key, range] of Object.entries(preferences.RANGES)) if (rand() < 0.8) out[key] = rangedValue(range);
  for (const [key, allowed] of Object.entries(preferences.CHOICES)) {
    if (rand() < 0.7) out[key] = pick([...allowed, ...allowed, 'Light', 'DARK', '', null, 1, true]);
  }
  if (rand() < 0.5) out.atmosphereStyle = pick([...preferences.ATMOSPHERE_STYLES, 'Aurora', '', null, 3]);
  for (const key of ['reduced', 'reduceMotion']) if (rand() < 0.7) out[key] = pick([true, false, 'true', 1, 0, null]);
  if (rand() < 0.8) {
    out.palette = pick([...Object.keys(flat.palettes), ...Object.keys(flat.palettes), 'Prism', 'unknown', '',
      'constructor', 'toString', '__proto__', 'hasOwnProperty', null, 7, generatedEntry,
      { modes: { light: { primary: '#000000', surface: '#ffffff' } } },
      { modes: { light: { primary: '#000000', surface: '#ffffff' }, dark: { primary: 1, surface: '#000000' } } },
      { modes: { light: { primary: '#000000', surface: '#ffffff' }, dark: { primary: '#ffffff', surface: '#000000' } } }]);
  }
  if (rand() < 0.15) out.unknownKey = 'dropped';
  return out;
}
const range = (n, f) => Array.from({ length: n }, (_, i) => f(i));

// ---------- the vectors ----------
const files = {};
const defaultsBare = { ...flat.default };
const defaultsNamed = { ...flat.default, palettes: Object.fromEntries(Object.keys(flat.palettes).map((k) => [k, true])) };

// preferences.normalisePreferences, with and without a palette table in the defaults
// (the two branches the function has for a string palette). The `palettes` key the
// function copies from `defaults` into its result is removed from the recorded output.
files['preferences.normalise'] = range(80, (i) => {
  const input = preferenceInput();
  const named = i % 2 === 0;
  const out = call(() => {
    const r = preferences.normalisePreferences(input, named ? defaultsNamed : defaultsBare);
    delete r.palettes; return r;
  });
  return { input: enc(input), defaults: named ? 'named' : 'bare', output: out };
});

// The resolver's own normaliser (prismata.js `normalize`), which coerces differently.
files['resolver.normalize'] = range(80, () => {
  const input = preferenceInput();
  return { input: enc(input), output: call(() => resolver.normalize(input)) };
});

// preferences.resolveDuration
const durationBases = [0, -0, 1, 120, 213.33, 293.33, 1400, 5000, 5001, 1e6, -120, NaN, Infinity, null, undefined, '', '120', ' 1e3 ', [], [7], true];
const speeds = [1, 0.25, 0.24, 2, 2.01, 0.5, 0, -1, NaN, Infinity, null, undefined, '', '0.5', '2', [], true, 1e-300];
files['preferences.resolveDuration'] = range(80, () => {
  const base = rand() < 0.5 ? pick(durationBases) : between(0, 6000);
  const speed = rand() < 0.5 ? pick(speeds) : between(0.1, 3);
  const reduce = pick([true, false, false, 'true', 1, null, undefined]);
  return { input: enc([base, speed, reduce]), output: call(() => preferences.resolveDuration(base, speed, reduce)) };
});

// resolve(value, mode): every custom property, in core's order. The same
// seeded inputs the F-03 first slice compared a 27-key subset of.
files['resolver.resolve'] = range(80, (i) => {
  const input = i < 12
    ? { palette: Object.keys(flat.palettes)[i % 6], elevation: [60, 150][i % 2], translucency: [35, 85][(i >> 1) % 2] }
    : preferenceInput();
  const mode = pick(['light', 'dark', 'dark', 'system', undefined, 'Dark']);
  return { input: enc([input, mode]), output: call(() => resolver.resolve(input, mode)) };
});

// palette.contrast
files['palette.contrast'] = range(60, (i) => {
  const a = i < 4 ? ['#000000', '#FFFFFF', '#fff', '777'][i] : hex6();
  const b = i < 4 ? ['#FFFFFF', '#000000', '#000', '#777777'][i] : hex6();
  return { input: [a, b], output: call(() => palette.contrast(a, b)) };
});

// palette.generatePalette
const seeds = ['#000000', '#FFFFFF', '#808080', '#7F7F80', '#FF0000', '#00FF00', '#0000FF', '#FFFF00', '#00FFFF',
  '#7338EF', '#2A7F62', 'abc', '#ABC', ' #12ab9f ', 'zz', '', '#12345', '#1234567'];
files['palette.generatePalette'] = range(60, (i) => {
  const options = { seed: i < seeds.length ? seeds[i] : hex6() };
  if (i >= seeds.length) {
    if (rand() < 0.3) options.companion = hex6();
    if (rand() < 0.3) options.glow = hex6();
    if (rand() < 0.5) options.tint = pick([0, 1, 0.35, -1, 2, NaN, '0.5', null, between(0, 1)]);
    if (rand() < 0.2) options.name = 'Named';
  }
  if (i === 56) delete options.seed;
  if (i === 57) options.companion = 'nope';
  return { input: enc(options), output: call(() => palette.generatePalette(options)) };
});

// state
const flagValues = [true, false, undefined, null, 0, 1, '', 'false', 'true', 'page', 'step'];
files['state.resolveIndicator'] = range(60, (i) => {
  if (i === 0) return { input: enc(null), output: call(() => state.resolveIndicator(null)) };
  const flags = {};
  for (const k of ['busy', 'current', 'pressed', 'selected', 'checked']) if (rand() < 0.6) flags[k] = pick(flagValues);
  return { input: enc(flags), output: call(() => state.resolveIndicator(flags)) };
});
files['state.resolveFieldState'] = range(50, (i) => {
  if (i === 0) return { input: enc(undefined), output: call(() => state.resolveFieldState(undefined)) };
  const flags = {};
  for (const k of ['invalid', 'required', 'focused']) if (rand() < 0.6) flags[k] = pick(flagValues);
  return { input: enc(flags), output: call(() => state.resolveFieldState(flags)) };
});
files['state.rangeProgress'] = range(60, (i) => {
  if (i === 0) return { input: enc(null), output: call(() => state.rangeProgress(null)) };
  const num = () => (rand() < 0.6 ? between(-200, 200) : pick([0, -0, NaN, Infinity, -Infinity, null, undefined, '', '50', [], true]));
  const r = { min: num(), max: num(), value: num() };
  if (i < 6) Object.assign(r, [{ min: 0, max: 0, value: 0 }, { min: 0, max: 100, value: 50 }, { min: 10, max: 0, value: 5 },
    { min: 0, max: 100, value: 150 }, { min: 0, max: 100, value: -1 }, { min: 0, max: 3, value: 1 }][i - 0] || {});
  return { input: enc(r), output: call(() => state.rangeProgress(r)) };
});



// modality: what a key press says about how the person is interacting. A DOM
// element cannot be written to JSON, so each target is recorded as the fields
// isTextEntry reads, and the element is built from them.
function element(desc) {
  if (!desc || typeof desc !== 'object') return desc;
  return {
    nodeType: desc.nodeType,
    tagName: desc.tagName,
    isContentEditable: desc.isContentEditable,
    getAttribute: (name) => (name === 'type' ? (desc.type === undefined ? null : desc.type) : null),
  };
}
const targets = [null, undefined, { nodeType: 3 }, { nodeType: 1, tagName: 'DIV' },
  { nodeType: 1, tagName: 'DIV', isContentEditable: true }, { nodeType: 1, tagName: 'TEXTAREA' },
  { nodeType: 1, tagName: 'INPUT' }, { nodeType: 1, tagName: 'INPUT', type: 'TEXT' },
  { nodeType: 1, tagName: 'INPUT', type: 'checkbox' }, { nodeType: 1, tagName: 'INPUT', type: 'search' },
  { nodeType: 1, tagName: 'INPUT', type: 'range' }, { nodeType: 1, tagName: 'BUTTON' },
  { nodeType: 1, tagName: 'input', type: 'text' }, { nodeType: 1, tagName: 'INPUT', type: 'datetime-local' }];
files['modality.isTextEntry'] = targets.map((t) => ({ input: enc(t), output: call(() => modality.isTextEntry(element(t))) }));
const keys = ['Tab', 'F6', 'F10', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'PageUp',
  'PageDown', 'Enter', ' ', 'Escape', 'a', 'A', 'Shift', 'Control', 'F5', 'Backspace', 'tab', 'arrowup', ''];
files['modality.modalityForKey'] = range(90, (i) => {
  const event = { key: i < keys.length ? keys[i] : pick(keys) };
  for (const m of ['metaKey', 'ctrlKey', 'altKey']) if (i >= keys.length && rand() < 0.25) event[m] = true;
  if (i >= keys.length && rand() < 0.1) event.shiftKey = true;
  event.target = i < keys.length ? null : pick(targets);
  const live = { ...event, target: element(event.target) };
  return { input: enc(event), output: call(() => modality.modalityForKey(live)) };
});

// presets: each material preset's keyframes from the travel and depth tokens.
const presetNames = [...presets.PRESETS, 'unknown', '', 'Frost'];
files['presets.presetKeyframes'] = range(90, (i) => {
  const name = i < presetNames.length ? presetNames[i] : pick(presets.PRESETS);
  const measured = i < presetNames.length ? { travel: 24, depth: 50 } : (rand() < 0.1 ? pick([null, undefined, 0, 'x']) : {});
  if (measured && typeof measured === 'object') {
    if (i >= presetNames.length) {
      if (rand() < 0.9) measured.travel = pick([0, 5, 24, 30, 50, -10, 12.5, 1e-7, 1e21, NaN, Infinity, '30', null, true, []]);
      if (rand() < 0.9) measured.depth = pick([0, 50, 6, -1, 33.333, NaN, '50', undefined]);
      if (rand() < 0.5) measured.anchored = pick([true, false, 1, 0, 'yes', '', null]);
      if (rand() < 0.5) measured.from = pick(['left', 'right', 'top', 'bottom', 'diagonal', '', null, 3]);
      if (rand() < 0.4) measured.softFlow = pick([true, false, 1, '']);
    }
  }
  return { input: enc([name, measured]), output: call(() => presets.presetKeyframes(name, measured)) };
});
files['presets.travelRole'] = [...presets.PRESETS, 'unknown', ''].map((n) => ({ input: n, output: call(() => presets.travelRole(n)) }));
files['presets.squash'] = range(40, (i) => {
  const pair = i < 6 ? [[0.9, 1.1], [1.045, 0.965], [0.99, 1.015], [1, 1], [2, 0.5], [0, 1]][i] : [between(0.5, 1.5), between(0.5, 1.5)];
  return { input: enc(pair), output: call(() => presets.squash(pair[0], pair[1])) };
});

// fidelity.resolveFidelity: the tier a scope renders at, from the request,
// the product's device rules and the device's signals.
const gpus = ['ANGLE (Apple, Apple M2 Pro, OpenGL 4.1)', 'Google SwiftShader', 'llvmpipe (LLVM 15.0.7)', 'Microsoft Basic Render Driver',
  'Adreno (TM) 640', 'Mali-G78', 'NVIDIA GeForce RTX 4070', 'SOFTWARE adapter', '', 7, null];
const platforms = ['Android', 'iOS', 'macOS', 'Windows', 'Linux', 'android', 'Chrome OS', '', 3];
const models = ['Pixel 6 Pro', 'Pixel 6a', 'SM-A515F', 'AFTMM', 'iPhone', '', undefined];
function signalsCase() {
  if (rand() < 0.07) return pick([null, undefined, 0, 'x', [], true]);
  const sg = {};
  if (rand() < 0.6) sg.gpu = pick(gpus);
  if (rand() < 0.6) sg.platform = pick(platforms);
  if (rand() < 0.4) sg.model = pick(models);
  if (rand() < 0.5) sg.mobile = pick([true, false, 1, 'true', null]);
  if (rand() < 0.5) sg.deviceMemory = pick([0.5, 1, 2, 3, 4, 8, NaN, null, '2', undefined]);
  if (rand() < 0.5) sg.cores = pick([1, 2, 4, 6, 8, 16, NaN, null, '4']);
  if (rand() < 0.3) sg.saveData = pick([true, false, 'yes', 1]);
  if (rand() < 0.3) sg.brands = pick([['Google Chrome', 'Chromium'], ['Microsoft Edge'], [], ['Opera', 7], 'Chromium', null]);
  if (rand() < 0.15) sg.reducedTransparency = pick([true, false, 'true']);
  if (rand() < 0.15) sg.forcedColors = pick([true, false, 1]);
  return sg;
}
const whens = [
  {}, { platform: 'Android' }, { platform: 'android' }, { platform: '/^and/i' }, { platform: '/^and/' },
  { model: '/^Pixel 6/' }, { model: ['/^Pixel/', 'AFTMM'] }, { gpu: '/adreno|mali/i' }, { mobile: true }, { mobile: 'true' },
  { brand: 'chromium' }, { brand: '/edge/i' }, { maxDeviceMemory: 4 }, { minDeviceMemory: 4 }, { maxCores: 4 }, { minCores: 8 },
  { maxDeviceMemory: '4' }, { platform: 'Android', maxCores: 4 }, { unknownKey: 1 }, { gpu: '/(/' }, { gpu: '/x/q' },
  { gpu: '/mali/gi' }, { platform: 3 }, { platform: null }, [], 'when', 0, null, { model: /re/.source }];
function rulesCase() {
  if (rand() < 0.08) return pick([null, undefined, 'rules', {}, 3]);
  return range(Math.floor(rand() * 4), () => {
    if (rand() < 0.08) return pick([null, 0, 'rule', []]);
    const rule = { when: pick(whens), tier: pick(['lite', 'full', 'baseline', 'auto', 'Lite', '', undefined]) };
    if (rand() < 0.3) rule.name = pick(['slow phones', '', 0, 'TV sticks', 7]);
    if (rand() < 0.1) delete rule.when;
    return rule;
  });
}
// Hand-written cases that reach every branch, then seeded random ones.
const pixel = { platform: 'Android', model: 'Pixel 6 Pro', mobile: true, gpu: 'Mali-G78', deviceMemory: 8, cores: 8, brands: ['Google Chrome', 'Chromium'] };
const lite = (when, extra) => ({ requested: 'auto', signals: { ...pixel, ...extra }, rules: [{ when, tier: 'lite', name: 'case' }] });
const fidelityCases = [
  undefined, null, {}, { requested: 'auto' }, { requested: 'full' }, { requested: 'lite' },
  lite({ platform: 'Android' }), lite({ platform: 'android' }), lite({ platform: 'iOS' }), lite({ platform: '/^and/i' }), lite({ platform: '/^and/' }),
  lite({ model: '/^Pixel 6/' }), lite({ model: ['/^iPhone/', 'pixel 6 pro'] }), lite({ gpu: '/adreno|mali/i' }), lite({ mobile: true }), lite({ mobile: 'true' }),
  lite({ brand: 'chromium' }), lite({ brand: '/edge/i' }), lite({ maxDeviceMemory: 8 }), lite({ minDeviceMemory: 16 }), lite({ maxCores: 4 }), lite({ minCores: 8 }),
  lite({ maxDeviceMemory: 4 }, { deviceMemory: null }), lite({ maxDeviceMemory: 4 }, { deviceMemory: undefined }), lite({ maxDeviceMemory: '10' }),
  lite({ unknownKey: 1 }), lite({ gpu: '/(/' }), lite({ gpu: '/x/q' }), lite({ gpu: '/mali/gi' }), lite({ brand: 'x' }, { brands: 'Chromium' }),
  lite([]), lite(['x']), lite('w'), lite(0), { requested: 'auto', signals: { mobile: true, cores: 4 } }, { requested: 'auto', signals: { mobile: true, cores: '4' } },
  { requested: 'full', rules: [{ when: {}, tier: 'baseline' }] }, { requested: 'baseline', rules: [{ when: {}, tier: 'lite' }] },
  { requested: 'full', signals: { forcedColors: true }, rules: [{ when: {}, tier: 'lite' }] }, { requested: 'auto', effects: 'opaque' },
];
files['fidelity.resolveFidelity'] = range(160, (i) => {
  if (i < fidelityCases.length) return { input: enc(fidelityCases[i]), output: call(() => fidelity.resolveFidelity(fidelityCases[i])) };
  const options = {};
  if (rand() < 0.95) options.requested = pick(['auto', 'auto', 'auto', 'auto', 'full', 'full', 'lite', 'baseline', 'Auto', null]);
  if (rand() < 0.85) options.signals = signalsCase();
  if (rand() < 0.7) options.rules = rulesCase();
  if (rand() < 0.2) options.effects = pick(['opaque', 'full', 'reduced', '', null]);
  return { input: enc(options), output: call(() => fidelity.resolveFidelity(options)) };
});

// ---------- added for core 4.0 (U-1) ----------
// Appended after every earlier file, so the shared seeded stream gives those
// files the same inputs it gave them before.
const motionRecipes = require('./tokens/motion-recipes.json').recipes;

// state.overlayFor: every overlay, against every panel and some hostile ones.
const overlayChoices = [...state.OVERLAYS, 'Glimmer', 'mirage', '', null, undefined, 3, {}];
const panels = ['frost', 'resin', 'haze', 'stone', 'plastic', '', null, undefined, 'Frost'];
files['state.overlayFor'] = overlayChoices.flatMap((o) => panels.map((p) => ({ input: enc([o, p]), output: call(() => state.overlayFor(o, p)) })));

// state.stateFamilyFor: every override row, every name in the lists, unknown
// names and components.
const familyCases = [];
for (const [id, own] of Object.entries(state.COMPONENT_STATE_OVERRIDES)) {
  for (const name of Object.keys(own)) familyCases.push([id, name], ['button', name]);
}
for (const name of Object.keys(state.STATE_NAME_DEFAULTS)) familyCases.push(['button', name]);
familyCases.push(['button', 'no-such-state'], ['', ''], ['dialog', 'open'], ['no-such-component', 'hover'],
  ['button', 'constructor'], ['constructor', 'hover'], ['button', 'Hover'], ['dialog', 'toString']);
files['state.stateFamilyFor'] = familyCases.map(([id, name]) => ({ input: enc([id, name]), output: call(() => state.stateFamilyFor(id, name)) }));
files['state.STATE_FAMILIES'] = [{ input: enc(null), output: enc([...state.STATE_FAMILIES]) }];

// presets.parseShadow and formatShadow: what resolve() writes, and hostile CSS.
const shadowSamples = [];
for (const palette of ['prism', 'graphite', 'ember']) {
  for (const mode of ['light', 'dark']) {
    const t = resolver.resolve({ palette, elevation: 60 + Math.floor(rand() * 90) }, mode);
    for (const key of Object.keys(t)) if (/shadow|glass/.test(key) && !/contact|cast/.test(key)) shadowSamples.push(t[key]);
  }
}
shadowSamples.push('none', '', null, undefined, 0, 'inset 0 1px 0 #fff', '0 0 4px #ABC8', '1px 2px 3px 4px #11223344',
  'inset 2px 2px rgb(1 2 3 / 0.5)', '0 0 0 rgba(1, 2)', 'rgba(255,0,0,.5) 1px 1px', 'insetx 1px 2px #000', '0 0 calc(2px) red',
  '1px 1px 1px rgb(0, 0, 0), , 2px 2px', '((,)) 1px', '1e1px -.5px 3.px #0000', 'x y z #12345678');
files['presets.parseShadow'] = shadowSamples.map((css) => ({ input: enc(css), output: call(() => presets.parseShadow(css)) }));
files['presets.formatShadow'] = shadowSamples.map((css) => ({ input: enc(css), output: call(() => presets.formatShadow(presets.parseShadow(css))) }));

// presets.alignShadows and mixShadows: lists of resolved shadows.
files['presets.alignShadows'] = range(40, () => {
  const lists = range(1 + Math.floor(rand() * 4), () => pick(shadowSamples));
  return { input: enc(lists), output: call(() => presets.alignShadows(lists)) };
});
files['presets.mixShadows'] = range(40, () => {
  const lists = [pick(shadowSamples), pick(shadowSamples)];
  const t = pick([0, 1, 0.5, between(-1, 2), NaN]);
  return { input: enc([lists, t]), output: call(() => { const [a, b] = presets.alignShadows(lists); return presets.mixShadows(a, b, t); }) };
});

// presets.materialFrames: every recipe against resolved lists, as motion.js
// reads them, in a few palettes, modes and elevations; then hostile ones.
const shadowSets = [];
for (const [palette, mode, elevation] of [['prism', 'light', 125], ['prism', 'dark', 125], ['graphite', 'dark', 60], ['fog', 'light', 150]]) {
  const t = resolver.resolve({ palette, elevation }, mode);
  shadowSets.push({ rest: t['--pr-button-default-shadow'] || t['--pr-shadow-float'], convex: t['--pr-button-hover-shadow'], dipped: t['--pr-button-pressed-shadow'], content: t['--pr-shadow-content'], panel: t['--pr-shadow-panel'], float: t['--pr-shadow-float'] });
}
const frameCases = [];
motionRecipes.forEach((recipe, i) => frameCases.push([recipe, shadowSets[i % shadowSets.length]]));
const pressRecipe = motionRecipes.find((r) => r.id === 'press');
frameCases.push([null, shadowSets[0]], [undefined, shadowSets[0]], [{}, shadowSets[0]], [{ tracks: {} }, shadowSets[0]],
  [pressRecipe, null], [pressRecipe, undefined], [pressRecipe, {}], [pressRecipe, 3],
  [{ tracks: { depth: ['float', 'nowhere', 'flat'] }, keyframes: [{ offset: 0 }, {}, 5] }, shadowSets[1]],
  [{ tracks: { bend: [{ state: 'convex' }, { state: 'dipped', amount: '0.5' }, null] }, keyframes: [{}, {}, {}] }, shadowSets[2]],
  [{ tracks: { tint: 'abc' }, keyframes: [{}, {}] }, shadowSets[3]], [{ tracks: { tint: [1] } }, shadowSets[0]]);
// The element's own shading, where a movement rests (core 5.5): a surface's own list, none, an empty one, and one that is no list.
const own = [shadowSets[1].panel, 'none', '', shadowSets[2].dipped, 5];
motionRecipes.forEach((recipe, i) => frameCases.push([recipe, shadowSets[i % shadowSets.length], own[i % own.length]]));
frameCases.push([pressRecipe, shadowSets[0], null], [pressRecipe, shadowSets[0], undefined], [{ tracks: { tint: [1] } }, shadowSets[0], own[0]],
  [{ tracks: { depth: ['flat', 'float', 'flat'] }, keyframes: [{}, {}, {}] }, shadowSets[1], own[0]], [{ tracks: { depth: ['float'] }, keyframes: [{}] }, shadowSets[1], own[0]], [{ tracks: { depth: ['flat', 'nowhere', 'float'] }, keyframes: [{}, {}, {}] }, shadowSets[1], own[0]]);
// The shading an interrupted movement had reached (core 5.9), with and without the element's own.
motionRecipes.forEach((recipe, i) => frameCases.push([recipe, shadowSets[i % shadowSets.length], i % 2 ? own[i % own.length] : null, own[(i + 1) % own.length]]));
frameCases.push([pressRecipe, shadowSets[0], own[0], null], [pressRecipe, shadowSets[0], own[0], undefined], [{ tracks: { tint: [1, 0] }, keyframes: [{}, {}] }, shadowSets[0], own[0], own[3]]);
files['presets.materialFrames'] = frameCases.map((c) => ({ input: enc(c), output: call(() => presets.materialFrames(...c)) }));
files['presets.partWayFrame'] = [...motionRecipes, null, undefined, {}, 'press', { partWay: 0 }].map((recipe) => ({ input: enc(recipe), output: call(() => presets.partWayFrame(recipe)) }));

// ---------- write ----------
mkdirSync(outDir, { recursive: true });
for (const [name, cases] of Object.entries(files)) {
  const doc = {
    function: name,
    core: { package: corePackage.name, version: corePackage.version, integrity },
    engine: `node ${process.version} ${process.platform}-${process.arch}`,
    generator: 'crates/prismata-core/vectors/gen-core-vectors.mjs',
    seed: '0x5eed0006',
    encoding: 'JSON; undefined, NaN, Infinity and -0 tagged as {"$undefined":true} and {"$f64":"..."}; throws as {"$throws":name,"message":...}',
    cases,
  };
  writeFileSync(join(outDir, `${name}.json`), JSON.stringify(doc, null, 1) + '\n');
  console.log(`${name}: ${cases.length} cases`);
}
