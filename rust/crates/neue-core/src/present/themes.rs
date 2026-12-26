//! `core/present/Themes.kt`: a slide's themes, the colours its words and shapes take by token (`@accent`), the faces
//! slides may be set in ([`slide_fonts`]) and a colour's text read and measured ([`slide_color`]).
//!
//! Parity lane: `present-themes`.

use std::sync::LazyLock;

use crate::kotlin;
use crate::kotlinx::Map;
use crate::present::present_model::{Presentation, ThemeOverride};
use crate::present::{get, put};

/// `Theme`.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// Its id, which presentations store.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Each token's colour, as `#RRGGBB`.
    pub colors: Map<String, String>,
    /// The titles' face.
    pub heading_font: String,
    /// The words' face.
    pub body_font: String,
    /// A second background colour, for a gradient.
    pub background_to: Option<String>,
    /// How bright the cards not talked about stay.
    pub dim: f32,
    /// How the cards talked about are marked.
    pub highlight: String,
    /// Titles in capitals.
    pub caps_titles: bool,
    /// Square and without depth.
    pub flat: bool,
}

/// `Theme.HIGHLIGHT_GLOW`.
pub const HIGHLIGHT_GLOW: &str = "GLOW";
/// `Theme.HIGHLIGHT_OUTLINE`.
pub const HIGHLIGHT_OUTLINE: &str = "OUTLINE";
/// `Theme.HIGHLIGHT_LIFT`.
pub const HIGHLIGHT_LIFT: &str = "LIFT";
/// `Theme.TOKENS`.
pub const TOKENS: [&str; 9] = ["bg", "surface", "text", "muted", "accent", "accent2", "accent3", "accent4", "line"];

/// `Theme.tokenName`: the token itself where it has no name.
#[must_use]
pub fn token_name(token: &str) -> &str {
    match token {
        "bg" => "Background",
        "surface" => "Surface",
        "text" => "Text",
        "muted" => "Muted text",
        "accent" => "Accent",
        "accent2" => "Accent 2",
        "accent3" => "Accent 3",
        "accent4" => "Accent 4",
        "line" => "Lines",
        _ => token,
    }
}

impl Theme {
    /// `color(token)`: the text's colour for a token it does not have, and black without one.
    #[must_use]
    pub fn color(&self, token: &str) -> &str {
        let of = |t: &str| get(&self.colors, &t.to_string()).map(String::as_str);
        of(token).or_else(|| of("text")).unwrap_or("#000000")
    }

    /// `with(override)`: the person's changes over it.
    #[must_use]
    pub fn with(mut self, over: Option<&ThemeOverride>) -> Theme {
        let Some(over) = over else { return self };
        for (token, color) in &over.colors.0 {
            put(&mut self.colors, token.clone(), color.clone());
        }
        self.heading_font = over.heading_font.clone().unwrap_or(self.heading_font);
        self.body_font = over.body_font.clone().unwrap_or(self.body_font);
        self.dim = over.dim.unwrap_or(self.dim);
        self.flat = over.flat.unwrap_or(self.flat);
        self
    }
}

/// `NEUE`: what a new presentation starts in.
pub const NEUE: &str = "neue";
/// `NEUE_INK`: what it starts in when the app is dark.
pub const NEUE_INK: &str = "neue-ink";
/// `PAPER`: Master UI. The id is what presentations store.
pub const PAPER: &str = "paper";
/// `INK`: Master UI Dark.
pub const INK: &str = "ink";
/// `ARENA`.
pub const ARENA: &str = "arena";
/// `NEON`.
pub const NEON: &str = "neon";
/// `DUEL`.
pub const DUEL: &str = "duel";
/// `CLEAN`.
pub const CLEAN: &str = "clean";
/// `MASTER`: the original look, light.
pub const MASTER: &str = PAPER;
/// `MASTER_DARK`: the original look, dark.
pub const MASTER_DARK: &str = INK;

/// A theme's colours in [`TOKENS`]' order, and Kotlin's defaults for the rest.
fn theme(id: &str, name: &str, colors: [&str; 9], heading: &str) -> Theme {
    Theme {
        id: id.to_string(),
        name: name.to_string(),
        colors: Map(TOKENS.iter().zip(colors).map(|(t, c)| ((*t).to_string(), c.to_string())).collect()),
        heading_font: heading.to_string(),
        body_font: slide_fonts::INTER.to_string(),
        background_to: None,
        dim: 0.28,
        highlight: HIGHLIGHT_GLOW.to_string(),
        caps_titles: false,
        flat: false,
    }
}

