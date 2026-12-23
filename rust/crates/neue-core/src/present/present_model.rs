//! `core/present/PresentModel.kt`: a presentation, slides on a 1920 by 1080 canvas with the deck they are about kept
//! inside. Kinds are strings, never enums, since a later build adds to them: a value an older build does not know reads
//! as it stands and is drawn as the default.
//!
//! Parity lanes: `present-codec` reads and writes it, `present-layouts` asks its words.

use crate::kotlin;
use crate::kotlinx::Map;
use crate::present::profile_plan::{ProfileOrigin, ProfileSource};
use crate::present::slide_layouts;
use crate::present::stage::webcam_layout::{Box, WebcamZone};
use crate::present::{distinct, get, themes};
use crate::present_class;
use crate::stored::generated::PresentPrefs;

present_class! {
    /// `Presentation`.
    Presentation {
        needs {
            /// Its id, which names its file.
            "id" => id: String,
            /// Its name.
            "name" => name: String,
        }
        has {
            /// When it was made, epoch ms.
            "createdAt" => created_at: i64 = 0,
            /// When it last changed.
            "updatedAt" => updated_at: i64 = 0,
            /// How the deck slides are told: [`Presentation::STYLES`].
            "style" => style: String = String::from(Presentation::STYLE_SPOTLIGHT),
            /// The deck as it stood when the presentation was made.
            "deck" => deck: Option<DeckSnapshot> = None,
            /// A theme's id, the first theme where there is none by it.
            "theme" => theme: String = String::from(themes::PAPER),
            /// The person's colours, fonts and dimming over the theme's own.
            "themeOverride" => theme_override: Option<ThemeOverride> = None,
            /// Where the camera stands.
            "webcam" => webcam: WebcamZone = WebcamZone::new(),
            /// The slides, in order.
            "slides" => slides: Vec<Slide> = Vec::new(),
            /// Who is presenting.
            "creator" => creator: String = String::new(),
            /// The shape it was written in.
            "version" => version: i32 = 1,
            /// The chosen print of each card, by a picture's key and never a path.
            "cardMedia" => card_media: Map<i32, String> = Map::default(),
            /// The saved list and guide the talk was prepared from.
            "profile" => profile: Option<ProfileOrigin> = None,
        }
    }
}

impl Presentation {
    /// `STYLE_SPOTLIGHT`: the whole deck, what is talked about lit.
    pub const STYLE_SPOTLIGHT: &str = "SPOTLIGHT";
    /// `STYLE_SLIDES`: each card or group large.
    pub const STYLE_SLIDES: &str = "SLIDES";
    /// `STYLE_BUILD_UP`: the deck built as it is talked about.
    pub const STYLE_BUILD_UP: &str = "BUILD_UP";
    /// `STYLES`.
    pub const STYLES: [&str; 3] = [Self::STYLE_SPOTLIGHT, Self::STYLE_SLIDES, Self::STYLE_BUILD_UP];
    /// `WIDTH`: the canvas's width.
    pub const WIDTH: f32 = 1920.0;
    /// `HEIGHT`: the canvas's height.
    pub const HEIGHT: f32 = 1080.0;

    /// `slide(id)`.
    #[must_use]
    pub fn slide(&self, id: &str) -> Option<&Slide> {
        self.slides.iter().find(|s| s.id == id)
    }

    /// `indexOf(id)`, none where Kotlin says -1.
    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.slides.iter().position(|s| s.id == id)
    }

    /// `deckSlides`: the deck slides shown, in order.
    #[must_use]
    pub fn deck_slides(&self) -> Vec<&Slide> {
        self.slides.iter().filter(|s| s.deck.is_some() && !s.hidden).collect()
    }
}

/// `Presentation.styleName`.
#[must_use]
pub fn style_name(style: &str) -> &'static str {
    match style {
        Presentation::STYLE_SLIDES => "Slides",
        Presentation::STYLE_BUILD_UP => "Build-up",
        _ => "Spotlight",
    }
}

/// `Presentation.styleLine`.
#[must_use]
pub fn style_line(style: &str) -> &'static str {
    match style {
        Presentation::STYLE_SLIDES => "Each card or group its own slide; the whole deck on demand",
        Presentation::STYLE_BUILD_UP => "Cards emerge as you talk and build into the deck",
        _ => "The whole deck, dimmed; what you talk about lights up",
    }
}

