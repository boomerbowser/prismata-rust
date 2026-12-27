// The baseline's boards as lists of shapes, for `cargo xtask verify-appearance`.
//
// It runs the page functions of the builder that draws them in Sketch, with Sketch
// replaced by plain objects, so no position and no value of a board is typed here. The
// builder and its record are read at the pinned tag and are not changed. What it writes
// stays in target/ and is never committed.
//
//   node tools/boards.mjs BUILD_JS SEED_JSON SURFACE_RECIPES_JSON OUT
//
// A button is as wide as its label, and Sketch measured the labels. Their widths are in
// the documents, which are too large to fetch for them, so they are kept in
// docs/conformance/board-words.json. After a new tag, read them again from a checkout of
// core, whose git objects alone are read:
//
//   node tools/boards.mjs --words CORE_CHECKOUT TAG
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import vm from 'node:vm';
const WORDS = resolve(fileURLToPath(import.meta.url), '../../docs/conformance/board-words.json');
if (process.argv[2] === '--words') {
  const [core, tag] = process.argv.slice(3);
  const git = (path) => execFileSync('git', ['-C', core, 'show', `${tag}:${path}`], { maxBuffer: 1 << 28 });
  const dir = mkdtempSync(`${tmpdir()}/boards-`), widths = {};
  // core's own reader of the documents, which needs no Sketch
  const { readSketch } = await import(pathToFileURL(resolve(core, 'baseline/tools/extract-record.mjs')));
  const walk = (l) => { if (l._class === 'text') { const s = l.attributedString, f = s.attributes?.[0]?.attributes?.MSAttributedStringFontAttribute?.attributes; (widths[s.string] ??= {})[f?.size ?? 0] = l.frame.width; } (l.layers || []).forEach(walk); };
  for (const doc of ['01 Foundations', '04 Actions and inputs']) { writeFileSync(`${dir}/b.sketch`, git(`baseline/Prismata Baseline/${doc}.sketch`)); readSketch(`${dir}/b.sketch`).pages.forEach(walk); }
  rmSync(dir, { recursive: true });
  const asked = JSON.parse(readFileSync(WORDS, 'utf8')).words;
  const words = Object.fromEntries(Object.keys(asked).sort().map((w) => [w, widths[w]]));
  writeFileSync(WORDS, JSON.stringify({ about: "How wide Sketch set the words on the baseline's boards, by size, read from its documents by tools/boards.mjs --words.", tag, words }, null, 1) + '\n');
  process.exit();
}
const { words: widths } = JSON.parse(readFileSync(WORDS, 'utf8'));
const [builder, record, recipes, out] = process.argv.slice(2);
const show = (path) => readFileSync(path, 'utf8');
const seed = JSON.parse(show(record));
const bends = JSON.parse(show(recipes)).fidelity.baseline.bend;

class Rectangle { constructor(x, y, width, height) { Object.assign(this, { x, y, width, height }); } }
class Node {
  constructor(o) { const { style, parent, ...rest } = o; Object.assign(this, rest); this.layers = []; this.transform = {}; this.style = mkStyle(style); this.parent = parent; parent?.layers?.push(this);
    this.sketchObject = { setHasClippingMask: () => { this.mask = true; } }; }
  adjustToFit() {}
  remove() { const a = this.parent.layers; a.splice(a.indexOf(this), 1); }
  set index(i) { const a = this.parent.layers; a.splice(a.indexOf(this), 1); a.splice(i, 0, this); }
}
function mkStyle(s) { return { opacity: 1, ...(s || {}), corners: { ...(s?.corners || {}) }, syncWithSharedStyle(sh) { Object.assign(this, structuredClone({ ...sh.style })); } }; }
class ShapePath extends Node { constructor(o) { super(o); this.kind = 'shape'; } }
ShapePath.ShapeType = { Oval: 'Oval' };
class Group extends Node { constructor(o) { super(o); this.kind = 'group'; } }
class Text extends Node {
  constructor(o) { super(o); this.kind = 'text'; }
  adjustToFit() {
    const by = widths[this.text], wide = by?.[this.style.fontSize] ?? Object.values(by || {})[0];
    if (wide == null) throw new Error(`board-words.json has no width for "${this.text}"; see the top of tools/boards.mjs`);
    // a board's label is in the document at its frame's width, which the builder made 44pt wider
    this.frame = this.name === 'measure' ? new Rectangle(0, 0, wide - 44, this.frame.height) : new Rectangle(this.frame.x, this.frame.y, wide, this.frame.height);
  }
}
const box = vm.createContext({ console, structuredClone, NSHomeDirectory: () => '', NSString: {}, NSData: {}, NSFileManager: {}, require: () => ({ ShapePath, Rectangle, Text, Group, Artboard: Group, Document: {}, SymbolMaster: {}, Swatch: {} }) });
const weights = seed.typography.weights;
vm.runInContext(show(builder).replace(/^(export default|module\.exports)/gm, '//') + `
;globalThis.go = (seed) => { SEED = seed; GRAIN = 'grain';
  Object.keys(seed.palettes).forEach((p) => MODES.forEach((m) => layerStylesFor(p, m).forEach((q) => { LS[q.name] = q; })));
  const scale = seed.typography.scale.concat(Array.of({ name: 'label', size: 16, leading: 1.3, tracking: 0, weight: seed.typography.weights.label }));
  MODES.forEach((m) => scale.forEach((st) => { const w = st.weight || weightOf(st.name); TS['Type/' + cap(m) + '/' + st.name] = { style: { fontSize: st.size, lineHeight: Math.round(st.size * st.leading * 100) / 100, kerning: Math.round(st.tracking * st.size * 100) / 100, textColor: col('prism', m, 'text').sketch, fontAxes: { Weight: { value: w, id: 0 } } } }; }));
  overlayPickingBoards = () => 0;
  return { pageComponents, pageCombinations, pageOverlays, appScene, materialPlate, plasticGround, dialogPlate, overlayLayer, button, text, defaultOverlay }; };`, box);