static ALL: LazyLock<Vec<Theme>> = LazyLock::new(|| {
    let outline = || HIGHLIGHT_OUTLINE.to_string();
    let to = |c: &str| Some(c.to_string());
    let instrument = || slide_fonts::INSTRUMENT.to_string();
    vec![
        Theme {
            body_font: instrument(),
            highlight: outline(),
            flat: true,
            ..theme(
                NEUE,
                "Neue",
                ["#FFFFFF", "#F9F8F6", "#101010", "#515151", "#101010", "#484848", "#303030", "#666666", "#C9C8C5"],
                slide_fonts::INSTRUMENT,
            )
        },
        Theme {
            body_font: instrument(),
            dim: 0.22,
            highlight: outline(),
            flat: true,
            ..theme(
                NEUE_INK,
                "Neue Ink",
                ["#111111", "#202020", "#FAF9F7", "#BDBDBD", "#FAF9F7", "#CCCCCC", "#ECECEC", "#A5A5A5", "#484848"],
                slide_fonts::INSTRUMENT,
            )
        },
        Theme {
            highlight: outline(),
            flat: true,
            ..theme(
                PAPER,
                "Master UI",
                ["#F4F2EC", "#FFFFFF", "#141414", "#4A4A4A", "#141414", "#4F4F4F", "#141414", "#6B6B6B", "#141414"],
                slide_fonts::INTER,
            )
        },
        Theme {
            dim: 0.22,
            highlight: outline(),
            flat: true,
            ..theme(
                INK,
                "Master UI Dark",
                ["#101010", "#1C1C1C", "#F2F0EA", "#B8B8B8", "#F2F0EA", "#B0B0B0", "#F2F0EA", "#9A9A9A", "#F2F0EA"],
                slide_fonts::INTER,
            )
        },
        Theme {
            background_to: to("#1B3354"),
            dim: 0.24,
            caps_titles: true,
            ..theme(
                ARENA,
                "Arena",
                ["#0E1A2B", "#16263D", "#F5F7FA", "#9FB0C7", "#F5B82E", "#3FA7FF", "#FF5A5F", "#4CD6A0", "#F5B82E"],
                slide_fonts::BEBAS,
            )
        },
        Theme {
            background_to: to("#241046"),
            dim: 0.2,
            caps_titles: true,
            ..theme(
                NEON,
                "Neon",
                ["#0B0716", "#170F2C", "#F7F2FF", "#A99BC9", "#FF3EA5", "#2DE2E6", "#B26BFF", "#FFE45E", "#2DE2E6"],
                slide_fonts::OSWALD,
            )
        },
        Theme {
            background_to: to("#3A1E12"),
            dim: 0.25,
            ..theme(
                DUEL,
                "Duel",
                ["#1A0F0A", "#2A1810", "#F8EBDD", "#C4A88F", "#E4B363", "#C2412D", "#7FA37A", "#6B8FB8", "#E4B363"],
                slide_fonts::PLAYFAIR,
            )
        },
        Theme {
            dim: 0.3,
            ..theme(
                CLEAN,
                "Clean",
                ["#FFFFFF", "#F2F5F9", "#16202C", "#5B6B7E", "#2F6BFF", "#16B79E", "#FF7A45", "#9B5CFF", "#2F6BFF"],
                slide_fonts::INTER,
            )
        },
    ]
});

/// `Themes.all`.
#[must_use]
pub fn all() -> &'static [Theme] {
    &ALL
}

/// `Themes.of(id)`: the first theme where there is none by it.
#[must_use]
pub fn of(id: &str) -> Theme {
    ALL.iter().find(|t| t.id == id).unwrap_or(&ALL[0]).clone()
}

/// `Themes.named(name)`: a theme by what a person or Ai calls it.
#[must_use]
pub fn named(name: &str) -> Option<Theme> {
    let n = kotlin::lowercase(kotlin::trim(name)).replace(['_', ' '], "-");
    match n.as_str() {
        "neue-ui" | "neue-paper" | "neue-light" => Some(of(NEUE)),
        "neue-dark" | "neue-ui-dark" => Some(of(NEUE_INK)),
        "master" | "master-ui" | "masterui" | "master-light" | "master-ui-light" => Some(of(MASTER)),
        "master-dark" | "master-ui-dark" | "masterui-dark" => Some(of(MASTER_DARK)),
        _ => ALL.iter().find(|t| t.id == n || kotlin::lowercase(&t.name).replace(' ', "-") == n).cloned(),
    }
}