present_class! {
    /// `DeckSnapshot`: the deck being presented, kept whole, so a deck edited or deleted later never breaks a slide.
    DeckSnapshot {
        needs {}
        has {
            /// The library deck it was taken from.
            "deckId" => deck_id: Option<String> = None,
            /// The deck's name.
            "name" => name: String = String::new(),
            /// The Main Deck, by passcode.
            "main" => main: Vec<i32> = Vec::new(),
            /// The Extra Deck.
            "extra" => extra: Vec<i32> = Vec::new(),
            /// The Side Deck.
            "side" => side: Vec<i32> = Vec::new(),
            /// The groups.
            "groups" => groups: Vec<SnapGroup> = Vec::new(),
            /// Each card's group.
            "assignments" => assignments: Map<i32, String> = Map::default(),
            /// The Fitted order.
            "fitted" => fitted: Vec<i32> = Vec::new(),
            /// How the groups are laid out: `AS_IS`, `FITTED` or `SEPARATE`.
            "arrangement" => arrangement: String = String::from("FITTED"),
            /// The artwork chosen for each card.
            "arts" => arts: Map<i32, i32> = Map::default(),
            /// Which palette the groups' colours read through.
            "palette" => palette: i32 = 0,
            /// When it was taken.
            "takenAt" => taken_at: i64 = 0,
        }
    }
}

impl DeckSnapshot {
    /// `SECTION_MAIN`.
    pub const SECTION_MAIN: &str = "M";
    /// `SECTION_EXTRA`.
    pub const SECTION_EXTRA: &str = "E";
    /// `SECTION_SIDE`.
    pub const SECTION_SIDE: &str = "S";

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.main.is_empty() && self.extra.is_empty() && self.side.is_empty()
    }

    /// `groupOf(id)`: the card's group, when there is still such a group.
    #[must_use]
    pub fn group_of(&self, id: i32) -> Option<&str> {
        get(&self.assignments, &id).filter(|g| self.groups.iter().any(|it| it.id == **g)).map(String::as_str)
    }

    /// `group(id)`.
    #[must_use]
    pub fn group(&self, id: &str) -> Option<&SnapGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// `ordered()`: the groups by order, then by id in Kotlin's text order.
    #[must_use]
    pub fn ordered(&self) -> Vec<&SnapGroup> {
        let mut out: Vec<&SnapGroup> = self.groups.iter().collect();
        out.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| kotlin::compare(&a.id, &b.id)));
        out
    }

    /// `distinct`: every passcode in the deck, once.
    #[must_use]
    pub fn distinct(&self) -> Vec<i32> {
        distinct(self.main.iter().chain(&self.extra).chain(&self.side).copied())
    }

    /// `section(name)`: the Main Deck for any other word.
    #[must_use]
    pub fn section(&self, name: &str) -> &[i32] {
        match name {
            Self::SECTION_EXTRA => &self.extra,
            Self::SECTION_SIDE => &self.side,
            _ => &self.main,
        }
    }
}

present_class! {
    /// `SnapGroup`: a group of the deck as it was.
    SnapGroup {
        needs {
            /// Its id.
            "id" => id: String,
            /// Its name.
            "name" => name: String,
        }
        has {
            /// Its colour's index.
            "color" => color: i32 = 0,
            /// Where it stands among the groups.
            "order" => order: i32 = 0,
        }
    }
}

present_class! {
    /// `DeckFocus`: what a deck slide talks about, and the note beside it.
    DeckFocus {
        needs {}
        has {
            /// Whole groups, by id.
            "groups" => groups: Vec<String> = Vec::new(),
            /// Cards, every copy.
            "cards" => cards: Vec<i32> = Vec::new(),
            /// Single copies, by key (`M:1234#2`).
            "copies" => copies: Vec<String> = Vec::new(),
            /// The whole deck.
            "all" => all: bool = false,
            /// Which sections are shown, all three when empty.
            "sections" => sections: Vec<String> = Vec::new(),
            /// The note's title.
            "title" => title: String = String::new(),
            /// The note.
            "note" => note: String = String::new(),
            /// Where the note stands.
            "notePlace" => note_place: String = String::from(DeckFocus::NOTE_AUTO),
        }
    }
}

impl DeckFocus {
    /// `NOTE_AUTO`: wherever the deck is drawn larger.
    pub const NOTE_AUTO: &str = "AUTO";
    /// `NOTE_SIDE`.
    pub const NOTE_SIDE: &str = "SIDE";
    /// `NOTE_BOTTOM`.
    pub const NOTE_BOTTOM: &str = "BOTTOM";
    /// `NOTE_NONE`.
    pub const NOTE_NONE: &str = "NONE";

