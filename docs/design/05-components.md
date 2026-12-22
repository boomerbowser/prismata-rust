# 05 · Components

> **Revised against core 4.0.0 (21 December 2026).** Each component is now
> specified by core's component model (`tokens/components/`): role, parts,
> patterns, layout, the family of each state, motion and availability per
> system. Controls keep 44pt (R-67), the spacing floors hold, icons come from
> the record's set, and anything new is drawn in the baseline first (R-28).
> Only what 4.0 made wrong was changed.

Requirements 2 and 3: a comparable number of components to Prismata React, and
components that are designed for devices, not copied from the web.

- **The number.** Core's component model has 284 entries. Prismata Rust takes
  all 284 through the disposition in [`../disposition.md`](../disposition.md),
  which is generated from the model and fails if an entry is missing or
  unknown. Since 4.0 the model gives each entry's availability per system;
  the disposition records the B-8 value S-12's ruling amounts to, and lists
  any difference from the model as a register entry for P-3 (plan entry U-3). It builds 270 as
  components with device forms, re-expresses 7 as platform mechanics that keep
  a status, delegates 1 to the operating system's own control, and proposes 6
  as not applicable, each with its reason (2 of the 6 are already not
  applicable on every platform). §5 adds 30 native entries to propose to core.
- **The design.** §1 to §3 say how a web-shaped catalogue entry becomes a
  device component. The disposition applies that method to every entry.

## 1. A component is a role with forms

Core's component model describes each entry by role, parts (each with its
surface, level and pattern), layout, the family of each state, motion and
availability; the catalogue record adds anatomy and semantics. None of those says "a dropdown under a text field", which
is one *presentation* of the role "choose one of several". On the web there is
one presentation. On devices there are three, and people know them by touch:

| Form | When | What it means |
|---|---|---|
| **compact** | Size class `compact`, modality `touch` | One hand, thumb reach, a soft keyboard, the bottom of the screen is the easy place. Choices rise as sheets. Navigation is a stack |
| **regular** | Size class `medium` and wider, or any pointer or hardware keyboard | Precision, hover, right-click, shortcuts, several things visible at once. Choices open as menus and popovers at the control. Navigation is a sidebar and panes |
| **room** | Viewing distance `room` | A remote, four directions and Select. Focus is the cursor. Nothing is hovered, typed or dragged. Choices are full-height focus lists |

`Form::Auto` picks from the three facts of 04 §2, live. An instance may pin a
form (`.form(Form::Regular)`), and a product may set the rule for a subtree.

A component keeps one identity across its forms: the same type, the same
properties, the same accessibility role, the same state and the same callbacks.
An application writes `Select::new(...)` once.

### What changes between forms, and what never does

| Changes with the form | Never changes |
|---|---|
| Where a choice surface appears: at the control, as a sheet, or full-height | The material of each part, from the entry's `surface` |
| How it is dismissed: click away, swipe down, Back | The states and their order (`state.js`), each drawn by its family (`states.json`) |
| Whether hover exists | Geometry tokens: pill actions, content radius, minimum target |
| Which gestures drive it | Semantics: role, name, value, relations |
| Which system surface is delegated to | The recipe bound to each state change |
| Density of information per screen | Selection as label weight; focus ring rules; status colours |

### A form belongs to its entry

The sheet a `Select` raises on a phone is not a new component. It is the
compact presentation of `select`'s own popup: it wears the `frost` surface core
already assigns to that entry, and plays the interim recipe named in 03 §11
until core publishes the proposed one. The same holds for a list's swipe
actions and pull to refresh, a time field's wheel, and a dialog's sheet. A form
introduces no value and no catalogue entry, so it does not wait on core. The
forms were ruled with the disposition on 2 December 2026 (S-12).

What does wait on core is the **standalone public component**: `Sheet`,
`SwipeActions` or `WheelPicker` as something an application composes by
itself (§5, `export-needs.md` X-3). Inside the library both use the same
crate-private presenters, so accepting an entry later exports what already
exists.

