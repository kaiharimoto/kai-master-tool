//! Another colour for something on a slide (`ColorPanel`): the theme's own by what they are for, so that a change of theme
//! changes them; a spread of common ones; and any, on a square of shades over a line of hues, or typed.

use neue_core::model::hsb;
use neue_core::present::themes::{self, Theme, slide_color};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node, Painter};
use neue_kit::press::Press;

use super::form::Dye;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::present::paint::{looks, shapes};
use crate::shell::{After, App, Dialog, Field, GRIP, Grip, Stands};

const NONE: &str = "colour:none";
const TOKEN: &str = "colour:token:";
const READY: &str = "colour:ready:";
const HEX: &str = "colour:hex";
const DONE: &str = "colour:done";

/// How wide it is, the room inside its edge, and how high its square and its line are, in dp.
const WIDE: f32 = 264.0;
const ROUND: f32 = 12.0;
const TALL: (f32, f32) = (120.0, 16.0);
/// Between its parts.
const GAP: f32 = 10.0;

struct Colours {
    at: (i32, i32),
    theme: Theme,
    none: bool,
    value: Option<String>,
    /// The hue, the saturation and the brightness its square stands at, which a grey keeps.
    hsb: [f32; 3],
    /// Whether the line of hues is held, or the square over it; none while neither is.
    hue: Option<bool>,
    writing: Option<Writing>,
    dye: Dye,
}

/// Opens it under what asked, at `at`; `none` offers no colour at all.
pub(super) fn open(app: &mut App, at: (f32, f32), (value, none): (Option<String>, bool), theme: Theme, dye: Dye) {
    let [_, r, g, b] = argb(value.as_deref(), &theme).to_be_bytes().map(i32::from);
    let at = (at.0.round() as i32, at.1.round() as i32 + 2);
    app.open_dialog(Colours { at, theme, none, value, hsb: hsb::from_rgb(r, g, b), hue: None, writing: None, dye });
}

/// A colour's own, or black.
fn argb(value: Option<&str>, theme: &Theme) -> u32 {
    let argb = slide_color::argb(value, theme).unwrap_or(0xFF00_0000);
    u32::try_from(argb & 0xFFFF_FFFF).unwrap_or(0xFF00_0000)
}

impl Colours {
    fn pick(&mut self, app: &mut App, value: Option<String>) {
        self.value = value;
        (self.dye)(app, self.value.as_deref());
    }

    /// A ready colour, or one typed: where the shades stand from then on (B651).
    fn take_up(&mut self, app: &mut App, value: Option<String>) {
        if value.is_some() {
            self.hsb = hsb::of(argb(value.as_deref(), &self.theme), self.hsb[0]);
        }
        self.pick(app, value);
    }

    fn hex(&self) -> String {
        let own = self.value.as_ref().filter(|value| !value.starts_with('@'));
        own.cloned().unwrap_or_else(|| slide_color::to_hex(i64::from(argb(self.value.as_deref(), &self.theme))))
    }

    /// The hand at a place on the part it holds.
    fn at(&mut self, app: &mut App, (x, y): (f32, f32), density: f32) {
        let wide = (WIDE - 2.0 * ROUND) * density;
        let across = (x / wide).clamp(0.0, 1.0);
        if self.hue == Some(true) {
            self.hsb[0] = across.min(0.999);
        } else {
            (self.hsb[1], self.hsb[2]) = (across, 1.0 - (y / (TALL.0 * density)).clamp(0.0, 1.0));
        }
        let [hue, saturation, brightness] = self.hsb;
        let [red, green, blue] = hsb::to_rgb(hue, saturation, brightness);
        let rgb = slide_color::to_hex(i64::from(u32::from_be_bytes([0xFF, red, green, blue])));
        self.pick(app, Some(rgb));
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        match self.writing.as_mut().map_or(Wrote::Nothing, |writing| writing.takes(input)) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let typed = self.writing.as_ref().and_then(|writing| slide_color::hex(writing.field.text()));
                if let Some(argb) = typed {
                    self.take_up(app, Some(slide_color::to_hex(argb)));
                }
            }
        }
        true
    }
}

