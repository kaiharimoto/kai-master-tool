//! The picture a deck is shared as (`shot/ShotDesigns.kt`, `DeckShot.kt`, `ShotGather.kt`), named content: the Main, Extra
//! and Side Deck as they stand, with none of the window around them, in the two shapes the settings choose between. The
//! picture's grounds and its bars are its own, in the colours of the person's groups; nothing here is chrome.
//!
//! What it shows is gathered off the builder at once ([`Model::of`]), laid out by arithmetic in dp before anything is drawn
//! ([`plan`]), so the picture is exactly as tall as what it holds, and drawn off any window ([`draw`]).
//!
//! The newest set's name under the counts is asked of `YGOPRODeck` once a run ([`Sets`]), off the window's thread and for ten
//! seconds at most: with none the line is left out.

use neue_core::deck::untitled::{in_a_file, or_untitled};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::deck::deck_rules::DeckRules;
use neue_core::kotlin;
use neue_core::layout::art_frame::{self, ArtFrame};
use neue_core::layout::deck_list::{self, Kind, Stack};
use neue_core::layout::group_bands::{self, BandInput, BandLayout};
use neue_core::layout::group_pieces::{self, PieceLayout};
use neue_core::layout::group_rows::{self, RowInput};
use neue_core::model::card::{BanStatus, Card, Format};
use neue_core::model::deck::DeckSection;
use neue_core::remote::card_set_release::{self, CardSetRelease};
use neue_core::stored::generated::NeueTheme;
use neue_kit::fonts::Fonts;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Painter, Rect, measure};
use neue_kit::text::Words;
use neue_kit::tokens::{Look, TypeRole, tokens};
use skia_safe::textlayout::TextAlign;
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, CubicResampler, EncodedImageFormat, Image, ImageInfo, Paint, SamplingOptions,
    canvas::SrcRectConstraint, surfaces,
};

use crate::banlists::Fetch;
use crate::builder::{Arrangement, CARD_RATIO};
use crate::decode;
use crate::faces::{self, Faces};
use crate::foil::{self, Mask, Shine};
use crate::groups::Keying;
use crate::library;
use crate::markers::{self, Outlines};
use crate::menus::Ask;
use crate::shell::{App, Held};

/// The shapes the picture takes (`ShotStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Every copy, ten across, in the groups' pieces with their name tabs.
    Picture,
    /// A decklist: each card's art, count and name in rows under its group, in two columns.
    List,
}

/// One section of the picture: its cards in the deck's order, and their groups when they are showing.
pub struct Section {
    /// Which.
    pub section: DeckSection,
    /// Its cards, none for one the pool does not know.
    pub cards: Vec<Option<Card>>,
    /// Each card's group.
    pub keying: Option<Keying>,
    /// The Main Deck's bands of groups, when the builder shows them.
    pub bands: Option<BandLayout>,
}

/// Everything the picture shows, as the builder stood when it was asked for.
pub struct Model {
    /// The deck's name.
    pub name: String,
    /// The region it is played in.
    pub format: Format,
    /// The rules in force, by whose list a card says its limit.
    pub rules: DeckRules,
    /// The day, `yyyy-mm-dd`.
    pub date: String,
    /// The newest set out by then, when it is known.
    pub latest: Option<CardSetRelease>,
    /// The deck's three sections.
    pub sections: Vec<Section>,
    /// Dark's ink and paper, else Light's.
    pub dark: bool,
    /// The foil on the cards, and their names stamped in it.
    pub shine: Shine,
    /// The groups' palette.
    pub palette: String,
    /// The picture's shape.
    pub style: Style,
}

impl Model {
    /// The builder's deck as it stands, on the day it is `now` where the device is.
    pub fn of(app: &App, now: i64) -> Model {
        let (state, settings) = (&app.builder, app.settings());
        // The groups are in the picture when they are on screen.
        let showing = state.groups_on && state.draft.is_none();
        let sections = DeckSection::ENTRIES.iter().map(|section| {
            let keying = Some(state.keying(*section)).filter(|keying| showing && !keying.is_empty());
            let cards = state.deck.section(*section).iter();
            let cards = cards.map(|id| state.cards.by_id(*id).map(|card| app.faces.wearing(card))).collect();
            Section {
                section: *section,
                cards,
                keying,
                bands: if *section == DeckSection::Main { bands(app) } else { None },
            }
        });
        Model {
            name: state.name.clone(),
            format: state.format,
            rules: state.rules(),
            date: library::day(now.saturating_add((app.zone)(now))),
            latest: None,
            sections: sections.collect(),
            dark: settings.theme == NeueTheme::Ink,
            shine: Shine::of(&settings.foil, &settings.foil_names),
            palette: settings.group_palette.clone(),
            style: if settings.shot_style == "list" { Style::List } else { Style::Picture },
        }
    }

