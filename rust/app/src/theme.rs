//! Colour tokens v2 "Tinta & Petrol" + v3 changes (DBD §4, `Theme.swift`), as 0xRRGGBB.
pub struct Tokens {
    pub canvas: u32,
    pub surface: u32,
    pub raised: u32,
    pub line: u32,
    pub text: u32,
    pub text2: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub warn: u32,
    pub fail: u32,
    pub ok: u32,
    pub caution: u32,
    pub caution_fill: u32,
    pub fail_bg: u32,
    /// window chrome of 1.4.5 (NavigationSplitView sidebar, macOS 26 toolbar buttons), measured
    /// from its screenshots: sidebar, selected sidebar row, round toolbar button and its ring
    pub sidebar: u32,
    pub pill: u32,
    pub chip: u32,
    pub chip_ring: u32,
    pub chip_hover: u32,
    pub chip_press: u32,
    /// section fill of a grouped Form (Settings, Setup)
    pub group: u32,
}

pub const LIGHT: Tokens = Tokens {
    canvas: 0xF3F0E8,
    surface: 0xFBF9F4,
    raised: 0xEAE6DC,
    line: 0xDED9CD,
    text: 0x1A1D23,
    text2: 0x5C6270,
    accent: 0x2B6B66,
    on_accent: 0xFFFFFF,
    warn: 0xA34A00,
    fail: 0xC2261B,
    ok: 0x1E6B34,
    caution: 0x876000,
    caution_fill: 0xA27A00,
    fail_bg: 0xF8E8E3,
    sidebar: 0xEEE9E0,
    pill: 0xD8D3CB,
    chip: 0xF7F3EB,
    chip_ring: 0xCFCAC2,
    chip_hover: 0xEDE9E1,
    chip_press: 0xE2DED5,
    group: 0xEAE8E1,
};

pub const DARK: Tokens = Tokens {
    canvas: 0x15171C,
    surface: 0x1D2026,
    raised: 0x2A2E36,
    line: 0x2A2E36,
    text: 0xECE8DF,
    text2: 0x9BA1AC,
    accent: 0x79B7B2,
    on_accent: 0x0F1A19,
    warn: 0xF0A04B,
    fail: 0xFF7A6B,
    ok: 0x7FD08A,
    caution: 0xE5C453,
    caution_fill: 0xE5C453,
    fail_bg: 0x3A2121,
    // the dark capture leaves the sidebar material transparent: one step off the canvas, as light
    sidebar: 0x1B1D22,
    pill: 0x2F3239,
    chip: 0x1C1C1E,
    chip_ring: 0x111215,
    chip_hover: 0x26272B,
    chip_press: 0x303136,
    // no dark capture of the 1.4.5 form: the light step (canvas, 3 % darker) mirrored to lighter
    group: 0x202227,
};

pub fn tokens(dark: bool) -> &'static Tokens {
    if dark { &DARK } else { &LIGHT }
}

/// WCAG 2.x contrast of two opaque sRGB colours (selftest AC78 in Theme.swift).
pub fn contrast(a: u32, b: u32) -> f64 {
    let lum = |c: u32| {
        let ch = |v: u32| {
            let v = (v & 255) as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c >> 16) + 0.7152 * ch(c >> 8) + 0.0722 * ch(c)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DBD §4: every text token the panel draws reads at >= 4.5:1 on its background, both looks.
    #[test]
    fn panel_text_tokens_pass_contrast() {
        for t in [&LIGHT, &DARK] {
            for (fg, bg) in [
                (t.text, t.surface),
                (t.text2, t.surface),
                (t.warn, t.surface),
                (t.fail, t.surface),
                (t.fail, t.fail_bg),
                (t.text, t.fail_bg),
            ] {
                assert!(
                    contrast(fg, bg) >= 4.5,
                    "{fg:06X} on {bg:06X}: {}",
                    contrast(fg, bg)
                );
            }
        }
        assert!((contrast(0xFFFFFF, 0x000000) - 21.0).abs() < 1e-9);
    }

    /// 1.4.5 chrome: a warm sidebar a step under the canvas with a taupe pill, never the teal
    /// accent or the surface; sidebar text, counts and toolbar glyphs stay >= 4.5:1 in every state.
    #[test]
    fn chrome_tokens_match_145_and_pass_contrast() {
        assert_eq!((LIGHT.sidebar, LIGHT.pill), (0xEEE9E0, 0xD8D3CB));
        for t in [&LIGHT, &DARK] {
            assert!(t.sidebar != t.surface && t.pill != t.accent);
            for (fg, bg) in [
                (t.text, t.sidebar),
                (t.text2, t.sidebar),
                (t.text, t.pill),
                (t.text, t.chip),
                (t.text, t.chip_hover),
                (t.text, t.chip_press),
                (t.text, t.raised),
                (t.text, t.group),
                (t.text2, t.group),
                (t.warn, t.group),
                (t.fail, t.group),
            ] {
                assert!(contrast(fg, bg) >= 4.5, "{fg:06X} on {bg:06X}");
            }
        }
    }
}
