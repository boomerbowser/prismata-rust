# Applicability: Meridian's ruling on every catalogue entry

Plan entry S-12. **Ruled on 2 December 2026: every disposition and every form
as written** (`requirements.md`, "S-11 and S-12 rulings"; the decisions are in
`s11-s12-decisions.md`). Recorded from `tools/disposition.txt` at that date, for
core 3.2.1 at `51e876c`. Kept until plan entry P-2 creates core's status record
`libraries/status/rust.json`. What each form does is in `disposition.md`.

| Entry | Category | Disposition | Compact | Regular | Room | Ruling |
284 entries: 270 build, 7 re-expressed, 1 delegated, 6 not-applicable.

|---|---|---|---|---|---|---|
| `app-shell` | 01 layout | build | offered | offered | offered | S12-4 |
| `container` | 01 layout | build | offered | offered | offered | S12-4 |
| `grid` | 01 layout | build | offered | offered | offered | S12-4 |
| `simple-grid` | 01 layout | build | offered | offered | offered | S12-4 |
| `stack` | 01 layout | build | as regular | offered | as regular | S12-4 |
| `group` | 01 layout | build | offered | offered | as regular | S12-4 |
| `divider` | 01 layout | build | offered | offered | as regular | S12-4 |
| `aspect-ratio` | 01 layout | build | as regular | offered | as regular | S12-4 |
| `scroll-area` | 01 layout | build | offered | offered | offered | S12-4 |
| `center` | 01 layout | build | as regular | offered | as regular | S12-4 |
| `space` | 01 layout | build | as regular | offered | as regular | S12-4 |
| `app-bar` | 01 layout | build | offered | offered | offered | S12-4 |
| `masonry` | 01 layout | build | offered | offered | offered | S12-4 |
| `overflow-list` | 01 layout | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `anchor` | 02 navigation | re-expressed | offered | offered | offered | S12-2 |
| `nav-link` | 02 navigation | re-expressed | offered | offered | offered | S12-2 |
| `nav-rail` | 02 navigation | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `dock` | 02 navigation | build | offered | offered | offered | S12-4 |
| `breadcrumbs` | 02 navigation | build | offered | offered | offered | S12-4 |
| `tabs` | 02 navigation | build | offered | offered | offered | S12-4 |
| `pagination` | 02 navigation | build | offered | offered | offered | S12-4 |
| `stepper` | 02 navigation | build | offered | offered | offered | S12-4 |
| `burger` | 02 navigation | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `command-palette` | 02 navigation | build | offered | offered | offered | S12-4 |
| `tree-view` | 02 navigation | build | offered | offered | offered | S12-4 |
| `affix` | 02 navigation | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `bottom-navigation` | 02 navigation | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `navigation-menu` | 02 navigation | build | offered | offered | offered | S12-4 |
| `table-of-contents` | 02 navigation | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `menubar` | 02 navigation | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `submenu` | 02 navigation | build | offered | offered | offered | S12-4 |
| `button` | 03 actions | build | offered | offered | offered | S12-4 |
| `icon-button` | 03 actions | build | offered | offered | offered | S12-4 |
| `button-group` | 03 actions | build | offered | offered | as regular | S12-4 |
| `split-button` | 03 actions | build | offered | offered | offered | S12-4 |
| `floating-action` | 03 actions | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `copy-button` | 03 actions | build | as regular | offered | not offered (S12-3) | S12-4, S12-3 |
| `close-button` | 03 actions | build | as regular | offered | offered | S12-4 |
| `action-bar` | 03 actions | build | offered | offered | offered | S12-4 |
| `speed-dial` | 03 actions | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `text-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `textarea` | 04 inputs | build | offered | offered | offered | S12-4 |
| `number-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `password-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `search-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `select` | 04 inputs | build | offered | offered | offered | S12-4 |
| `combobox` | 04 inputs | build | offered | offered | offered | S12-4 |
| `multi-select` | 04 inputs | build | offered | offered | offered | S12-4 |
| `checkbox` | 04 inputs | build | offered | offered | offered | S12-4 |
| `checkbox-group` | 04 inputs | build | offered | offered | as regular | S12-4 |
| `radio` | 04 inputs | build | offered | offered | offered | S12-4 |
| `radio-group` | 04 inputs | build | offered | offered | as regular | S12-4 |
| `switch` | 04 inputs | build | offered | offered | offered | S12-4 |
| `slider` | 04 inputs | build | offered | offered | offered | S12-4 |
| `range-slider` | 04 inputs | build | offered | offered | offered | S12-4 |
| `segmented-control` | 04 inputs | build | offered | offered | offered | S12-4 |
| `rating` | 04 inputs | build | offered | offered | offered | S12-4 |
| `pin-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `tags-input` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `chip` | 04 inputs | build | as regular | offered | as regular | S12-4 |
| `color-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `date-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `date-picker` | 04 inputs | build | offered | offered | offered | S12-4 |
| `date-range-picker` | 04 inputs | build | offered | offered | offered | S12-4 |
| `time-input` | 04 inputs | build | offered | offered | offered | S12-4 |
| `file-input` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `dropzone` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `form-field` | 04 inputs | build | offered | offered | as regular | S12-4 |
| `fieldset` | 04 inputs | build | offered | offered | as regular | S12-4 |
| `transfer` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `cascader` | 04 inputs | build | offered | offered | offered | S12-4 |
| `mentions` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `rich-text-surface` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `helper-text` | 04 inputs | build | as regular | offered | as regular | S12-4 |
| `autocomplete` | 04 inputs | build | offered | offered | offered | S12-4 |
| `native-select` | 04 inputs | delegated | offered | offered | offered | S12-2 |
| `date-time-picker` | 04 inputs | build | offered | offered | offered | S12-4 |
| `month-picker` | 04 inputs | build | offered | offered | offered | S12-4 |
| `year-picker` | 04 inputs | build | offered | offered | offered | S12-4 |
| `digital-clock` | 04 inputs | build | as regular | offered | offered | S12-4 |
| `angle-slider` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `knob` | 04 inputs | build | offered | offered | offered | S12-4 |
| `mask-input` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `json-input` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `color-area` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `color-slider` | 04 inputs | build | as regular | offered | offered | S12-4 |
| `color-wheel` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `color-swatch` | 04 inputs | build | as regular | offered | as regular | S12-4 |
| `color-swatch-picker` | 04 inputs | build | offered | offered | offered | S12-4 |
| `token-field` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `upload` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `upload-zone` | 04 inputs | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `card` | 05 data display | build | offered | offered | offered | S12-4 |
| `table` | 05 data display | build | offered | offered | offered | S12-4 |
| `data-table` | 05 data display | build | offered | offered | offered | S12-4 |
| `list` | 05 data display | build | offered | offered | offered | S12-4 |
| `description-list` | 05 data display | build | offered | offered | as regular | S12-4 |
| `avatar` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `avatar-group` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `badge` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `status-badge` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `indicator` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `image` | 05 data display | build | offered | offered | as regular | S12-4 |
| `timeline` | 05 data display | build | offered | offered | offered | S12-4 |
| `accordion` | 05 data display | build | offered | offered | offered | S12-4 |
| `collapse` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `spoiler` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `carousel` | 05 data display | build | offered | offered | offered | S12-4 |
| `statistic` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `code` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `kbd` | 05 data display | build | offered | offered | offered | S12-4 |
| `theme-icon` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `authored-bubble` | 05 data display | build | offered | offered | offered | S12-4 |
| `caption` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `calendar` | 05 data display | build | offered | offered | offered | S12-4 |
| `data-view` | 05 data display | build | offered | offered | offered | S12-4 |
| `image-list` | 05 data display | build | offered | offered | offered | S12-4 |
| `organization-chart` | 05 data display | build | offered | offered | offered | S12-4 |
| `rolling-number` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `image-compare` | 05 data display | build | offered | offered | offered | S12-4 |
| `marquee` | 05 data display | build | offered | offered | offered | S12-4 |
| `overlay-badge` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `navigation-tree` | 05 data display | build | offered | offered | offered | S12-4 |
| `resizable-table` | 05 data display | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `stat-card` | 05 data display | build | offered | offered | offered | S12-4 |
| `kpi-tile` | 05 data display | build | offered | offered | offered | S12-4 |
| `trend-indicator` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `delta-badge` | 05 data display | build | as regular | offered | as regular | S12-4 |
| `alert` | 06 feedback | build | offered | offered | as regular | S12-4 |
| `toast` | 06 feedback | build | offered | offered | offered | S12-4 |
| `notification` | 06 feedback | build | offered | offered | offered | S12-4 |
| `progress` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `ring-progress` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `loader` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `skeleton` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `loading-overlay` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `empty-state` | 06 feedback | build | offered | offered | offered | S12-4 |
| `result` | 06 feedback | build | offered | offered | offered | S12-4 |
| `popconfirm` | 06 feedback | build | offered | offered | offered | S12-4 |
| `tour` | 06 feedback | build | offered | offered | offered | S12-4 |
| `semi-circle-progress` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `meter-group` | 06 feedback | build | as regular | offered | as regular | S12-4 |
| `banner` | 06 feedback | build | offered | offered | offered | S12-4 |
| `dialog` | 07 overlays | build | offered | offered | offered | S12-4 |
| `drawer` | 07 overlays | build | offered | offered | offered | S12-4 |
| `menu` | 07 overlays | build | offered | offered | offered | S12-4 |
| `context-menu` | 07 overlays | build | offered | offered | offered | S12-4 |
| `popover` | 07 overlays | build | offered | offered | offered | S12-4 |
| `hover-card` | 07 overlays | build | offered | offered | offered | S12-4 |
| `tooltip` | 07 overlays | build | offered | offered | offered | S12-4 |
| `scrim` | 07 overlays | build | as regular | offered | as regular | S12-4 |
| `portal` | 07 overlays | re-expressed | offered | offered | offered | S12-2 |
| `floating-window` | 07 overlays | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `overlay-arrow` | 07 overlays | build | as regular | offered | not offered (S12-3) | S12-4, S12-3 |
| `title` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `text` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `blockquote` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `mark` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `prose` | 08 typography | build | offered | offered | offered | S12-4 |
| `highlight` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `number-formatter` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `display` | 08 typography | build | offered | offered | as regular | S12-4 |
| `heading` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `lead` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `prose-list` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `code-block` | 08 typography | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `truncate` | 08 typography | build | offered | offered | offered | S12-4 |
| `cite` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `abbreviation` | 08 typography | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `text-balance` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `gradient-text` | 08 typography | build | as regular | offered | as regular | S12-4 |
| `visually-hidden` | 09 utility | re-expressed | as regular | offered | as regular | S12-2 |
| `skip-link` | 09 utility | re-expressed | offered | offered | offered | S12-2 |
| `focus-trap` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `transition` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `direction-provider` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `theme-provider` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `reduced-effects` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `resizable` | 09 utility | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `watermark` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `qr-code` | 09 utility | build | offered | offered | offered | S12-4 |
| `click-away` | 09 utility | re-expressed | offered | offered | offered | S12-2 |
| `animate-on-scroll` | 09 utility | re-expressed | as regular | offered | offered | S12-2 |
| `no-ssr` | 09 utility | not applicable | — | — | — | S12-1 |
| `global-styles` | 09 utility | not applicable | — | — | — | S12-1 |
| `terminal` | 09 utility | not applicable | — | — | — | S12-1 |
| `border-beam` | 09 utility | not applicable | — | — | — | S12-1 |
| `pressable` | 09 utility | build | offered | offered | offered | S12-4 |
| `focusable` | 09 utility | build | as regular | offered | offered | S12-4 |
| `drag-handle` | 09 utility | build | offered | offered | offered | S12-4 |
| `drop-indicator` | 09 utility | build | as regular | offered | not offered (S12-3) | S12-4, S12-3 |
| `virtualizer` | 09 utility | build | as regular | offered | as regular | S12-4 |
| `shared-element-transition` | 09 utility | build | offered | offered | as regular | S12-4 |
| `toolbar` | 09 utility | build | offered | offered | offered | S12-4 |
| `router-provider` | 09 utility | not applicable | — | — | — | S12-1 |
| `ssr-provider` | 09 utility | not applicable | — | — | — | S12-1 |
| `chart-surface` | 10 charts | build | offered | offered | offered | S12-4 |
| `bar-chart` | 10 charts | build | offered | offered | as regular | S12-4 |
| `line-chart` | 10 charts | build | offered | offered | offered | S12-4 |
| `area-chart` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `pie-chart` | 10 charts | build | offered | offered | offered | S12-4 |
| `donut-chart` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `scatter-chart` | 10 charts | build | offered | offered | offered | S12-4 |
| `radar-chart` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `spark-line` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `gauge` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `heatmap` | 10 charts | build | offered | offered | offered | S12-4 |
| `funnel-chart` | 10 charts | build | offered | offered | as regular | S12-4 |
| `chart-legend` | 10 charts | build | offered | offered | offered | S12-4 |
| `chart-tooltip` | 10 charts | build | offered | offered | offered | S12-4 |
| `calendar-heatmap` | 10 charts | build | offered | offered | offered | S12-4 |
| `treemap` | 10 charts | build | offered | offered | offered | S12-4 |
| `sankey` | 10 charts | build | offered | offered | offered | S12-4 |
| `candlestick-chart` | 10 charts | build | offered | offered | offered | S12-4 |
| `waterfall-chart` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `bullet-chart` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `box-plot` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `histogram` | 10 charts | build | as regular | offered | as regular | S12-4 |
| `geo-map` | 10 charts | build | offered | offered | offered | S12-4 |
| `network-graph` | 10 charts | build | offered | offered | offered | S12-4 |
| `video-player` | 11 media | build | offered | offered | offered | S12-4 |
| `audio-player` | 11 media | build | offered | offered | offered | S12-4 |
| `media-controls` | 11 media | build | as regular | offered | offered | S12-4 |
| `gallery` | 11 media | build | offered | offered | offered | S12-4 |
| `lightbox` | 11 media | build | offered | offered | offered | S12-4 |
| `price` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `price-range` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `discount-badge` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `quantity-stepper` | 12 commerce | build | offered | offered | offered | S12-4 |
| `variant-selector` | 12 commerce | build | as regular | offered | offered | S12-4 |
| `stock-indicator` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `product-card` | 12 commerce | build | offered | offered | offered | S12-4 |
| `product-gallery` | 12 commerce | build | offered | offered | offered | S12-4 |
| `cart-item` | 12 commerce | build | offered | offered | offered | S12-4 |
| `cart-summary` | 12 commerce | build | offered | offered | offered | S12-4 |
| `coupon-input` | 12 commerce | build | as regular | offered | not offered (S12-3) | S12-4, S12-3 |
| `checkout-steps` | 12 commerce | build | offered | offered | offered | S12-4 |
| `payment-method` | 12 commerce | build | offered | offered | offered | S12-4 |
| `address-form` | 12 commerce | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `order-summary` | 12 commerce | build | offered | offered | offered | S12-4 |
| `shipping-selector` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `delivery-estimate` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `wishlist-button` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `review` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `rating-summary` | 12 commerce | build | as regular | offered | as regular | S12-4 |
| `filter-panel` | 12 commerce | build | offered | offered | offered | S12-4 |
| `sort-select` | 12 commerce | build | offered | offered | offered | S12-4 |
| `compare-table` | 12 commerce | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `recently-viewed` | 12 commerce | build | as regular | offered | offered | S12-4 |
| `screen` | 13 screens | build | offered | offered | offered | S12-4 |
| `page-header` | 13 screens | build | offered | offered | offered | S12-4 |
| `view-stack` | 13 screens | build | offered | offered | offered | S12-4 |
| `master-detail` | 13 screens | build | offered | offered | offered | S12-4 |
| `split-view` | 13 screens | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `command-bar` | 13 screens | build | offered | offered | offered | S12-4 |
| `status-bar` | 13 screens | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `workspace` | 13 screens | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `focus-mode` | 13 screens | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `empty-screen` | 13 screens | build | as regular | offered | as regular | S12-4 |
| `error-screen` | 13 screens | build | as regular | offered | as regular | S12-4 |
| `loading-screen` | 13 screens | build | as regular | offered | as regular | S12-4 |
| `offline-screen` | 13 screens | build | as regular | offered | as regular | S12-4 |
| `not-found-screen` | 13 screens | build | as regular | offered | as regular | S12-4 |
| `permission-screen` | 13 screens | build | offered | offered | offered | S12-4 |
| `dashboard-shell` | 14 blocks | build | offered | offered | offered | S12-4 |
| `metrics-row` | 14 blocks | build | offered | offered | offered | S12-4 |
| `analytics-panel` | 14 blocks | build | offered | offered | offered | S12-4 |
| `data-table-block` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `crud-form-block` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `settings-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `auth-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `profile-block` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `activity-feed` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `notification-centre` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `player-shell` | 14 blocks | build | offered | offered | offered | S12-4 |
| `playlist-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `storefront-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `product-detail-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `checkout-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `cart-drawer` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
| `pricing-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `onboarding-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `search-block` | 14 blocks | build | offered | offered | offered | S12-4 |
| `editor-block` | 14 blocks | build | offered | offered | not offered (S12-3) | S12-4, S12-3 |
