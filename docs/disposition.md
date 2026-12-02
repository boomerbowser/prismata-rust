# Disposition: every catalogue entry in Prismata Rust

**Generated. Do not edit.** Written by `tools/build-disposition.mjs` from
`tools/disposition.txt` and core's catalogue. Change the text file and run the
script. It fails if core has an entry this file lacks, or the reverse.

Core read: `@prismata/core` 3.2.1, `prismata-design-system` at `51e876c`.

| | Entries |
|---|---|
| In core's catalogue | 284 |
| Built as a component with device forms | 270 |
| Re-expressed as a platform mechanic, still with a status | 7 |
| Delegated to the operating system's own control | 1 |
| Not applicable, with a reason | 6 |

The forms are defined in `design/05-components.md` §1: **compact** is a
compact touch screen, **regular** a pointer or hardware keyboard, **room** a
television. Surface and motion are core's own assignments for the entry,
copied from the catalogue so the two can be read together. Meridian ruled
every disposition and every form as written on 2 December 2026 (plan entry
S-12; `applicability.md`).

## Layout and structure (14)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `app-shell` | `AppShell` · ui | Dock at the bottom, one stack per destination, content edge to edge under the system bars | Sidebar, title-bar toolbar, content, optional inspector | Top destination row over a focus region | Safe-area insets; window chrome; window activation | plastic, frost, dock · — |
| `container` | `Container` · ui | Compact gutter token | Base and wide gutter tokens, capped at the container maximum | Inside the overscan-safe area | — | none · — |
| `grid` | `Grid` · ui | Columns collapse by size class | Explicit tracks | Focus moves by row and column | — | none · — |
| `simple-grid` | `SimpleGrid` · ui | Fewer columns, from the minimum cell width | Columns from the minimum cell width | Focus grid | — | none · — |
| `stack` | `Stack` · ui | As regular | Vertical flow at the spacing scale | As regular | — | none · — |
| `group` | `Group` · ui | Wraps | Horizontal flow, wraps | As regular | — | none · — |
| `divider` | `Divider` · ui | Inset to align with row text | Full width | As regular | Snapped to one device pixel | none · — |
| `aspect-ratio` | `AspectRatio` · ui | As regular | Holds a ratio | As regular | — | none · — |
| `scroll-area` | `ScrollArea` · ui | Platform inertia and over-scroll, edge fade, scroll-to-top from the status bar | Prismata scrollbar by surface, stable gutter, wheel and touchpad | Scrolls to keep focus inside the safe area | System scroll physics; status-bar tap | none · — |
| `center` | `Center` · ui | As regular | Centres its child | As regular | — | none · — |
| `space` | `Space` · ui | As regular | A gap from the spacing scale | As regular | — | none · — |
| `app-bar` | `AppBar` · ui | Large title that collapses into the bar on scroll; back at the leading edge | Merges into the window's title bar | Title only; actions move to the options key | Window chrome; back gesture | frost · — |
| `masonry` | `Masonry` · ui | Two columns | Columns by width | Rows with remembered focus | — | none · — |
| `overflow-list` | `OverflowList` · ui | Overflow becomes an action sheet | Overflow becomes a menu | Not offered | — | none, frost · — |

## Navigation (17)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `anchor` *(re-expressed)* | `Anchor` · ui | In-app destination or the system opener; long press previews | Link with a status hint; context menu to copy or open | Focusable link | System URL opener; link preview | none · — |
| `nav-link` *(re-expressed)* | `NavLink` · ui | Row that pushes onto the stack | A pill destination with icon, label and current-location dot; current by label weight | Focusable destination | — | nav-item · selection |
| `nav-rail` | `NavRail` · ui | Not shown: the dock takes its place | A leading Frost panel of destinations: icons at medium width, expanded to a sidebar when there is room | Not offered | — | frost, nav-item · selection |
| `dock` | `Dock` · ui | Floating Resin dock above the home indicator | Dock or toolbar cluster | Top row | Safe-area insets | dock · selection-travel |
| `breadcrumbs` | `Breadcrumbs` · ui | Collapses to a back control titled with the parent | Full trail; middle crumbs collapse to a menu | Not shown: Back is the remote's | Back gesture | none · breadcrumb |
| `tabs` | `Tabs` · ui | Segments at the top; panels swipe | Segments; arrow keys move, pill travels | Row; moving down enters the panel | — | dock · tab-in, selection-travel |
| `pagination` | `Pagination` · ui | Becomes load-more on scroll, or previous and next | Numbered pages | Previous and next | — | control · selection |
| `stepper` | `Stepper` · ui | One step per screen with a progress header | Horizontal or vertical steps | One step per screen | — | control, haze · selection |
| `burger` | `Burger` · ui | Opens the drawer | Toggles the sidebar | Not offered | — | control · icon-turn |
| `command-palette` | `CommandPalette` · ui | Pull-down search sheet over the current screen | Floating panel on the platform's shortcut; lists every registered shortcut | Search screen with the system keyboard or voice | Global shortcut; system text entry | mirage, dialog, field · menu-in, menu-out |
| `tree-view` | `TreeView` · ui | Drill-in: a branch pushes a screen | Outline with disclosure, arrow keys, type-ahead, drag to reorder | Outline moved by direction keys | — | haze · accordion-in |
| `affix` | `Affix` · ui | Pins inside the safe area and above the keyboard | Pins once its container scrolls past a threshold | Not offered | Safe-area and keyboard insets | resin · — |
| `bottom-navigation` | `BottomNavigation` · ui | A Resin plane of destinations with Haze label fills, above the home indicator | Not shown: the rail takes its place | Not offered | Safe-area insets | dock · selection-travel |
| `navigation-menu` | `NavigationMenu` · ui | Each item pushes a screen holding its panel's content | A horizontal row of items whose rich panels open beneath them | Top row; an item's panel opens on Select | — | none, frost · menu-in, menu-out |
| `table-of-contents` | `TableOfContents` · ui | A sheet opened from the app bar | Trailing column that follows scroll | Not offered | — | haze · selection |
| `menubar` | `Menubar` · ui | Not shown; its commands stay in the command palette | In-window bar on Windows and Linux; the system menu bar on macOS | Not offered | macOS global menu; iPad keyboard menu | none, frost · menu-in, menu-out |
| `submenu` | `Submenu` · ui | Pushes within the sheet | Flyout with a safe hover triangle | Pushes within the list | — | frost · menu-in, menu-out |