    /// What the picture is called (`shotFileName`): the deck's name and the day, with nothing a file system refuses.
    pub fn file_name(&self) -> String {
        let name = if kotlin::is_blank(&self.name) { "Deck".to_string() } else { in_a_file(&self.name) };
        let safe = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], " ");
        format!("{} {}.png", kotlin::trim(&safe), self.date)
    }

    /// The cards the picture needs a face for, each once.
    pub fn cards(&self) -> Vec<&Card> {
        let mut all: Vec<&Card> = Vec::new();
        for card in self.sections.iter().flat_map(|s| &s.cards).flatten() {
            if !all.iter().any(|seen| seen.id == card.id) {
                all.push(card);
            }
        }
        all
    }

    /// The sections the picture carries: the Main Deck always, the others when they have anything in them.
    fn shown(&self) -> Vec<&Section> {
        self.sections.iter().filter(|s| s.section == DeckSection::Main || !s.cards.is_empty()).collect()
    }
}

/// The bands the builder is showing, or the same deck laid out for the picture's shape; none when it shows none.
fn bands(app: &App) -> Option<BandLayout> {
    let state = &app.builder;
    if !state.groups_on || state.draft.is_some() || state.prefs.arrangement == Arrangement::AsIs {
        return None;
    }
    let ids: Vec<i32> = state.deck.main.iter().map(|id| id.0).collect();
    let drawn = state.frame().and_then(|frame| frame.pieces.bands.clone());
    if let Some(drawn) = drawn.filter(|bands| bands.row.len() == ids.len()) {
        return Some(drawn);
    }
    let keying = state.keying(DeckSection::Main);
    let order = keying.order();
    let set_order: Vec<i32> = state.groups.groups.fitted.iter().map(|id| id.0).collect();
    let pane = (1600.0, 900.0);
    if state.prefs.arrangement == Arrangement::Separate {
        let rows = RowInput { set_order: &set_order, ..RowInput::new(&ids, &keying.of_cell, &order, pane) };
        return group_rows::layout(&rows).ok().flatten();
    }
    let bands = BandInput { set_order: &set_order, ..BandInput::new(&ids, &keying.of_cell, &order, pane) };
    group_bands::layout(&bands, None)
}

// ---- the plan: everything the picture draws, placed, in dp ------------------------------------------------------------

/// A place, from the picture's corner: how far in and down, how wide and how high.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At(pub f32, pub f32, pub f32, pub f32);

/// The picture's type: the kit's roles, sized by the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// The deck's name and a section's.
    Title,
    /// Words, and a count, whose figures are tabular already.
    Text,
    /// A group's name on its bar.
    Label,
    /// The app's name at the foot.
    Medium,
}

/// Words placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    /// What they say.
    pub words: String,
    /// Their type.
    pub face: Face,
    /// Its size.
    pub size: f32,
    /// Their colour.
    pub colour: Color,
    /// Where they stand in their place.
    pub align: TextAlign,
}

/// The groups' outlines and name tabs behind a section's cards.
pub struct Pieces {
    keying: Keying,
    layout: PieceLayout,
    cells: Vec<(f32, f32)>,
    card: (f32, f32),
    frame: f32,
    tab: f32,
}

/// One thing the picture draws.
pub enum Item {
    /// A card's face.
    Card(Option<Card>),
    /// The window of a card's art, squared.
    Art(Option<Card>),
    /// Words.
    Words(Said),
    /// A ground.
    Fill(Color),
    /// The app's mark.
    Mark,
    /// The groups' outlines.
    Pieces(Box<Pieces>),
}

/// Everything placed, and how large the picture is.
pub struct Plan {
    /// How wide, in dp.
    pub width: f32,
    /// How high.
    pub height: f32,
    /// What it draws, in order.
    pub items: Vec<(At, Item)>,
}

/// The plan as it is written, down the picture.
struct Writer<'a> {
    model: &'a Model,
    ink: Color,
    paper: Color,
    quiet: Color,
    width: f32,
    /// A thousand and eightieth of the width.
    u: f32,
    pad: f32,
    inner: f32,
    y: f32,
    items: Vec<(At, Item)>,
}

impl<'a> Writer<'a> {
    fn new(width: f32, model: &'a Model) -> Self {
        let colors = tokens().colors(look(model), false);
        let u = width / 1080.0;
        let pad = 40.0 * u;
        Writer {
            model,
            ink: colors.ink,
            paper: colors.paper,
            quiet: colors.quiet,
            width,
            u,
            pad,
            inner: width - pad * 2.0,
            y: 0.0,
            items: Vec::new(),
        }
    }

