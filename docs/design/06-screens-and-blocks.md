# 06 · Screens and blocks

> **Revised against core 4.0.0 (21 December 2026).** Screens and blocks now
> come from core's component model (`screens.json`, `blocks.json`), each with
> its parts, layout and availability per system; native blocks are drawn in
> the baseline first (R-28). Only what 4.0 made wrong was changed.

Requirement 7: when designing blocks and screens, heavily consider layouts and
formats that are unfamiliar to the web and deeply familiar to device users.

Core's component model has 15 screens and 20 blocks (`tokens/components/`
`screens.json` and `blocks.json`), each a composition of the model's own
entries with its layout and availability. All 35 are in
[`../disposition.md`](../disposition.md), each with a compact, a regular and,
where it makes sense, a room form. This file designs the formats those forms
are made of, and then 16 blocks that have no web counterpart, to propose to
core (`export-needs.md` X-3).

Blocks are compositions of built entries only (old plan, H-23). None paints a
material or plays a motion of its own.

## 1. The formats device users know

Each format below is a layout a web page rarely has and a device user meets
every day. Each names the entries it is made of, so it is buildable from the
catalogue.

### 1.1 The tab root (phone)

A floating Resin plane holds three to five destinations. Each destination is its
own stack, with its own scroll position, kept while the person is elsewhere.
Plastic runs edge to edge beneath the status bar and the home indicator; content
insets itself.

```
┌──────────────────────────┐
│ status bar (system)      │   Plastic continues underneath
│ Inbox            ⌕   ＋  │   app-bar: large title, collapses on scroll
│ ┌──────────────────────┐ │
│ │ Haze row             │ │   list: swipe actions, pull to refresh
│ │ Haze row             │ │
│ │ Haze row             │ │
│ └──────────────────────┘ │
│   ╭──────────────────╮   │   bottom-navigation: a Resin plane, Haze label
│   │ ● Inbox  ○  ○  ○ │   │   fills, the selected one on the primary pill
│   ╰──────────────────╯   │
│ ─────── home indicator   │   never covered
└──────────────────────────┘
```

Made of: `app-shell`, `bottom-navigation` on `dock`, `view-stack`, `app-bar`,
`list`, `safe-area`.

### 1.2 The stack, with a title that collapses

A pushed screen arrives from the end of the reading direction, and the one
beneath stays visible behind it while a finger pulls it back. The large title
shrinks into the bar as the content scrolls, and the bar's Frost appears only
once content is under it.

Made of: `view-stack`, `screen`, `page-header`, `app-bar`. Motion:
`view-push-in`, `view-push-out`, finger-driven.

### 1.3 The sheet with detents

A Frost surface from the bottom edge that rests at a peek, at half and at full
height. The content behind stays live at the first two. This is the format of a
map with results, a player with its queue, a filter panel, a compose form. On
the web it is usually a modal that covers everything.

```
 peek                     half                     full
┌────────────────┐      ┌────────────────┐      ┌────────────────┐
│                │      │   live content │      │ ┌────────────┐ │
│  live content  │      │ ╭────────────╮ │      │ │ ▬          │ │
│                │      │ │ ▬          │ │      │ │ title    ✕ │ │
│ ╭────────────╮ │      │ │ title      │ │      │ │ Haze rows  │ │
│ │ ▬  title   │ │      │ │ Haze rows  │ │      │ │ Haze rows  │ │
└─┴────────────┴─┘      └─┴────────────┴─┘      └─┴────────────┴─┘
```

Rules: the grabber is a control with a name and the actions "expand" and
"collapse"; a scroll inside the sheet moves the sheet first until it is full,
then the content; Back steps down one detent, then dismisses. At `medium` width
and wider the same view docks as a side panel.

Made of: `sheet` (proposed), `scroll-area`, `list`. Motion: `sheet-detent`.

### 1.4 The inset grouped list

Settings on every phone: titled sections of Haze rows on Plastic, each row a
label with a value, a switch or a disclosure, the whole row the target. In a
desktop window the same model is a settings window with a sidebar of sections.
At room distance it is two columns: sections on the leading side, the focused
section's rows on the other.

Made of: `settings-block`, `fieldset`, `list`, `switch`, `select`, `nav-link`.

### 1.5 Edge actions and edit mode

