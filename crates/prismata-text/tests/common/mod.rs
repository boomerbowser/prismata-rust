//! What the tests share.
#![allow(dead_code, reason = "each test file uses some of it")]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test may fail loudly"
)]

use prismata_text::{Fonts, Setting, Step, Style, Type};

pub(crate) const ARABIC: &[u8] = include_bytes!("../fonts/NotoNaskhArabic-subset.ttf");
pub(crate) const JAPANESE: &[u8] = include_bytes!("../fonts/NotoSansCJKjp-subset.otf");

/// Manrope and the two test faces, and nothing of this machine's.
pub(crate) fn fonts() -> Fonts {
    let fonts = Fonts::bundled();
    assert_eq!(fonts.add(ARABIC.to_vec()), ["Noto Naskh Arabic"]);
    assert_eq!(fonts.add(JAPANESE.to_vec()), ["Noto Sans CJK JP"]);
    fonts
}

pub(crate) fn style(step: Step) -> Style {
    Style::new(Type::of(step), &Setting::default())
}

/// The same numbers on every run (`SplitMix64`).
pub(crate) struct Dice(pub(crate) u64);

impl Dice {
    pub(crate) fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        usize::try_from((z ^ (z >> 31)) % sides as u64).unwrap()
    }

    pub(crate) fn of<T: Copy>(&mut self, these: &[T]) -> T {
        these[self.roll(these.len())]
    }

    /// Words of several scripts, joined as people join them.
    pub(crate) fn words(&mut self, most: usize) -> String {
        const WORDS: [&str; 18] = [
            "a",
            "illegible",
            "Settings",
            "Wi-Fi",
            "naïve",
            "e\u{301}te\u{301}",
            "extraordinarily",
            "12,450.75",
            "(1)",
            "—",
            "الإعدادات",
            "تم",
            "نص",
            "عربي،",
            "設定",
            "プライバシー：",
            "保存しました。",
            "日本語",
        ];
        let mut out = String::new();
        for at in 0..=self.roll(most) {
            if at > 0 {
                out.push_str(self.of(&[" ", " ", " ", " ", "  ", "\n"]));
            }
            out.push_str(self.of(&WORDS));
        }
        out
    }
}