## Actions (9)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `button` | `Button` · ui | Touch-up inside; sliding off cancels | Click, Space, Enter; optional shortcut | Select; focus rises | Haptic on press | control · press, hover |
| `icon-button` | `IconButton` · ui | Target padded to the minimum | Tooltip names it | Label shown beside the focused icon | — | control · press, icon-turn |
| `button-group` | `ButtonGroup` · ui | Stacks vertically when it would not fit | One shared surface | As regular | — | group · press, selection-travel |
| `split-button` | `SplitButton` · ui | Long press or the trailing part opens an action sheet | Trailing part opens a menu | Holding Select opens the list | — | group · menu-in, menu-out |
| `floating-action` | `FloatingAction` · ui | Above the dock, inside the safe area, clear of the keyboard | Rarely used; bottom trailing of its pane | Not offered | Safe-area and keyboard insets | control · press |
| `copy-button` | `CopyButton` · ui | As regular | Writes to the system clipboard, then confirms | Not offered | System clipboard | control · copy-confirm |
| `close-button` | `CloseButton` · ui | As regular | Also Escape | Not shown: Back closes | — | control · press |
| `action-bar` | `ActionBar` · ui | Bar above the dock or keyboard while items are selected | Bar at the pane's edge | Options list | — | dock · press |
| `speed-dial` | `SpeedDial` · ui | Fans upward from the floating action | Hover or click opens | Not offered | — | control · press, menu-in, menu-out |

