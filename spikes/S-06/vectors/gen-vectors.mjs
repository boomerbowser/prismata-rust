// Spike S-06: conformance vectors generated from @prismata/core's own JavaScript.
//
// Throwaway spike code (handoff-entries.md, S phase). It requires core's modules
// read-only from the design-system checkout beside this folder, feeds them
// seeded, deliberately hostile inputs, and writes what they return. The files it
// writes are the proposed shape of export need X-2: core would run this (or its
// successor) in its own build and publish `tokens/conformance/*.json`.
//
//   node spikes/S-06/vectors/gen-vectors.mjs [path to core's repository]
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
import { writeFileSync, mkdirSync, readFileSync, existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const here = dirname(fileURLToPath(import.meta.url));
// core's repository: the argument, else the workspace's core/ (since 9 December 2026),
// else the older prismata-design-system/ folder. Still expects core/ inside it.
const designSystem = resolve(process.argv[2] || ['../../../../core', '../../../../prismata-design-system']
  .map((p) => join(here, p)).find((p) => existsSync(join(p, 'core/package.json'))) || join(here, '../../../../core'));
const require = createRequire(join(designSystem, 'core/package.json'));

const preferences = require('./assets/core/preferences.js');
const palette = require('./assets/core/palette.js');
const state = require('./assets/core/state.js');
const resolver = require('./assets/prismata.js');
const flat = require('./tokens/prismata.json');
const corePackage = JSON.parse(readFileSync(join(designSystem, 'core/package.json'), 'utf8'));
let commit = 'unknown';
try { commit = execFileSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: designSystem }).toString().trim(); } catch { /* not a checkout */ }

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

// The resolver's elevation-scaled shadows, rgba composites and scaled durations:
// the subset of resolve() that is arithmetic rather than a copied token.
const compositeKeys = [
  '--pr-shadow-contact', '--pr-shadow-cast', '--pr-shadow-content', '--pr-shadow-panel', '--pr-shadow-float',
  '--pr-atmosphere-one', '--pr-atmosphere-two', '--pr-atmosphere-glow', '--pr-acrylic-fill', '--pr-glass-fill',
  '--pr-content-fill', '--pr-focus-feather-1', '--pr-focus-feather-2', '--pr-focus-feather-3', '--pr-focus-feather-4',
  '--pr-focus-shadow', '--pr-edge', '--pr-rim', '--pr-control-edge',
  '--pr-press', '--pr-state', '--pr-spatial', '--pr-exit', '--pr-material', '--pr-liquid', '--pr-flow', '--pr-departure',
];
files['resolver.composites'] = range(80, (i) => {
  const input = i < 12
    ? { palette: Object.keys(flat.palettes)[i % 6], elevation: [60, 150][i % 2], translucency: [35, 85][(i >> 1) % 2] }
    : preferenceInput();
  const mode = pick(['light', 'dark', 'dark', 'system', undefined, 'Dark']);
  const out = call(() => {
    const t = resolver.resolve(input, mode);
    return Object.fromEntries(compositeKeys.map((k) => [k, t[k]]));
  });
  return { input: enc([input, mode]), output: out };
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

// Maths, bit for bit. The ports call cbrt, pow, exp, sin, cos, atan2 and hypot; whether
// a Rust maths backend returns V8's bits is the question S-06 must answer before
// "the port matches exactly" can be promised. Inputs span the ranges the ports use.
const bitsOf = (x) => { const v = new DataView(new ArrayBuffer(8)); v.setFloat64(0, x); return v.getBigUint64(0).toString(16).padStart(16, '0'); };
const mathCases = [];
const addMath = (fn, args) => mathCases.push({ fn, args: args.map(bitsOf), out: bitsOf(Math[fn](...args)) });
for (let i = 0; i < 400; i++) addMath('cbrt', [rand() < 0.8 ? rand() : between(-1e3, 1e3)]);
for (let i = 0; i < 400; i++) addMath('pow', [between(0, 1.3), 2.4]);
for (let i = 0; i < 400; i++) addMath('pow', [rand(), 1 / 2.4]);
for (let i = 0; i < 400; i++) addMath('pow', [between(-0.2, 1.2), 3]);
for (let i = 0; i < 400; i++) addMath('exp', [between(-60, 5)]);
for (let i = 0; i < 400; i++) addMath('sin', [between(0, 2 * Math.PI)]);
for (let i = 0; i < 400; i++) addMath('cos', [between(0, 2 * Math.PI)]);
for (let i = 0; i < 400; i++) addMath('atan2', [between(-0.4, 0.4), between(-0.4, 0.4)]);
for (let i = 0; i < 400; i++) addMath('hypot', [between(-0.4, 0.4), between(-0.4, 0.4)]);
files['math.bits'] = mathCases;

// ---------- write ----------
const outDir = join(here, 'out');
mkdirSync(outDir, { recursive: true });
for (const [name, cases] of Object.entries(files)) {
  const doc = {
    function: name,
    core: { package: corePackage.name, version: corePackage.version, commit },
    generator: 'prismata-rust/spikes/S-06/vectors/gen-vectors.mjs',
    seed: '0x5eed0006',
    encoding: 'JSON; undefined, NaN, Infinity and -0 tagged as {"$undefined":true} and {"$f64":"..."}; throws as {"$throws":name,"message":...}',
    cases,
  };
  writeFileSync(join(outDir, `${name}.json`), JSON.stringify(doc, null, 1) + '\n');
  console.log(`${name}: ${cases.length} cases`);
}
