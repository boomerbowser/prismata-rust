# Disposition: every catalogue entry in Prismata Rust

**Generated. Do not edit.** Written by `tools/build-disposition.mjs` from
`tools/disposition.txt` and core's catalogue. Change the text file and run the
script. It fails if core has an entry this file lacks, or the reverse.

Core read: `@prismata/core` 5.11.0, the npm tarball the workspace pins (integrity `sha512-CsoZAst7TcTgvejzDlltTayhAf+WB0iZTo79FWtgtkcF5kAxi4ym41OhfFuV3XiqIRTay32VZM24FoqtrK44oA==`).

| | Entries |
|---|---|
| In core's catalogue and component model | 284 |
| Built as a component with device forms | 270 |
| Re-expressed as a platform mechanic, still with a status | 7 |
| Delegated to the operating system's own control | 1 |
| Not applicable, with a reason | 6 |

The forms are defined in `design/05-components.md` §1: **compact** is a
compact touch screen, **regular** a pointer or hardware keyboard, **room** a
television. Surface and motion are core's own assignments for the entry,
copied from the catalogue so the two can be read together. Meridian ruled
every disposition and every form as written on 2 December 2026 (plan entry
S-12; `applicability.md`), and on 23 December 2026 put 29 television forms back
that had been left out (P3-3).

**Availability (B-8).** Since 4.0 the component model gives each entry an
availability per system. The last section lists every place where what S-12
ruled amounts to something other than the model's value: each is a register
entry this library proposes to core through P-3, citing its ruling. Mapping a
ruled disposition into B-8 terms is bookkeeping; changing one is Meridian's.

## Layout and structure (14)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `app-shell` | `AppShell` · ui · container | Dock at the bottom, one stack per destination, content edge to edge under the system bars | Sidebar, title-bar toolbar, content, optional inspector | Top destination row over a focus region | Safe-area insets; window chrome; window activation | plastic, frost, dock, control, stone · — |
| `container` | `Container` · ui · container | Compact gutter token | Base and wide gutter tokens, capped at the container maximum | Inside the overscan-safe area | — | none · — |
| `grid` | `Grid` · ui · container | Columns collapse by size class | Explicit tracks | Focus moves by row and column | — | none · — |
| `simple-grid` | `SimpleGrid` · ui · container | Fewer columns, from the minimum cell width | Columns from the minimum cell width | Focus grid | — | none · — |
| `stack` | `Stack` · ui · container | As regular | Vertical flow at the spacing scale | As regular | — | none · — |
| `group` | `Group` · ui · container | Wraps | Horizontal flow, wraps | As regular | — | none · — |
| `divider` | `Divider` · ui · display | Inset to align with row text | Full width | As regular | Snapped to one device pixel | none · — |
| `aspect-ratio` | `AspectRatio` · ui · container | As regular | Holds a ratio | As regular | — | none · — |
| `scroll-area` | `ScrollArea` · ui · container | Platform inertia and over-scroll, edge fade, scroll-to-top from the status bar | Prismata scrollbar by surface, stable gutter, wheel and touchpad | Scrolls to keep focus inside the safe area | System scroll physics; status-bar tap | none · — |
| `center` | `Center` · ui · container | As regular | Centres its child | As regular | — | none · — |
| `space` | `Space` · ui · container | As regular | A gap from the spacing scale | As regular | — | none · — |
| `app-bar` | `AppBar` · ui · navigation | Large title that collapses into the bar on scroll; back at the leading edge | Merges into the window's title bar | Title only; actions move to the options key | Window chrome; back gesture | frost · — |
| `masonry` | `Masonry` · ui · container | Two columns | Columns by width | Rows with remembered focus | — | none · reorder |
| `overflow-list` | `OverflowList` · ui · container | Overflow becomes an action sheet | Overflow becomes a menu | Not offered | — | frost, control · — |

## Navigation (17)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `anchor` *(re-expressed)* | `Anchor` · ui · navigation | In-app destination or the system opener; long press previews | Link with a status hint; context menu to copy or open | Focusable link | System URL opener; link preview | none · — |
| `nav-link` *(re-expressed)* | `NavLink` · ui · navigation | Row that pushes onto the stack | A pill destination with icon, label and current-location dot; current by label weight | Focusable destination | — | nav-item · selection |
| `nav-rail` | `NavRail` · ui · navigation | Not shown: the dock takes its place | A leading Frost panel of destinations: icons at medium width, expanded to a sidebar when there is room | Not offered | — | frost, nav-item · selection |
| `dock` | `Dock` · ui · navigation | Floating Resin dock above the home indicator | Dock or toolbar cluster | Top row | Safe-area insets | dock, control, stone · selection-travel |
| `breadcrumbs` | `Breadcrumbs` · ui · navigation | Collapses to a back control titled with the parent | Full trail; middle crumbs collapse to a menu | Not shown: Back is the remote's | Back gesture | none · breadcrumb |
| `tabs` | `Tabs` · ui · navigation | Segments at the top; panels swipe | Segments; arrow keys move, pill travels | Row; moving down enters the panel | — | resin, control, frost · tab-in, selection-travel |
| `pagination` | `Pagination` · ui · navigation | Becomes load-more on scroll, or previous and next | Numbered pages | Previous and next | — | control, haze · selection |
| `stepper` | `Stepper` · ui · navigation | One step per screen with a progress header | Horizontal or vertical steps | One step per screen | — | control, haze, resin · selection, raise-complete |
| `burger` | `Burger` · ui · navigation | Opens the drawer | Toggles the sidebar | Select opens the sidebar from the leading edge and moves the focus into it; Back closes it | — | control · icon-turn |
| `command-palette` | `CommandPalette` · ui · overlay | Pull-down search sheet over the current screen | Floating panel on the platform's shortcut; lists every registered shortcut | Search screen with the system keyboard or voice | Global shortcut; system text entry | overlay, dialog, field, resin, haze · menu-in, menu-out |
| `tree-view` | `TreeView` · ui · navigation | Drill-in: a branch pushes a screen | Outline with disclosure, arrow keys, type-ahead, drag to reorder | Outline moved by direction keys | — | haze, resin · accordion-in |
| `affix` | `Affix` · ui · navigation | Pins inside the safe area and above the keyboard | Pins once its container scrolls past a threshold | Not offered | Safe-area and keyboard insets | resin · — |
| `bottom-navigation` | `BottomNavigation` · ui · navigation | A Resin plane of destinations with Haze label fills, above the home indicator | Not shown: the rail takes its place | The same plane at the bottom of the safe area; left and right move, Select opens | Safe-area insets | dock, control, haze · selection-travel |
| `navigation-menu` | `NavigationMenu` · ui · navigation | Each item pushes a screen holding its panel's content | A horizontal row of items whose rich panels open beneath them | Top row; an item's panel opens on Select | — | none, frost · menu-in, menu-out |
| `table-of-contents` | `TableOfContents` · ui · navigation | A sheet opened from the app bar | Trailing column that follows scroll | Not offered | — | haze, resin · selection |
| `menubar` | `Menubar` · ui · navigation | Not shown; its commands stay in the command palette | In-window bar on Windows and Linux; the system menu bar on macOS | A row at the top of the safe area; Select opens a menu, left and right move between menus, Back closes | macOS global menu; iPad keyboard menu | none, frost · menu-in, menu-out |
| `submenu` | `Submenu` · ui · navigation | Pushes within the sheet | Flyout with a safe hover triangle | Pushes within the list | — | frost, haze · menu-in, menu-out |