## Inputs and forms (52)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `text-input` | `TextInput` · ui | Software keyboard of the declared kind; scrolls clear of the keyboard | Platform editing keys and context menu | Select opens the system text entry | Input method; autofill; spell check | field · field-focus, field-invalid, field-valid |
| `textarea` | `Textarea` · ui | Grows with content to a limit | Resizable by a handle | Select opens the system text entry | Input method; dictation | field · field-focus |
| `number-input` | `NumberInput` · ui | Numeric keyboard; steppers at the trailing edge | Arrow keys and wheel step | Stepper on left and right | Locale number format | field · field-focus, field-invalid, field-valid |
| `password-input` | `PasswordInput` · ui | Offers saved and strong passwords | Reveal toggle; no clipboard history | Select opens secure text entry | Password autofill; secure entry | field · field-focus, field-invalid, field-valid |
| `search-input` | `SearchInput` · ui | Search key on the keyboard; cancel beside the field; recent searches beneath | Platform find shortcut focuses it | System keyboard or voice | Voice entry where offered | field · field-focus, field-invalid, field-valid |
| `select` | `Select` · ui | The system's picker for a short plain list; otherwise a sheet of rows | The system's pop-up for a short plain list; otherwise a menu at the trigger | Full-height focus list | — | field, frost · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `combobox` | `Combobox` · ui | Full sheet with a search field | Filtered list under the field | Search screen | Input method | field, frost · popover-in, popover-out |
| `multi-select` | `MultiSelect` · ui | Sheet with toggling rows and Done | List with chips in the field | Focus list with toggles | — | field, compact, frost · field-focus, field-invalid, field-valid, menu-in, menu-out, list-in, list-out |
| `checkbox` | `Checkbox` · ui | The whole row is the target | Space toggles | Select toggles | Haptic on change | choice · check, check-off |
| `checkbox-group` | `CheckboxGroup` · ui | Inset grouped rows | A labelled group; arrow keys move between boxes | As regular | — | none · — |
| `radio` | `Radio` · ui | The whole row is the target | Arrow keys move and select | Select chooses | Haptic on change | choice · check, check-off |
| `radio-group` | `RadioGroup` · ui | Inset grouped rows | A labelled group; arrow keys move and select | As regular | — | none · — |
| `switch` | `Switch` · ui | Tap or drag the thumb | Space toggles | Select toggles | Haptic on change | choice · switch-on, switch-off |
| `slider` | `Slider` · ui | Drag anywhere on the track; value label lifts above the thumb | Arrow keys step, Page keys jump | Left and right step, accelerating when held | Haptic at steps and ends | choice · slider-step |
| `range-slider` | `RangeSlider` · ui | Two thumbs with separate targets | Tab moves between thumbs | One thumb at a time | Haptic at steps and ends | choice · slider-step |
| `segmented-control` | `SegmentedControl` · ui | Tap or drag the pill | Arrow keys | Left and right | Haptic on change | dock · selection-travel |
| `rating` | `Rating` · ui | Tap or slide | Arrow keys | Left and right | Haptic per step | none · selection |
| `pin-input` | `PinInput` · ui | One-time-code offer from the system; numeric keyboard | Paste fills every cell | On-screen digits | One-time-code autofill | field · field-focus, field-invalid, field-valid |
| `tags-input` | `TagsInput` · ui | Return adds; backspace removes | Comma or Enter adds | Not offered | Input method | field, compact · field-focus, field-invalid, field-valid, list-in, list-out |
| `chip` | `Chip` · ui | As regular | Resin tag; removable chips take Delete | As regular | — | control · selection, press |
| `color-input` | `ColorInput` · ui | Sheet with area, sliders and swatches | Popover; eyedropper where the system has one | Swatch grid | System colour sampler | field · field-focus, field-invalid, field-valid |
| `date-input` | `DateInput` · ui | Segments with a numeric keyboard, or the wheel form | Segmented field; arrows step each segment | Focus columns | Locale calendar and order | field · field-focus, field-invalid, field-valid |
| `date-picker` | `DatePicker` · ui | Sheet with a month that pages by swipe | Popover calendar; arrows move by day and week | Focus grid of days | Locale calendar and first weekday | field, frost, haze · field-focus, field-invalid, field-valid, menu-in, menu-out, selection, page-in |
| `date-range-picker` | `DateRangePicker` · ui | Full sheet, months scrolling vertically | Two months side by side | Two steps: start, then end | Locale calendar | field, frost, haze · field-focus, field-invalid, field-valid, menu-in, menu-out, selection, page-in |
| `time-input` | `TimeInput` · ui | Wheel columns | Segmented field | Focus columns | 12 or 24 hours from the system | field · field-focus, field-invalid, field-valid |
| `file-input` | `FileInput` · ui | Opens the document or photo picker | Opens the file dialog; accepts a drop | Not offered | System pickers | control, haze · list-in, list-out, progress-change |
| `dropzone` | `Dropzone` · ui | A button that opens the picker; accepts a drop from another app on a tablet | Drop target for files from the desktop | Not offered | Drag and drop; system pickers | haze · drag-pickup, drag-settle |
| `form-field` | `FormField` · ui | Label above; error beneath and scrolled into view | Label above or beside | As regular | — | none · — |
| `fieldset` | `Fieldset` · ui | Inset grouped section with a header | Titled group | As regular | — | haze · — |
| `transfer` | `Transfer` · ui | Two steps: choose, then review | Two lists with move controls and drag between them | Not offered | — | haze, control · list-in |
| `cascader` | `Cascader` · ui | Drill-in sheet | Columns in a popover | Drill-in list | — | field, frost, haze · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `mentions` | `Mentions` · ui | Suggestions in a bar above the keyboard | Suggestions at the caret | Not offered | Input method | frost, haze · menu-in, menu-out |
| `rich-text-surface` | `RichTextSurface` · editor | Formatting in a keyboard accessory bar; selection uses the system edit menu | Toolbar, shortcuts and the slash menu | Not offered | Input method; system edit menu | field, frost · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `helper-text` | `HelperText` · ui | As regular | Beneath the field, related to it in the tree | As regular | — | none · hint-in, hint-out |
| `autocomplete` | `Autocomplete` · ui | Suggestions above the keyboard | List under the field | Search screen | Input method | field, frost · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `native-select` *(delegated)* | `NativeSelect` · ui | The system's own picker | The system's pop-up menu where it has one | The system's list | System picker controls | field · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `date-time-picker` | `DateTimePicker` · ui | Sheet: calendar, then wheels | Popover with both | Two steps | Locale calendar and clock | field, frost · field-focus, field-invalid, field-valid, menu-in, menu-out, selection, page-in |
| `month-picker` | `MonthPicker` · ui | Wheel or grid in a sheet | Grid in a popover | Focus grid | Locale calendar | frost, haze · selection, page-in |
| `year-picker` | `YearPicker` · ui | Wheel in a sheet | Grid in a popover | Focus grid | Locale calendar | frost, haze · selection, page-in |
| `digital-clock` | `DigitalClock` · ui | As regular | A list of selectable times at a fixed interval | Focus list | 12 or 24 hours from the system | frost, haze · selection |
| `angle-slider` | `AngleSlider` · ui | Drag around the dial | Arrow keys step | Not offered | Haptic at detents | resin · slider-step |
| `knob` | `Knob` · ui | Vertical drag, fine with a second finger | Wheel and arrow keys | Left and right | Haptic at detents | resin · slider-step |
| `mask-input` | `MaskInput` · ui | Keyboard chosen from the mask | Typing fills the mask; paste is reformatted | Not offered | Input method | field · field-focus, field-invalid, field-valid |
| `json-input` | `JsonInput` · ui | Monospace editor with a validation bar | Editor with formatting on a shortcut | Not offered | — | field · field-focus, field-invalid, field-valid |
| `color-area` | `ColorArea` · ui | Drag; a loupe above the finger | Arrow keys in two axes | Not offered | — | resin · — |
| `color-slider` | `ColorSlider` · ui | As regular | As slider | Left and right | — | resin · — |
| `color-wheel` | `ColorWheel` · ui | Drag around the ring | Arrow keys step | Not offered | — | resin · — |
| `color-swatch` | `ColorSwatch` · ui | As regular | A named colour, never hue alone | As regular | — | none · selection |
| `color-swatch-picker` | `ColorSwatchPicker` · ui | Grid of swatches | Arrow keys in two axes | Focus grid | — | none · selection |
| `token-field` | `TokenField` · ui | As tags-input, with suggestions above the keyboard | Tokens edit in place | Not offered | Input method | field, compact · field-focus, field-invalid, field-valid, list-in, list-out |
| `upload` | `Upload` · ui | Picker, then rows with progress; continues in the background where the system allows | File dialog or drop; progress rows | Not offered | System pickers; background transfer | control, haze · list-in, list-out, progress-change |
| `upload-zone` | `UploadZone` · ui | A button with the accepted kinds stated | Large drop target | Not offered | Drag and drop | haze · drag-pickup, drag-settle |

