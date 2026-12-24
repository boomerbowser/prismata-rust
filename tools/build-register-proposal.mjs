#!/usr/bin/env node
// Writes docs/register-proposal.json: what Prismata Rust proposes for core's platform registers (plan entry P-3).
// It reads the pinned registers' own text, this library's disposition and, for the television list that two libraries
// share, Prismata SwiftUI's. Core's own validator then judges the result. Nothing is written to core.
//   node tools/build-register-proposal.mjs [core checkout] [Prismata SwiftUI checkout]
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const core = resolve(process.argv[2] ?? join(root, '../core')), sister = resolve(process.argv[3] ?? join(root, '../swiftui'));
const tag = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^tag = "(.+)"/m)[1];
const show = (p) => execFileSync('git', ['-C', core, 'show', `${tag}:${p}`], { encoding: 'utf8', maxBuffer: 1 << 27 });
const systems = ['windows', 'linux', 'macos', 'ios', 'android', 'tv'];
const reviewed = { windows: 'Windows Server 2025', linux: 'GNOME 48 and KDE Plasma 6.3', macos: 'macOS 27', ios: 'iOS 27', android: 'Android 17', tv: 'tvOS 27 and Android TV 16' };

// --- Entries whose availability is not the default ---------------------------------------------------------------
const ours = {};
const text = readFileSync(join(root, 'docs/disposition.md'), 'utf8');
for (const [, id, system, to, ruling] of text.slice(text.indexOf('## Register entries')).matchAll(/^\| `([\w-]+)` \| (\w+) \| prismata \| ([\w-]+) \| (\S+) \|/gm)) (ours[system] ??= {})[id] = { to, ruling };
const theirs = new Set([...readFileSync(join(sister, 'docs/disposition.md'), 'utf8').matchAll(/^\| `([\w-]+)` \| ([^|]*\|){3} Not offered/gm)].map((m) => m[1]));
const everywhere = new Set(Object.keys(ours.ios));
const components = {}, differ = { onlyRust: [], onlySwiftUI: [], elsewhere: new Set() };
for (const s of systems) {
  components[s] = {};
  for (const [id, { to, ruling }] of Object.entries(ours[s])) {
    // A register speaks for every library. Prismata React Native builds `router-provider`, and it and Prismata SwiftUI keep
    // Prismata's own field on `native-select` and open the system's menu, which the `select-menu` service records.
    if (id === 'router-provider' || id === 'native-select') { differ.elsewhere.add(id); continue; }
    if (s === 'tv' && !everywhere.has(id) && !theirs.has(id)) { differ.onlyRust.push(id); continue; }
    const shared = s === 'tv' && !everywhere.has(id);
    components[s][id] = { availability: to, ruling: `Meridian, 2 December 2026 (Prismata Rust ${ruling})${shared ? '; Meridian, 21 December 2026 (Prismata SwiftUI D-6)' : ''}`, evidence: ['rust/docs/disposition.md', ...(shared ? ['swiftui/docs/disposition.md'] : [])], reviewedFor: reviewed[s] };
  }
}
for (const id of theirs) if (!ours.tv[id]) differ.onlySwiftUI.push(id);

differ.elsewhere = [...differ.elsewhere];

// --- Materials (S-14) ----------------------------------------------------------------------------------------------
const glass = (s) => ({ technique: 'native-adjusted', implementation: "Prismata's own over everything the library draws. Over content an application cannot read (a web page, a map, video, another toolkit's view), the system's thin blur beneath all of Prismata's paint", ruling: 'proposed; Meridian ruled the same for Prismata SwiftUI, 21 December 2026 (D-4)', evidence: ['rust/docs/spikes/S-14-native-materials.md', 'swiftui/docs/spikes/S-03-system-blur.md'], reviewedFor: s === 'tv' ? 'tvOS 27' : reviewed[s] });
const materials = Object.fromEntries(['macos', 'ios', 'tv'].map((s) => [s, { frost: glass(s), resin: glass(s) }]));

