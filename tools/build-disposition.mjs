#!/usr/bin/env node
// Builds docs/disposition.md from tools/disposition.txt, core's catalogue and
// core's component model. Fails if an entry of core's catalogue or model has no
// disposition, if a disposition names an entry core does not have, if the
// catalogue and the model disagree on the entries, or if a line is malformed.
//
// Reads the @prismata/core tarball the workspace pins (target/core/<version>/,
// fetched by `cargo xtask fetch`), or core's repository when its path is given:
//
//   node prismata-rust/tools/build-disposition.mjs [path to core's repository]
//
// Planning tool only. It writes nothing outside prismata-rust/docs/.

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { corePackage, coreRepo } from './core-package.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
// The pinned release, as Cargo.toml records it.
const manifest = readFileSync(join(root, 'Cargo.toml'), 'utf8');
const pin = manifest.match(/\[workspace\.metadata\.prismata\.core\]\s*version = "([^"]+)"\s*integrity = "([^"]+)"/);
const pinned = pin && join(root, 'target', 'core', pin[1], 'package');
const fromTarball = !process.argv[2] && pinned && existsSync(join(pinned, 'package.json'));
if (!process.argv[2] && !fromTarball) {
  console.error('The pinned @prismata/core tarball is not fetched. Run `cargo xtask verify-font`, or give the path to core\'s repository.');
  process.exit(1);
}
const core = fromTarball ? null : coreRepo(process.argv[2]);
const packageDir = fromTarball ? pinned : corePackage(core);
console.error(`core: ${packageDir}`);
const catalogueDir = join(packageDir, 'tokens', 'catalogue');

const DISPOSITIONS = new Set(['build', 're-expressed', 'delegated', 'not-applicable']);
const CRATES = { ui: 'prismata-ui', charts: 'prismata-charts', media: 'prismata-media', commerce: 'prismata-commerce', editor: 'prismata-editor', blocks: 'prismata-blocks' };

const errors = [];
const fail = (message) => errors.push(message);

// Core's catalogue, in its own order.
const categories = readdirSync(catalogueDir).filter((f) => f.endsWith('.json')).sort().map((file) => {
  const data = JSON.parse(readFileSync(join(catalogueDir, file), 'utf8'));
  return { file, name: data.name, components: data.components };
});
const known = new Map();
for (const category of categories) for (const c of category.components) known.set(c.id, c);

// Core's component model: each entry's role and its availability per system.
const SYSTEMS = ['windows', 'linux', 'macos', 'ios', 'android', 'tv'];
const AVAILABILITY = new Set(['prismata', 'native-styled', 'native-substitute', 'platform-only', 'not-applicable']);
const modelDir = join(packageDir, 'tokens', 'components');
const model = new Map();
for (const file of readdirSync(modelDir).filter((f) => f.endsWith('.json') && !['index.json', 'patterns.json'].includes(f))) {
  const data = JSON.parse(readFileSync(join(modelDir, file), 'utf8'));
  for (const list of Object.values(data)) {
    if (!Array.isArray(list)) continue;
    for (const entry of list) if (entry && entry.id) model.set(entry.id, entry);
  }
}
for (const id of known.keys()) if (!model.has(id)) fail(`"${id}" is in core's catalogue and not in its component model`);
for (const id of model.keys()) if (!known.has(id)) fail(`"${id}" is in core's component model and not in its catalogue`);
for (const [id, entry] of model) {
  for (const system of SYSTEMS) {
    const value = entry.availability?.[system];
    if (!AVAILABILITY.has(value)) fail(`"${id}": the model's availability on ${system} is "${value}", not a B-8 value`);
  }
}

// The dispositions.
const rows = new Map();
const text = readFileSync(join(here, 'disposition.txt'), 'utf8');
text.split('\n').forEach((line, index) => {
  if (!line.trim() || line.startsWith('#')) return;
  const cells = line.split('|').map((cell) => cell.trim());
  const at = `disposition.txt:${index + 1}`;
  if (cells.length !== 8) return fail(`${at}: expected 8 cells, found ${cells.length}`);
  const [id, type, crate, disposition, compact, regular, room, native] = cells;
  if (!known.has(id)) return fail(`${at}: "${id}" is not in core's catalogue`);
  if (rows.has(id)) return fail(`${at}: "${id}" appears twice`);
  if (!DISPOSITIONS.has(disposition)) return fail(`${at}: unknown disposition "${disposition}"`);
  if (disposition === 'not-applicable') {
    if (!compact) fail(`${at}: a not-applicable entry needs its reason`);
  } else {
    if (!/^[A-Z][A-Za-z0-9]+$/.test(type)) fail(`${at}: "${type}" is not a type name`);
    if (!CRATES[crate]) fail(`${at}: unknown crate "${crate}"`);
    if (!regular || regular === '=') fail(`${at}: the regular form must be stated`);
    if (!compact) fail(`${at}: the compact form must be stated`);
    if (!room) fail(`${at}: the room form must be stated, or "-"`);
  }
  rows.set(id, { id, type, crate, disposition, compact, regular, room, native });
});
for (const id of known.keys()) if (!rows.has(id)) fail(`"${id}" is in core's catalogue and has no disposition`);

const types = new Map();
for (const row of rows.values()) {
  if (row.disposition === 'not-applicable') continue;
  if (types.has(row.type)) fail(`type ${row.type} is used by both "${types.get(row.type)}" and "${row.id}"`);
  types.set(row.type, row.id);
}

if (errors.length) {
  console.error(errors.join('\n'));
  console.error(`\n${errors.length} problem(s). docs/disposition.md was not written.`);
  process.exit(1);
}

// What was read.
const version = JSON.parse(readFileSync(join(packageDir, 'package.json'), 'utf8')).version;
let commit = 'unknown';
if (core) {
  try { commit = execFileSync('git', ['-C', core, 'rev-parse', '--short', 'HEAD'], { encoding: 'utf8' }).trim(); } catch { /* not a checkout */ }
}

const count = (d) => [...rows.values()].filter((r) => r.disposition === d).length;

// What S-12's ruled disposition amounts to in B-8's terms, per system. A
// re-expressed entry is still Prismata's own; the delegated one is the
// system's control in Prismata's place; a room form ruled "not offered"
// (S12-3) is not applicable on a television. 29 of the 45 were ruled back in (P3-3).
const RULING = { build: 'S12-4', 're-expressed': 'S12-2', delegated: 'S12-2', 'not-applicable': 'S12-1' };
function availability(row, system) {
  if (row.disposition === 'not-applicable') return { value: 'not-applicable', ruling: RULING[row.disposition] };
  if (row.disposition === 'delegated') return { value: 'native-substitute', ruling: RULING[row.disposition] };
  if (system === 'tv' && row.room === '-') return { value: 'not-applicable', ruling: 'S12-3' };
  return { value: 'prismata', ruling: RULING[row.disposition] };
}
const departures = [];
for (const [id, row] of rows) {
  for (const system of SYSTEMS) {
    const ours = availability(row, system);
    const theirs = model.get(id).availability[system];
    if (ours.value !== theirs) departures.push({ id, system, ours: ours.value, theirs, ruling: ours.ruling });
  }
}
const cell = (value, regular) => (value === '=' ? 'As regular' : value === '-' ? 'Not offered' : value || '').replace(/\|/g, '\\|');
const list = (value) => (Array.isArray(value) ? value : value ? [value] : []);

const out = [];
out.push('# Disposition: every catalogue entry in Prismata Rust');
out.push('');
out.push('**Generated. Do not edit.** Written by `tools/build-disposition.mjs` from');
out.push('`tools/disposition.txt` and core\'s catalogue. Change the text file and run the');
out.push('script. It fails if core has an entry this file lacks, or the reverse.');
out.push('');
out.push(fromTarball
  ? `Core read: \`@prismata/core\` ${version}, the npm tarball the workspace pins (integrity \`${pin[2]}\`).`
  : `Core read: \`@prismata/core\` ${version}, core's repository at \`${commit}\`.`);
out.push('');
out.push('| | Entries |');
out.push('|---|---|');
out.push(`| In core's catalogue and component model | ${known.size} |`);
out.push(`| Built as a component with device forms | ${count('build')} |`);
out.push(`| Re-expressed as a platform mechanic, still with a status | ${count('re-expressed')} |`);
out.push(`| Delegated to the operating system's own control | ${count('delegated')} |`);
out.push(`| Not applicable, with a reason | ${count('not-applicable')} |`);
out.push('');
out.push('The forms are defined in `design/05-components.md` §1: **compact** is a');
out.push('compact touch screen, **regular** a pointer or hardware keyboard, **room** a');
out.push('television. Surface and motion are core\'s own assignments for the entry,');
out.push('copied from the catalogue so the two can be read together. Meridian ruled');
out.push('every disposition and every form as written on 2 December 2026 (plan entry');
out.push('S-12; `applicability.md`), and on 23 December 2026 put 29 television forms back');
out.push('that had been left out (P3-3).');
out.push('');
out.push('**Availability (B-8).** Since 4.0 the component model gives each entry an');
out.push('availability per system. The last section lists every place where what S-12');
out.push('ruled amounts to something other than the model\'s value: each is a register');
out.push('entry this library proposes to core through P-3, citing its ruling. Mapping a');
out.push('ruled disposition into B-8 terms is bookkeeping; changing one is Meridian\'s.');

for (const category of categories) {
  out.push('');
  out.push(`## ${category.name} (${category.components.length})`);
  out.push('');
  const applicable = category.components.filter((c) => rows.get(c.id).disposition !== 'not-applicable');
  const not = category.components.filter((c) => rows.get(c.id).disposition === 'not-applicable');
  if (applicable.length) {
    out.push('| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |');
    out.push('|---|---|---|---|---|---|---|');
    for (const c of applicable) {
      const r = rows.get(c.id);
      const tag = r.disposition === 'build' ? '' : ` *(${r.disposition})*`;
      const coreCell = `${list(c.surface).join(', ') || '—'} · ${list(c.motion).join(', ') || '—'}`;
      out.push(`| \`${c.id}\`${tag} | \`${r.type}\` · ${CRATES[r.crate].replace('prismata-', '')} · ${model.get(c.id).role} | ${cell(r.compact)} | ${cell(r.regular)} | ${cell(r.room)} | ${cell(r.native) === 'Not offered' ? '—' : cell(r.native)} | ${coreCell} |`);
    }
  }
  if (not.length) {
    out.push('');
    out.push('Not applicable (ruled 2 December 2026, S12-1):');
    out.push('');
    for (const c of not) out.push(`- \`${c.id}\`: ${rows.get(c.id).compact}`);
  }
}
const exceptions = [...rows.values()].filter((r) => r.room.includes('Exception:'));
out.push('');
out.push(`## Exceptions on a television (${exceptions.length})`);
out.push('');
out.push('What a remote or a television cannot do, listed as Meridian asked (P3-3). Everything');
out.push('else these entries do has a form above.');
out.push('');
out.push('| Entry | What a person cannot do there |');
out.push('|---|---|');
for (const r of exceptions) out.push(`| \`${r.id}\` | ${r.room.split('Exception:')[1].trim()} |`);
out.push('');
out.push('## Register entries to propose (P-3)');
out.push('');
const bySystem = (system) => departures.filter((d) => d.system === system);
out.push('| System | Entries whose availability differs from the model |');
out.push('|---|---|');
for (const system of SYSTEMS) out.push(`| \`${system}\` | ${bySystem(system).length} |`);
out.push('');
out.push('| Entry | System | Model | Ruled here | Ruling |');
out.push('|---|---|---|---|---|');
for (const d of departures) out.push(`| \`${d.id}\` | ${d.system} | ${d.theirs} | ${d.ours} | ${d.ruling} |`);
out.push('');

writeFileSync(join(root, 'docs', 'disposition.md'), out.join('\n'));
console.log(`docs/disposition.md: ${known.size} entries from core ${version}${fromTarball ? ' (pinned tarball)' : ` (${commit})`}; ${departures.length} register entries to propose; ` +
  `${count('build')} built, ${count('re-expressed')} re-expressed, ${count('delegated')} delegated, ${count('not-applicable')} not applicable.`);