## Data display (36)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `card` | `Card` · ui | Full-width in a list; the whole card is the target when it has one action | Hover light on fine pointers | Focusable; rises on focus | — | haze · list-in, list-out |
| `table` | `Table` · ui | Rows become stacked records | Columns, sticky header, horizontal scroll contained | Rows focus as a unit | — | table · list-in, list-out, highlight |
| `data-table` | `DataTable` · ui | Stacked records; sort and filter in a sheet; selection by long press | Sort, resize and reorder columns; grid keyboard model; context menu; multi-select | Rows focus as a unit; sort from the options key | Drag and drop of rows out of the window | table · list-in, highlight |
| `list` | `List` · ui | Inset sections, swipe actions, pull to refresh, edit mode | Selection with modifiers, context menu, keyboard | One focused row | Haptics; drag and drop | haze · list-in, list-out, reorder |
| `description-list` | `DescriptionList` · ui | Term above value | Two columns | As regular | — | haze · — |
| `avatar` | `Avatar` · ui | As regular | Circular; initials when no image | As regular | System image decoders | none · — |
| `avatar-group` | `AvatarGroup` · ui | As regular | Overlapping, with an overflow count | As regular | — | none · — |
| `badge` | `Badge` · ui | As regular | Count or dot | As regular | — | compact · highlight, attention |
| `status-badge` | `StatusBadge` · ui | As regular | Status pair with symbol and words | As regular | — | status · success, attention |
| `indicator` | `Indicator` · ui | As regular | A small circular Haze mark on a control, carrying its state; the state is named in the tree | As regular | — | indicator · — |
| `image` | `Image` · ui | Pinch to zoom where enabled | Reserved layout box; arrives with media-in | As regular | System image decoders | haze · media-in |
| `timeline` | `Timeline` · ui | Single column | Alternating or single column | Focus by item | — | resin · list-in |
| `accordion` | `Accordion` · ui | Full-width rows | Arrow keys between headers | Select toggles | — | haze · accordion-in, accordion-out |
| `collapse` | `Collapse` · ui | As regular | A region that opens and closes | As regular | — | none · accordion-in, accordion-out |
| `spoiler` | `Spoiler` · ui | As regular | Show more, show less | As regular | — | none · accordion-in |
| `carousel` | `Carousel` · ui | Finger-driven paging with a page control | Previous and next, arrow keys, touchpad swipe | One item per focus move | Haptic on page settle | control, haze · carousel-next, carousel-previous |
| `statistic` | `Statistic` · ui | As regular | A figure with its label | As regular | Locale number format | haze · highlight |
| `code` | `Code` · ui | As regular | Inline or block monospace, with an optional copy action | As regular | — | none · — |
| `kbd` | `Kbd` · ui | Not shown where there is no hardware keyboard | Shows the platform's own key names and symbols | Shows remote key glyphs | Platform key names | compact · — |
| `theme-icon` | `ThemeIcon` · ui | As regular | An icon on a tinted ground | As regular | — | none · — |
| `authored-bubble` | `AuthoredBubble` · ui | Long press opens reactions and the menu | Hover shows actions; context menu | Focusable | — | bubble · message-in |
| `caption` | `Caption` · ui | As regular | Descriptive text below or over media | As regular | — | stone · caption-in |
| `calendar` | `Calendar` · ui | Months scroll vertically; a day opens a sheet | Month grid; arrows move by day and week | Focus grid | Locale calendar | frost, haze · selection, page-in |
| `data-view` | `DataView` · ui | List layout only, switching to grid at medium | List and grid with a switch | Grid | — | haze · list-in, list-out |
| `image-list` | `ImageList` · ui | Two or three columns; opens the lightbox | Columns by width | Focus grid | — | haze · media-in |
| `organization-chart` | `OrganizationChart` · ui | Pan and pinch; a node opens a sheet | Pan, zoom, arrow keys along the tree | Direction keys along the tree | — | haze · accordion-in |
| `rolling-number` | `RollingNumber` · ui | As regular | Digits roll to a new value | As regular | Locale digits | none · — |
| `image-compare` | `ImageCompare` · ui | Drag the divider | Drag, or arrow keys | Left and right | — | resin · drag-pickup, drag-settle |
| `marquee` | `Marquee` · ui | Scrolls continuously; pauses while touched; removed under reduced motion | Scrolls continuously; pauses on hover and focus; removed under reduced motion | Scrolls continuously; pauses while focused | — | none · — |
| `overlay-badge` | `OverlayBadge` · ui | As regular | A badge anchored to a corner of its host | As regular | — | haze · attention |
| `navigation-tree` | `NavigationTree` · ui | Drill-in | Sidebar outline | Outline | — | haze · accordion-in |
| `resizable-table` | `ResizableTable` · ui | Columns fit the width; no resize handles | Drag column edges; double-click fits content | Not offered | — | table · list-in, highlight, resize-settle |
| `stat-card` | `StatCard` · ui | Full width, or two across | Grid cell | Focusable | — | haze · highlight |
| `kpi-tile` | `KpiTile` · ui | Two across | Grid cell | Focusable | — | haze · highlight |
| `trend-indicator` | `TrendIndicator` · ui | As regular | Direction by arrow and words, not colour alone | As regular | — | none · highlight |
| `delta-badge` | `DeltaBadge` · ui | As regular | Signed change with its symbol | As regular | Locale number format | haze · highlight |