    /// `DeckFocus(all = true)`.
    #[must_use]
    pub fn whole() -> Self {
        Self { all: true, ..Self::new() }
    }

    /// `isEmpty`: nothing to talk about.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.all && self.groups.is_empty() && self.cards.is_empty() && self.copies.is_empty()
    }
}

present_class! {
    /// `Slide`: one with a [`DeckFocus`] is a deck slide.
    Slide {
        needs {
            /// Its id.
            "id" => id: String,
        }
        has {
            /// Its title.
            "title" => title: String = String::new(),
            /// The layout it was made from.
            "layout" => layout: String = String::from(slide_layouts::BLANK),
            /// Its own background.
            "background" => background: Option<Fill> = None,
            /// What is on it, the last on top.
            "elements" => elements: Vec<Element> = Vec::new(),
            /// What of the deck it talks about.
            "deck" => deck: Option<DeckFocus> = None,
            /// How it arrives.
            "transition" => transition: Transition = Transition::new(),
            /// The speaker's notes.
            "notes" => notes: String = String::new(),
            /// The time set or rehearsed on it, ms.
            "durationMs" => duration_ms: Option<i64> = None,
            /// The camera here: [`Slide::CAMERA_DEFAULT`], a preset, or a box of its own.
            "camera" => camera: String = String::from(Slide::CAMERA_DEFAULT),
            /// Left out of the show.
            "hidden" => hidden: bool = false,
            /// The module that made it.
            "module" => module: Option<ModuleRef> = None,
            /// The section it begins.
            "section" => section: Option<String> = None,
            /// The camera's box when [`Slide::camera`] is [`Slide::CAMERA_CUSTOM`].
            "cameraBox" => camera_box: Option<Box> = None,
            /// What it rests on, never on the audience's canvas.
            "source" => source: Option<ProfileSource> = None,
        }
    }
}

impl Slide {
    /// `CAMERA_DEFAULT`: where the presentation has it.
    pub const CAMERA_DEFAULT: &str = "DEFAULT";
    /// `CAMERA_HIDDEN`.
    pub const CAMERA_HIDDEN: &str = "HIDDEN";
    /// `CAMERA_CUSTOM`: a box of this slide's own.
    pub const CAMERA_CUSTOM: &str = "CUSTOM";

    /// `element(id)`.
    #[must_use]
    pub fn element(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }

    /// `isDeck`.
    #[must_use]
    pub fn is_deck(&self) -> bool {
        self.deck.is_some()
    }
}

present_class! {
    /// `ModuleRef`: which module made a slide, and from what.
    ModuleRef {
        needs {
            /// The module.
            "type" => kind: String,
        }
        has {
            /// What it was made from.
            "params" => params: Map<String, String> = Map::default(),
            /// When.
            "generatedAt" => generated_at: i64 = 0,
        }
    }
}