    fn words(&mut self, at: At, words: impl Into<String>, face: Face, size: f32, colour: Color) {
        self.aligned(at, words, face, size, colour, TextAlign::Left);
    }

    fn aligned(&mut self, at: At, words: impl Into<String>, face: Face, size: f32, colour: Color, align: TextAlign) {
        self.items.push((at, Item::Words(Said { words: words.into(), face, size, colour, align })));
    }

    fn header(&mut self) {
        let (u, pad, inner, ink) = (self.u, self.pad, self.inner, self.ink);
        self.y = pad;
        let name = or_untitled(&self.model.name);
        self.words(At(pad, self.y, inner, 72.0 * u), name, Face::Title, 60.0 * u, ink);
        self.y += 84.0 * u;
        let counted = |s: &Section| format!("{} {}", s.cards.len(), s.section.display_name());
        let counts = self.model.sections.iter().map(counted).collect::<Vec<_>>().join("   ");
        let line = format!("{counts}   \u{b7}   {}   \u{b7}   {}", self.model.format.name(), self.model.date);
        self.words(At(pad, self.y, inner, 36.0 * u), line, Face::Text, 26.0 * u, ink);
        self.y += 38.0 * u;
        if let Some(set) = &self.model.latest {
            let code = if kotlin::is_blank(&set.code) { String::new() } else { format!(" ({})", set.code) };
            let line = format!("Latest set: {}{code}", set.name);
            self.words(At(pad, self.y, inner, 30.0 * u), line, Face::Text, 21.0 * u, self.quiet);
            self.y += 32.0 * u;
        }
        self.y += 18.0 * u;
        self.items.push((At(pad, self.y, inner, 2.0 * u), Item::Fill(ink)));
        self.y += 2.0 * u + 26.0 * u;
    }

    fn heading(&mut self, x: f32, width: f32, section: &Section) {
        let (u, y, ink, quiet) = (self.u, self.y, self.ink, self.quiet);
        let name = format!("{} deck", section.section.display_name());
        self.words(At(x, y, width * 0.7, 32.0 * u), name, Face::Title, 24.0 * u, ink);
        let at = At(x + width * 0.7, y, width * 0.3, 32.0 * u);
        self.aligned(at, section.cards.len().to_string(), Face::Text, 22.0 * u, quiet, TextAlign::Right);
    }

    fn footer(&mut self) {
        let (u, pad, inner, ink, quiet) = (self.u, self.pad, self.inner, self.ink, self.quiet);
        self.y += 9.0 * u;
        let high = 72.0 * u;
        self.items.push((At(pad, self.y + (high - 22.0 * u) / 2.0, 22.0 * u, 22.0 * u), Item::Mark));
        let line = self.y + (high - 26.0 * u) / 2.0;
        let half = inner / 2.0;
        self.words(At(pad + 32.0 * u, line, half, 26.0 * u), "NEUE MASTER TOOL", Face::Medium, 20.0 * u, ink);
        let at = At(pad + half, line, half, 26.0 * u);
        self.aligned(at, "Card images from YGOPRODeck", Face::Text, 18.0 * u, quiet, TextAlign::Right);
        self.y += high;
    }

    fn plan(self) -> Plan {
        Plan { width: self.width, height: self.y, items: self.items }
    }

    /// A section's cards as the builder lays them: in rows of `columns`, broken into the groups' pieces with `gap` between
    /// two of them, `mark` wide a line round each and `tab` high a name over it.
    fn grid(&mut self, section: &Section, columns: i32, pieces: Option<&PieceLayout>, sizes: (f32, f32, f32, f32)) {
        let (card_width, gap, frame, tab) = sizes;
        let card_height = card_width / CARD_RATIO;
        let count = section.cards.len() as i32;
        let room = if pieces.is_some() { tab } else { 0.0 };
        let rows = pieces.map_or((count + columns - 1) / columns, PieceLayout::row_count);
        let top = self.y + room;
        let place = |i: i32| {
            let (col, row, x, y) = match pieces {
                Some(p) => {
                    let at = i as usize;
                    (p.col(i), p.row(i), p.shift_x[at], p.shift_y[at])
                }
                None => (i % columns, i / columns, 0, 0),
            };
            (self.pad + col as f32 * card_width + x as f32 * gap, top + row as f32 * card_height + y as f32 * gap)
        };
        let cells: Vec<(f32, f32)> = (0..count).map(place).collect();
        let high = room + rows as f32 * card_height + pieces.map_or(0, PieceLayout::span_y) as f32 * gap;
        if let (Some(pieces), Some(keying)) = (pieces, &section.keying) {
            let marks = Pieces {
                keying: keying.clone(),
                layout: pieces.clone(),
                cells: cells.clone(),
                card: (card_width, card_height),
                frame,
                tab,
            };
            self.items.push((At(0.0, 0.0, self.width, self.y + high + gap), Item::Pieces(Box::new(marks))));
        }
        for ((x, y), card) in cells.into_iter().zip(&section.cards) {
            self.items.push((At(x, y, card_width, card_height), Item::Card(card.clone())));
        }
        self.y += high;
    }
}