## Feedback and status (15)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `alert` | `Alert` · ui | Full-width inline | Inline; dismissible | As regular | — | haze · attention |
| `toast` | `Toast` · ui | Rises above the dock, inside the safe area; swipe to dismiss | Bottom or top corner; pauses while hovered or focused | Top, inside the safe area | Haptic by status; announced politely | frost, haze · toast-in, toast-out |
| `notification` | `Notification` · ui | In-app row; mirrors to a system notification when the app is in the background, if the product opts in | As compact | In-app only | System notifications | frost, haze · toast-in, toast-out |
| `progress` | `Progress` · ui | As regular | Determinate bar, or the travelling indicator while pending | As regular | App-icon progress on desktop | none · progress-change, activity-travel |
| `ring-progress` | `RingProgress` · ui | As regular | Determinate ring, or the turning arc while pending | As regular | — | none · progress-change, success |
| `loader` | `Loader` · ui | As regular | A continuous indicator bound to pending work | As regular | — | none · activity-turn |
| `skeleton` | `Skeleton` · ui | As regular | Haze placeholders that resolve to content | As regular | — | none · skeleton-resolve, skeleton-sweep |
| `loading-overlay` | `LoadingOverlay` · ui | As regular | A Resin and Haze card over a busy region; the region is marked busy | As regular | — | mirage · — |
| `empty-state` | `EmptyState` · ui | Centred in the scroll view | Centred in the pane | Centred, action focused | — | haze · empty-in |
| `result` | `Result` · ui | Full screen with one primary action | Centred in the pane | Centred | Haptic by status | haze · success |
| `popconfirm` | `Popconfirm` · ui | Action sheet with the consequence stated | Popover at the trigger | Dialog | Haptic: the attention cue | frost, haze · popover-in, popover-out |
| `tour` | `Tour` · ui | Coach marks with a sheet for the text | Popover anchored to each target | Full-screen steps | — | frost, mirage · popover-in, popover-out |
| `semi-circle-progress` | `SemiCircleProgress` · ui | As regular | A half ring | As regular | — | none · progress-change |
| `meter-group` | `MeterGroup` · ui | As regular | Several proportions on one bar, with a legend | As regular | — | none · progress-change |
| `banner` | `Banner` · ui | Under the app bar, full width | Under the title bar | Top, inside the safe area | — | haze · toast-in, toast-out, attention |

## Overlays (11)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `dialog` | `Dialog` · ui | Alerts centred; anything with fields becomes a sheet | Centred Haze over Mirage | Centred; safest action focused | Back gesture | dialog, mirage · mirage, mirage-out, dismiss |
| `drawer` | `Drawer` · ui | From the leading edge by swipe, or from the bottom as a sheet | Side sheet, modal or docked | Trailing focus panel | Edge gestures | frost, mirage · drawer-in, drawer-out |
| `menu` | `Menu` · ui | Action sheet, or a menu at the control for short lists | Menu at the trigger; may leave the window | Focus list | System backdrop for out-of-window menus | frost, haze · menu-in, menu-out |
| `context-menu` | `ContextMenu` · ui | Long press: the item lifts as a preview with its menu | Secondary click and the context-menu key | Holding Select | Haptic on open | frost · menu-in, menu-out |
| `popover` | `Popover` · ui | Becomes a sheet at compact width | Anchored, with an arrow; may leave the window | Dialog | — | frost, haze · popover-in, popover-out |
| `hover-card` | `HoverCard` · ui | Long press previews | Hover with a delay; focus also opens | Focus dwell | — | frost · popover-in, popover-out |
| `tooltip` | `Tooltip` · ui | Long press on icon-only actions | Hover with a delay; focus; Escape dismisses | Focus dwell | — | frost · tooltip-in, tooltip-out |
| `scrim` | `Scrim` · ui | As regular | Mirage behind a modal | As regular | — | mirage · mirage, mirage-out |
| `portal` *(re-expressed)* | `Portal` · ui | The window's overlay layer | The overlay layer, or a separate window | The overlay layer | Child windows on desktop | none · — |
| `floating-window` | `FloatingWindow` · ui | Becomes a sheet | A draggable, resizable panel that stays inside the window; a product may promote it to a system utility window | Not offered | System windows | resin-panel · drawer-in, drawer-out |
| `overlay-arrow` | `OverlayArrow` · ui | As regular | The pointer on a popover, flipped by collision | Not offered | — | none · — |

## Typography (17)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `title` | `Title` · ui | As regular | Type step title; heading level set separately | As regular | Text scaling | none · — |
| `text` | `Text` · ui | As regular | Body type | As regular | Text scaling | none · — |
| `blockquote` | `Blockquote` · ui | As regular | Quoted text with attribution | As regular | — | haze · — |
| `mark` | `Mark` · ui | As regular | Highlighted run | As regular | — | none · highlight |
| `prose` | `Prose` · ui | Full width with gutters | Capped at the reading measure | Capped, larger leading | Text scaling | none · — |
| `highlight` | `Highlight` · ui | As regular | Marks matches of a query | As regular | — | haze · highlight |
| `number-formatter` | `NumberFormatter` · ui | As regular | Numbers, currency and units by locale | As regular | Locale formats | none · — |
| `display` | `Display` · ui | Smaller end of the display range | Larger end of the range | As regular | Text scaling | none · — |
| `heading` | `Heading` · ui | As regular | Type step heading | As regular | Text scaling | none · — |
| `lead` | `Lead` · ui | As regular | Introductory paragraph | As regular | — | none · — |
| `prose-list` | `ProseList` · ui | As regular | Ordered and unordered lists in prose | As regular | — | none · — |
| `code-block` | `CodeBlock` · ui | Horizontal scroll contained; copy button | Line numbers, copy, wrap toggle | Not offered | System clipboard | haze · — |
| `truncate` | `Truncate` · ui | Long press shows the whole text | Tooltip shows the whole text | Focus dwell shows it | — | none · — |
| `cite` | `Cite` · ui | As regular | A citation | As regular | — | none · — |
| `abbreviation` | `Abbreviation` · ui | Tap shows the expansion | Hover shows the expansion | Not offered | — | none · — |
| `text-balance` | `TextBalance` · ui | As regular | Balances line lengths in headings | As regular | — | none · — |
| `gradient-text` | `GradientText` · ui | As regular | Text filled with a palette gradient | As regular | — | none · — |