// --- Services (S-09) -----------------------------------------------------------------------------------------------
const tech = (replaces, fallback, where) => Object.entries(where).map(([s, implementation]) => [s, { implementation, replaces, fallback, evidence: ['rust/docs/spikes/S-09-platform-services.md'], reviewedFor: reviewed[s] }]);
const services = {
  'file-panel': tech('A file browser drawn by Prismata', 'The trigger says that files cannot be opened here', { windows: 'IFileOpenDialog, IFileSaveDialog', linux: 'The FileChooser portal', macos: 'NSOpenPanel, NSSavePanel', ios: 'UIDocumentPickerViewController', android: 'The storage access framework' }),
  'photo-picker': tech('A photo browser drawn by Prismata', 'The file panel', { macos: 'PHPickerViewController', ios: 'PHPickerViewController', android: 'The photo picker' }),
  'share-panel': tech('A share sheet drawn by Prismata', 'Copy to the clipboard', { windows: 'DataTransferManager', macos: 'NSSharingServicePicker', ios: 'UIActivityViewController', android: 'Intent.createChooser' }),
  'print-panel': tech('A print dialog drawn by Prismata', 'The trigger is not shown', { windows: 'PrintManager', linux: 'The Print portal', macos: 'NSPrintPanel', ios: 'UIPrintInteractionController', android: 'PrintManager' }),
  'menu-bar': tech('`menubar` drawn in the window', '`menubar` drawn in the window', { macos: "NSMenu, built from the component's own menu model" }),
  'select-menu': tech('The open list of `native-select`, and of `select` with 2 to 7 plain options (U8-2)', "Prismata's own list", { ios: "UIMenu, from Prismata's field", android: "The system's list popup, from Prismata's field" }),
};
for (const [, e] of services['select-menu']) { e.ruling = 'Meridian, 22 December 2026 (U8-2)'; e.evidence = ['rust/docs/requirements.md, U8-2']; }
const technologies = Object.fromEntries(systems.map((s) => [s, {}]));
for (const [id, list] of Object.entries(services)) for (const [s, e] of list) technologies[s][id] = e;

