//! The looks' tokens, the type roles, the grid and the motion, as Kotlin's theme holds them: `fixtures/ui/tokens.json`,
//! which `UiTokensFixtureTest` writes from `NuColors.of`, `NuType`, `NuGrid` and `NuMotion`, and CI holds to them.
//! The file is carried inside the program and read once, so there is one source and nothing to generate.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use skia_safe::Color;

/// The tokens, as Kotlin wrote them.
const TOKENS: &str = include_str!("../../../../fixtures/ui/tokens.json");

/// A look: Light, Dark or Material (offered since kai's word of 2026-12-09), each standard or at High contrast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    /// Paper and ink: white paper, black ink.
    Light,
    /// Ink and paper: black paper, white ink.
    Dark,
    /// Material's ground under white ink.
    Material,
}

impl Look {
    /// Every look, in the tokens' order.
    pub const ALL: [Look; 3] = [Look::Light, Look::Dark, Look::Material];

    /// Its key in the tokens, standard or at High contrast: `light`, `light-high`, and so on.
    pub fn key(self, high: bool) -> &'static str {
        match (self, high) {
            (Look::Light, false) => "light",
            (Look::Light, true) => "light-high",
            (Look::Dark, false) => "dark",
            (Look::Dark, true) => "dark-high",
            (Look::Material, false) => "material",
            (Look::Material, true) => "material-high",
        }
    }
}

/// A look's colours: the two fills, the quiet and the rest of the ramp, as `NuColors` holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    /// Whether the look is dark: white ink on a dark ground.
    pub dark: bool,
    /// The ground.
    pub paper: Color,
    /// Everything read, and every action.
    pub ink: Color,
    /// Off, not chosen, disabled, a placeholder.
    pub quiet: Color,
    /// The selection behind chosen words.
    pub selection: Color,
    /// A veil of the ground over what a layer covers.
    pub veil: Color,
    /// The caret.
    pub caret: Color,
    /// Ink at a quarter: never words.
    pub ink25: Color,
    /// Ink at an eighth.
    pub ink12: Color,
    /// Ink at a sixteenth.
    pub ink06: Color,
}

/// A type role: a font file and its size, weight, line height and tracking, as `NuType` holds them. Lengths in dp.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRole {
    /// The font file, one of [`crate::fonts::FILES`].
    pub font: String,
    /// The weight: 400 or 500.
    pub weight: i32,
    /// The size.
    pub size: f32,
    /// The line box's height.
    pub line_height: f32,
    /// Tracking, in thousandths of the size.
    pub letter_spacing_thousandths_of_em: f32,
}

/// The four type roles of Neue UI: one family, two weights, three sizes.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRoles {
    /// Label: 12 over 16, medium.
    pub label: TypeRole,
    /// Text: 14 over 20, regular.
    pub text: TypeRole,
    /// Text, medium: what is chosen, on, or the one to press.
    pub text_medium: TypeRole,
    /// Title: 20 over 28, regular, tracked a hundredth tighter.
    pub title: TypeRole,
}

/// The grid, in dp, as `NuGrid` holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Grid {
    pub unit: i32,
    pub line: i32,
    pub module: i32,
    pub gutter: i32,
    pub margin: i32,
    pub pane: i32,
    pub bar: i32,
    pub phone_margin: i32,
    pub phone_gutter: i32,
    pub rail: i32,
    pub strip: i32,
    pub rail_row: i32,
    pub phone_columns: i32,
}

/// The motion's durations, in milliseconds, as `NuMotion` holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Motion {
    pub fast: i32,
    pub base: i32,
    pub slow: i32,
    pub page: i32,
    pub panel: i32,
}

/// A font file as the tokens name it: its size and its SHA-256, so the file carried here can be held to Kotlin's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontFile {
    /// Its length in bytes.
    pub bytes: u64,
    /// Its SHA-256, in lower-case hexadecimal.
    pub sha256: String,
}

/// Everything the tokens hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    looks: BTreeMap<String, Colors>,
    /// The type roles.
    pub types: TypeRoles,
    /// The font files, by name.
    pub fonts: BTreeMap<String, FontFile>,
    /// The grid.
    pub grid: Grid,
    /// The motion.
    pub motion: Motion,
}

impl Tokens {
    /// A look's colours.
    pub fn colors(&self, look: Look, high: bool) -> &Colors {
        &self.looks[look.key(high)]
    }
}