## Utility and behaviour (25)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `visually-hidden` *(re-expressed)* | `VisuallyHidden` · ui | As regular | An accessibility-tree node with no paint | As regular | Accessibility tree | none · — |
| `skip-link` *(re-expressed)* | `SkipLink` · ui | Not needed: landmarks and the rotor reach content | A landmark jump on the platform's shortcut | Not needed | Accessibility landmarks | haze · — |
| `focus-trap` | `FocusTrap` · ui | As regular | A focus scope that contains and restores | As regular | — | none · — |
| `transition` | `Transition` · ui | As regular | Presence bound to a recipe | As regular | — | none · — |
| `direction-provider` | `DirectionProvider` · ui | As regular | Sets left-to-right or right-to-left for a subtree; defaults to the system's | As regular | System locale | none · — |
| `theme-provider` | `Themed` · ui | As regular | The theme scope | As regular | System settings | none · — |
| `reduced-effects` | `ReducedEffects` · ui | As regular | Pins the effects axis for a subtree | As regular | System transparency setting | none · — |
| `resizable` | `Resizable` · ui | Not offered: panes are fixed or full-screen | Drag a divider; arrow keys resize; double-click resets | Not offered | Resize cursors | resin · resize-settle |
| `watermark` | `Watermark` · ui | As regular | A repeating mark layered over content, absent from the tree | As regular | — | none · — |
| `qr-code` | `QrCode` · ui | Raises screen brightness while shown full-screen, if the product asks | Renders a code | Renders a code for a phone to scan | Screen brightness | haze · — |
| `click-away` *(re-expressed)* | `ClickAway` · ui | Tap outside, and Back | Click outside, and Escape | Back | Back gesture | none · — |
| `animate-on-scroll` *(re-expressed)* | `AnimateOnScroll` · ui | As regular | Arrival when first scrolled into view, once | Arrival when first focused into view | — | none · — |
| `pressable` | `Pressable` · ui | Touch-up inside, slide-off cancels, long press | Click and keyboard activation | Select | Haptics | none · — |
| `focusable` | `Focusable` · ui | As regular | Joins the focus order and shows the ring by modality | Joins directional focus | — | none · — |
| `drag-handle` | `DragHandle` · ui | Long press, then drag; a keyboard-free alternative in the row's menu | Grab cursor; keyboard move with arrows | Move mode from the options key | Haptic on pickup and drop | drag-handle · drag-pickup, drag-settle |
| `drop-indicator` | `DropIndicator` · ui | As regular | Shows where a dragged item will land | Not offered | — | none · — |
| `virtualizer` | `Virtualizer` · ui | As regular | Windowed rows that keep the focused one | As regular | — | none · — |
| `shared-element-transition` | `SharedElement` · ui | Finger-driven where the transition is | One element carried between two views | As regular | — | none · — |
| `toolbar` | `Toolbar` · ui | Bar above the keyboard or the dock; overflow to an action sheet | In the title bar; arrow keys between items; customisable where the platform expects it | Options list | Window chrome | dock · — |

Not applicable (ruled 2 December 2026, S12-1):

- `no-ssr`: There is no server render in a native application
- `global-styles`: There is no global stylesheet; the theme scope carries every value
- `terminal`: Not applicable on every platform, by core's catalogue
- `border-beam`: Not applicable on every platform, by core's catalogue
- `router-provider`: Navigation is the view stack and the Navigation model; there is no URL router
- `ssr-provider`: There is no server render in a native application

## Charts (24)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `chart-surface` | `ChartSurface` · charts | Touch and hold shows the value; pinch zooms where enabled | Hover shows the value; keyboard steps through marks | Direction keys step through marks | Haptic on crossing a mark | haze · — |
| `bar-chart` | `BarChart` · charts | Horizontal bars when labels are long | Vertical or horizontal bars | As regular | — | none · mark-in |
| `line-chart` | `LineChart` · charts | Scrub with a finger | Hover crosshair | Step through points | — | none · mark-in |
| `area-chart` | `AreaChart` · charts | As regular | As line chart | As regular | — | none · — |
| `pie-chart` | `PieChart` · charts | Tap a segment | Hover or arrow keys choose a segment | Step through segments | — | none · mark-in |
| `donut-chart` | `DonutChart` · charts | As regular | As pie chart, with a centre figure | As regular | — | none · — |
| `scatter-chart` | `ScatterChart` · charts | Pinch zooms; tap chooses the nearest point | Hover the nearest point; drag to zoom | Step through points | — | none · — |
| `radar-chart` | `RadarChart` · charts | As regular | Axes labelled outside the web | As regular | — | none · — |
| `spark-line` | `SparkLine` · charts | As regular | An inline trend with a text summary | As regular | — | none · — |
| `gauge` | `Gauge` · charts | As regular | A value on an arc with its figure | As regular | — | none · — |
| `heatmap` | `Heatmap` · charts | Horizontal scroll contained; tap a cell | Hover a cell; arrow keys in two axes | Focus grid | — | none · — |
| `funnel-chart` | `FunnelChart` · charts | Vertical stages | Horizontal or vertical stages | As regular | — | none · — |
| `chart-legend` | `ChartLegend` · charts | Beneath the chart; tap toggles a series | Beside or beneath; click toggles | Focusable entries | — | haze · selection |
| `chart-tooltip` | `ChartTooltip` · charts | A fixed read-out above the chart, clear of the finger | At the pointer | A fixed read-out | — | frost · tooltip-in, tooltip-out |
| `calendar-heatmap` | `CalendarHeatmap` · charts | Scrolls by month | A year across | Focus grid | Locale calendar | none · — |
| `treemap` | `Treemap` · charts | Tap drills in | Hover names a tile; click drills in | Focus tiles | — | none · — |
| `sankey` | `Sankey` · charts | Horizontal scroll contained; tap a flow | Hover a flow | Step through flows | — | none · — |
| `candlestick-chart` | `CandlestickChart` · charts | Scrub and pinch | Crosshair and drag to zoom | Step through periods | — | none · — |
| `waterfall-chart` | `WaterfallChart` · charts | As regular | Running total by step | As regular | — | none · — |
| `bullet-chart` | `BulletChart` · charts | As regular | Measure against target and ranges | As regular | — | none · — |
| `box-plot` | `BoxPlot` · charts | As regular | Distribution with its five figures in the tree | As regular | — | none · — |
| `histogram` | `Histogram` · charts | As regular | Binned counts | As regular | — | none · — |
| `geo-map` | `GeoMap` · charts | Pan and pinch | Pan, wheel zoom, keyboard pan | Step through regions | — | none · — |
| `network-graph` | `NetworkGraph` · charts | Pan and pinch; tap a node | Drag nodes; hover highlights neighbours | Step through nodes | — | none · — |