/// `Themes.of(p)`: the theme a presentation is drawn in, with the person's changes.
#[must_use]
pub fn of_presentation(p: &Presentation) -> Theme {
    of(&p.theme).with(p.theme_override.as_ref())
}

/// `SlideFonts`: the faces slides may be set in.
pub mod slide_fonts {
    /// `INSTRUMENT`.
    pub const INSTRUMENT: &str = "instrument";
    /// `INTER`.
    pub const INTER: &str = "inter";
    /// `MONO`.
    pub const MONO: &str = "mono";
    /// `BEBAS`.
    pub const BEBAS: &str = "bebas";
    /// `OSWALD`.
    pub const OSWALD: &str = "oswald";
    /// `PLAYFAIR`.
    pub const PLAYFAIR: &str = "playfair";
    /// `MARKER`.
    pub const MARKER: &str = "marker";
    /// `all`, in the order they are offered.
    pub const ALL: [&str; 7] = [INSTRUMENT, INTER, BEBAS, OSWALD, PLAYFAIR, MARKER, MONO];

    /// `name(id)`.
    #[must_use]
    pub fn name(id: &str) -> &'static str {
        match id {
            INSTRUMENT => "Instrument Sans",
            MONO => "JetBrains Mono",
            BEBAS => "Bebas Neue",
            OSWALD => "Oswald",
            PLAYFAIR => "Playfair Display",
            MARKER => "Permanent Marker",
            _ => "Inter",
        }
    }
}

/// `SlideColor`: a colour written `#RGB`, `#RRGGBB`, `#AARRGGBB` or as a theme's token, read to an ARGB number.
pub mod slide_color {
    use super::Theme;
    use crate::ai::double_to_long;
    use crate::kotlin;
    use crate::layout::coerce;
    use crate::present::long_to_float;

    /// `argb(value, theme)`: none when it is not a colour; `@transparent` and `@none` are 0.
    #[must_use]
    pub fn argb(value: Option<&str>, theme: &Theme) -> Option<i64> {
        let v = kotlin::trim(value?);
        if v.is_empty() {
            return None;
        }
        match v.strip_prefix('@') {
            Some("transparent" | "none") => Some(0),
            Some(token) => hex(theme.color(token)),
            None => hex(v),
        }
    }

    /// `hex(value)`. Eight digits may begin with a sign, as Kotlin's `toLongOrNull(16)` reads them.
    #[must_use]
    pub fn hex(value: &str) -> Option<i64> {
        let v = kotlin::trim(value);
        let s = v.strip_prefix('#').unwrap_or(v);
        let full = match kotlin::length(s) {
            3 => s.chars().fold("FF".to_string(), |out, c| format!("{out}{c}{c}")),
            6 => format!("FF{s}"),
            8 => s.to_string(),
            _ => return None,
        };
        kotlin::to_long_or_null_radix(&full, 16)
    }

    /// `toHex(argb)`: `#RRGGBB` when it is opaque, else `#AARRGGBB`.
    #[must_use]
    pub fn to_hex(argb: i64) -> String {
        let a = (argb >> 24) & 0xff;
        let rgb = argb & 0xff_ffff;
        if a == 0xff { format!("#{rgb:06X}") } else { format!("#{a:02X}{rgb:06X}") }
    }

    /// One channel of a colour, 0 to 255.
    pub(crate) fn channel(argb: i64, shift: u32) -> u8 {
        u8::try_from((argb >> shift) & 0xff).unwrap_or_default()
    }

    /// `luminance(argb)`: WCAG's relative luminance.
    #[must_use]
    pub fn luminance(argb: i64) -> f64 {
        let ch = |shift: u32| {
            let c = f64::from(channel(argb, shift)) / 255.0;
            if c <= 0.03928 { c / 12.92 } else { crate::everywhere::pow((c + 0.055) / 1.055, 2.4) }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
    }

    /// `contrast(a, b)`: WCAG's, 1 to 21.
    #[must_use]
    pub fn contrast(a: i64, b: i64) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// `faded(argb, alpha)`: its alpha times `alpha`.
    #[must_use]
    pub fn faded(argb: i64, alpha: f32) -> i64 {
        let a = long_to_float((argb >> 24) & 0xff) * coerce(alpha, 0.0, 1.0);
        (double_to_long(f64::from(a)) << 24) | (argb & 0xff_ffff)
    }
}