fn look(model: &Model) -> Look {
    if model.dark { Look::Dark } else { Look::Light }
}

/// The picture laid out in its shape.
pub fn plan(model: &Model) -> Plan {
    match model.style {
        Style::Picture => picture(model),
        Style::List => list(model),
    }
}

/// Pixels a dp each is drawn at: both come out a little over 3000 pixels wide.
pub fn density(style: Style) -> f32 {
    if style == Style::Picture { 2.0 } else { 3.0 }
}

/// The builder's picture, 1600 wide.
fn picture(model: &Model) -> Plan {
    let mut w = Writer::new(1600.0, model);
    w.header();
    let main = w.inner / 10.0;
    let gap = main * 0.24;
    let tab = gap * 0.8;
    for section in model.shown() {
        w.heading(w.pad, w.inner, section);
        w.y += 44.0 * w.u;
        let bands = section.bands.as_ref().filter(|_| section.keying.is_some());
        let columns = match (&bands, section.section) {
            (Some(bands), _) => bands.columns,
            (None, DeckSection::Main) => 10,
            _ => 15,
        };
        let pieces = match (bands, &section.keying) {
            (Some(bands), _) => Some(bands.pieces()),
            (None, Some(keying)) => Some(group_pieces::of(&keying.of_cell, columns)),
            _ => None,
        };
        let span = pieces.as_ref().map_or(0, PieceLayout::span_x);
        let card = (w.inner - gap * span as f32) / columns as f32;
        if section.cards.is_empty() {
            w.words(At(w.pad, w.y, w.inner, 40.0), "Empty", Face::Text, 22.0 * w.u, w.quiet);
            w.y += 40.0;
        }
        w.grid(section, columns, pieces.as_ref(), (card, gap, main * 0.035, tab));
        w.y += 36.0 * w.u;
    }
    w.footer();
    w.plan()
}

/// A decklist's row, its group's bar and what is left under a group, in dp.
const ROW: f32 = 62.0;
const BAR: f32 = 40.0;
const BETWEEN: f32 = 14.0;

/// A group of a decklist: its name, its colour, and its cards, each once with its copies.
struct Block {
    name: String,
    colour: Color,
    stacks: Vec<(Option<Card>, Stack)>,
}

impl Block {
    fn height(&self) -> f32 {
        BAR + self.stacks.len() as f32 * ROW + BETWEEN
    }
}

/// A section's groups: the person's own when they are showing, else Monsters, Spells and Traps; then any card in none.
fn blocks(model: &Model, section: &Section, ink: Color) -> Vec<Block> {
    let palette = markers::palette(&model.palette);
    let group = |id: &str, label: &str, colour: Color| (id.to_string(), label.to_string(), colour);
    let kind = |card: &Option<Card>| card.as_ref().map(|c| deck_list::kind_of(&c.type_name).name().to_string());
    let (keys, groups): (Vec<_>, Vec<_>) = if let Some(keying) = &section.keying {
        let own = keying.keys.iter().map(|k| group(&k.id, &k.label, markers::hue(palette, k.color)));
        (keying.of_cell.clone(), own.collect())
    } else {
        let kinds = Kind::ENTRIES.iter().map(|k| group(k.name(), k.label(), ink));
        (section.cards.iter().map(kind).collect(), kinds.collect())
    };
    let ids: Vec<Option<i32>> = section.cards.iter().map(|card| card.as_ref().map(|c| c.id.0)).collect();
    let all = deck_list::stacks(&ids, &keys);
    let of = |key: Option<&str>, name: &str, colour: Color| {
        let mine = all.iter().filter(|stack| stack.key.as_deref() == key);
        let stacks: Vec<_> = mine.map(|s| (section.cards[s.first as usize].clone(), s.clone())).collect();
        (!stacks.is_empty()).then(|| Block { name: name.to_string(), colour, stacks })
    };
    let named = groups.iter().map(|(id, name, colour)| of(Some(id), name, *colour));
    named.chain([of(None, "Other", ink)]).flatten().collect()
}