## Actions (9)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `button` | `Button` · ui · action | Touch-up inside; sliding off cancels | Click, Space, Enter; optional shortcut | Select; focus rises | Haptic on press | control · press, hover, release, hover-out, loading-in, loading-out |
| `icon-button` | `IconButton` · ui · action | Target padded to the minimum | Tooltip names it | Label shown beside the focused icon | — | control · press, icon-turn, release, loading-in, loading-out |
| `button-group` | `ButtonGroup` · ui · container | Stacks vertically when it would not fit | One shared surface | As regular | — | group · press, selection-travel |
| `split-button` | `SplitButton` · ui · action | Long press or the trailing part opens an action sheet | Trailing part opens a menu | Holding Select opens the list | — | group · menu-in, menu-out |
| `floating-action` | `FloatingAction` · ui · action | Above the dock, inside the safe area, clear of the keyboard | Rarely used; bottom trailing of its pane | Bottom trailing inside the safe area, the last stop of its region | Safe-area and keyboard insets | control · press |
| `copy-button` | `CopyButton` · ui · action | As regular | Writes to the system clipboard, then confirms | Copies inside the application, then confirms. Exception: tvOS has no clipboard to share with others | System clipboard | control · copy-confirm |
| `close-button` | `CloseButton` · ui · action | As regular | Also Escape | Not shown: Back closes | — | control · press |
| `action-bar` | `ActionBar` · ui · container | Bar above the dock or keyboard while items are selected | Bar at the pane's edge | Options list | — | group · press |
| `speed-dial` | `SpeedDial` · ui · action | Fans upward from the floating action | Hover or click opens | Select fans it upward; up and down move through the actions, Back closes | — | control · press, menu-in, menu-out |