present_class! {
    /// `Element`: anything on a slide, one flat shape for every kind. Its box is in canvas units, or in fractions of the
    /// slide's stage when it is anchored to it.
    Element {
        needs {
            /// Its id.
            "id" => id: String,
            /// Kotlin's `type`: one of [`Element::TYPES`].
            "type" => kind: String,
        }
        has {
            /// Its left edge.
            "x" => x: f32 = 0.0,
            /// Its top.
            "y" => y: f32 = 0.0,
            /// Its width.
            "w" => w: f32 = 400.0,
            /// Its height.
            "h" => h: f32 = 200.0,
            /// Degrees, clockwise.
            "rotation" => rotation: f32 = 0.0,
            /// From 0 to 1.
            "opacity" => opacity: f32 = 1.0,
            /// What its box is measured in.
            "anchor" => anchor: String = String::from(Element::ANCHOR_CANVAS),
            /// Held where it is.
            "locked" => locked: bool = false,
            /// Elements with one group's id move as one.
            "group" => group: Option<String> = None,
            /// A name the person gave it.
            "name" => name: String = String::new(),
            /// Its words.
            "paras" => paras: Vec<Para> = Vec::new(),
            /// The theme's style its words take.
            "role" => role: String = String::from(Element::ROLE_NONE),
            /// Whether its words shrink to its box.
            "fit" => fit: String = String::from(Element::FIT_SHRINK),
            /// Where its words stand, top to bottom.
            "vAlign" => v_align: String = String::from(Element::V_TOP),
            /// Room inside its edge.
            "padding" => padding: f32 = 0.0,
            /// Which shape.
            "shape" => shape: String = String::from(Element::SHAPE_RECT),
            /// A rounded rectangle's radius.
            "corner" => corner: f32 = 0.0,
            /// Its fill.
            "fill" => fill: Option<Fill> = None,
            /// Its line.
            "stroke" => stroke: Option<Stroke> = None,
            /// Its shadow.
            "shadow" => shadow: Option<Shadow> = None,
            /// A picture in the presentation's media folder.
            "media" => media: Option<String> = None,
            /// The picture's crop: left, top, right, bottom.
            "crop" => crop: Vec<f32> = Vec::new(),
            /// How the picture fills its box.
            "imageFit" => image_fit: String = String::from(Element::FIT_COVER),
            /// Its cards.
            "cards" => cards: Vec<i32> = Vec::new(),
            /// How they stand.
            "cardLayout" => card_layout: String = String::from(Element::CARDS_ROW),
            /// Each card's name under it.
            "cardLabels" => card_labels: bool = false,
            /// A deck's focus on a slide of one's own.
            "focus" => focus: Option<DeckFocus> = None,
            /// A table's rows.
            "table" => table: Vec<Vec<String>> = Vec::new(),
            /// A chart.
            "chart" => chart: Option<Chart> = None,
            /// A number.
            "stat" => stat: Option<Stat> = None,
            /// A code's text.
            "qr" => qr: Option<String> = None,
            /// Its builds.
            "animations" => animations: Vec<Anim> = Vec::new(),
            /// Elements with one key on two slides morph.
            "morphKey" => morph_key: Option<String> = None,
            /// Changed by hand since a module made it, so a refresh leaves it.
            "edited" => edited: bool = false,
            /// The slide a click on it goes to.
            "link" => link: Option<String> = None,
            /// A guide for the creator, left out of every export.
            "guide" => guide: bool = false,
        }
    }
}

impl Element {
    /// `TEXT`.
    pub const TEXT: &str = "TEXT";
    /// `SHAPE`.
    pub const SHAPE: &str = "SHAPE";
    /// `IMAGE`.
    pub const IMAGE: &str = "IMAGE";
    /// `CARD`.
    pub const CARD: &str = "CARD";
    /// `CARDS`.
    pub const CARDS: &str = "CARDS";
    /// `DECK`.
    pub const DECK: &str = "DECK";
    /// `CAMERA`.
    pub const CAMERA: &str = "CAMERA";
    /// `TABLE`.
    pub const TABLE: &str = "TABLE";
    /// `CHART`.
    pub const CHART: &str = "CHART";
    /// `STAT`.
    pub const STAT: &str = "STAT";
    /// `QR`.
    pub const QR: &str = "QR";
    /// `TYPES`.
    pub const TYPES: [&str; 11] = [
        Self::TEXT,
        Self::SHAPE,
        Self::IMAGE,
        Self::CARD,
        Self::CARDS,
        Self::DECK,
        Self::CAMERA,
        Self::TABLE,
        Self::CHART,
        Self::STAT,
        Self::QR,
    ];
    /// `ANCHOR_CANVAS`.
    pub const ANCHOR_CANVAS: &str = "CANVAS";
    /// `ANCHOR_STAGE`.
    pub const ANCHOR_STAGE: &str = "STAGE";
    /// `ROLE_TITLE`.
    pub const ROLE_TITLE: &str = "TITLE";
    /// `ROLE_SUBTITLE`.
    pub const ROLE_SUBTITLE: &str = "SUBTITLE";
    /// `ROLE_BODY`.
    pub const ROLE_BODY: &str = "BODY";
    /// `ROLE_CAPTION`.
    pub const ROLE_CAPTION: &str = "CAPTION";
    /// `ROLE_NONE`.
    pub const ROLE_NONE: &str = "NONE";
    /// `FIT_SHRINK`.
    pub const FIT_SHRINK: &str = "SHRINK";
    /// `FIT_NONE`.
    pub const FIT_NONE: &str = "NONE";
    /// `FIT_COVER`.
    pub const FIT_COVER: &str = "COVER";
    /// `FIT_CONTAIN`.
    pub const FIT_CONTAIN: &str = "CONTAIN";
    /// `V_TOP`.
    pub const V_TOP: &str = "TOP";
    /// `V_MIDDLE`.
    pub const V_MIDDLE: &str = "MIDDLE";
    /// `V_BOTTOM`.
    pub const V_BOTTOM: &str = "BOTTOM";
    /// `SHAPE_RECT`.
    pub const SHAPE_RECT: &str = "RECT";
    /// `SHAPE_ROUNDED`.
    pub const SHAPE_ROUNDED: &str = "ROUNDED";
    /// `SHAPE_ELLIPSE`.
    pub const SHAPE_ELLIPSE: &str = "ELLIPSE";
    /// `SHAPE_TRIANGLE`.
    pub const SHAPE_TRIANGLE: &str = "TRIANGLE";
    /// `SHAPE_DIAMOND`.
    pub const SHAPE_DIAMOND: &str = "DIAMOND";
    /// `SHAPE_STAR`.
    pub const SHAPE_STAR: &str = "STAR";
    /// `SHAPE_CHEVRON`.
    pub const SHAPE_CHEVRON: &str = "CHEVRON";
    /// `SHAPE_ARROW`.
    pub const SHAPE_ARROW: &str = "ARROW";
    /// `SHAPE_LINE`.
    pub const SHAPE_LINE: &str = "LINE";
    /// `SHAPE_ARROW_LINE`.
    pub const SHAPE_ARROW_LINE: &str = "ARROW_LINE";
    /// `SHAPE_CALLOUT`.
    pub const SHAPE_CALLOUT: &str = "CALLOUT";
    /// `SHAPES`.
    pub const SHAPES: [&str; 11] = [
        Self::SHAPE_RECT,
        Self::SHAPE_ROUNDED,
        Self::SHAPE_ELLIPSE,
        Self::SHAPE_TRIANGLE,
        Self::SHAPE_DIAMOND,
        Self::SHAPE_STAR,
        Self::SHAPE_CHEVRON,
        Self::SHAPE_ARROW,
        Self::SHAPE_CALLOUT,
        Self::SHAPE_LINE,
        Self::SHAPE_ARROW_LINE,
    ];
    /// `CARDS_ROW`.
    pub const CARDS_ROW: &str = "ROW";
    /// `CARDS_FAN`.
    pub const CARDS_FAN: &str = "FAN";
    /// `CARDS_GRID`.
    pub const CARDS_GRID: &str = "GRID";