/// A decklist, 1080 wide so its words read on a phone: the Main Deck in two columns, then the Extra Deck beside the Side.
fn list(model: &Model) -> Plan {
    let mut w = Writer::new(1080.0, model);
    w.header();
    let gap = 36.0;
    let wide = (w.inner - gap) / 2.0;
    let mut shown = model.shown();
    let main = shown.remove(0);
    w.heading(w.pad, w.inner, main);
    w.y += 42.0;
    let all = blocks(model, main, w.ink);
    let heights: Vec<f32> = all.iter().map(Block::height).collect();
    let (left, right) = all.split_at(deck_list::split(&heights) as usize);
    let (pad, top) = (w.pad, w.y);
    let feet = [column(&mut w, (pad, top, wide), left), column(&mut w, (pad + wide + gap, top, wide), right)];
    w.y = feet[0].max(feet[1]) + 12.0;
    if !shown.is_empty() {
        let start = w.y;
        let mut foot = start;
        for (i, section) in shown.into_iter().enumerate() {
            let x = pad + i as f32 * (wide + gap);
            w.y = start;
            w.heading(x, wide, section);
            let all = blocks(model, section, w.ink);
            foot = foot.max(column(&mut w, (x, start + 42.0, wide), &all));
        }
        w.y = foot + 12.0;
    }
    w.footer();
    w.plan()
}

/// `blocks` down a column `wide` across from `x`, `y`; where it ends.
fn column(w: &mut Writer<'_>, (x, mut y, wide): (f32, f32, f32), blocks: &[Block]) -> f32 {
    let (ink, paper) = (w.ink, w.paper);
    for block in blocks {
        let on = markers::lettering(block.colour);
        w.items.push((At(x, y, wide, BAR), Item::Fill(block.colour)));
        w.words(At(x + 12.0, y, wide - 80.0, BAR), &*block.name, Face::Label, 19.0, on);
        let count: i32 = block.stacks.iter().map(|(_, stack)| stack.count).sum();
        w.aligned(At(x + wide - 68.0, y, 56.0, BAR), count.to_string(), Face::Text, 21.0, on, TextAlign::Right);
        y += BAR;
        for (card, stack) in &block.stacks {
            w.items.push((At(x, y, ROW, ROW), Item::Art(card.clone())));
            w.words(At(x + ROW + 12.0, y, 44.0, ROW), stack.count.to_string(), Face::Text, 26.0, ink);
            let limit = card.as_ref().map(|c| w.model.rules.status_of(c)).filter(|b| *b != BanStatus::Unlimited);
            let name = card.as_ref().map_or("Unknown card", |c| c.name.as_str());
            let room = wide - ROW - 56.0 - if limit.is_some() { 40.0 } else { 0.0 };
            w.words(At(x + ROW + 56.0, y, room, ROW), name, Face::Text, 22.0, ink);
            if let Some(limit) = limit {
                let at = At(x + wide - 30.0, y + (ROW - 30.0) / 2.0, 30.0, 30.0);
                w.items.push((at, Item::Fill(ink)));
                w.aligned(at, limit.max_copies().to_string(), Face::Text, 18.0, paper, TextAlign::Center);
            }
            y += ROW;
        }
        y += BETWEEN;
    }
    y
}

// ---- drawing it ------------------------------------------------------------------------------------------------------

/// The picture as a PNG, and how many of its cards had no face to put in it.
pub fn draw(fonts: &Fonts, model: &Model, faces: &Faces) -> Result<(Vec<u8>, usize), String> {
    let plan = plan(model);
    let density = density(model.style);
    let size = ((plan.width * density) as i32, (plan.height * density) as i32);
    let kit = Kit::new(fonts.clone(), *tokens().colors(look(model), false), density);
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).ok_or("there is no room to draw the picture")?;
    surface.canvas().clear(kit.colors.paper);
    let nodes = plan.items.iter().filter_map(|(at, item)| node(&kit, model, faces, *at, item)).collect();
    let page = Node::stack((Bias::START, Bias::START), nodes);
    measure(&page, Constraints::up_to(size.0, size.1)).paint(surface.canvas());
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None);
    let png = png.ok_or("the picture could not be encoded")?;
    let missing = model.cards().into_iter().filter(|card| faces.best(card.id.0).is_none()).count();
    Ok((png.as_bytes().to_vec(), missing))
}

/// Where the sets are listed (`YgoProDeckApi.fetchCardSets`).
const SETS: &str = "https://db.ygoprodeck.com/api/v7/cardsets.php";
/// How long a picture waits for them.
const WAITS: Duration = Duration::from_secs(10);
/// And for the originals of its cards (`artMs`): the small ones are drawn where they did not come in time.
const POSES: Duration = Duration::from_secs(20);

