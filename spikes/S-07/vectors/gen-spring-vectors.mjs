// Spike S-07: conformance vectors for core/assets/core/spring.js, in S-06's format
// (docs/spikes/S-06-generation.md §7). Throwaway spike code; core read only.
//
//   node spikes/S-07/vectors/gen-spring-vectors.mjs [path to core's repository]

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
const spring = require('./assets/core/spring.js');
const recipes = require('./tokens/motion-recipes.json');
const corePackage = JSON.parse(readFileSync(join(designSystem, 'core/package.json'), 'utf8'));
let commit = 'unknown';
try { commit = execFileSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: designSystem }).toString().trim(); } catch { /* not a checkout */ }

let seedState = 0x5eed0007;
function rand() {
  seedState |= 0; seedState = (seedState + 0x6d2b79f5) | 0;
  let t = Math.imul(seedState ^ (seedState >>> 15), 1 | seedState);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const pick = (xs) => xs[Math.floor(rand() * xs.length)];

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
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, enc(x)]));
  return v;
}

const files = {};

// Every recipe: its spring through every function, and the displacement at
// 41 evenly spaced times across its settle time and beyond it.
// The three continuous indicators loop on an easing and carry no spring (S-07 finding).
files['spring.recipes'] = recipes.recipes.filter((r) => r.spring).map((r) => {
  const s = r.spring;
  const settle = spring.settleTime(s);
  const times = Array.from({ length: 41 }, (_, k) => (k * settle * 1.25) / 40 / 1000);
  return {
    input: enc({ id: r.id, spring: { stiffness: s.stiffness, damping: s.damping, mass: s.mass }, duration: r.duration, times }),
    output: enc({
      normalised: spring.normaliseSpring(s),
      dampingRatio: spring.dampingRatio(s),
      settleTime: settle,
      overshoots: spring.overshoots(s),
      peakOvershoot: spring.peakOvershoot(s),
      toPlatform: spring.toPlatform(s),
      samples: times.map((t) => spring.sampleSpring(s, t)),
      authored: { dampingRatio: s.dampingRatio, platform: s.platform },
    }),
  };
});

// Hostile springs and times.
const junk = [undefined, null, NaN, Infinity, -Infinity, 0, -0, -1, '', '180', true, [], {}];
const springCase = (i) => {
  if (i < 6) {
    return [
      { stiffness: 100, damping: 20, mass: 1 },   // zeta exactly 1
      { stiffness: 400, damping: 40, mass: 1 },   // zeta exactly 1
      { stiffness: 64, damping: 32, mass: 4 },    // zeta exactly 1, mass not 1
      { stiffness: 180, damping: 0, mass: 1 },    // undamped: never settles
      { stiffness: 180, damping: 200, mass: 1 },  // strongly over-damped
      null,
    ][i];
  }
  const s = {};
  for (const k of ['stiffness', 'damping', 'mass']) if (rand() < 0.85) s[k] = rand() < 0.6 ? rand() * 2000 * (k === 'mass' ? 0.005 : 1) : pick(junk);
  return s;
};
files['spring.hostile'] = Array.from({ length: 60 }, (_, i) => {
  const s = springCase(i);
  const t = i < 6 ? 0.25 : pick([0, -1, NaN, Infinity, null, undefined, '0.1', 0.016, 0.5, 2, 1e-9]);
  return {
    input: enc({ spring: s, t }),
    output: enc({
      normalised: spring.normaliseSpring(s),
      dampingRatio: spring.dampingRatio(s),
      sample: spring.sampleSpring(s, t),
      settleTime: spring.settleTime(s),
      peakOvershoot: spring.peakOvershoot(s),
      toPlatform: spring.toPlatform(s),
    }),
  };
});

const outDir = join(here, 'out');
mkdirSync(outDir, { recursive: true });
for (const [name, cases] of Object.entries(files)) {
  writeFileSync(join(outDir, `${name}.json`), JSON.stringify({
    function: name,
    core: { package: corePackage.name, version: corePackage.version, commit },
    generator: 'prismata-rust/spikes/S-07/vectors/gen-spring-vectors.mjs',
    seed: '0x5eed0007',
    encoding: 'As S-06: JSON; undefined, NaN, Infinity and -0 tagged; throws as {"$throws":...}',
    cases,
  }, null, 1) + '\n');
  console.log(`${name}: ${cases.length} cases`);
}