/// The tokens, read once.
pub fn tokens() -> &'static Tokens {
    static READ: OnceLock<Tokens> = OnceLock::new();
    READ.get_or_init(|| read(TOKENS).unwrap_or_else(|why| panic!("fixtures/ui/tokens.json does not read: {why}")))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    kotlin: String,
    looks: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    #[serde(rename = "type")]
    types: BTreeMap<String, RawRole>,
    fonts: BTreeMap<String, FontFile>,
    grid: Grid,
    motion: Motion,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawRole {
    font: String,
    weight: i32,
    size: f32,
    line_height: f32,
    letter_spacing_thousandths_of_em: f32,
    line_height_alignment: String,
    line_height_trim: String,
}

/// A colour as the tokens write it, `#AARRGGBB`: alpha first and straight, which is Skia's own order.
pub fn color(text: &str) -> Result<Color, String> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 8 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    hex.and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .map(Color::new)
        .ok_or_else(|| format!("{text:?} is not #AARRGGBB"))
}

fn read(text: &str) -> Result<Tokens, String> {
    let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.format != 1 {
        return Err(format!("format {}, and this build reads 1", file.format));
    }
    let _ = file.kotlin;
    let mut looks = BTreeMap::new();
    for (key, values) in &file.looks {
        let get = |name: &str| -> Result<Color, String> {
            values
                .get(name)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("look {key} has no {name}"))
                .and_then(color)
        };
        let dark =
            values.get("dark").and_then(serde_json::Value::as_bool).ok_or_else(|| format!("look {key}: dark"))?;
        let colors = Colors {
            dark,
            paper: get("paper")?,
            ink: get("ink")?,
            quiet: get("quiet")?,
            selection: get("selection")?,
            veil: get("veil")?,
            caret: get("caret")?,
            ink25: get("ink25")?,
            ink12: get("ink12")?,
            ink06: get("ink06")?,
        };
        // Every token is named once: a token Kotlin adds is read here before it is drawn.
        if values.len() != 10 {
            return Err(format!("look {key} holds {} tokens, and this build reads 10", values.len()));
        }
        looks.insert(key.clone(), colors);
    }
    for look in Look::ALL {
        for high in [false, true] {
            if !looks.contains_key(look.key(high)) {
                return Err(format!("no look {}", look.key(high)));
            }
        }
    }
    let role = |name: &str| -> Result<TypeRole, String> {
        let raw = file.types.get(name).ok_or_else(|| format!("no type role {name}"))?;
        // Compose's line height here is centred and not trimmed; the kit draws no other.
        if raw.line_height_alignment != "center" || raw.line_height_trim != "none" {
            return Err(format!(
                "type role {name}: line height {} and trim {}",
                raw.line_height_alignment, raw.line_height_trim
            ));
        }
        Ok(TypeRole {
            font: raw.font.clone(),
            weight: raw.weight,
            size: raw.size,
            line_height: raw.line_height,
            letter_spacing_thousandths_of_em: raw.letter_spacing_thousandths_of_em,
        })
    };
    if file.types.len() != 4 {
        return Err(format!("{} type roles, and this build reads 4", file.types.len()));
    }
    let types = TypeRoles {
        label: role("label")?,
        text: role("text")?,
        text_medium: role("textMedium")?,
        title: role("title")?,
    };
    Ok(Tokens { looks, types, fonts: file.fonts, grid: file.grid, motion: file.motion })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tokens_read_as_kotlin_wrote_them() {
        let t = tokens();
        let light = t.colors(Look::Light, false);
        assert!(!light.dark);
        assert_eq!(light.paper, Color::new(0xFFFF_FFFF));
        assert_eq!(light.ink, Color::new(0xFF00_0000));
        assert!(t.colors(Look::Dark, true).dark);
        assert!((t.types.title.size - 20.0).abs() < f32::EPSILON);
        assert_eq!(t.types.label.weight, 500);
        assert_eq!(t.grid.unit, 4);
        assert_eq!(t.fonts.len(), 2);
    }

    #[test]
    fn a_colour_is_alpha_first() {
        assert_eq!(color("#9E000000"), Ok(Color::from_argb(0x9E, 0, 0, 0)));
        assert!(color("#FFF").is_err());
        assert!(color("FF000000").is_err());
    }
}