/// The printed sets, asked for once a run of the app, and the picture that waits for them (`ShotSets`, `DeckShots.taking`).
pub struct Sets {
    fetch: Option<Fetch>,
    /// How long a picture waits.
    pub waits: Duration,
    /// And how long for its cards' own pictures.
    pub poses: Duration,
    posing: Option<(Model, Instant)>,
    kept: Option<Vec<CardSetRelease>>,
    taking: Option<(Model, Receiver<Option<Vec<CardSetRelease>>>)>,
}

impl Held for Sets {
    fn make(_app: &App) -> Self {
        Sets { fetch: None, waits: WAITS, poses: POSES, posing: None, kept: None, taking: None }
    }
}

/// From now on the sets are fetched by `fetch`; until then no picture asks for them.
pub fn fetched_by(app: &mut App, fetch: Fetch) {
    app.with(|sets: &mut Sets, _| sets.fetch = Some(fetch));
}

/// The builder's deck taken as a picture (`DeckShots.export`), and left for the window to keep, at once or as soon as the
/// newest set is known. A deck of nothing is a picture of its name, as in Kotlin.
pub fn take(app: &mut App) {
    let now = app.held::<library::Library>().map_or_else(library::now, |library| (library.clock)());
    let model = Model::of(app, now);
    let waker = app.waker.clone();
    let model = app.with(|sets: &mut Sets, _| {
        // One at a time.
        if sets.taking.is_some() || sets.posing.is_some() {
            return None;
        }
        let Some(fetch) = sets.fetch.clone().filter(|_| sets.kept.is_none()) else { return Some(model) };
        let ((tell, heard), waits) = (channel(), sets.waits);
        let started = thread::Builder::new().name("sets".to_string()).spawn(move || {
            let (got, answer) = channel();
            let read = move || got.send(fetch(SETS).ok().and_then(|text| card_set_release::decode(&text).ok()));
            // An answer later than that is nobody's.
            let asked = thread::Builder::new().name("sets-asked".to_string()).spawn(read);
            let list = asked.ok().and_then(|_| answer.recv_timeout(waits).ok().flatten());
            let _ = tell.send(list);
            waker.wake();
        });
        if started.is_err() {
            return Some(model);
        }
        sets.taking = Some((model, heard));
        None
    });
    let waits = model.is_none_or(|model| !poses(app, model));
    if waits {
        app.note("Taking the picture");
    }
}

/// The picture drawn, unless its cards' own pictures are still to come: then those are asked for, and it waits. Whether it was.
fn poses(app: &mut App, model: Model) -> bool {
    app.faces.pose(model.cards().iter().map(|card| card.id.0).collect());
    if app.faces.all_posed() {
        finish(app, model);
        return true;
    }
    let (waker, waits) = (app.waker.clone(), app.with(|sets: &mut Sets, _| sets.poses));
    app.with(|sets: &mut Sets, _| sets.posing = Some((model, Instant::now() + waits)));
    // The window is woken when they have been waited for long enough, if nothing woke it before.
    let _ = thread::Builder::new().name("the picture's cards".to_string()).spawn(move || {
        thread::sleep(waits);
        waker.wake();
    });
    false
}

/// The picture that waited drawn, once the sets and its cards' pictures came or did not in time. Whether it was.
pub(crate) fn follow(app: &mut App) -> bool {
    let here = app.faces.all_posed();
    let ready = |sets: &mut Sets, _: &mut App| {
        sets.posing.take_if(|(_, until)| here || Instant::now() >= *until).map(|(model, _)| model)
    };
    if app.held::<Sets>().is_some_and(|sets| sets.posing.is_some()) {
        let Some(model) = app.with(ready) else { return false };
        finish(app, model);
        return true;
    }
    if app.held::<Sets>().is_none_or(|sets| sets.taking.is_none()) {
        return false;
    }
    let model = app.with(|sets: &mut Sets, _| {
        let (_, heard) = sets.taking.as_ref()?;
        let list = match heard.try_recv() {
            Ok(list) => list,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
        };
        sets.kept = list;
        sets.taking.take().map(|(model, _)| model)
    });
    let Some(model) = model else { return false };
    // Drawn, or its cards' pictures are asked for by the frame that follows.
    poses(app, model);
    true
}