    /// `Element(id, type, x, y, w, h)`.
    #[must_use]
    pub fn placed(id: impl Into<String>, kind: &str, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h, ..Self::new(id, kind) }
    }

    /// `plainText`: its words, a line a paragraph.
    #[must_use]
    pub fn plain_text(&self) -> String {
        self.paras.iter().map(Para::text).collect::<Vec<_>>().join("\n")
    }

    /// `isGuide`: a guide, or one of the end card's dashed boxes as the builds before the field made them.
    #[must_use]
    pub fn is_guide(&self) -> bool {
        let old = || {
            let words = self.plain_text();
            ["Next video", "Subscribe"].contains(&kotlin::trim(&words))
        };
        let dashed = self.stroke.as_ref().is_some_and(|s| s.dash == Stroke::DASH_DASHED);
        self.guide || (self.kind == Self::SHAPE && dashed && old())
    }
}

/// `Element.shapeName`.
#[must_use]
pub fn shape_name(shape: &str) -> &'static str {
    match shape {
        Element::SHAPE_ROUNDED => "Rounded",
        Element::SHAPE_ELLIPSE => "Oval",
        Element::SHAPE_TRIANGLE => "Triangle",
        Element::SHAPE_DIAMOND => "Diamond",
        Element::SHAPE_STAR => "Star",
        Element::SHAPE_CHEVRON => "Chevron",
        Element::SHAPE_ARROW => "Arrow",
        Element::SHAPE_CALLOUT => "Callout",
        Element::SHAPE_LINE => "Line",
        Element::SHAPE_ARROW_LINE => "Arrow line",
        _ => "Rectangle",
    }
}

/// `Element.typeName`.
#[must_use]
pub fn type_name(kind: &str) -> &'static str {
    match kind {
        Element::TEXT => "Text",
        Element::SHAPE => "Shape",
        Element::IMAGE => "Picture",
        Element::CARD => "Card",
        Element::CARDS => "Cards",
        Element::DECK => "Deck",
        Element::CAMERA => "Camera",
        Element::TABLE => "Table",
        Element::CHART => "Chart",
        Element::STAT => "Number",
        Element::QR => "Code",
        _ => "Element",
    }
}