// --- Roles ---------------------------------------------------------------------------------------------------------
// Core's sentence stands unless a screen reader showed otherwise. `heard` says which ones were read aloud in a spike.
const heard = { windows: ['S-01', 'NVDA'], linux: ['S-01', 'Orca'], android: ['S-02', 'TalkBack'], tv: ['S-03', "TalkBack's television edition"] };
const spoken = new Set(['action', 'text-entry', 'overlay', 'status']);
const behind = 'What lies behind a modal one leaves the tree';
const better = {
  windows: {
    overlay: `UI Automation ControlType.Window with the dialog's title and question as its name and description; ControlType.Menu or ToolTip for those. ${behind}`,
    'text-entry': 'UI Automation ControlType.Edit with the Value and Text patterns, named by its label',
    choice: 'UI Automation ControlType.CheckBox, RadioButton or ComboBox with the Toggle or SelectionItem pattern; List and ListItem for a list that selects',
    toggle: 'UI Automation ControlType.Button with the Toggle pattern',
    range: 'UI Automation ControlType.Slider with the RangeValue pattern',
    status: 'UI Automation ControlType.StatusBar with LiveSetting Polite (Assertive when urgent), its words as its name; ControlType.ProgressBar with the RangeValue pattern',
    media: 'UI Automation ControlType.Image with a name; a decorative picture leaves the tree',
    chart: 'UI Automation ControlType.Image or Group whose name summarises the data, with a data grid alternative',
  },
  linux: {
    overlay: `AT-SPI ROLE_DIALOG with its title and question as name and description, ROLE_POPUP_MENU or ROLE_TOOL_TIP. ${behind}`,
    'text-entry': 'AT-SPI ROLE_ENTRY (ROLE_TEXT over several lines), editable, named by its label',
    choice: 'AT-SPI ROLE_CHECK_BOX, ROLE_RADIO_BUTTON or ROLE_COMBO_BOX; ROLE_LIST_BOX and ROLE_LIST_ITEM for a list that selects',
    toggle: 'AT-SPI ROLE_TOGGLE_BUTTON with its checked state',
    range: 'AT-SPI ROLE_SLIDER with the Value interface',
    status: 'AT-SPI ROLE_STATUS_BAR or ROLE_NOTIFICATION as a live region (ROLE_ALERT when urgent), its words as its name and never as its value; ROLE_PROGRESS_BAR or ROLE_LEVEL_BAR with the Value interface',
    media: 'AT-SPI ROLE_IMAGE with a name; a decorative picture leaves the tree',
    chart: 'AT-SPI ROLE_IMAGE with a name that summarises the data, and a table alternative',
  },
  android: {
    action: "A node of class android.widget.Button with the click action (Compose: Role.Button)",
    overlay: `A dialog window or a pane with a title, which announces its title and question as it opens, since TalkBack reads only the button that takes the focus. ${behind}`,
    'text-entry': 'A node of class android.widget.EditText with its text and selection, named by its label',
    container: 'A traversal group with a description; a list gives its length and each row its place',
  },
  tv: {
    overlay: `tvOS: a modal container that takes the focus. Android TV and Amazon: a dialog that announces its title and question as it opens. Roku: a Dialog node that takes focus. ${behind}`,
    'text-entry': "The system's own text entry on its own screen. On Android TV the field's label is repeated once it has text, since that TalkBack leaves it out",
  },
};
const roles = {};
for (const s of Object.keys(heard)) {
  const today = JSON.parse(show(`platforms/${s}.json`)).roles; roles[s] = {};
  for (const [role, { semantics }] of Object.entries(today)) {
    const [spike, reader] = heard[s], said = spoken.has(role);
    roles[s][role] = { semantics: better[s]?.[role] ?? semantics, changed: Boolean(better[s]?.[role]), evidence: said ? `${spike}: ${reader} read it` : 'Not heard yet. F-11 checks it' };
  }
}

const proposal = { $description: `What Prismata Rust proposes for core's platform registers (P-3). Generated by tools/build-register-proposal.mjs against core ${tag}. Every row waits for Meridian's ruling unless it names one.`, materials, components, technologies, roles, differ };
writeFileSync(join(root, 'docs/register-proposal.json'), `${JSON.stringify(proposal, null, 2)}\n`);

// --- Would core take it? ------------------------------------------------------------------------------------------
const at = join(mkdtempSync(join(tmpdir(), 'registers-')), 'validate.cjs'); writeFileSync(at, show('tools/validate-platforms.cjs'));
const { validateRegisters, PLATFORMS } = createRequire(import.meta.url)(at);
const ids = new Set(JSON.parse(show('packages/npm/tokens/catalogue.json')).categories.flatMap((c) => c.components.map((x) => x.id)));
const merged = Object.fromEntries(PLATFORMS.map((p) => { const r = JSON.parse(show(`platforms/${p}.json`)); return [p, { ...r, materials: { ...r.materials, ...materials[p] }, components: { ...r.components, ...components[p] }, technologies: { ...r.technologies, ...technologies[p] } }]; }));
const found = validateRegisters(merged, ids); if (found.length) { console.error(found.join('\n')); process.exit(1); }
const n = (o) => Object.entries(o).map(([k, v]) => `${k} ${Object.keys(v).length}`).join(', ');
console.log(`docs/register-proposal.json: components ${n(components)}; services ${n(technologies)}; roles reworded ${Object.entries(roles).map(([k, v]) => `${k} ${Object.values(v).filter((r) => r.changed).length}`).join(', ')}; television lists differ on ${differ.onlyRust.length + differ.onlySwiftUI.length}. Core's validator passes.`);