## Inputs and forms (52)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `text-input` | `TextInput` · ui · text-entry | Software keyboard of the declared kind; scrolls clear of the keyboard | Platform editing keys and context menu | Select opens the system text entry | Input method; autofill; spell check | field, haze, control · field-focus, field-invalid, field-valid |
| `textarea` | `Textarea` · ui · text-entry | Grows with content to a limit | Resizable by a handle | Select opens the system text entry | Input method; dictation | field, haze, control · field-focus |
| `number-input` | `NumberInput` · ui · text-entry | Numeric keyboard; steppers at the trailing edge | Arrow keys and wheel step | Stepper on left and right | Locale number format | field, haze, control · field-focus, field-invalid, field-valid |
| `password-input` | `PasswordInput` · ui · text-entry | Offers saved and strong passwords | Reveal toggle; no clipboard history | Select opens secure text entry | Password autofill; secure entry | field, haze, control · field-focus, field-invalid, field-valid |
| `search-input` | `SearchInput` · ui · text-entry | Search key on the keyboard; cancel beside the field; recent searches beneath | Platform find shortcut focuses it | System keyboard or voice | Voice entry where offered | field, haze, control · field-focus, field-invalid, field-valid |
| `select` | `Select` · ui · choice | The system's picker for a short plain list; otherwise a sheet of rows | The system's pop-up for a short plain list; otherwise a menu at the trigger | Full-height focus list | — | field, frost, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `combobox` | `Combobox` · ui · choice | Full sheet with a search field | Filtered list under the field | Search screen | Input method | field, frost, haze, control · popover-in, popover-out |
| `multi-select` | `MultiSelect` · ui · choice | Sheet with toggling rows and Done | List with chips in the field | Focus list with toggles | — | field, compact, frost, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out, list-in, list-out |
| `checkbox` | `Checkbox` · ui · choice | The whole row is the target | Space toggles | Select toggles | Haptic on change | choice, haze, control · check, check-off |
| `checkbox-group` | `CheckboxGroup` · ui · choice | Inset grouped rows | A labelled group; arrow keys move between boxes | As regular | — | haze, control · — |
| `radio` | `Radio` · ui · choice | The whole row is the target | Arrow keys move and select | Select chooses | Haptic on change | choice, haze, control · check, check-off |
| `radio-group` | `RadioGroup` · ui · choice | Inset grouped rows | A labelled group; arrow keys move and select | As regular | — | haze, control · — |
| `switch` | `Switch` · ui · toggle | Tap or drag the thumb | Space toggles | Select toggles | Haptic on change | choice, haze · switch-on, switch-off |
| `slider` | `Slider` · ui · range | Drag anywhere on the track; value label lifts above the thumb | Arrow keys step, Page keys jump | Left and right step, accelerating when held | Haptic at steps and ends | choice · slider-step |
| `range-slider` | `RangeSlider` · ui · range | Two thumbs with separate targets | Tab moves between thumbs | One thumb at a time | Haptic at steps and ends | choice · slider-step |
| `segmented-control` | `SegmentedControl` · ui · choice | Tap or drag the pill | Arrow keys | Left and right | Haptic on change | resin, control · selection-travel |
| `rating` | `Rating` · ui · range | Tap or slide | Arrow keys | Left and right | Haptic per step | none · selection |
| `pin-input` | `PinInput` · ui · text-entry | One-time-code offer from the system; numeric keyboard | Paste fills every cell | On-screen digits | One-time-code autofill | field, haze, control · field-focus, field-invalid, field-valid |
| `tags-input` | `TagsInput` · ui · text-entry | Return adds; backspace removes | Comma or Enter adds | Select opens the system's text entry and each entry adds a tag; Select on a tag offers to remove it | Input method | field, compact, haze, control · field-focus, field-invalid, field-valid, list-in, list-out |
| `chip` | `Chip` · ui · toggle | As regular | Resin tag; removable chips take Delete | As regular | — | control · selection, press |
| `color-input` | `ColorInput` · ui · text-entry | Sheet with area, sliders and swatches | Popover; eyedropper where the system has one | Swatch grid | System colour sampler | field, haze, frost, control · field-focus, field-invalid, field-valid |
| `date-input` | `DateInput` · ui · text-entry | Segments with a numeric keyboard, or the wheel form | Segmented field; arrows step each segment | Focus columns | Locale calendar and order | field, haze, frost, control · field-focus, field-invalid, field-valid |
| `date-picker` | `DatePicker` · ui · choice | Sheet with a month that pages by swipe | Popover calendar; arrows move by day and week | Focus grid of days | Locale calendar and first weekday | field, frost, haze, resin · field-focus, field-invalid, field-valid, menu-in, menu-out, selection, page-in |
| `date-range-picker` | `DateRangePicker` · ui · choice | Full sheet, months scrolling vertically | Two months side by side | Two steps: start, then end | Locale calendar | field, frost, haze, resin · field-focus, field-invalid, field-valid, menu-in, menu-out, selection, page-in |
| `time-input` | `TimeInput` · ui · text-entry | Wheel columns | Segmented field | Focus columns | 12 or 24 hours from the system | field, haze, control · field-focus, field-invalid, field-valid |
| `file-input` | `FileInput` · ui · action | Opens the document or photo picker | Opens the file dialog; accepts a drop | Select opens a list of the files the application supplies. Exception: a television has no file panel to browse | System pickers | control, haze, resin · list-in, list-out, progress-change |
| `dropzone` | `Dropzone` · ui · action | A button that opens the picker; accepts a drop from another app on a tablet | Drop target for files from the desktop | A button that opens the list of files the application supplies. Exception: nothing can be dropped on a television | Drag and drop; system pickers | compact, haze, control · drag-pickup, drag-settle |
| `form-field` | `FormField` · ui · container | Label above; error beneath and scrolled into view | Label above or beside | As regular | — | haze, control · — |
| `fieldset` | `Fieldset` · ui · container | Inset grouped section with a header | Titled group | As regular | — | frost-haze, frost, haze, control · — |
| `transfer` | `Transfer` · ui · choice | Two steps: choose, then review | Two lists with move controls and drag between them | Not offered | — | haze, control, resin · list-in |
| `cascader` | `Cascader` · ui · choice | Drill-in sheet | Columns in a popover | Drill-in list | — | field, frost, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `mentions` | `Mentions` · ui · text-entry | Suggestions in a bar above the keyboard | Suggestions at the caret | A list of people beside the field adds one at the end. Exception: no suggestions while typing, because the system's text entry covers the screen | Input method | frost, haze, control · menu-in, menu-out |
| `rich-text-surface` | `RichTextSurface` · editor · text-entry | Formatting in a keyboard accessory bar; selection uses the system edit menu | Toolbar, shortcuts and the slash menu | Focus moves by paragraph; Select opens the system's text entry, and a row of formats applies to the whole paragraph. Exception: no formatting of part of a paragraph | Input method; system edit menu | field, frost, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `helper-text` | `HelperText` · ui · display | As regular | Beneath the field, related to it in the tree | As regular | — | none · hint-in, hint-out |
| `autocomplete` | `Autocomplete` · ui · choice | Suggestions above the keyboard | List under the field | Search screen | Input method | field, frost, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `native-select` *(delegated)* | `NativeSelect` · ui · choice | The system's own picker | The system's pop-up menu where it has one | The system's list | System picker controls | field, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `date-time-picker` | `DateTimePicker` · ui · choice | Sheet: calendar, then wheels | Popover with both | Two steps | Locale calendar and clock | field, frost, haze, control · field-focus, field-invalid, field-valid, menu-in, menu-out, selection, page-in |
| `month-picker` | `MonthPicker` · ui · choice | Wheel or grid in a sheet | Grid in a popover | Focus grid | Locale calendar | frost, haze, resin · selection, page-in |
| `year-picker` | `YearPicker` · ui · choice | Wheel in a sheet | Grid in a popover | Focus grid | Locale calendar | frost, haze, resin · selection, page-in |
| `digital-clock` | `DigitalClock` · ui · choice | As regular | A list of selectable times at a fixed interval | Focus list | 12 or 24 hours from the system | frost, haze, resin · selection |
| `angle-slider` | `AngleSlider` · ui · range | Drag around the dial | Arrow keys step | Select takes hold; left and right step, holding goes faster; Select lets go and Back undoes | Haptic at detents | resin, haze, control · slider-step |
| `knob` | `Knob` · ui · range | Vertical drag, fine with a second finger | Wheel and arrow keys | Left and right | Haptic at detents | resin, haze, control · slider-step |
| `mask-input` | `MaskInput` · ui · text-entry | Keyboard chosen from the mask | Typing fills the mask; paste is reformatted | The system's text entry, then the mask is applied | Input method | field, haze, control · field-focus, field-invalid, field-valid |
| `json-input` | `JsonInput` · ui · text-entry | Monospace editor with a validation bar | Editor with formatting on a shortcut | The system's text entry, then the validation bar says what is wrong and where | — | field, haze, control · field-focus, field-invalid, field-valid |
| `color-area` | `ColorArea` · ui · range | Drag; a loupe above the finger | Arrow keys in two axes | Select takes hold; the arrows step in two axes; Select lets go and Back undoes | — | resin · — |
| `color-slider` | `ColorSlider` · ui · range | As regular | As slider | Left and right | — | resin · — |
| `color-wheel` | `ColorWheel` · ui · range | Drag around the ring | Arrow keys step | Select takes hold; left and right step around the ring; Select lets go and Back undoes | — | resin · — |
| `color-swatch` | `ColorSwatch` · ui · choice | As regular | A named colour, never hue alone | As regular | — | none · selection |
| `color-swatch-picker` | `ColorSwatchPicker` · ui · choice | Grid of swatches | Arrow keys in two axes | Focus grid | — | none · selection |
| `token-field` | `TokenField` · ui · text-entry | As tags-input, with suggestions above the keyboard | Tokens edit in place | As tags-input, with the suggestions as a list under the field once the text entry closes | Input method | field, compact, haze, control · field-focus, field-invalid, field-valid, list-in, list-out |
| `upload` | `Upload` · ui · action | Picker, then rows with progress; continues in the background where the system allows | File dialog or drop; progress rows | As file-input, then rows with progress; Select on a row offers to stop or retry it | System pickers; background transfer | control, haze, resin · list-in, list-out, progress-change |
| `upload-zone` | `UploadZone` · ui · action | A button with the accepted kinds stated | Large drop target | As dropzone, with the accepted kinds stated. Exception: nothing can be dropped on a television | Drag and drop | compact, haze, control · drag-pickup, drag-settle |