- Meridian accepted the proposed **entries** for core's catalogue on 2 December
  2026 (D-6). An entry's public type is exported once core publishes it; if
  core's review drops one, its type is not exported and the forms that use the
  same presenter are unaffected.
- If Meridian declines a **form** in S-12, that entry shows its regular form on
  that device, which always exists: a menu at the control on a phone.

## 2. The ten moves

Every entry in the disposition applies one or more of these. They are the
answer to "not simply a copy of existing web components".

1. **A menu becomes a sheet on a compact touch screen.** `select`,
   `combobox`, `multi-select`, `menu`, `date-picker`, `color-input`,
   `popconfirm`, `cascader`. The sheet has detents, a grabber and swipe-to-dismiss,
   and is Frost with Haze rows, as the catalogue's overlay surface says.
2. **Hover becomes long press, and focus dwell at room distance.** `tooltip`,
   `hover-card`, `context-menu`, `overlay-badge`. A long press gives a haptic
   and lifts a preview.
3. **A click-away dismissal becomes Back.** Every overlay answers the
   platform's back action: the edge swipe, the predictive back gesture, Escape,
   the remote's Back.
4. **A page becomes a stack.** `view-stack`, `screen`, `page-header`,
   `breadcrumbs`. Pushes come from the reading direction's end and can be
   pulled back by a finger. A title collapses into the bar as content scrolls.
5. **Tabs move to where the hand is.** `tabs`, `bottom-navigation`, `nav-rail`,
   `dock`, `navigation-menu`: one navigation model that is a Resin dock at the
   bottom of a phone, a rail on a tablet, a sidebar in a window and a top row
   on a television.
6. **A row gets edge actions.** `list`, `table`, `cart-item`, `notification`:
   swipe actions on touch, a context menu and keyboard shortcuts with a
   pointer, an options key at room distance.
7. **A table becomes cards.** `table`, `data-table`, `compare-table`,
   `description-list`: at `compact` each row is a stacked record with its
   primary column as the title; columns return at `medium`.
8. **The system's surface replaces an imitation.** Files, photos, sharing,
   printing, notifications, payment, credentials, the macOS menu bar (04 §4.5).
9. **Typing is replaced where typing is poor.** At room distance,
   `number-input` is a stepper, `date-input` is a set of focus columns,
   `search-input` opens the system keyboard or voice entry. On touch,
   `pin-input` takes the one-time code the system offers.
10. **A web mechanic becomes its platform equivalent, or is declared not
    applicable.** `portal` is the overlay layer. `skip-link` and
    `visually-hidden` are accessibility-tree landmarks and labels.
    `no-ssr`, `ssr-provider`, `router-provider` and `global-styles` have no
    native meaning.

## 3. What every component has

### 3.1 The same interface conventions

| Convention | Rule |
|---|---|
| Construction | `Name::new(required…)`, then builder methods. Nothing required is a builder method |
| Value | Controlled (`.value(v).on_change(f)`) or uncontrolled (`.default_value(v)`), as React Aria's are |
| Variants | Exactly those the catalogue entry and its surface records name. A variant core does not have does not compile |
| Callbacks | `on_press`, `on_change`, `on_open_change`, `on_submit`. Each receives the application's state (01 §5) |
| Identity | `.key(k)` in lists, so state and motion follow the item |
| Labelling | A visible label, or `.accessibility_label(text)`. An icon-only action without one fails to build in debug and logs once in release |
| Overrides | `.form(…)`, `.motion(Motion::Manual)`, `.feedback(Feedback::None)` |

### 3.2 What each entry owes before its status is `implemented`

This extends the old plan's five to eight, because there are more devices.

1. **The material and motion modules**, worn, never painted locally.
2. **A catalogue-application screen per applicable form**, plus one per state
   that only operating a control reaches.
3. **Logic tests** against `NullPlatform`: every state, every form selection,
   every callback.
4. **An accessibility-tree snapshot** per form: role, name, value, states,
   relations, actions.
5. **Golden images** on the software renderer for every state, in both modes,
   both densities and both directions.
6. **Device captures** compared with the baseline's pictures (the entry's
   conformance picture, or its board in the v49 exports), across the matrix of
   09 §7, within the native tolerance once ruled (09 §5).