present_class! {
    /// `Para`: a paragraph.
    Para {
        needs {}
        has {
            /// Its runs of styled words.
            "runs" => runs: Vec<Run> = Vec::new(),
            /// Left, centred or right.
            "align" => align: String = String::from(Para::ALIGN_LEFT),
            /// A bullet, a number or neither.
            "list" => list: String = String::from(Para::LIST_NONE),
            /// How far in it stands.
            "indent" => indent: i32 = 0,
            /// Line height, a multiple of the size.
            "lineHeight" => line_height: f32 = 1.2,
            /// Room after it.
            "after" => after: f32 = 0.0,
        }
    }
}

impl Para {
    /// `ALIGN_LEFT`.
    pub const ALIGN_LEFT: &str = "LEFT";
    /// `ALIGN_CENTER`.
    pub const ALIGN_CENTER: &str = "CENTER";
    /// `ALIGN_RIGHT`.
    pub const ALIGN_RIGHT: &str = "RIGHT";
    /// `LIST_NONE`.
    pub const LIST_NONE: &str = "NONE";
    /// `LIST_BULLET`.
    pub const LIST_BULLET: &str = "BULLET";
    /// `LIST_NUMBER`.
    pub const LIST_NUMBER: &str = "NUMBER";

    /// `text`: its runs joined.
    #[must_use]
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    /// `Para.of(text, style, align)`.
    #[must_use]
    pub fn of(text: &str, style: RunStyle, align: &str) -> Self {
        Self { runs: vec![Run { text: text.to_string(), style }], align: align.to_string(), ..Self::new() }
    }

    /// `Para.of(text)`: in the role's own style, from the left.
    #[must_use]
    pub fn plain(text: &str) -> Self {
        Self::of(text, RunStyle::new(), Self::ALIGN_LEFT)
    }
}

present_class! {
    /// `Run`: words in one style.
    Run {
        needs {
            /// The words.
            "text" => text: String,
        }
        has {
            /// Their style.
            "style" => style: RunStyle = RunStyle::new(),
        }
    }
}

present_class! {
    /// `RunStyle`: what is not given is the role's, from the theme.
    RunStyle {
        needs {}
        has {
            /// A face's id.
            "font" => font: Option<String> = None,
            /// The size, in canvas units.
            "size" => size: Option<f32> = None,
            /// 400, 500 or 700.
            "weight" => weight: Option<i32> = None,
            /// Slanted.
            "italic" => italic: bool = false,
            /// Underlined.
            "underline" => underline: bool = false,
            /// Struck through.
            "strike" => strike: bool = false,
            /// A colour or a theme's token.
            "color" => color: Option<String> = None,
            /// The colour behind the words.
            "highlight" => highlight: Option<String> = None,
            /// Room between letters, in ems.
            "tracking" => tracking: Option<f32> = None,
            /// All capitals.
            "caps" => caps: bool = false,
        }
    }
}

present_class! {
    /// `Fill`: one colour, or a gradient.
    Fill {
        needs {}
        has {
            /// Solid, linear or radial.
            "kind" => kind: String = String::from(Fill::SOLID),
            /// The colour.
            "color" => color: String = String::from("@surface"),
            /// A gradient's colours.
            "stops" => stops: Vec<String> = Vec::new(),
            /// A linear gradient's angle, 0 left to right, 90 top to bottom.
            "angle" => angle: f32 = 90.0,
            /// A picture filling a slide's background.
            "media" => media: Option<String> = None,
            /// How much a background picture is darkened.
            "scrim" => scrim: f32 = 0.0,
        }
    }
}

impl Fill {
    /// `SOLID`.
    pub const SOLID: &str = "SOLID";
    /// `LINEAR`.
    pub const LINEAR: &str = "LINEAR";
    /// `RADIAL`.
    pub const RADIAL: &str = "RADIAL";

    /// `Fill.solid(color)`.
    #[must_use]
    pub fn solid(color: &str) -> Self {
        Self { color: color.to_string(), ..Self::new() }
    }
}

present_class! {
    /// `Stroke`: a line round a shape.
    Stroke {
        needs {}
        has {
            /// Its colour.
            "color" => color: String = String::from("@text"),
            /// Its width.
            "width" => width: f32 = 4.0,
            /// Solid, dashed or dotted.
            "dash" => dash: String = String::from(Stroke::DASH_SOLID),
        }
    }
}

impl Stroke {
    /// `DASH_SOLID`.
    pub const DASH_SOLID: &str = "SOLID";
    /// `DASH_DASHED`.
    pub const DASH_DASHED: &str = "DASHED";
    /// `DASH_DOTTED`.
    pub const DASH_DOTTED: &str = "DOTTED";
}