## Data display (36)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `card` | `Card` · ui · container | Full-width in a list; the whole card is the target when it has one action | Hover light on fine pointers | Focusable; rises on focus | — | compact, frost, haze, resin · list-in, list-out |
| `table` | `Table` · ui · display | Rows become stacked records | Columns, sticky header, horizontal scroll contained | Rows focus as a unit | — | table, resin, haze · list-in, list-out, highlight |
| `data-table` | `DataTable` · ui · display | Stacked records; sort and filter in a sheet; selection by long press | Sort, resize and reorder columns; grid keyboard model; context menu; multi-select | Rows focus as a unit; sort from the options key | Drag and drop of rows out of the window | table, resin, haze · list-in, highlight |
| `list` | `List` · ui · display | Inset sections, swipe actions, pull to refresh, edit mode | Selection with modifiers, context menu, keyboard | One focused row | Haptics; drag and drop | compact, resin, haze · list-in, list-out, reorder |
| `description-list` | `DescriptionList` · ui · display | Term above value | Two columns | As regular | — | frost-haze · — |
| `avatar` | `Avatar` · ui · display | As regular | Circular; initials when no image | As regular | System image decoders | none · — |
| `avatar-group` | `AvatarGroup` · ui · display | As regular | Overlapping, with an overflow count | As regular | — | none · — |
| `badge` | `Badge` · ui · status | As regular | Count or dot | As regular | — | compact, control, haze, frost · highlight, attention |
| `status-badge` | `StatusBadge` · ui · status | As regular | Status pair with symbol and words | As regular | — | status, frost · success, attention |
| `indicator` | `Indicator` · ui · status | As regular | A small circular Haze mark on a control, carrying its state; the state is named in the tree | As regular | — | indicator, resin, haze, field · — |
| `image` | `Image` · ui · media | Pinch to zoom where enabled | Reserved layout box; arrives with media-in | As regular | System image decoders | haze, frost · media-in |
| `timeline` | `Timeline` · ui · display | Single column | Alternating or single column | Focus by item | — | resin, control · list-in, raise-complete |
| `accordion` | `Accordion` · ui · display | Full-width rows | Arrow keys between headers | Select toggles | — | compact, resin, haze · accordion-in, accordion-out |
| `collapse` | `Collapse` · ui · display | As regular | A region that opens and closes | As regular | — | none · accordion-in, accordion-out |
| `spoiler` | `Spoiler` · ui · display | As regular | Show more, show less | As regular | — | none · accordion-in |
| `carousel` | `Carousel` · ui · display | Finger-driven paging with a page control | Previous and next, arrow keys, touchpad swipe | One item per focus move | Haptic on page settle | control, haze, frost · carousel-next, carousel-previous |
| `statistic` | `Statistic` · ui · display | As regular | A figure with its label | As regular | Locale number format | haze, frost · highlight |
| `code` | `Code` · ui · display | As regular | Inline or block monospace, with an optional copy action | As regular | — | control · — |
| `kbd` | `Kbd` · ui · display | Not shown where there is no hardware keyboard | Shows the platform's own key names and symbols | Shows remote key glyphs | Platform key names | compact, resin, frost · — |
| `theme-icon` | `ThemeIcon` · ui · display | As regular | An icon on a tinted ground | As regular | — | none · — |
| `authored-bubble` | `AuthoredBubble` · ui · display | Long press opens reactions and the menu | Hover shows actions; context menu | Focusable | — | frost, bubble, resin, haze · message-in |
| `caption` | `Caption` · ui · media | As regular | Descriptive text below or over media | As regular | — | stone, frost · caption-in |
| `calendar` | `Calendar` · ui · display | Months scroll vertically; a day opens a sheet | Month grid; arrows move by day and week | Focus grid | Locale calendar | frost, haze, control · selection, page-in |
| `data-view` | `DataView` · ui · display | List layout only, switching to grid at medium | List and grid with a switch | Grid | — | compact, resin, haze · list-in, list-out |
| `image-list` | `ImageList` · ui · media | Two or three columns; opens the lightbox | Columns by width | Focus grid | — | compact, frost, haze · media-in |
| `organization-chart` | `OrganizationChart` · ui · display | Pan and pinch; a node opens a sheet | Pan, zoom, arrow keys along the tree | Direction keys along the tree | — | compact, resin, haze · accordion-in |
| `rolling-number` | `RollingNumber` · ui · display | As regular | Digits roll to a new value | As regular | Locale digits | none · — |
| `image-compare` | `ImageCompare` · ui · media | Drag the divider | Drag, or arrow keys | Left and right | — | resin, control · drag-pickup, drag-settle |
| `marquee` | `Marquee` · ui · display | Scrolls continuously; pauses while touched; removed under reduced motion | Scrolls continuously; pauses on hover and focus; removed under reduced motion | Scrolls continuously; pauses while focused | — | control · — |
| `overlay-badge` | `OverlayBadge` · ui · display | As regular | A badge anchored to a corner of its host | As regular | — | frost-haze, resin · attention |
| `navigation-tree` | `NavigationTree` · ui · navigation | Drill-in | Sidebar outline | Outline | — | haze, resin · accordion-in |
| `resizable-table` | `ResizableTable` · ui · display | Columns fit the width; no resize handles | Drag column edges; double-click fits content | Select on a column's edge takes hold; left and right step its width; Select lets go and Back undoes | — | table, resin, haze · list-in, highlight, resize-settle |
| `stat-card` | `StatCard` · ui · display | Full width, or two across | Grid cell | Focusable | — | frost-haze · highlight |
| `kpi-tile` | `KpiTile` · ui · display | Two across | Grid cell | Focusable | — | compact, resin, haze · highlight |
| `trend-indicator` | `TrendIndicator` · ui · status | As regular | Direction by arrow and words, not colour alone | As regular | — | none · highlight |
| `delta-badge` | `DeltaBadge` · ui · status | As regular | Signed change with its symbol | As regular | Locale number format | haze, status, frost · highlight |

## Feedback and status (15)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `alert` | `Alert` · ui · status | Full-width inline | Inline; dismissible | As regular | — | frost-haze · attention |
| `toast` | `Toast` · ui · status | Rises above the dock, inside the safe area; swipe to dismiss | Bottom or top corner; pauses while hovered or focused | Top, inside the safe area | Haptic by status; announced politely | frost, haze · toast-in, toast-out |
| `notification` | `Notification` · ui · status | In-app row; mirrors to a system notification when the app is in the background, if the product opts in | As compact | In-app only | System notifications | frost, haze · toast-in, toast-out |
| `progress` | `Progress` · ui · status | As regular | Determinate bar, or the travelling indicator while pending | As regular | App-icon progress on desktop | none · progress-change, activity-travel |
| `ring-progress` | `RingProgress` · ui · status | As regular | Determinate ring, or the turning arc while pending | As regular | — | none · progress-change, success |
| `loader` | `Loader` · ui · status | As regular | A continuous indicator bound to pending work | As regular | — | none · activity-turn |
| `skeleton` | `Skeleton` · ui · status | As regular | Haze placeholders that resolve to content | As regular | — | none · skeleton-resolve, skeleton-sweep |
| `loading-overlay` | `LoadingOverlay` · ui · status | As regular | A Resin and Haze card over a busy region; the region is marked busy | As regular | — | overlay · — |
| `empty-state` | `EmptyState` · ui · status | Centred in the scroll view | Centred in the pane | Centred, action focused | — | frost-haze · empty-in |
| `result` | `Result` · ui · status | Full screen with one primary action | Centred in the pane | Centred | Haptic by status | frost-haze · success |
| `popconfirm` | `Popconfirm` · ui · overlay | Action sheet with the consequence stated | Popover at the trigger | Dialog | Haptic: the attention cue | frost, haze · popover-in, popover-out |
| `tour` | `Tour` · ui · overlay | Coach marks with a sheet for the text | Popover anchored to each target | Full-screen steps | — | frost, overlay · popover-in, popover-out |
| `semi-circle-progress` | `SemiCircleProgress` · ui · status | As regular | A half ring | As regular | — | none · progress-change |
| `meter-group` | `MeterGroup` · ui · status | As regular | Several proportions on one bar, with a legend | As regular | — | none · progress-change |
| `banner` | `Banner` · ui · status | Under the app bar, full width | Under the title bar | Top, inside the safe area | — | frost-haze · toast-in, toast-out, attention |