const B = box.go(seed);
const page = () => new Group({ name: 'page' });
const pages = [page(), page(), page()];
B.pageCombinations({}, pages[0]); B.pageOverlays({}, pages[1]); B.pageComponents({}, pages[2]);

// Sketch's sigma for an outer shadow's blur, as the builder converts it. An inner layer's is
// half its blur: 0.435 draws a pressed button's edge 2.2 levels off, and a half 0.9.
const K = 0.435;
const hex = (h) => { h = typeof h === 'string' ? h : h.color; return [1, 3, 5, 7].map((i) => (h.length > i ? parseInt(h.slice(i, i + 2), 16) / 255 : 1)); };
const fill = (f) => {
  if (typeof f === 'string') return { kind: 'solid', colour: hex(f) };
  if (f.fillType === 'Color') return { kind: 'solid', colour: hex(f.color) };
  if (f.fillType === 'Pattern') return { kind: 'grain' };
  const g = f.gradient, a = g.stops[0].position, z = g.stops.at(-1).position;
  // Sketch trims a gradient to its first and last stops, then places the stops along the rest.
  return { kind: g.gradientType.toLowerCase(), from: [g.from.x, g.from.y], to: [g.to.x, g.to.y], aspect: g.aspectRatio ?? 1, stops: g.stops.map((s) => ({ at: a + s.position * (z - a), colour: hex(s.color) })) };
};
const lerpBend = (name, side) => { const t = bends[name], k = ['strength', 'band', 'falloff', 'softness'];
  if (side <= t[0].shortSide) return k.map((q) => t[0][q]);
  for (let i = 1; i < t.length; i++) if (side <= t[i].shortSide) { const u = (side - t[i - 1].shortSide) / (t[i].shortSide - t[i - 1].shortSide); return k.map((q) => t[i - 1][q] + (t[i][q] - t[i - 1][q]) * u); }
  return k.map((q) => t.at(-1)[q]); };
const distortion = (mat) => seed.palettes.prism.light.materials[mat].glass.distortion;
const materialOf = (b) => ['resin', 'frost'].find((m) => distortion(m) === b.distortion);
function flatten(node, out, clip, opacity, dx = 0, dy = 0, state = '') {
  if (node.kind === 'group') {
    // a group is placed by its frame; its own shapes start at 0, 0
    if (node.frame && node.parent?.kind) { dx += node.frame.x; dy += node.frame.y; }
    if (/^Button \/ /.test(node.name) && node.parent && !/palettes|Prism/.test(node.name)) state = ' ' + node.name.split(' / ')[2].toLowerCase();
    const o = opacity * (node.style.opacity ?? 1); let c = clip;
    for (const l of node.layers) { if (l.mask) c = { rect: [l.frame.x + dx, l.frame.y + dy, l.frame.width, l.frame.height], radius: l.style.corners.radii?.[0] ?? 0 }; else flatten(l, out, c, o, dx, dy, state); }
    return out;
  }
  const f = node.frame, rect = [f.x + dx, f.y + dy, f.width, f.height], s = node.style;
  // the loader's arc is a path: left out of the drawing and of the comparison
  if (/^Progress/.test(node.name)) { out.push({ op: 'text', text: '', rect, size: 1, line: 1, kerning: 0, weight: 400, align: 'left', colour: [0, 0, 0, 0], clip }); return out; }
  if (node.kind === 'text') { out.push({ op: 'text', text: node.text, rect, size: s.fontSize, line: s.lineHeight, kerning: s.kerning, weight: s.fontAxes.Weight.value, align: s.alignment || 'left', colour: hex(s.textColor), clip }); return out; }
  const sh = (inner) => (q) => ({ inner, x: q.x, y: q.y, sigma: q.blur * (inner ? 0.5 : K), spread: q.spread || 0, colour: hex(q.color) });
  const blur = (s.blurs || []).find((b) => b.blurType === 'Gaussian'), glass = (s.blurs || []).find((b) => b.blurType === 'Glass');
  const oval = node.shapeType === 'Oval', side = Math.min(f.width, f.height);
  out.push({ op: 'shape', name: node.name + (node.name === 'Shell' ? state : ''), rect, radius: Math.min(oval ? side / 2 : s.corners.radii?.[0] ?? 0, side / 2), opacity: opacity * (s.opacity ?? 1), fills: (s.fills || []).map(fill),
    border: s.borders?.[0] ? { colour: hex(s.borders[0].color), width: s.borders[0].thickness } : null,
    shadows: [...(s.shadows || []).map(sh(false)), ...(s.innerShadows || []).map(sh(true))].filter((l) => l.colour[3] > 0), feather: blur?.radius ?? 0,
    glass: glass ? { material: materialOf(glass), sigma: glass.radius, saturation: glass.saturation, brightness: glass.brightness, bend: lerpBend(materialOf(glass), side) } : null, clip });
  return out;
}
const slug = (n) => n.toLowerCase().replace(/ \/ /g, '-');
const boards = pages.flatMap((p) => p.layers).filter((b) => b.frame?.width && !/^Study/.test(b.name)).map((b) => ({ name: slug(b.name), size: [b.frame.width, b.frame.height], ops: flatten(b, [], null, 1, -b.frame.x, -b.frame.y) }));
writeFileSync(out, JSON.stringify(boards));
