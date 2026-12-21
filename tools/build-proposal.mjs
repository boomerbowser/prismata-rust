#!/usr/bin/env node
// Builds proposal/index.html, the single-page reading copy of the design
// proposal and development plan, from the Markdown files in docs/.
//
//   node prismata-rust/tools/build-proposal.mjs
//
// The Markdown files are the source. This page is generated; do not edit it.
// markdown-it is taken from the prismata-preview checkout beside this folder.

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
// markdown-it from the design system site's checkout (sites/design-system since 9 December 2026).
const require = createRequire(join(root, '..', 'sites', 'design-system', 'package.json'));
const MarkdownIt = require('markdown-it');

const DOCS = [
  ['Design proposal', [
    ['overview', 'Overview', 'docs/design/00-overview.md'],
    ['architecture', 'Architecture', 'docs/design/01-architecture.md'],
    ['materials', 'Materials and rendering', 'docs/design/02-materials-and-rendering.md'],
    ['motion', 'Motion', 'docs/design/03-motion.md'],
    ['platform', 'Platform integration', 'docs/design/04-platform-integration.md'],
    ['components', 'Components', 'docs/design/05-components.md'],
    ['screens', 'Screens and blocks', 'docs/design/06-screens-and-blocks.md'],
    ['feedback', 'Sound and haptics', 'docs/design/07-sound-and-haptics.md'],
    ['accessibility', 'Accessibility and text', 'docs/design/08-accessibility-and-text.md'],
    ['quality', 'Robustness and quality', 'docs/design/09-robustness-and-quality.md'],
    ['disposition', 'All 284 entries', 'docs/disposition.md'],
    ['exports', 'Asks of core', 'docs/export-needs.md'],
  ]],
  ['Development plan', [
    ['plan', 'The plan', 'docs/development-plan.md'],
    ['core4', 'What core 4.0 changes', 'docs/core-4.0-gap.md'],
    ['entries', 'Work entries', 'docs/handoff-entries.md'],
  ]],
  ['Reference', [
    ['brief', 'The brief', 'docs/requirements.md'],
  ]],
];

const routeOf = new Map();
for (const [, docs] of DOCS) for (const [route, , file] of docs) routeOf.set(basename(file), route);