present_class! {
    /// `Shadow`.
    Shadow {
        needs {}
        has {
            /// Its colour.
            "color" => color: String = String::from("#66000000"),
            /// How soft it is.
            "blur" => blur: f32 = 24.0,
            /// How far right it falls.
            "dx" => dx: f32 = 0.0,
            /// How far down.
            "dy" => dy: f32 = 8.0,
        }
    }
}

present_class! {
    /// `Chart`.
    Chart {
        needs {}
        has {
            /// Which chart.
            "kind" => kind: String = String::from(Chart::COLUMN),
            /// Each value's label.
            "labels" => labels: Vec<String> = Vec::new(),
            /// The series.
            "series" => series: Vec<ChartSeries> = Vec::new(),
            /// The value axis's top, the data's own when none.
            "max" => max: Option<f32> = None,
            /// The values are percentages.
            "percent" => percent: bool = false,
            /// Each label's deck group, by its colour's index.
            "groups" => groups: Option<Vec<i32>> = None,
        }
    }
}

impl Chart {
    /// `BAR`.
    pub const BAR: &str = "BAR";
    /// `COLUMN`.
    pub const COLUMN: &str = "COLUMN";
    /// `PIE`.
    pub const PIE: &str = "PIE";
    /// `DONUT`.
    pub const DONUT: &str = "DONUT";
    /// `LINE`.
    pub const LINE: &str = "LINE";
}

present_class! {
    /// `ChartSeries`.
    ChartSeries {
        needs {}
        has {
            /// Its name.
            "name" => name: String = String::new(),
            /// Its values.
            "values" => values: Vec<f32> = Vec::new(),
            /// A colour of its own.
            "color" => color: Option<String> = None,
        }
    }
}

present_class! {
    /// `Stat`: a number, what it counts, and a line under it.
    Stat {
        needs {}
        has {
            /// The number.
            "value" => value: String = String::new(),
            /// What it counts.
            "label" => label: String = String::new(),
            /// The line under it.
            "sub" => sub: String = String::new(),
        }
    }
}

impl Stat {
    /// `Stat(value, label, sub)`.
    #[must_use]
    pub fn of(value: &str, label: &str, sub: &str) -> Self {
        Self { value: value.to_string(), label: label.to_string(), sub: sub.to_string() }
    }
}

present_class! {
    /// `Anim`: a build, an element entering, drawing the eye or leaving.
    Anim {
        needs {
            /// Its id.
            "id" => id: String,
        }
        has {
            /// Entering, drawing the eye or leaving.
            "kind" => kind: String = String::from(Anim::ENTRANCE),
            /// What it does.
            "effect" => effect: String = String::from(Anim::FADE),
            /// What starts it.
            "trigger" => trigger: String = String::from(Anim::ON_CLICK),
            /// How long it runs.
            "durationMs" => duration_ms: i32 = 450,
            /// How long it waits.
            "delayMs" => delay_ms: i32 = 0,
            /// Where it stands in its slide's order.
            "order" => order: i32 = 0,
        }
    }
}

impl Anim {
    /// `ENTRANCE`.
    pub const ENTRANCE: &str = "ENTRANCE";
    /// `EMPHASIS`.
    pub const EMPHASIS: &str = "EMPHASIS";
    /// `EXIT`.
    pub const EXIT: &str = "EXIT";
    /// `FADE`.
    pub const FADE: &str = "FADE";
    /// `RISE`.
    pub const RISE: &str = "RISE";
    /// `DROP`.
    pub const DROP: &str = "DROP";
    /// `ZOOM`.
    pub const ZOOM: &str = "ZOOM";
    /// `WIPE`.
    pub const WIPE: &str = "WIPE";
    /// `FLY_LEFT`.
    pub const FLY_LEFT: &str = "FLY_LEFT";
    /// `FLY_RIGHT`.
    pub const FLY_RIGHT: &str = "FLY_RIGHT";
    /// `TYPE`.
    pub const TYPE: &str = "TYPE";
    /// `PULSE`.
    pub const PULSE: &str = "PULSE";
    /// `GROW`.
    pub const GROW: &str = "GROW";
    /// `SPIN`.
    pub const SPIN: &str = "SPIN";
    /// `GLOW`.
    pub const GLOW: &str = "GLOW";
    /// `ENTRANCE_EFFECTS`.
    pub const ENTRANCE_EFFECTS: [&str; 8] =
        [Self::FADE, Self::RISE, Self::DROP, Self::ZOOM, Self::WIPE, Self::FLY_LEFT, Self::FLY_RIGHT, Self::TYPE];
    /// `EMPHASIS_EFFECTS`.
    pub const EMPHASIS_EFFECTS: [&str; 4] = [Self::PULSE, Self::GROW, Self::SPIN, Self::GLOW];
    /// `EXIT_EFFECTS`.
    pub const EXIT_EFFECTS: [&str; 7] =
        [Self::FADE, Self::RISE, Self::DROP, Self::ZOOM, Self::WIPE, Self::FLY_LEFT, Self::FLY_RIGHT];
    /// `ON_CLICK`.
    pub const ON_CLICK: &str = "ON_CLICK";
    /// `WITH_PREVIOUS`.
    pub const WITH_PREVIOUS: &str = "WITH_PREVIOUS";
    /// `AFTER_PREVIOUS`.
    pub const AFTER_PREVIOUS: &str = "AFTER_PREVIOUS";
}

