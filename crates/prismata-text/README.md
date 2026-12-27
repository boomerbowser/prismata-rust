# prismata-text

Prismata's text (design 08 §5). In development.

- **`Fonts`** holds Manrope, which is bundled, and the system's own typefaces for letters that Manrope lacks.
- **`Style`** is a step of core's type scale, set for a person's text size, spacing, language and reading direction.
- **`Block`** is words in lines. It is measured in points, so words break in the same places on every screen, and `Fonts::runs` gives the glyphs on that screen's pixels.
- **`Editor`** is text that a person selects, types, composes and undoes.

```rust
use prismata_text::{Fonts, Room, Setting, Step, Style, Type};

let fonts = Fonts::bundled();
let style = Style::new(Type::of(Step::Heading), &Setting::default());
let block = fonts.block("Settings and Bluetooth", &style, Room::Within(160.0));
assert_eq!(block.lines().count(), 2);
let runs = fonts.runs(&block, (0.0, 0.0), 1.25);
assert!(!runs.is_empty());
```

Manrope comes from `prismata-core` and is under the SIL Open Font License (`prismata_core::assets::MANROPE_LICENCE`). This crate is under MIT or Apache-2.0.