## Overlays (11)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `dialog` | `Dialog` · ui · overlay | Alerts centred; anything with fields becomes a sheet | Centred Haze over Mirage | Centred; safest action focused | Back gesture | dialog, overlay, haze · overlay, overlay-out, dismiss, dialog-in, dialog-out |
| `drawer` | `Drawer` · ui · overlay | From the leading edge by swipe, or from the bottom as a sheet | Side sheet, modal or docked | Trailing focus panel | Edge gestures | frost, overlay · drawer-in, drawer-out |
| `menu` | `Menu` · ui · overlay | Action sheet, or a menu at the control for short lists | Menu at the trigger; may leave the window | Focus list | System backdrop for out-of-window menus | frost, haze · menu-in, menu-out |
| `context-menu` | `ContextMenu` · ui · overlay | Long press: the item lifts as a preview with its menu | Secondary click and the context-menu key | Holding Select | Haptic on open | frost · menu-in, menu-out |
| `popover` | `Popover` · ui · overlay | Becomes a sheet at compact width | Anchored, with an arrow; may leave the window | Dialog | — | frost, haze · popover-in, popover-out, popover-reposition |
| `hover-card` | `HoverCard` · ui · overlay | Long press previews | Hover with a delay; focus also opens | Focus dwell | — | frost, haze · popover-in, popover-out, popover-reposition |
| `tooltip` | `Tooltip` · ui · overlay | Long press on icon-only actions | Hover with a delay; focus; Escape dismisses | Focus dwell | — | frost · tooltip-in, tooltip-out |
| `scrim` | `Scrim` · ui · overlay | As regular | Mirage behind a modal | As regular | — | overlay · overlay, overlay-out |
| `portal` *(re-expressed)* | `Portal` · ui · container | The window's overlay layer | The overlay layer, or a separate window | The overlay layer | Child windows on desktop | none · — |
| `floating-window` | `FloatingWindow` · ui · overlay | Becomes a sheet | A draggable, resizable panel that stays inside the window; a product may promote it to a system utility window | A panel inside the safe area; the options key offers Move and Resize, and then the arrows step | System windows | resin-panel, haze · drawer-in, drawer-out, window-resize |
| `overlay-arrow` | `OverlayArrow` · ui · display | As regular | The pointer on a popover, flipped by collision | Not offered | — | none · — |

## Typography (17)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `title` | `Title` · ui · display | As regular | Type step title; heading level set separately | As regular | Text scaling | none · — |
| `text` | `Text` · ui · display | As regular | Body type | As regular | Text scaling | none · — |
| `blockquote` | `Blockquote` · ui · display | As regular | Quoted text with attribution | As regular | — | frost-haze · — |
| `mark` | `Mark` · ui · display | As regular | Highlighted run | As regular | — | none · highlight |
| `prose` | `Prose` · ui · display | Full width with gutters | Capped at the reading measure | Capped, larger leading | Text scaling | none · — |
| `highlight` | `Highlight` · ui · display | As regular | Marks matches of a query | As regular | — | haze, resin · highlight |
| `number-formatter` | `NumberFormatter` · ui · display | As regular | Numbers, currency and units by locale | As regular | Locale formats | none · — |
| `display` | `Display` · ui · display | Smaller end of the display range | Larger end of the range | As regular | Text scaling | none · — |
| `heading` | `Heading` · ui · display | As regular | Type step heading | As regular | Text scaling | none · — |
| `lead` | `Lead` · ui · display | As regular | Introductory paragraph | As regular | — | none · — |
| `prose-list` | `ProseList` · ui · display | As regular | Ordered and unordered lists in prose | As regular | — | none · — |
| `code-block` | `CodeBlock` · ui · display | Horizontal scroll contained; copy button | Line numbers, copy, wrap toggle | Not offered | System clipboard | compact, resin, haze · — |
| `truncate` | `Truncate` · ui · display | Long press shows the whole text | Tooltip shows the whole text | Focus dwell shows it | — | none · — |
| `cite` | `Cite` · ui · display | As regular | A citation | As regular | — | none · — |
| `abbreviation` | `Abbreviation` · ui · display | Tap shows the expansion | Hover shows the expansion | Its paragraph takes the focus, and Select shows the expansions in it | — | none · — |
| `text-balance` | `TextBalance` · ui · display | As regular | Balances line lengths in headings | As regular | — | none · — |
| `gradient-text` | `GradientText` · ui · display | As regular | Text filled with a palette gradient | As regular | — | none · — |

## Utility and behaviour (25)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `visually-hidden` *(re-expressed)* | `VisuallyHidden` · ui · display | As regular | An accessibility-tree node with no paint | As regular | Accessibility tree | frost · — |
| `skip-link` *(re-expressed)* | `SkipLink` · ui · navigation | Not needed: landmarks and the rotor reach content | A landmark jump on the platform's shortcut | Not needed | Accessibility landmarks | compact, resin · — |
| `focus-trap` | `FocusTrap` · ui · container | As regular | A focus scope that contains and restores | As regular | — | none · — |
| `transition` | `Transition` · ui · display | As regular | Presence bound to a recipe | As regular | — | resin · — |
| `direction-provider` | `DirectionProvider` · ui · container | As regular | Sets left-to-right or right-to-left for a subtree; defaults to the system's | As regular | System locale | resin, haze · — |
| `theme-provider` | `Themed` · ui · container | As regular | The theme scope | As regular | System settings | resin · — |
| `reduced-effects` | `ReducedEffects` · ui · container | As regular | Pins the effects axis for a subtree | As regular | System transparency setting | frost, haze · — |
| `resizable` | `Resizable` · ui · range | Not offered: panes are fixed or full-screen | Drag a divider; arrow keys resize; double-click resets | The divider is a stop; Select takes hold, left and right step, Select lets go and Back undoes | Resize cursors | resin, haze, control · resize-settle |
| `watermark` | `Watermark` · ui · display | As regular | A repeating mark layered over content, absent from the tree | As regular | — | frost, haze · — |
| `qr-code` | `QrCode` · ui · media | Raises screen brightness while shown full-screen, if the product asks | Renders a code | Renders a code for a phone to scan | Screen brightness | frost-haze · — |
| `click-away` *(re-expressed)* | `ClickAway` · ui · container | Tap outside, and Back | Click outside, and Escape | Back | Back gesture | frost · — |
| `animate-on-scroll` *(re-expressed)* | `AnimateOnScroll` · ui · display | As regular | Arrival when first scrolled into view, once | Arrival when first focused into view | — | resin · — |
| `pressable` | `Pressable` · ui · action | Touch-up inside, slide-off cancels, long press | Click and keyboard activation | Select | Haptics | control · — |
| `focusable` | `Focusable` · ui · action | As regular | Joins the focus order and shows the ring by modality | Joins directional focus | — | control · — |
| `drag-handle` | `DragHandle` · ui · action | Long press, then drag; a keyboard-free alternative in the row's menu | Grab cursor; keyboard move with arrows | Move mode from the options key | Haptic on pickup and drop | drag-handle, resin, haze · drag-pickup, drag-settle |
| `drop-indicator` | `DropIndicator` · ui · status | As regular | Shows where a dragged item will land | Shows where the held item will land as the arrows move it | — | resin, haze · — |
| `virtualizer` | `Virtualizer` · ui · container | As regular | Windowed rows that keep the focused one | As regular | — | none · — |
| `shared-element-transition` | `SharedElement` · ui · media | Finger-driven where the transition is | One element carried between two views | As regular | — | none · — |
| `toolbar` | `Toolbar` · ui · container | Bar above the keyboard or the dock; overflow to an action sheet | In the title bar; arrow keys between items; customisable where the platform expects it | Options list | Window chrome | dock, control · — |