A row slides to reveal actions; a full swipe performs the first. An Edit
control turns the list into a selection list with a reorder handle and a bar of
bulk actions above the dock. With a pointer the same actions live in a context
menu and on the keyboard, and selection uses modifiers.

Made of: `list`, `swipe-actions` (proposed), `action-bar`, `drag-handle`.

### 1.6 The keyboard-attached composer

A message field that rides the software keyboard, with the conversation
scrolling beneath it. Dragging the conversation down takes the keyboard with
the finger.

Made of: `authored-bubble`, `textarea`, `keyboard-accessory` (proposed),
`scroll-area`. Motion: `message-in`, `keyboard-track`.

### 1.7 The mini-player that grows

A docked strip above the tab bar, showing what is playing. Pulling it up, or
tapping it, grows it into the full player as one shared element. The system's
lock screen and remote keys control the same session.

Made of: `player-shell`, `audio-player`, `media-controls`, `now-playing`
(proposed). Motion: `detail-expand`, finger-driven.

### 1.8 Columns that fold (tablet, foldable, desktop)

Sidebar, list, detail and inspector: four columns in a wide window, three at
`expanded`, two at `medium`, a stack at `compact`. Columns hide from the outside
in, each with a control that brings it back. On a foldable the divider sits on
the fold.

```
 large                                   expanded                 compact
┌──────┬─────────┬──────────────┬─────┐ ┌──────┬────────┬───────┐ ┌────────┐
│ side │ list    │ detail       │ insp│ │ side │ list   │ detail│ │ list   │
│ bar  │         │              │     │ │ bar  │        │       │ │   ↓    │
│      │         │              │     │ │      │        │       │ │ detail │
└──────┴─────────┴──────────────┴─────┘ └──────┴────────┴───────┘ └────────┘
```

Made of: `split-view`, `master-detail`, `sidebar` and `inspector` (proposed),
`resizable`.

### 1.9 The document window (desktop)

The toolbar lives in the title bar, beside the system's own window buttons.
The sidebar's Frost runs to the top of the window. Tabs for open documents sit
in the title bar. A status bar closes the foot. The menu bar holds every
command, with its shortcut: in the window on Windows and Linux, in the system
bar on macOS. Each document is its own window, and windows remember their
frames.

Made of: `window` and `window-chrome` (proposed), `workspace`, `toolbar`,
`menubar`, `status-bar`, `tabs`, `shortcut` (proposed).

### 1.10 The status-area utility (desktop)

An icon in the notification area or the menu bar that opens a small Frost
panel anchored to it: a timer, a connection, a quick capture. It has no dock
icon and no main window.

Made of: `tray-item` (proposed), `popover`.

### 1.11 The command window (desktop)

A floating panel summoned by a system-wide shortcut, above every application,
with one field and a list of results. It dismisses on Escape and when it loses
focus.

Made of: `command-palette`, `window` (proposed) in its utility role.

### 1.12 Shelves (television)

A hero fills the upper screen. Beneath it, titled rows of cards scroll
sideways; the screen scrolls vertically one row at a time so the focused row
keeps its place. Each row remembers its focused card. The hero follows the
focused card. Everything sits inside the overscan-safe area.

```
┌──────────────────────────────────────────────┐
│  Home   Search   Library            (top row) │
│                                                │
│  HERO title                                    │   follows focus
│  supporting line                 ▶ Play        │
│                                                │
│  Continue watching                             │
│  ╔════════╗ ┌────────┐ ┌────────┐ ┌────────┐  │   focus: ring + rise
│  ║ focused║ │        │ │        │ │        │  │
│  ╚════════╝ └────────┘ └────────┘ └────────┘  │
│  Recommended                                   │
│  ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐  │
└──────────────────────────────────────────────┘
```

Made of: `focus-shelf`, `focus-grid` and `remote-hints` (proposed), `card`,
`tabs`. Motion: `focus-move`.

### 1.13 The transport overlay (television)

Playback fills the screen. Any key shows a Resin transport at the foot with a
scrubber; left and right scrub, accelerating when held; Select plays and
pauses; Back hides the overlay first and leaves on the second press.

Made of: `video-player`, `media-controls`, `slider`.

### 1.14 Sign in on another device (television)

A television has no good keyboard. Sign-in and payment show a code and a short
address, and complete on the person's phone.

Made of: `auth-block`, `checkout-block`, `qr-code`, `pin-input` (display only).