fn finish(app: &mut App, mut model: Model) {
    let latest = |sets: &mut Sets, _: &mut App| {
        sets.kept.as_ref().and_then(|kept| card_set_release::latest(kept, &model.date).cloned())
    };
    model.latest = app.with(latest);
    let drawn = Fonts::for_a_person().and_then(|fonts| draw(&fonts, &model, &app.faces));
    app.faces.pose(Vec::new());
    match drawn {
        Ok((png, missing)) => app.asked.push(Ask::KeepPicture { name: model.file_name(), png, missing }),
        Err(why) => app.failed(format!("The picture could not be saved: {why}")),
    }
}

/// One thing of the plan where it stands.
fn node(kit: &Kit, model: &Model, faces: &Faces, at: At, item: &Item) -> Option<Node> {
    let inside = match item {
        Item::Fill(colour) => painted(ground(*colour)),
        Item::Mark => painted(mark(kit)),
        Item::Words(said) => words(kit, said, at),
        Item::Card(card) => face(kit, model, faces, card.as_ref()?, at),
        Item::Art(card) => {
            let card = card.as_ref()?;
            painted(art(faces.best(card.id.0)?, ArtFrame::of(&card.frame_type).unwrap_or(STANDARD)))
        }
        Item::Pieces(marks) => {
            let k = kit.density;
            let role = TypeRole { size: marks.tab * 0.6, ..tokens().types.label.clone() };
            let cells: Vec<(f32, f32)> = marks.cells.iter().map(|(x, y)| (x * k, y * k)).collect();
            painted(markers::outlines(
                kit,
                &Outlines {
                    keying: &marks.keying,
                    pieces: &marks.layout,
                    at: &cells,
                    card_width: marks.card.0 * k,
                    card_height: marks.card.1 * k,
                    palette: markers::palette(&model.palette),
                    tab: Some(marks.tab * k),
                    frame: marks.frame * k,
                    role: &role,
                    alone: None,
                    seen: 1.0,
                },
            )?)
        }
    };
    Some(inside.outside(vec![
        Modifier::Padding(kit.px(at.0), kit.px(at.1), 0, 0),
        Modifier::Width(kit.px(at.2)),
        Modifier::Height(kit.px(at.3)),
    ]))
}

/// The frame a card with none of the pool's is read by.
const STANDARD: ArtFrame = art_frame::STANDARD;

fn painted(painter: Painter) -> Node {
    Node::space().outside(vec![Modifier::FillMaxSize, Modifier::Draw(painter)])
}

fn ground(colour: Color) -> Painter {
    Painter::unknown(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_anti_alias(true).set_color(colour);
        canvas.draw_rect(faces::skia_rect(bounds), &paint);
    }))
}

/// The app's mark (`NeueMark`): on ink, three cards of paper cut by ink, in hundredths of it, painted in order.
fn mark(kit: &Kit) -> Painter {
    const SHAPES: [(f32, f32, f32, f32, bool); 5] = [
        (44.0, 16.0, 32.0, 46.0, true),
        (32.0, 24.0, 36.0, 50.0, false),
        (34.0, 26.0, 32.0, 46.0, true),
        (22.0, 34.0, 36.0, 50.0, false),
        (24.0, 36.0, 32.0, 46.0, true),
    ];
    let (ink, paper) = (kit.colors.ink, kit.colors.paper);
    Painter::unknown(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_anti_alias(true).set_color(ink);
        let r = faces::skia_rect(bounds);
        canvas.draw_rect(r, &paint);
        let k = r.width() / 100.0;
        for (x, y, w, h, on) in SHAPES {
            paint.set_color(if on { paper } else { ink });
            canvas.draw_rect(skia_safe::Rect::from_xywh(r.left + x * k, r.top + y * k, w * k, h * k), &paint);
        }
    }))
}

/// Words down the middle of their place, one line of them.
fn words(kit: &Kit, said: &Said, at: At) -> Node {
    let types = &tokens().types;
    let role = match said.face {
        Face::Title => &types.title,
        Face::Text => &types.text,
        Face::Label => &types.label,
        Face::Medium => &types.text_medium,
    };
    let role = TypeRole { size: said.size, line_height: said.size * 1.2, ..role.clone() };
    let line = Node::text(Words {
        fonts: kit.fonts.clone(),
        role,
        colour: said.colour,
        density: kit.density,
        raster: kit.raster,
        text: said.words.clone(),
        align: said.align,
        max_lines: Some(1),
        composing: None,
        struck: false,
        first: 0,
        caret: None,
        chosen: None,
        field: false,
        least: None,
        spans: Vec::new(),
    });
    let line = line.outside(vec![Modifier::Width(kit.px(at.2)), Modifier::Height(kit.px(said.size * 1.3))]);
    Node::stack((Bias::START, Bias::CENTER), vec![line])
}