const md = new MarkdownIt({ html: false, linkify: false, typographer: false });
const escape = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const slug = (s) => s.toLowerCase().replace(/<[^>]+>/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');

const figures = {
  layers: readFileSync(join(here, 'figures', 'layers.html'), 'utf8'),
  forms: readFileSync(join(here, 'figures', 'forms.html'), 'utf8'),
};

function render(route, file) {
  let text = readFileSync(join(root, file), 'utf8');
  if (route === 'brief') text = '# The brief\n\n' + text.slice(text.indexOf('## The brief of 2 December 2026'));
  // The one Mermaid graph is drawn as a figure here; the Markdown keeps it for other readers.
  text = text.replace(/```mermaid[\s\S]*?```/g, 'FIGURE-LAYERS');
  let html = md.render(text);

  const headings = [];
  html = html.replace(/<h([1-4])>([\s\S]*?)<\/h\1>/g, (_, level, inner) => {
    const id = `${route}--${slug(inner)}`;
    if (level === '2') headings.push([id, inner.replace(/<[^>]+>/g, '')]);
    return `<h${level} id="${id}">${inner}</h${level}>`;
  });
  html = html.replace(/<a href="([^"]+)">([\s\S]*?)<\/a>/g, (_, href, inner) => {
    if (/^https?:/.test(href)) return `<a href="${href}" target="_blank" rel="noopener">${inner}</a>`;
    const target = routeOf.get(basename(href.split('#')[0]));
    if (target && !/^\.\.\/(prismata-|\.\.)/.test(href) && !href.includes('prismata-sister')) return `<a href="#${target}">${inner}</a>`;
    return `<span class="path">${inner}</span>`;
  });
  html = html.replace(/<table>/g, '<div class="table"><table>').replace(/<\/table>/g, '</table></div>');
  html = html.replace(/<p>FIGURE-LAYERS<\/p>/, figures.layers);
  if (route === 'overview') html = html.replace(/(<h2 id="overview--1-the-brief)/, figures.forms + '$1');

  const title = (html.match(/<h1[^>]*>([\s\S]*?)<\/h1>/) || [])[1] || route;
  const onPage = headings.length > 2
    ? `<nav class="on-page" aria-label="In this section"><span>In this section</span>${headings.map(([id, t]) => `<button type="button" data-jump="${id}">${t}</button>`).join('')}</nav>`
    : '';
  html = html.replace(/<\/h1>/, `</h1>${onPage}`);
  return { html, title };
}

const sections = [];
const nav = [];
const options = [];
for (const [group, docs] of DOCS) {
  nav.push(`<p class="group">${group}</p><ul>`);
  options.push(`<optgroup label="${escape(group)}">`);
  for (const [route, label, file] of docs) {
    const { html } = render(route, file);
    sections.push(`<section id="${route}" class="doc"${route === 'overview' ? '' : ' hidden'}>${html}</section>`);
    nav.push(`<li><a href="#${route}" data-route="${route}">${label}</a></li>`);
    options.push(`<option value="${route}">${escape(label)}</option>`);
  }
  nav.push('</ul>');
  options.push('</optgroup>');
}

const css = readFileSync(join(here, 'figures', 'page.css'), 'utf8');
const page = `<title>Prismata Rust Proposal</title>
<meta name="claude:search" content="The design proposal and development plan for Prismata Rust, a Rust component library for a design system. A long reading page with a section list: design chapters, a disposition of every catalogue entry, export needs, the plan, its work entries and what core 4.0 changes. A technical specification and implementation plan.">
<meta name="claude:viewport-fit-sides" content="cover">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Manrope:wght@400;500;650;750&family=JetBrains+Mono:wght@400;600&display=swap">
<style>
${css}
</style>
<div class="shell">
  <aside class="rail">
    <p class="mark">Prismata Rust</p>
    <p class="status">Design proposal and development plan · 2 December 2026 · for Meridian Digital · decisions D-1 to D-11 confirmed</p>
    <nav aria-label="Sections">${nav.join('')}</nav>
  </aside>
  <div class="picker">
    <label for="doc-select">Section</label>
    <select id="doc-select">${options.join('')}</select>
  </div>
  <main>
${sections.join('\n')}
  </main>
</div>
<script>
(function () {
  var docs = Array.prototype.slice.call(document.querySelectorAll('section.doc'));
  var links = Array.prototype.slice.call(document.querySelectorAll('a[data-route]'));
  var select = document.getElementById('doc-select');
  var routes = docs.map(function (d) { return d.id; });
  function show(scroll) {
    var route = location.hash.slice(1);
    if (routes.indexOf(route) < 0) route = 'overview';
    docs.forEach(function (d) { d.hidden = d.id !== route; });
    links.forEach(function (a) {
      if (a.dataset.route === route) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
    });
    select.value = route;
    if (scroll) window.scrollTo(0, 0);
  }
  window.addEventListener('hashchange', function () { show(true); });
  select.addEventListener('change', function () { location.hash = select.value; });
  document.addEventListener('click', function (event) {
    var jump = event.target.closest('[data-jump]');
    if (!jump) return;
    var target = document.getElementById(jump.dataset.jump);
    if (target) target.scrollIntoView({ block: 'start' });
  });
  show(false);
})();
</script>
`;

mkdirSync(join(root, 'proposal'), { recursive: true });
writeFileSync(join(root, 'proposal', 'index.html'), page);
console.log(`proposal/index.html: ${sections.length} sections, ${(page.length / 1024).toFixed(0)} KB`);