## Media (5)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `video-player` | `VideoPlayer` · media | Controls appear on tap; double tap seeks; swipe down leaves full screen; rotates to landscape | Controls on hover; platform media keys; full screen | Transport on the remote; scrub with left and right | System decoders; picture in picture; lock-screen transport | resin, haze, stone, frost · media-in, menu-in, menu-out |
| `audio-player` | `AudioPlayer` · media | Mini-player above the dock that expands | Bar at the window's foot | Full-screen with artwork | System decoders; lock-screen transport; media keys | haze, resin, frost · media-in, menu-in, menu-out |
| `media-controls` | `MediaControls` · media | As regular | Resin transport over the media, hidden after a pause in input while playing | Shown while a key was recently pressed | Media keys and remote commands | resin, haze · — |
| `gallery` | `Gallery` · media | Grid; tap opens the lightbox with a shared element | Grid with keyboard selection | Focus grid | System image decoders | haze, mirage · media-in, caption-in, selection |
| `lightbox` | `Lightbox` · media | Swipe between items, pinch to zoom, swipe down to dismiss | Arrow keys, wheel zoom, Escape | Left and right; Back closes | Share | mirage · media-in, caption-in |

## Commerce (24)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `price` | `Price` · commerce | As regular | An amount in the buyer's locale | As regular | Locale currency format | none · — |
| `price-range` | `PriceRange` · commerce | As regular | Two amounts as a range | As regular | Locale currency format | none · — |
| `discount-badge` | `DiscountBadge` · commerce | As regular | A reduction stated in words and figures | As regular | — | haze · attention |
| `quantity-stepper` | `QuantityStepper` · commerce | Large minus and plus targets | Arrow keys and typing | Left and right | Haptic per step | field · slider-step |
| `variant-selector` | `VariantSelector` · commerce | As regular | Chips that wrap; unavailable ones stay visible and say so | Focus row | — | haze · selection |
| `stock-indicator` | `StockIndicator` · commerce | As regular | Availability in words with its status | As regular | — | none · — |
| `product-card` | `ProductCard` · commerce | Two across; long press previews | Grid cell with hover actions | Focusable poster | — | haze · list-in, list-out |
| `product-gallery` | `ProductGallery` · commerce | Swipe between images, pinch to zoom | Thumbnails beside the main image; hover zoom | One image per focus move | — | haze, mirage · media-in, selection |
| `cart-item` | `CartItem` · commerce | Swipe to remove; stepper inline | Row with stepper and remove | Row with an options list | Haptic on remove | haze · list-in, list-out |
| `cart-summary` | `CartSummary` · commerce | Pinned above the dock with the total | Trailing column | Trailing panel | — | haze · — |
| `coupon-input` | `CouponInput` · commerce | As regular | A field with apply, and the result in words | Not offered | — | field · field-focus, field-invalid, field-valid |
| `checkout-steps` | `CheckoutSteps` · commerce | One step per screen | Steps across the top | One step per screen | — | haze · selection |
| `payment-method` | `PaymentMethod` · commerce | The device wallet first, then other methods; never collects card data itself | Methods as radio rows | A code to finish on a phone | Device wallet sheet | haze · selection |
| `address-form` | `AddressForm` · commerce | The system offers saved addresses | Fields ordered by the country's format | Not offered | Address autofill | field · field-focus, field-invalid, field-valid |
| `order-summary` | `OrderSummary` · commerce | Collapsed to a total that expands | Trailing column | Panel | — | haze · — |
| `shipping-selector` | `ShippingSelector` · commerce | As regular | Radio rows with price and estimate | As regular | — | haze · selection |
| `delivery-estimate` | `DeliveryEstimate` · commerce | As regular | A date range in the buyer's locale | As regular | Locale date format | none · — |
| `wishlist-button` | `WishlistButton` · commerce | As regular | A toggle, announced as pressed or not | As regular | Haptic on change | control · press, selection |
| `review` | `Review` · commerce | As regular | A rating, its author, date and text | As regular | — | haze · list-in, list-out |
| `rating-summary` | `RatingSummary` · commerce | As regular | Average and distribution, with figures | As regular | — | haze · — |
| `filter-panel` | `FilterPanel` · commerce | A sheet with an apply button showing the result count | Leading column that filters as it changes | Options panel | — | frost, haze · — |
| `sort-select` | `SortSelect` · commerce | Action sheet | Menu | Focus list | — | field · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `compare-table` | `CompareTable` · commerce | Two products at a time, swiped between | Columns with a sticky first column | Not offered | — | table · — |
| `recently-viewed` | `RecentlyViewed` · commerce | As regular | Horizontal row | Focus shelf | — | none · list-in |