Not applicable (ruled 2 December 2026, S12-1):

- `no-ssr`: There is no server render in a native application
- `global-styles`: There is no global stylesheet; the theme scope carries every value
- `terminal`: Not applicable on every platform, by core's catalogue
- `border-beam`: Not applicable on every platform, by core's catalogue
- `router-provider`: Navigation is the view stack and the Navigation model; there is no URL router
- `ssr-provider`: There is no server render in a native application

## Charts (24)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `chart-surface` | `ChartSurface` · charts · chart | Touch and hold shows the value; pinch zooms where enabled | Hover shows the value; keyboard steps through marks | Direction keys step through marks | Haptic on crossing a mark | haze, resin · — |
| `bar-chart` | `BarChart` · charts · chart | Horizontal bars when labels are long | Vertical or horizontal bars | As regular | — | resin, haze · mark-in |
| `line-chart` | `LineChart` · charts · chart | Scrub with a finger | Hover crosshair | Step through points | — | resin, haze · mark-in |
| `area-chart` | `AreaChart` · charts · chart | As regular | As line chart | As regular | — | resin, haze · — |
| `pie-chart` | `PieChart` · charts · chart | Tap a segment | Hover or arrow keys choose a segment | Step through segments | — | resin, haze · mark-in |
| `donut-chart` | `DonutChart` · charts · chart | As regular | As pie chart, with a centre figure | As regular | — | resin, haze · — |
| `scatter-chart` | `ScatterChart` · charts · chart | Pinch zooms; tap chooses the nearest point | Hover the nearest point; drag to zoom | Step through points | — | resin, haze · — |
| `radar-chart` | `RadarChart` · charts · chart | As regular | Axes labelled outside the web | As regular | — | resin, haze · — |
| `spark-line` | `SparkLine` · charts · chart | As regular | An inline trend with a text summary | As regular | — | none · — |
| `gauge` | `Gauge` · charts · chart | As regular | A value on an arc with its figure | As regular | — | none · — |
| `heatmap` | `Heatmap` · charts · chart | Horizontal scroll contained; tap a cell | Hover a cell; arrow keys in two axes | Focus grid | — | resin, haze · — |
| `funnel-chart` | `FunnelChart` · charts · chart | Vertical stages | Horizontal or vertical stages | As regular | — | resin, haze · — |
| `chart-legend` | `ChartLegend` · charts · chart | Beneath the chart; tap toggles a series | Beside or beneath; click toggles | Focusable entries | — | haze, resin · selection |
| `chart-tooltip` | `ChartTooltip` · charts · chart | A fixed read-out above the chart, clear of the finger | At the pointer | A fixed read-out | — | frost, resin, haze · tooltip-in, tooltip-out |
| `calendar-heatmap` | `CalendarHeatmap` · charts · chart | Scrolls by month | A year across | Focus grid | Locale calendar | resin, haze · — |
| `treemap` | `Treemap` · charts · chart | Tap drills in | Hover names a tile; click drills in | Focus tiles | — | resin, haze · — |
| `sankey` | `Sankey` · charts · chart | Horizontal scroll contained; tap a flow | Hover a flow | Step through flows | — | resin, haze · — |
| `candlestick-chart` | `CandlestickChart` · charts · chart | Scrub and pinch | Crosshair and drag to zoom | Step through periods | — | resin, haze · — |
| `waterfall-chart` | `WaterfallChart` · charts · chart | As regular | Running total by step | As regular | — | resin, haze · — |
| `bullet-chart` | `BulletChart` · charts · chart | As regular | Measure against target and ranges | As regular | — | none · — |
| `box-plot` | `BoxPlot` · charts · chart | As regular | Distribution with its five figures in the tree | As regular | — | resin, haze · — |
| `histogram` | `Histogram` · charts · chart | As regular | Binned counts | As regular | — | resin, haze · — |
| `geo-map` | `GeoMap` · charts · chart | Pan and pinch | Pan, wheel zoom, keyboard pan | Step through regions | — | resin, haze · — |
| `network-graph` | `NetworkGraph` · charts · chart | Pan and pinch; tap a node | Drag nodes; hover highlights neighbours | Step through nodes | — | resin, haze · — |

## Media (5)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `video-player` | `VideoPlayer` · media · media | Controls appear on tap; double tap seeks; swipe down leaves full screen; rotates to landscape | Controls on hover; platform media keys; full screen | Transport on the remote; scrub with left and right | System decoders; picture in picture; lock-screen transport | resin, haze, stone, frost · media-in, menu-in, menu-out |
| `audio-player` | `AudioPlayer` · media · media | Mini-player above the dock that expands | Bar at the window's foot | Full-screen with artwork | System decoders; lock-screen transport; media keys | haze, resin, frost · media-in, menu-in, menu-out |
| `media-controls` | `MediaControls` · media · media | As regular | Resin transport over the media, hidden after a pause in input while playing | Shown while a key was recently pressed | Media keys and remote commands | resin, haze · — |
| `gallery` | `Gallery` · media · media | Grid; tap opens the lightbox with a shared element | Grid with keyboard selection | Focus grid | System image decoders | compact, overlay, resin, haze · media-in, caption-in, selection |
| `lightbox` | `Lightbox` · media · overlay | Swipe between items, pinch to zoom, swipe down to dismiss | Arrow keys, wheel zoom, Escape | Left and right; Back closes | Share | overlay, control · media-in, caption-in |

