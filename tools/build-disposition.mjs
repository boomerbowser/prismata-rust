#!/usr/bin/env node
// Builds docs/disposition.md from tools/disposition.txt and core's catalogue.
// Fails if an entry of core's catalogue has no disposition, if a disposition
// names an entry core does not have, or if a line is malformed.
//
//   node prismata-rust/tools/build-disposition.mjs [path to prismata-design-system]
//
// Planning tool only. It writes nothing outside prismata-rust/docs/.

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
// core's repository: the argument, else the workspace's core/ (since 9 December 2026),
// else the older prismata-design-system/ folder.
const core = resolve(process.argv[2] ?? (['core', 'prismata-design-system'].map((d) => join(root, '..', d))
  .find((d) => existsSync(join(d, 'core', 'package.json'))) ?? join(root, '..', 'core')));
console.error(`core: ${core}`);
const catalogueDir = join(core, 'core', 'tokens', 'catalogue');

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
const version = JSON.parse(readFileSync(join(core, 'core', 'package.json'), 'utf8')).version;
let commit = 'unknown';
try { commit = execFileSync('git', ['-C', core, 'rev-parse', '--short', 'HEAD'], { encoding: 'utf8' }).trim(); } catch { /* not a checkout */ }

const count = (d) => [...rows.values()].filter((r) => r.disposition === d).length;
const cell = (value, regular) => (value === '=' ? 'As regular' : value === '-' ? 'Not offered' : value || '').replace(/\|/g, '\\|');
const list = (value) => (Array.isArray(value) ? value : value ? [value] : []);

const out = [];
out.push('# Disposition: every catalogue entry in Prismata Rust');
out.push('');
out.push('**Generated. Do not edit.** Written by `tools/build-disposition.mjs` from');
out.push('`tools/disposition.txt` and core\'s catalogue. Change the text file and run the');
out.push('script. It fails if core has an entry this file lacks, or the reverse.');
out.push('');
out.push(`Core read: \`@prismata/core\` ${version}, \`prismata-design-system\` at \`${commit}\`.`);
out.push('');
out.push('| | Entries |');
out.push('|---|---|');
out.push(`| In core's catalogue | ${known.size} |`);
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
out.push('S-12; `applicability.md`).');

for (const category of categories) {
  out.push('');
  out.push(`## ${category.name} (${category.components.length})`);
  out.push('');
  const applicable = category.components.filter((c) => rows.get(c.id).disposition !== 'not-applicable');
  const not = category.components.filter((c) => rows.get(c.id).disposition === 'not-applicable');
  if (applicable.length) {
    out.push('| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |');
    out.push('|---|---|---|---|---|---|---|');
    for (const c of applicable) {
      const r = rows.get(c.id);
      const tag = r.disposition === 'build' ? '' : ` *(${r.disposition})*`;
      const coreCell = `${list(c.surface).join(', ') || '—'} · ${list(c.motion).join(', ') || '—'}`;
      out.push(`| \`${c.id}\`${tag} | \`${r.type}\` · ${CRATES[r.crate].replace('prismata-', '')} | ${cell(r.compact)} | ${cell(r.regular)} | ${cell(r.room)} | ${cell(r.native) === 'Not offered' ? '—' : cell(r.native)} | ${coreCell} |`);
    }
  }
  if (not.length) {
    out.push('');
    out.push('Not applicable (ruled 2 December 2026, S12-1):');
    out.push('');
    for (const c of not) out.push(`- \`${c.id}\`: ${rows.get(c.id).compact}`);
  }
}
out.push('');

writeFileSync(join(root, 'docs', 'disposition.md'), out.join('\n'));
console.log(`docs/disposition.md: ${known.size} entries from core ${version} (${commit}); ` +
  `${count('build')} built, ${count('re-expressed')} re-expressed, ${count('delegated')} delegated, ${count('not-applicable')} not applicable.`);