/// `Anim.effectName`.
#[must_use]
pub fn effect_name(effect: &str) -> &'static str {
    match effect {
        Anim::RISE => "Rise",
        Anim::DROP => "Drop",
        Anim::ZOOM => "Zoom",
        Anim::WIPE => "Wipe",
        Anim::FLY_LEFT => "Fly from left",
        Anim::FLY_RIGHT => "Fly from right",
        Anim::TYPE => "Typewriter",
        Anim::PULSE => "Pulse",
        Anim::GROW => "Grow",
        Anim::SPIN => "Spin",
        Anim::GLOW => "Glow",
        _ => "Fade",
    }
}

/// `Anim.triggerName`.
#[must_use]
pub fn trigger_name(trigger: &str) -> &'static str {
    match trigger {
        Anim::WITH_PREVIOUS => "With previous",
        Anim::AFTER_PREVIOUS => "After previous",
        _ => "On click",
    }
}

present_class! {
    /// `Transition`: how a slide arrives.
    Transition {
        needs {}
        has {
            /// Which way.
            "kind" => kind: String = String::from(Transition::FADE),
            /// How long.
            "durationMs" => duration_ms: i32 = 500,
            /// From where, for a push or a cover.
            "direction" => direction: String = String::from(Transition::LEFT),
        }
    }
}

impl Transition {
    /// `NONE`.
    pub const NONE: &str = "NONE";
    /// `FADE`.
    pub const FADE: &str = "FADE";
    /// `PUSH`.
    pub const PUSH: &str = "PUSH";
    /// `COVER`.
    pub const COVER: &str = "COVER";
    /// `ZOOM`.
    pub const ZOOM: &str = "ZOOM";
    /// `MORPH`.
    pub const MORPH: &str = "MORPH";
    /// `KINDS`.
    pub const KINDS: [&str; 6] = [Self::NONE, Self::FADE, Self::PUSH, Self::COVER, Self::ZOOM, Self::MORPH];
    /// `OFFERED`: what the Slide tab offers.
    pub const OFFERED: [&str; 6] = Self::KINDS;
    /// `LEFT`.
    pub const LEFT: &str = "LEFT";
    /// `RIGHT`.
    pub const RIGHT: &str = "RIGHT";
    /// `UP`.
    pub const UP: &str = "UP";
    /// `DOWN`.
    pub const DOWN: &str = "DOWN";
}

/// `Transition.kindName`.
#[must_use]
pub fn transition_name(kind: &str) -> &'static str {
    match kind {
        Transition::NONE => "Cut",
        Transition::PUSH => "Push",
        Transition::COVER => "Cover",
        Transition::ZOOM => "Zoom",
        Transition::MORPH => "Morph",
        _ => "Fade",
    }
}

present_class! {
    /// `ThemeOverride`: the person's changes over a theme.
    ThemeOverride {
        needs {}
        has {
            /// Colours by token.
            "colors" => colors: Map<String, String> = Map::default(),
            /// The titles' face.
            "headingFont" => heading_font: Option<String> = None,
            /// The words' face.
            "bodyFont" => body_font: Option<String> = None,
            /// How bright what is not talked about stays.
            "dim" => dim: Option<f32> = None,
            /// Square and without depth, or softened.
            "flat" => flat: Option<bool> = None,
        }
    }
}

/// `PresentPrefs.startTheme(appDark)`: the theme a new presentation starts in, the one picked, else Master UI.
#[must_use]
pub fn start_theme(prefs: &PresentPrefs, app_dark: bool) -> &str {
    if prefs.theme_chosen {
        &prefs.theme
    } else if app_dark {
        themes::NEUE_INK
    } else {
        themes::NEUE
    }
}