/// A card's face with its foil at rest, and how many copies the rules allow in its corner; its name on a face of its own
/// while it has no picture.
fn face(kit: &Kit, model: &Model, faces: &Faces, card: &Card, at: At) -> Node {
    let mut on = Vec::new();
    match faces.best(card.id.0) {
        Some(image) => {
            let (shine, frame) = (model.shine, ArtFrame::of(&card.frame_type));
            let read = || Mask::read(&image, &card.frame_type);
            let lights = faces.lights();
            let name = shine.stamps().then(|| lights.mask(card.id.0, image.width(), read)).flatten();
            on.push(painted(Painter::unknown(Rc::new(move |canvas: &Canvas, bounds: Rect| {
                let size = (bounds.width, bounds.height);
                let (x, y, w, h) = decode::fitted((image.width(), image.height()), size);
                fitted(
                    canvas,
                    &image,
                    image.bounds().into(),
                    Rect { x: bounds.x + x, y: bounds.y + y, width: w, height: h },
                );
                // The foil at rest: the light straight on, as a card lies on a table.
                canvas.save();
                canvas.translate((bounds.x as f32, bounds.y as f32));
                let size = (size.0 as f32, size.1 as f32);
                foil::stamp(canvas, size, Some((0.0, 0.0)), frame.as_ref(), (shine, name.as_deref()));
                canvas.restore();
            }))));
        }
        None => on.push(nameless(kit, &card.name, at.2)),
    }
    let limit = model.rules.status_of(card);
    if limit != BanStatus::Unlimited {
        let least = kit.px(16.0);
        let count =
            kit.nu_text(&limit.max_copies().to_string(), Role::Label, kit.colors.paper, Some(1), TextAlign::Left);
        on.push(Node::stack((Bias::CENTER, Bias::CENTER), vec![count]).outside(vec![
            Modifier::Padding(kit.px(4.0), kit.px(4.0), 0, 0),
            Modifier::Draw(ground(kit.colors.ink)),
            Modifier::WidthIn(least, INFINITY),
            Modifier::HeightIn(least, INFINITY),
            Modifier::Padding(kit.px(3.0), 0, kit.px(3.0), 0),
        ]));
    }
    Node::stack((Bias::START, Bias::START), on).with(Modifier::Clip)
}

/// A card with no picture (`TokenFace`): its name in the middle of a face of paper with an ink edge, in Label on a face
/// under 72 dp wide.
fn nameless(kit: &Kit, name: &str, width: f32) -> Node {
    let (paper, ink, edge) = (kit.colors.paper, kit.colors.ink, kit.px(1.0) as f32);
    let ground = Painter::unknown(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let r = faces::skia_rect(bounds);
        let mut paint = Paint::default();
        paint.set_anti_alias(true).set_color(ink);
        canvas.draw_rect(r, &paint);
        paint.set_color(paper);
        canvas.draw_rect(r.with_inset((edge, edge)), &paint);
    }));
    let (role, lines) = if width - 8.0 < 72.0 { (Role::Label, 4) } else { (Role::Text, 3) };
    let words = kit.nu_text(name, role, ink, Some(lines), TextAlign::Center);
    let pad = kit.px(4.0);
    Node::stack((Bias::CENTER, Bias::CENTER), vec![words]).outside(vec![
        Modifier::FillMaxSize,
        Modifier::Draw(ground),
        Modifier::Padding(pad, pad, pad, pad),
    ])
}

/// The window of a card's art, squared about its middle: a pendulum's is wider than it is tall.
fn art(image: Image, frame: ArtFrame) -> Painter {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let (left, right) = ((frame.left + frame.bevel) * w, (frame.right - frame.bevel) * w);
    let (top, bottom) = ((frame.top + frame.bevel * w / h) * h, (frame.bottom - frame.bevel * w / h) * h);
    let side = (right - left).min(bottom - top);
    // `toInt()` of each.
    let whole = |v: f32| (v as i32) as f32;
    let from = skia_safe::Rect::from_xywh(whole((left + right - side) / 2.0), whole(top), whole(side), whole(side));
    Painter::unknown(Rc::new(move |canvas: &Canvas, bounds: Rect| fitted(canvas, &image, from, bounds)))
}

/// The part `from` of `image` in `into`, as smoothly as Compose draws it (`FilterQuality.High`).
fn fitted(canvas: &Canvas, image: &Image, from: skia_safe::Rect, into: Rect) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        image,
        Some((&from, SrcRectConstraint::Strict)),
        faces::skia_rect(into),
        SamplingOptions::from(CubicResampler::mitchell()),
        &paint,
    );
}