## 2. The catalogue's 20 blocks, by form

The disposition gives each block one line per form. This table adds what makes
each one native, beyond its layout.

| Block | What the device form adds |
|---|---|
| `dashboard-shell` | Tab root on a phone; columns that fold elsewhere; panels reorder by drag where there is a pointer |
| `metrics-row` | A swiped row with a page control on a phone |
| `analytics-panel` | Scrub the chart with a finger, with a haptic on each mark |
| `data-table-block` | Stacked records, filter sheet, selection by long press; export goes to the share surface |
| `crud-form-block` | A full sheet with Cancel and Save in its bar; unsaved changes confirm before dismissal, including by swipe and Back |
| `settings-block` | §1.4, and each setting that mirrors a system setting says so and links to it |
| `auth-block` | The system's saved credentials and passkeys first; biometrics to return; §1.14 on a television |
| `profile-block` | A header that collapses; the photo is chosen with the system's picker |
| `activity-feed` | Pull to refresh; new items arrive by `list-in` only when the list is at its start |
| `notification-centre` | In-app list, mirrored to system notifications when the product opts in; the app badge follows the unread count |
| `player-shell` | §1.7 and §1.13; the system transport and picture in picture |
| `playlist-block` | Reorder in edit mode; drag out as a typed payload on desktop |
| `storefront-block` | Filters and sort in a sheet, and more products loading on scroll, on a phone; shelves (§1.12) on a television |
| `product-detail-block` | The buy bar pinned above the home indicator; the gallery opens the lightbox as a shared element |
| `checkout-block` | The device wallet first; addresses offered by the system; one step per screen |
| `cart-drawer` | §1.3 on a phone |
| `pricing-block` | Plans swiped between; purchase itself is the product's and the store's |
| `onboarding-block` | Paged, with permission primers placed before each system prompt |
| `search-block` | Scopes under the field, recent searches, voice entry where the system offers it |
| `editor-block` | The keyboard accessory bar on touch; the document window on desktop |

## 3. Native blocks to propose to core

Sixteen blocks with no web counterpart. Each is designed from the formats above
and built only from catalogue entries and the proposed entries of 05 §5. Each
is drawn in the Sketch baseline first, approved, then carried into the record
and core (R-28, B-10); the agent draws them in plan entry U-8.

| Proposed block | Format | Classes |
|---|---|---|
| `tab-root-shell` | §1.1 | Phone |
| `stack-screen` | §1.2 | Phone, tablet |
| `detent-sheet-block` | §1.3, over a map or media ground | Phone, tablet |
| `grouped-settings` | §1.4 | All |
| `triage-list` | §1.5: an inbox with swipe, edit mode and pull to refresh | Phone, tablet |
| `conversation-block` | §1.6 | Phone, tablet, desktop |
| `mini-player-block` | §1.7 | Phone, tablet |
| `folding-columns` | §1.8 | Tablet, foldable, desktop |
| `document-window` | §1.9 | Desktop |
| `settings-window` | §1.4 in its window form | Desktop |
| `status-utility` | §1.10 | Desktop |
| `command-window` | §1.11 | Desktop |
| `browse-shelves` | §1.12 | Television |
| `detail-poster` | A poster beside a title, facts and actions, with related shelves beneath | Television |
| `transport-overlay` | §1.13 | Television |
| `second-device-sign-in` | §1.14 | Television |

## 4. The 15 screens

Screens are the frames blocks sit in. Three rules apply to all of them here.

- **A screen owns its safe areas.** `Screen` insets content from system bars,
  cut-outs, the home indicator, the keyboard and, at room distance, overscan.
  Plastic is never inset.
- **A screen answers Back.** Each one declares what Back does: pop, dismiss,
  confirm discarding, or leave.
- **System states are stated plainly.** `offline-screen` reads the system's
  reachability and says what still works. `permission-screen` explains before
  the system's prompt and, when a permission was refused, offers the system's
  settings page, because the application cannot ask twice.

## 5. What is deliberately not here

- **Home-screen widgets, lock-screen activities and watch faces.** These are
  drawn by the system from a declarative description in the vendor's own UI
  framework and cannot host this renderer. They belong to Prismata SwiftUI and
  Prismata Compose.
- **Window open, close and minimise animations.** The system's.
- **Store purchase flows.** The store's.