## Screens (15)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `screen` | `Screen` · blocks | A stack entry with an app bar, safe areas and the keyboard handled | A pane or a window | A focus region inside the overscan-safe area | Safe-area insets; back gesture | plastic, frost · — |
| `page-header` | `PageHeader` · blocks | Large collapsing title | Title, breadcrumb and actions in the title bar | Title only | Window chrome | frost · — |
| `view-stack` | `ViewStack` · blocks | Push and pop, pulled back from the edge | Push and pop inside a pane, with back in the toolbar | Push and pop on Select and Back | Back gesture; predictive back | none · view-push-in, view-push-out |
| `master-detail` | `MasterDetail` · blocks | List pushes detail | Two columns | List, then detail | — | frost, haze · page-in |
| `split-view` | `SplitView` · blocks | One region at a time | Two resizable regions; a fold is a divider | Not offered | Fold posture | none · resize-settle |
| `command-bar` | `CommandBar` · blocks | Toolbar above the dock | Toolbar in the title bar | Options list | Window chrome | dock · — |
| `status-bar` | `StatusBar` · blocks | A Stone line above the dock, only while there is status to report | A Stone bar at the foot of the view | Not offered | — | stone · — |
| `workspace` | `Workspace` · blocks | One document at a time, switched from a sheet | Tabs in the title bar, panes, inspector | Not offered | Multiple windows | plastic, frost · — |
| `focus-mode` | `FocusMode` · blocks | Hides the dock and bars; tap restores | Full screen, chrome hidden until the pointer moves | Not offered | System full screen | none · page-in, page-out |
| `empty-screen` | `EmptyScreen` · blocks | As regular | An empty state filling a screen | As regular | — | haze · empty-in |
| `error-screen` | `ErrorScreen` · blocks | As regular | What failed, in words, with a way forward | As regular | — | haze · page-in |
| `loading-screen` | `LoadingScreen` · blocks | As regular | Skeletons of the coming layout | As regular | — | none · skeleton-resolve |
| `offline-screen` | `OfflineScreen` · blocks | As regular | Says the device is offline and what still works | As regular | System reachability | haze · page-in |
| `not-found-screen` | `NotFoundScreen` · blocks | As regular | Says the destination no longer exists, with a way back | As regular | — | haze · page-in |
| `permission-screen` | `PermissionScreen` · blocks | Explains before the system asks; links to system settings when refused | As compact | As compact | System permission prompts and settings | haze · page-in |

## Blocks (20)

| Entry | Type · crate | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `dashboard-shell` | `DashboardShell` · blocks | Dock and stacked cards | Sidebar, toolbar and a grid of panels | Top row and focus grid | — | plastic, frost, control · — |
| `metrics-row` | `MetricsRow` · blocks | Two across, or a swiped row | A row of tiles | Focus row | — | none · — |
| `analytics-panel` | `AnalyticsPanel` · blocks | Chart with its range in a segmented control | Chart with toolbar and legend | Chart with a range row | — | haze · — |
| `data-table-block` | `DataTableBlock` · blocks | Search, filter sheet and stacked records | Toolbar, table, pagination and bulk actions | Not offered | — | table · — |
| `crud-form-block` | `CrudFormBlock` · blocks | Full-screen sheet with Cancel and Save in the bar | Dialog or pane with a footer | Not offered | — | frost, haze · — |
| `settings-block` | `SettingsBlock` · blocks | Grouped inset list that pushes detail | A settings window with a sidebar | Two columns of focus rows | — | haze · — |
| `auth-block` | `AuthBlock` · blocks | System credentials first, then fields | Centred card | A code to sign in on a phone | Credentials; biometrics | plastic, haze · — |
| `profile-block` | `ProfileBlock` · blocks | Header that collapses over a list | Two columns | Not offered | — | haze · — |
| `activity-feed` | `ActivityFeed` · blocks | Pull to refresh; rows with swipe actions | Timeline in a pane | Not offered | — | haze · list-in, list-out |
| `notification-centre` | `NotificationCentre` · blocks | A full screen from the bell | A popover or trailing panel | Not offered | System notifications | frost, haze · toast-in, toast-out, list-in, list-out |
| `player-shell` | `PlayerShell` · blocks | Mini-player that expands; queue as a sheet | Transport bar, queue in a side panel | Full-screen with a transport overlay | System transport | resin, haze · — |
| `playlist-block` | `PlaylistBlock` · blocks | Reorder in edit mode; swipe to remove | Drag to reorder; multi-select | Focus list | — | haze · list-in, list-out, reorder |
| `storefront-block` | `StorefrontBlock` · blocks | Two-column grid; filters and sort in a sheet; more loads on scroll | Product grid with a filter column, sort and pagination | Focus shelves by category | — | none · — |
| `product-detail-block` | `ProductDetailBlock` · blocks | Gallery, then details, with the buy bar pinned | Gallery beside details | Poster beside details | Device wallet | none · — |
| `checkout-block` | `CheckoutBlock` · blocks | One step per screen, wallet first | Steps beside the order summary | A code to finish on a phone | Device wallet; address autofill | frost, haze · — |
| `cart-drawer` | `CartDrawer` · blocks | A sheet with detents | A trailing drawer | Not offered | — | frost, haze · drawer-in, drawer-out |
| `pricing-block` | `PricingBlock` · blocks | Plans swiped between, with a page control | Plans side by side | Focus row | In-app purchase is the product's | haze · — |
| `onboarding-block` | `OnboardingBlock` · blocks | Paged, with a page control and permission primers | A window with steps | Full-screen steps | System permission prompts | frost, mirage · page-in, page-out |
| `search-block` | `SearchBlock` · blocks | Field in the app bar, scopes beneath, recent and suggested | Field in the toolbar with results in the content pane | Keyboard grid or voice, results as shelves | Voice entry | frost, haze · menu-in, menu-out, list-in, list-out |
| `editor-block` | `EditorBlock` · blocks | Document with a keyboard accessory bar | Toolbar, document and outline | Not offered | Input method; system edit menu | frost, haze · — |