7. **An input walk-through**: keyboard only, touch only, remote only where the
   form exists, and one screen reader per system.
8. **The status record** set from the build that produced 1 to 7.

### 3.3 Cross-cutting behaviour

| Concern | Rule | Source |
|---|---|---|
| Target size | Controls keep 44pt (`component.action.minTarget`, R-67), at every scale factor and text size. The visual may be smaller; the target may not | CONTRACT §4, R-67 |
| Spacing floors | Text, icons and indicators keep the floors for the density (`floors`: text edge, text line, edge, corner, gap, nest, beside, mark; small controls their own), and a field's rim is `fieldRim` (R-41, R-46, R-50). A layout grows rather than crosses one; `verify-floors` checks it | `floors` in the token file |
| Icons | From the record's set (`./icons`, IC-1), drawn at `component.icon.scale` (R-65); inside a control a glyph's floors are measured to its box (R-67) | `icons.json` |
| Text scaling | Labels wrap or the layout reflows. Nothing clips, nothing shrinks | 04 §4.1 |
| Direction | Layout, icons with direction, swipe actions and push direction mirror in right-to-left | Guide |
| Density | Comfortable and compact change padding from the space tokens, never reading size or target | `DESIGN.md` |
| Selection | Label weight. A pill indicator may travel behind it (`selection-travel`); a check mark never means selected | CONTRACT §4 |
| Disabled | `component.action.disabledOpacity`, no press motion, still focusable where the platform expects it, and never the only explanation | Catalogue |
| Neumorphic edge | Raised, dipped, held or convex in every state, and moving between them in every animation. It is the elevation style and how a control answers the hand, so no component animates position, size or colour alone | N-3 |
| Room for sub-elements | A component grows to hold a ring, tick, badge, clear button or error glyph as it appears, and shrinks as it leaves: 16 and a gap of 16 before a button's label (`loading-in`, `loading-out`). A label that changes takes the width it needs the same way. Nothing is laid over text, neighbours move with it, and reduced motion takes the end size at once. The view declares the sub-element; layout makes the room, so a component cannot forget to | N-4, core R-7, R-50 |
| Loading | A continuous indicator bound to real pending work (03 §7), in the room above | `motion.md` |
| Errors | Words beside the control, a field-state indicator, and the tree's invalid state | `DESIGN.md` |
| Fallbacks | All four material branches; `still` motion; forced colours | CONTRACT §2, §4 |

## 4. Worked specifications

Six entries in full, in handoff form, to show the level every entry is designed
to. Values are named tokens; nothing here is a number the library would type.

### 4.1 `button` · `Button`

**Role.** Start an action.

| Part | Material | Geometry |
|---|---|---|
| Shell | Surface `control`: Resin | Radius `component.action.radius` (pill). Height and target `component.action.minTarget` |
| Reading pad | Haze layer, inset `component.haze.inset` | Padding `component.action.paddingBlock` / `paddingInline`; gap `component.action.gap` |
| Label, icon | Crisp, above the pad | Icon `component.icon.action` |

**Variants** are the model's (`patterns.json`, `button.variants`), which
answers export need X-14. Each state is drawn by its family from
`states.json`: hover `convex`, pressed `dipped`, focus `focus`, disabled
`quiet`, loading `held`, with the shadows, the convex shell and the face that
`stateTokens` resolves from the record's recipes. `quiet` has no pad and is
refused over media by the rule the specification states.

| State | Appearance | Motion | Feedback cue |
|---|---|---|---|
| Hover (fine pointer only) | The `convex` family: lifted shell, convex face | `hover`; `hover-out` | — |
| Pressed | The `dipped` family: the face pressed in | `press`; `release` | `tap` |
| Focus (keyboard, remote, program) | The focus ring | None: immediate | `focus` at room distance |
| Disabled | Disabled opacity | None | — |
| Loading | The `held` family: label kept, the loading ring in its slot, action ignored | `loading-in`, `activity-turn` while pending, `loading-out` | — |