impl Dialog for Colours {
    fn title(&self, _: &App) -> String {
        "Colour".into()
    }

    fn stands(&self) -> Stands {
        Stands::By(self.at.0, self.at.1)
    }

    fn width(&self) -> f32 {
        WIDE
    }

    fn body(&self, kit: &Kit, _: &App, _room: i32) -> Option<Node> {
        let side = kit.px(24.0);
        let swatch = |value: Option<&str>, chosen: bool, name: String, label: &str| {
            let colour = value.and_then(|value| shapes::read(value, &self.theme));
            Node::space().outside(vec![
                Modifier::Width(side),
                Modifier::Height(side),
                Modifier::Draw(looks::swatch(kit, colour, chosen)),
                Modifier::Press(Press::labelled(name, label)),
            ])
        };
        let gap = kit.px(6.0);
        let mut own = Vec::new();
        if self.none {
            own.push(swatch(None, self.value.is_none(), NONE.into(), "No colour"));
        }
        own.extend(themes::TOKENS.iter().map(|token| {
            let value = format!("@{token}");
            let chosen = self.value.as_ref() == Some(&value);
            swatch(Some(&value), chosen, format!("{TOKEN}{token}"), themes::token_name(token))
        }));
        let ready = looks::SPREAD.iter().map(|hex| {
            let chosen = self.value.as_ref().is_some_and(|value| value.eq_ignore_ascii_case(hex));
            swatch(Some(hex), chosen, format!("{READY}{hex}"), hex)
        });
        let wide = kit.px(WIDE - 2.0 * ROUND);
        let picture = |high: f32, draw: Painter| {
            Node::space().outside(vec![Modifier::Width(wide), Modifier::Height(kit.px(high)), Modifier::Draw(draw)])
        };
        let [hue, saturation, brightness] = self.hsb;
        let held =
            vec![picture(TALL.0, looks::shades(hue, (saturation, brightness))), picture(TALL.1, looks::hues(hue))];
        let held = Node::column(kit.px(GAP), Bias::START, held)
            .pressing(Press::labelled(format!("{GRIP}colour"), "Shade, over its hue"));
        let hex = self.hex();
        let (said, caret) = parts::written(self.writing.as_ref(), HEX, &hex);
        let field = kit.dense_typed(said, "#RRGGBB", caret);
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(HEX))]).named(HEX);
        let done = kit.action("Done", ActionStyle::default()).pressing(Press::new(DONE));
        let parts = vec![
            kit.label("Theme", false),
            Node::flow(gap, Along::Start, gap, own),
            kit.label("Colours", false),
            Node::flow(gap, Along::Start, gap, ready.collect()),
            kit.label("Any colour", false),
            held,
            Node::row(kit.px(8.0), Bias::CENTER, vec![field.weighted(1.0, true), done]).with(Modifier::Width(wide)),
        ];
        let round = kit.px(ROUND);
        let own = Node::column(kit.px(GAP), Bias::START, parts).with(Modifier::Padding(round, round, round, round));
        Some(own.outside(vec![Modifier::Draw(looks::field(kit, true))]))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let value = if name == HEX {
            self.writing = Some(Writing::new(HEX, &self.hex(), false));
            return After::Stays;
        } else if name == NONE {
            None
        } else if let Some(token) = name.strip_prefix(TOKEN) {
            Some(format!("@{token}"))
        } else if let Some(hex) = name.strip_prefix(READY) {
            Some(hex.to_string())
        } else {
            return After::Closes;
        };
        self.take_up(app, value);
        After::Stays
    }

    fn gripped(&mut self, app: &mut App, _: &str, grip: Grip, density: f32) -> bool {
        match grip {
            Grip::Down(_, at) => {
                self.writing = None;
                self.hue = Some(at.1 > (TALL.0 + GAP / 2.0) * density);
                self.at(app, at, density);
            }
            Grip::Moved(_, at) => self.at(app, at, density),
            Grip::Up(_) => self.hue = None,
            Grip::Wheel(..) => return false,
        }
        true
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }
}