## Commerce (24)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `price` | `Price` · commerce · display | As regular | An amount in the buyer's locale | As regular | Locale currency format | none · — |
| `price-range` | `PriceRange` · commerce · display | As regular | Two amounts as a range | As regular | Locale currency format | none · — |
| `discount-badge` | `DiscountBadge` · commerce · status | As regular | A reduction stated in words and figures | As regular | — | haze, control, status, frost · attention |
| `quantity-stepper` | `QuantityStepper` · commerce · range | Large minus and plus targets | Arrow keys and typing | Left and right | Haptic per step | field, control, haze · slider-step |
| `variant-selector` | `VariantSelector` · commerce · choice | As regular | Chips that wrap; unavailable ones stay visible and say so | Focus row | — | haze, resin · selection |
| `stock-indicator` | `StockIndicator` · commerce · status | As regular | Availability in words with its status | As regular | — | none · — |
| `product-card` | `ProductCard` · commerce · container | Two across; long press previews | Grid cell with hover actions | Focusable poster | — | compact, resin, haze, frost · list-in, list-out |
| `product-gallery` | `ProductGallery` · commerce · media | Swipe between images, pinch to zoom | Thumbnails beside the main image; hover zoom | One image per focus move | — | compact, overlay, resin, haze · media-in, selection |
| `cart-item` | `CartItem` · commerce · container | Swipe to remove; stepper inline | Row with stepper and remove | Row with an options list | Haptic on remove | compact, resin, haze · list-in, list-out |
| `cart-summary` | `CartSummary` · commerce · container | Pinned above the dock with the total | Trailing column | Trailing panel | — | frost-haze, resin · — |
| `coupon-input` | `CouponInput` · commerce · text-entry | As regular | A field with apply, and the result in words | Not offered | — | field, control, haze · field-focus, field-invalid, field-valid |
| `checkout-steps` | `CheckoutSteps` · commerce · navigation | One step per screen | Steps across the top | One step per screen | — | haze, resin · selection |
| `payment-method` | `PaymentMethod` · commerce · choice | The device wallet first, then other methods; never collects card data itself | Methods as radio rows | A code to finish on a phone | Device wallet sheet | compact, resin, haze, control · selection |
| `address-form` | `AddressForm` · commerce · text-entry | The system offers saved addresses | Fields ordered by the country's format | One field a row, each through the system's text entry; the country comes from a list and reorders the rest | Address autofill | field, control, haze · field-focus, field-invalid, field-valid |
| `order-summary` | `OrderSummary` · commerce · status | Collapsed to a total that expands | Trailing column | Panel | — | frost-haze, resin · — |
| `shipping-selector` | `ShippingSelector` · commerce · choice | As regular | Radio rows with price and estimate | As regular | — | compact, resin, haze, control · selection |
| `delivery-estimate` | `DeliveryEstimate` · commerce · status | As regular | A date range in the buyer's locale | As regular | Locale date format | none · — |
| `wishlist-button` | `WishlistButton` · commerce · toggle | As regular | A toggle, announced as pressed or not | As regular | Haptic on change | control · press, selection |
| `review` | `Review` · commerce · display | As regular | A rating, its author, date and text | As regular | — | frost-haze · list-in, list-out |
| `rating-summary` | `RatingSummary` · commerce · display | As regular | Average and distribution, with figures | As regular | — | haze, frost · — |
| `filter-panel` | `FilterPanel` · commerce · choice | A sheet with an apply button showing the result count | Leading column that filters as it changes | Options panel | — | frost, haze, control · — |
| `sort-select` | `SortSelect` · commerce · choice | Action sheet | Menu | Focus list | — | field, control, haze, frost · field-focus, field-invalid, field-valid, menu-in, menu-out |
| `compare-table` | `CompareTable` · commerce · display | Two products at a time, swiped between | Columns with a sticky first column | Not offered | — | table, resin, haze · — |
| `recently-viewed` | `RecentlyViewed` · commerce · container | As regular | Horizontal row | Focus shelf | — | resin, haze · list-in |

## Screens (15)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `screen` | `Screen` · blocks · container | A stack entry with an app bar, safe areas and the keyboard handled | A pane or a window | A focus region inside the overscan-safe area | Safe-area insets; back gesture | plastic, frost, resin, haze · — |
| `page-header` | `PageHeader` · blocks · container | Large collapsing title | Title, breadcrumb and actions in the title bar | Title only | Window chrome | frost · — |
| `view-stack` | `ViewStack` · blocks · navigation | Push and pop, pulled back from the edge | Push and pop inside a pane, with back in the toolbar | Push and pop on Select and Back | Back gesture; predictive back | plastic, frost, resin, haze · view-push-in, view-push-out |
| `master-detail` | `MasterDetail` · blocks · container | List pushes detail | Two columns | List, then detail | — | frost, haze, plastic, resin · page-in |
| `split-view` | `SplitView` · blocks · container | One region at a time | Two resizable regions; a fold is a divider | Two regions side by side; the focus moves between them, and the divider works as resizable | Fold posture | plastic, resin, haze, control · resize-settle |
| `command-bar` | `CommandBar` · blocks · container | Toolbar above the dock | Toolbar in the title bar | Options list | Window chrome | dock, resin · — |
| `status-bar` | `StatusBar` · blocks · status | A Stone line above the dock, only while there is status to report | A Stone bar at the foot of the view | Not offered | — | frost, stone · — |
| `workspace` | `Workspace` · blocks · container | One document at a time, switched from a sheet | Tabs in the title bar, panes, inspector | Tabs in the top row and up to two panes; the options key opens the inspector | Multiple windows | plastic, frost, haze · — |
| `focus-mode` | `FocusMode` · blocks · toggle | Hides the dock and bars; tap restores | Full screen, chrome hidden until the pointer moves | Not offered | System full screen | plastic, frost, haze · page-in, page-out |
| `empty-screen` | `EmptyScreen` · blocks · status | As regular | An empty state filling a screen | As regular | — | frost-haze, plastic · empty-in |
| `error-screen` | `ErrorScreen` · blocks · status | As regular | What failed, in words, with a way forward | As regular | — | frost-haze, plastic · page-in |
| `loading-screen` | `LoadingScreen` · blocks · status | As regular | Skeletons of the coming layout | As regular | — | plastic, resin, haze · skeleton-resolve |
| `offline-screen` | `OfflineScreen` · blocks · status | As regular | Says the device is offline and what still works | As regular | System reachability | frost-haze, plastic · page-in |
| `not-found-screen` | `NotFoundScreen` · blocks · status | As regular | Says the destination no longer exists, with a way back | As regular | — | frost-haze, plastic · page-in |
| `permission-screen` | `PermissionScreen` · blocks · status | Explains before the system asks; links to system settings when refused | As compact | As compact | System permission prompts and settings | frost-haze, plastic · page-in |

## Blocks (20)