| Form | Behaviour |
|---|---|
| compact | Press on touch-up inside the target. Sliding off cancels. A long press does nothing unless a menu is attached |
| regular | Click, Space and Enter. `.shortcut(keys)` registers it with the window and shows the keys in its tooltip and in the menu bar item bound to the same action |
| room | Select. Focus rises by `focus-move` (D-9) |

**Accessibility.** Role button; name from the label; the pressed and busy
states; the default action. A toggle button is a different entry.

**Edge cases.** A long label wraps to two lines and the pill becomes a
stadium at the content radius ceiling; an icon-only button is `icon-button`; a
button that opens a menu is `Menu`'s trigger.

### 4.2 `select` · `Select<T>`

**Role.** Choose one value from a list.

| Form | Presentation | Dismissal | Keyboard and remote |
|---|---|---|---|
| compact | The trigger is a `field` surface showing the value. Pressing it raises a **sheet**: Frost, a grabber, a title from the label, Haze rows at target height, the chosen row in label weight. Above a set length the sheet opens at the full detent with a search field | Choosing a row, swiping down, Back, or the scrim | — |
| regular | A **menu** at the trigger, at least as wide, on the overlay layer; it may leave the window (02 §7.2) | Choosing, Escape, a click outside, focus leaving | Arrows move, typing jumps to a match, Home and End, Enter chooses |
| room | A **full-height focus list** at the trailing edge, the current value focused | Select chooses, Back cancels | The four directions |
| system | Core's entry asks for the native select "wherever the option set allows it". Where the system has a picker, `Form::Auto` uses it for 2 to 7 plain text options. From 8 to 12, or for anything with an icon, a note or a group, it uses Prismata's own forms, and past 12 a full-height list with a search (ruled 22 December 2026, U8-2). Until core publishes the threshold, `select` uses Prismata's own forms. `native-select` always uses the system's picker | The system's | The system's |