| Entry | Type · crate · role | Compact | Regular | Room | Native | Core: surface · motion |
|---|---|---|---|---|---|---|
| `dashboard-shell` | `DashboardShell` · blocks · container | Dock and stacked cards | Sidebar, toolbar and a grid of panels | Top row and focus grid | — | plastic, frost, control, stone · — |
| `metrics-row` | `MetricsRow` · blocks · display | Two across, or a swiped row | A row of tiles | Focus row | — | resin, haze · — |
| `analytics-panel` | `AnalyticsPanel` · blocks · chart | Chart with its range in a segmented control | Chart with toolbar and legend | Chart with a range row | — | frost-haze, resin · — |
| `data-table-block` | `DataTableBlock` · blocks · display | Search, filter sheet and stacked records | Toolbar, table, pagination and bulk actions | Not offered | — | table, resin, haze · — |
| `crud-form-block` | `CrudFormBlock` · blocks · container | Full-screen sheet with Cancel and Save in the bar | Dialog or pane with a footer | A dialog of fields, one a row, with Cancel and Save below | — | frost, haze, control · — |
| `settings-block` | `SettingsBlock` · blocks · container | Grouped inset list that pushes detail | A settings window with a sidebar | Two columns of focus rows | — | frost-haze, resin, control · — |
| `auth-block` | `AuthBlock` · blocks · container | System credentials first, then fields | Centred card | A code to sign in on a phone | Credentials; biometrics | plastic, frost-haze, resin, control · — |
| `profile-block` | `ProfileBlock` · blocks · container | Header that collapses over a list | Two columns | Not offered | — | compact, resin, haze, control · — |
| `activity-feed` | `ActivityFeed` · blocks · display | Pull to refresh; rows with swipe actions | Timeline in a pane | Not offered | — | frost-haze, resin · list-in, list-out |
| `notification-centre` | `NotificationCentre` · blocks · display | A full screen from the bell | A popover or trailing panel | Not offered | System notifications | frost, haze · toast-in, toast-out, list-in, list-out |
| `player-shell` | `PlayerShell` · blocks · media | Mini-player that expands; queue as a sheet | Transport bar, queue in a side panel | Full-screen with a transport overlay | System transport | resin, haze · — |
| `playlist-block` | `PlaylistBlock` · blocks · choice | Reorder in edit mode; swipe to remove | Drag to reorder; multi-select | Focus list | — | compact, resin, haze · list-in, list-out, reorder |
| `storefront-block` | `StorefrontBlock` · blocks · container | Two-column grid; filters and sort in a sheet; more loads on scroll | Product grid with a filter column, sort and pagination | Focus shelves by category | — | resin, haze, frost · — |
| `product-detail-block` | `ProductDetailBlock` · blocks · container | Gallery, then details, with the buy bar pinned | Gallery beside details | Poster beside details | Device wallet | resin, haze · — |
| `checkout-block` | `CheckoutBlock` · blocks · container | One step per screen, wallet first | Steps beside the order summary | A code to finish on a phone | Device wallet; address autofill | frost, haze, control · — |
| `cart-drawer` | `CartDrawer` · blocks · overlay | A sheet with detents | A trailing drawer | Not offered | — | frost, haze, overlay · drawer-in, drawer-out |
| `pricing-block` | `PricingBlock` · blocks · choice | Plans swiped between, with a page control | Plans side by side | Focus row | In-app purchase is the product's | compact, resin, haze · — |
| `onboarding-block` | `OnboardingBlock` · blocks · overlay | Paged, with a page control and permission primers | A window with steps | Full-screen steps | System permission prompts | frost, overlay, haze · page-in, page-out, raise-complete |
| `search-block` | `SearchBlock` · blocks · overlay | Field in the app bar, scopes beneath, recent and suggested | Field in the toolbar with results in the content pane | Keyboard grid or voice, results as shelves | Voice entry | frost, haze, overlay, resin · menu-in, menu-out, list-in, list-out |
| `editor-block` | `EditorBlock` · blocks · text-entry | Document with a keyboard accessory bar | Toolbar, document and outline | The outline at the leading edge moves the document; the document edits as rich-text-surface. Exception: no formatting of part of a paragraph | Input method; system edit menu | frost, haze · — |

## Exceptions on a television (7)

What a remote or a television cannot do, listed as Meridian asked (P3-3). Everything
else these entries do has a form above.

| Entry | What a person cannot do there |
|---|---|
| `copy-button` | tvOS has no clipboard to share with others |
| `file-input` | a television has no file panel to browse |
| `dropzone` | nothing can be dropped on a television |
| `mentions` | no suggestions while typing, because the system's text entry covers the screen |
| `rich-text-surface` | no formatting of part of a paragraph |
| `upload-zone` | nothing can be dropped on a television |
| `editor-block` | no formatting of part of a paragraph |

## Register entries to propose (P-3)

| System | Entries whose availability differs from the model |
|---|---|
| `windows` | 7 |
| `linux` | 7 |
| `macos` | 7 |
| `ios` | 7 |
| `android` | 7 |
| `tv` | 23 |

| Entry | System | Model | Ruled here | Ruling |
|---|---|---|---|---|
| `overflow-list` | tv | prismata | not-applicable | S12-3 |
| `nav-rail` | tv | prismata | not-applicable | S12-3 |
| `affix` | tv | prismata | not-applicable | S12-3 |
| `table-of-contents` | tv | prismata | not-applicable | S12-3 |
| `transfer` | tv | prismata | not-applicable | S12-3 |
| `native-select` | windows | prismata | native-substitute | S12-2 |
| `native-select` | linux | prismata | native-substitute | S12-2 |
| `native-select` | macos | prismata | native-substitute | S12-2 |
| `native-select` | ios | prismata | native-substitute | S12-2 |
| `native-select` | android | prismata | native-substitute | S12-2 |
| `native-select` | tv | prismata | native-substitute | S12-2 |
| `overlay-arrow` | tv | prismata | not-applicable | S12-3 |
| `code-block` | tv | prismata | not-applicable | S12-3 |
| `no-ssr` | windows | prismata | not-applicable | S12-1 |
| `no-ssr` | linux | prismata | not-applicable | S12-1 |
| `no-ssr` | macos | prismata | not-applicable | S12-1 |
| `no-ssr` | ios | prismata | not-applicable | S12-1 |
| `no-ssr` | android | prismata | not-applicable | S12-1 |
| `no-ssr` | tv | prismata | not-applicable | S12-1 |
| `global-styles` | windows | prismata | not-applicable | S12-1 |
| `global-styles` | linux | prismata | not-applicable | S12-1 |
| `global-styles` | macos | prismata | not-applicable | S12-1 |
| `global-styles` | ios | prismata | not-applicable | S12-1 |
| `global-styles` | android | prismata | not-applicable | S12-1 |
| `global-styles` | tv | prismata | not-applicable | S12-1 |
| `terminal` | windows | prismata | not-applicable | S12-1 |
| `terminal` | linux | prismata | not-applicable | S12-1 |
| `terminal` | macos | prismata | not-applicable | S12-1 |
| `terminal` | ios | prismata | not-applicable | S12-1 |
| `terminal` | android | prismata | not-applicable | S12-1 |
| `terminal` | tv | prismata | not-applicable | S12-1 |
| `border-beam` | windows | prismata | not-applicable | S12-1 |
| `border-beam` | linux | prismata | not-applicable | S12-1 |
| `border-beam` | macos | prismata | not-applicable | S12-1 |
| `border-beam` | ios | prismata | not-applicable | S12-1 |
| `border-beam` | android | prismata | not-applicable | S12-1 |
| `border-beam` | tv | prismata | not-applicable | S12-1 |
| `router-provider` | windows | prismata | not-applicable | S12-1 |
| `router-provider` | linux | prismata | not-applicable | S12-1 |
| `router-provider` | macos | prismata | not-applicable | S12-1 |
| `router-provider` | ios | prismata | not-applicable | S12-1 |
| `router-provider` | android | prismata | not-applicable | S12-1 |
| `router-provider` | tv | prismata | not-applicable | S12-1 |
| `ssr-provider` | windows | prismata | not-applicable | S12-1 |
| `ssr-provider` | linux | prismata | not-applicable | S12-1 |
| `ssr-provider` | macos | prismata | not-applicable | S12-1 |
| `ssr-provider` | ios | prismata | not-applicable | S12-1 |
| `ssr-provider` | android | prismata | not-applicable | S12-1 |
| `ssr-provider` | tv | prismata | not-applicable | S12-1 |
| `coupon-input` | tv | prismata | not-applicable | S12-3 |
| `compare-table` | tv | prismata | not-applicable | S12-3 |
| `status-bar` | tv | prismata | not-applicable | S12-3 |
| `focus-mode` | tv | prismata | not-applicable | S12-3 |
| `data-table-block` | tv | prismata | not-applicable | S12-3 |
| `profile-block` | tv | prismata | not-applicable | S12-3 |
| `activity-feed` | tv | prismata | not-applicable | S12-3 |
| `notification-centre` | tv | prismata | not-applicable | S12-3 |
| `cart-drawer` | tv | prismata | not-applicable | S12-3 |