**States** (core's): idle, focus, open, filled, invalid, disabled. **Motion**
(core's): `field-focus`, `field-invalid`, `field-valid`, `menu-in`, `menu-out`.
The compact sheet is finger-driven and plays `menu-in` and `menu-out` until
core publishes `sheet-in`, `sheet-out` and `sheet-detent` (03 §11).
**Feedback:** `select` on choosing.

**Accessibility.** A combo box with a list box popup in regular; a button that
opens a modal list in compact, announced with its title; the selected option
exposed as selected, not as checked.

**Edge cases.** No options: the row area shows the entry's empty state. Very
long option text wraps in the sheet and truncates with a tooltip in the menu.
The value set by program plays `selection` once.

### 4.3 `dialog` · `Dialog`, and the sheet it becomes

**Role.** A blocking decision.

| Part | Material |
|---|---|
| Overlay | The product's overlay (Glimmer by default; `overlay_for` keeps a Frost panel off Reverie), over everything in the window, while opening, open and closing |
| Frame | Surface `dialog`: Resin at the Frost radius, the float level |
| Decision surface | A Haze pad in the frame, holding the title and body |
| Actions | `control` buttons in a footer, the primary last in reading order |

| Form | Presentation |
|---|---|
| compact | An **alert** (a short question with at most three actions) stays centred. Any dialog with fields or scrolling content becomes a **sheet** from the bottom edge with a single full detent, keeping its overlay |
| regular | Centred, at most `component.overlay.maxWidth` |
| room | Centred, the safest action focused first |

**Behaviour.** Modality and focus containment take effect in the frame it
opens. The first focusable element, or the one marked, takes focus. Escape,
Back and the scrim dismiss unless `.dismissible(false)`. Focus returns to the
opener. **Motion:** `overlay` and `dialog-in` on entry; `dismiss`,
`dialog-out` and `overlay-out` on exit, as the model assigns. In the
sheet form the same recipes are finger-driven. **Feedback:** `present`.

**Accessibility.** A named modal dialog; an alert dialog when it interrupts.
Content behind is removed from the tree while it is open.

### 4.4 `list` · `List`, `ListRow`

**Role.** A collection of rows that may be pressed, selected and acted on.

| Form | Presentation and gestures |
|---|---|
| compact | Full-width Haze rows grouped in inset sections. **Swipe actions** at either edge; a full swipe commits the first action. **Pull to refresh** when `.on_refresh` is set. **Edit mode** for multiple selection and reordering by a drag handle. A long press lifts the row and opens its menu |
| regular | Rows select on click, extend with Shift and toggle with the platform's command key. Arrow keys move; Space selects; the context-menu key opens the row's menu; Delete runs the destructive action after confirmation. Rows can be dragged out of the window as typed payloads |
| room | One focused row at a time; Select presses it; holding Select opens its menu |

**Virtualised** always: only visible rows exist as elements, and the focused
row is kept while it scrolls out (the R-29 case). **Motion** (core's): `list-in`,
`list-out`, `reorder`. The compact gestures use the interims of 03 §11 until
core publishes `swipe-reveal`, `swipe-commit` and `refresh-pull`.
**Feedback:** `select`, `detent` when a swipe passes its commit point,
`success` on refresh ending.

**Accessibility.** A list with its size; each row's position; row actions
exposed as custom actions so a screen-reader user has every swipe action
without swiping.

### 4.5 `tabs`, `bottom-navigation`, `nav-rail`, `dock` · one `Navigation` model

**Role.** Move between a product's top-level destinations.

An application declares destinations once:

```rust
Navigation::new(state.destination)
    .item(Dest::Home, "Home", Icon::Home, home_view)
    .item(Dest::Search, "Search", Icon::Search, search_view)
    .item(Dest::Library, "Library", Icon::Library, library_view)
    .on_change(|s: &mut App, d| s.destination = d)
```

| Size class and distance | Presentation | Entry it is |
|---|---|---|
| compact, hand | A floating Resin plane above the home indicator, with Haze label fills, an icon and a label for each destination, the selected one on the primary pill | `bottom-navigation` on surface `dock` |
| medium | A Frost **rail** at the leading edge, collapsed to icons | `nav-rail`, collapsed |
| expanded and wider, desk | The same rail expanded to a **sidebar**; the window's title bar runs over it. Sections and a search field need the proposed `sidebar` entry | `nav-rail`, expanded |
| room | A **top row** of destinations; moving down enters the content | `tabs` |

Each destination keeps its own navigation stack and scroll position. Pressing
the selected destination again pops its stack to the root, then scrolls to the
top. **Motion** (core's): `selection-travel` for the pill, `selection` in the rail, `tab-in` for the content.
**Feedback:** `select`. **Accessibility:** a tab list; selection exposed as
selected.

`tabs` used *inside* a screen, for sections of one destination, stays a row of
segments at the top in every form and is swipeable between panels on touch.

### 4.6 `text-input` · `TextInput`

**Role.** One line of text.

| Part | Material |
|---|---|
| Shell | Surface `field`: Resin, with its field-state indicator |
| Well | Haze, inset `component.field.wellInset` |
| Text, caret, selection | Crisp, from `prismata-text`; the caret and selection handles follow the platform's shape |

| Form | Behaviour |
|---|---|
| compact | Focus raises the software keyboard of the declared kind (`.keyboard(Keyboard::Email)`), with the declared return key. The screen scrolls so the field and its error stay above the keyboard. `.content_type(…)` lets the system offer saved values and one-time codes |
| regular | The platform's editing keys, shortcuts and context menu, including the system's spelling and look-up items |
| room | Select opens the system's text entry; the field shows the result |

**Composition.** Marked text from an input method is underlined in place, and
the candidate window is positioned at the caret (08 §4). **Motion:**
`field-focus`, `field-invalid`, `field-valid`. No optical effect while typing
(02 §8). **Feedback:** none while typing; `danger` when a submission is refused.

**Accessibility.** A text field with its label, value, selection, placeholder
as description, and the invalid state with the error text related to it.

## 5. Native entries to propose to core

The guide says desktop things outside the catalogue are proposed as catalogue
entries "so every platform weighs them", never added in one library. The same
rule now covers mobile and television. These 30 are designed here and carried
in `export-needs.md` X-3. Since 4.0 an addition is drawn in the Sketch
baseline first, approved, then carried into the record and core (R-28,
B-10): the agent draws them in plan entry U-8. Each names the existing surface it wears, so none
needs a new material.

| Proposed entry | Category | What it is | Surface | Classes |
|---|---|---|---|---|
| `sheet` | overlays | A surface from the bottom edge with detents, a grabber and swipe-to-dismiss; modal or not | `frost`, `haze` | Phone, tablet |
| `action-sheet` | overlays | A short list of actions for the thing just pressed, with a separate cancel | `frost`, `control` | Phone, tablet |
| `context-preview` | overlays | A lifted preview of an item with its menu beneath, from a long press | `frost` | Phone, tablet |
| `window` | layout | A top-level window with its role (document, utility, settings) | `plastic` | Desktop, tablet |
| `window-chrome` | layout | The title-bar region: title, toolbar items, drag region, the system's buttons | `frost` | Desktop |
| `sidebar` | navigation | A collapsible leading column of destinations and sections | `frost` | Tablet, desktop |
| `inspector` | layout | A collapsible trailing column of properties for the selection | `frost` | Tablet, desktop |
| `safe-area` | layout | Insets content from system bars, cut-outs and the keyboard | `none` | All |
| `keyboard-accessory` | inputs | A bar attached to the software keyboard | `resin-panel` | Phone, tablet |
| `wheel-picker` | inputs | Columns of values turned by a finger or by the remote | `haze` | Phone, tablet, television |
| `swipe-actions` | actions | Actions revealed at a row's edge | `control` | Phone, tablet |
| `pull-to-refresh` | feedback | A refresh armed by pulling a scroll view past its start | `indicator` | Phone, tablet |
| `page-control` | navigation | Position within a small set of pages | `indicator` | Phone, tablet, television |
| `share` | actions | Hand content to the system's share surface | `control` | All but television |
| `file-dialog` | overlays | The system's open, save and folder dialogs | `native` | Desktop, tablet, phone |
| `print-dialog` | overlays | The system's print surface | `native` | Desktop, tablet, phone |
| `system-notification` | feedback | A notification delivered by the operating system | `native` | All but television |
| `app-badge` | feedback | A count or progress on the application's icon | `native` | Desktop, phone, tablet |
| `tray-item` | navigation | A status-area icon with a menu or a popover panel | `native`, `frost` | Desktop |
| `shortcut` | utility | A keyboard shortcut, registered, discoverable and shown in menus | `none` | Desktop, tablet |
| `biometric-gate` | utility | Confirm the person's presence before revealing or committing | `native` | Desktop, phone, tablet |
| `credential-field` | inputs | Password, passkey and one-time-code entry with the system's offer | `field` | All |
| `wallet-button` | commerce | Pay through the device's wallet | `native` | Phone, tablet, desktop |
| `now-playing` | media | The system's transport, artwork and remote commands | `native` | All |
| `picture-in-picture` | media | A floating player that outlives the screen | `native` | All but television |
| `route-picker` | media | Send playback to another device | `control` | Phone, tablet, desktop |
| `focus-shelf` | navigation | A titled horizontal row of focusable cards | `haze` | Television |
| `focus-grid` | layout | A grid navigated in four directions with remembered focus | `haze` | Television |
| `remote-hints` | utility | A legend of what the remote's keys do on this screen | `stone` | Television |
| `haptic` and `sound` cues | utility | Not visual: the feedback vocabulary of 07, bound to state | `none` | All |

Counting the catalogue's 284 with these 30, Prismata Rust designs 314 entries.

## 6. The catalogue application

The live reference, as PD-5 ruled for every sister library. It is one Rust
application that runs on all eight systems.

- A screen for every entry and every form, reachable by search.
- Every theme axis exposed, as React's documentation site exposes them:
  palette, mode, density, radius, atmosphere, effects, fidelity, motion tier and
  speed, direction, text size and feedback.
- A **form switch** that pins compact, regular or room on any device, so a
  designer can review a phone sheet on a desktop.
- A **device panel** showing which fidelity rule, motion tier and feedback
  profile this device matched, and why.
- Every gate reaches components through it (R-18).
