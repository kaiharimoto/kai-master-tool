//! A card opened large (`CardViewer.kt`), by a hold, by Space or by a phone's tap: its picture as tall as the window allows,
//! and beside it everything the side column says, with everything that can be done to it. On a window taller than it is wide
//! its words come first and its picture has the height they leave (`TextFirstCard.kt`). A press outside it, Esc or × closes it.

use std::borrow::Cow;

use crate::effects::asks;
use neue_core::duel::effects::fx_asks::VIEWER;
use neue_core::layout::text_first;
use neue_core::model::card::Card;
use neue_core::model::unknown_card;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{CARD_RATIO, SCROLL_REACH, Selection};
use crate::card_menu;
use crate::faces::{self, Shown, Slot};
use crate::inspector::{self, chose as read};
use crate::own_art::Artwork;
use crate::shell::{App, Drawn, Row, choosing, menu};
use crate::showcase;

/// What everything pressed on it begins with.
const OWN: &str = "viewer:";
/// The window round it, which closes it.
const OUTSIDE: &str = "viewer:outside";
/// Its ×.
pub const CLOSE: &str = "viewer:close";
const FULL: &str = "viewer:full";
/// What is done to the card, by the key of its row.
const DO: &str = "viewer:do:";
/// The box its words scroll in.
pub(crate) const SCROLL: &str = "scroll:viewer";

/// `TEXT_FIRST_ART_MIN`: the least the picture shrinks to while the words are fitted, still known on sight.
const ART_LEAST: f32 = 140.0;

/// The card opened large, while one is.
fn viewed(app: &App) -> Option<Cow<'_, Card>> {
    app.builder.card_of(app.desk.viewing?)
}

/// What can be done to it (`entriesFor`): from where it was opened, found again by its card if the deck changed under it.
fn entries(app: &App, card: &Card) -> Vec<Row> {
    let Some(Selection::InDeck(_, section, at)) = app.builder.selection else {
        return card_menu::of_the_pool(app, card);
    };
    let ids = app.builder.deck.section(section);
    let printings = card.passcodes();
    let here = Some(at).filter(|at| ids.get(*at).is_some_and(|id| printings.contains(id)));
    match here.or_else(|| ids.iter().position(|id| printings.contains(id))) {
        Some(at) => card_menu::of_the_deck(app, card, section, at),
        None => card_menu::of_the_pool(app, card),
    }
}

/// The rows of what can be done, as a menu that stands where it is (`Menu`).
fn does(kit: &Kit, rows: &[Row]) -> Node {
    let gaps: Vec<bool> = rows.iter().enumerate().map(|(i, row)| i > 0 && row.entry.separator_before).collect();
    let lines = rows.iter().enumerate().map(|(i, row)| {
        if row.does.is_none() {
            let (pad, top) = (kit.px(8.0), if i > 0 { kit.px(8.0) } else { 0 });
            return kit.label(&row.entry.label, true).with(Modifier::Padding(pad, top, pad, 0));
        }
        let press = Press::new(format!("{DO}{}", row.key)).unless(row.entry.disabled, row.reason.as_deref());
        menu::entry(kit, &row.entry).outside(vec![Modifier::Press(press)])
    });
    kit.menu_of(lines.collect(), &gaps, vec![Modifier::FillMaxWidth])
}

/// The card opened large over a window `width` × `height` pixels, while one is.
pub(crate) fn draw(kit: &Kit, app: &App, (width, height): (i32, i32)) -> Option<Node> {
    let card = &*viewed(app)?;
    let over = if unknown_card::holds(card) {
        number(kit, app, card, width)
    } else if height > width {
        tall(kit, app, card, (width, height))
    } else {
        wide(kit, app, card, (width, height))
    };
    let round = vec![
        Modifier::Ground(Ground::Veil(kit.colors.veil)),
        Modifier::Press(Press::new(OUTSIDE).caption("")),
        Modifier::FillMaxSize,
    ];
    // A screen reader is kept in it, as the pointer and the keys are.
    let is = Is::a(What::Dialog).called(card.name.clone());
    Some(Node::stack((Bias::CENTER, Bias::CENTER), vec![over]).outside(round).is(is))
}

fn face(kit: &Kit, app: &App, card: &Card, (width, height): (i32, i32)) -> Node {
    let state = &app.builder;
    let shown = Shown { corner: state.corner(&state.marks(), card, None), ..Shown::default() };
    faces::face(kit, &app.faces, Slot::Viewer, card, width, height, shown)
}

/// Its name and what stands at the end of its line, `room` pixels wide: the whole screen, and ×. Where they leave the name a
/// width that breaks it inside a word, or cuts a figure, they have a line of their own over it (B1276).
fn head(kit: &Kit, app: &App, card: &Card, (large, apart): (bool, f32), room: i32) -> Node {
    let full =
        Press::new(FULL).tip("Full screen: the card as large as it goes, turning with the pointer or the tablet", None);
    let named = inspector::heading(kit, &app.builder, card, large);
    let actions = vec![
        kit.action("Full screen", ActionStyle::default()).pressing(full),
        kit.glyph("\u{d7}", false, false).pressing(Press::labelled(CLOSE, "Close")),
    ];
    let taken: i32 = actions.iter().map(|it| measure(it, Constraints::up_to(room, INFINITY)).bounds.width).sum();
    if inspector::heading_least(kit, &app.builder, card, large) > room - taken - kit.px(apart) {
        let actions = Node::row(0, Bias::START, actions);
        return Node::column(0, Bias::END, vec![actions, named.with(Modifier::FillMaxWidth)])
            .with(Modifier::FillMaxWidth);
    }
    let named = named.outside(vec![Modifier::Padding(0, 0, kit.px(apart), 0)]).weighted(1.0, true);
    Node::row(0, Bias::START, std::iter::once(named).chain(actions).collect()).with(Modifier::FillMaxWidth)
}

fn words(card: &Card) -> &str {
    if neue_core::kotlin::is_blank(&card.description) { "No card text." } else { &card.description }
}

/// Its words are ones to choose.
fn chooses(kit: &Kit, app: &App, card: &Card) -> Modifier {
    choosing::chooses(kit, app, format!("{OWN}words:{}", card.id.0))
}

fn art(kit: &Kit, app: &App, card: &Card) -> Node {
    let state = &app.builder;
    let art = state.artworks.get(&card.id.0).copied().unwrap_or_else(|| Artwork::printed(card));
    inspector::artwork(kit, state, card, art)
}

/// `ViewerEffects`: the card's effect as code, or the way to have it written, while Ai is on; half a line of paper over it.
fn effects(kit: &Kit, app: &App, card: &Card) -> Option<Node> {
    let written = app.builder.effect.as_ref()?.of(&app.builder.cards, card)?;
    let paper = Node::space().with(Modifier::Height(kit.px(tokens().grid.unit as f32 * 3.0)));
    let said = vec![paper, kit.section("Effect as code"), written.node(kit, &app.builder.cards, card, VIEWER)];
    Some(Node::column(kit.px(12.0), Bias::START, said))
}

/// A number the card list does not know has nothing to show large: what is known of it, and what to do with it.
fn number(kit: &Kit, app: &App, card: &Card, width: i32) -> Node {
    let (pad, round) = (kit.px(24.0), kit.px(12.0));
    let own = kit.glyph("\u{d7}", false, false).pressing(Press::labelled(CLOSE, "Close"));
    let read = inspector::unknown(kit, &app.builder, OWN, card)
        .outside(vec![Modifier::Padding(0, 0, round, 0)])
        .weighted(1.0, true);
    let said = vec![
        Node::row(0, Bias::START, vec![read, own]).with(Modifier::FillMaxWidth),
        kit.section("Do"),
        does(kit, &entries(app, card)),
    ];
    Node::column(kit.px(16.0), Bias::START, said).outside(vec![
        Modifier::Padding(round, round, round, round),
        Modifier::Width(kit.px(480.0).min(width - 2 * round)),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Named(SCROLL.into()),
        Modifier::VerticalScrolled(kit.px(SCROLL_REACH), app.scrolled(SCROLL)),
        Modifier::Padding(pad, pad, pad, pad),
    ])
}

fn wide(kit: &Kit, app: &App, card: &Card, (width, height): (i32, i32)) -> Node {
    let (wide, high) = (width as f32 / kit.density, height as f32 / kit.density);
    let pad = 32.0;
    let details = (wide * 0.4).min(480.0);
    // As tall as the window allows, unless it is too narrow for that and the words beside it.
    let tall = (high * 0.88 - pad * 2.0).min((wide * 0.94 - details - pad * 3.0) / CARD_RATIO);
    let size = (kit.px(tall * CARD_RATIO), kit.px(tall));
    let inner = kit.px(details) - kit.px(12.0);
    let mut said = vec![
        head(kit, app, card, (true, 16.0), inner),
        kit.words(words(card), false, false).outside(vec![chooses(kit, app, card)]),
        Node::space(),
        art(kit, app, card),
        inspector::tags(kit, OWN, card, inner),
        Node::space(),
        inspector::copies(kit, &app.builder, OWN, card),
    ];
    said.extend(effects(kit, app, card));
    said.extend([Node::space(), kit.section("Do"), does(kit, &entries(app, card))]);
    let said = Node::column(kit.px(20.0), Bias::START, said).outside(vec![
        Modifier::Named(SCROLL.into()),
        Modifier::Width(kit.px(details)),
        Modifier::Height(size.1),
        Modifier::VerticalScrolled(kit.px(SCROLL_REACH), app.scrolled(SCROLL)),
        Modifier::Padding(0, 0, kit.px(12.0), 0),
    ]);
    let pad = kit.px(pad);
    Node::row(pad, Bias::START, vec![face(kit, app, card, size), said]).outside(vec![
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Padding(pad, pad, pad, pad),
    ])
}

fn tall(kit: &Kit, app: &App, card: &Card, (width, height): (i32, i32)) -> Node {
    let (wide, high) = (width as f32 / kit.density, height as f32 / kit.density);
    let (pad, round) = (kit.px(16.0), kit.px(12.0));
    let inner = width - 2 * round - 2 * pad;
    let most = (wide - 16.0 * 4.0).min(high * 0.5 * CARD_RATIO) / CARD_RATIO;
    let head = head(kit, app, card, (false, 12.0), inner);
    let up_to = Constraints::up_to(inner, INFINITY);
    let above = measure(&head, up_to).bounds.height;
    // The kit's two sizes, Text's and then Label's, never one between.
    let roles = [(14, Role::Text), (12, Role::Label)];
    let set = |size: i32| {
        let role = roles.iter().find(|(own, _)| *own == size).map_or(Role::Text, |(_, role)| *role);
        kit.nu_text(words(card), role, kit.colors.ink, None, TextAlign::Left)
    };
    let room = kit.px(high - 24.0 - 16.0 * 2.0);
    let natural = kotlin_round(inner as f32 / CARD_RATIO).min(kit.px(most));
    let fit = text_first::fit(Some(room), above + 2 * pad, kit.px(ART_LEAST), natural, &roles.map(|r| r.0), |size| {
        measure(&set(size), up_to).bounds.height
    });
    let across = kotlin_round(fit.art as f32 * CARD_RATIO).min(inner);
    let picture = Node::place(vec![((inner - across) / 2, 0)], vec![face(kit, app, card, (across, fit.art))])
        .with(Modifier::Width(inner))
        .with(Modifier::Height(fit.art));
    let said = vec![
        head,
        picture,
        set(fit.size).outside(vec![chooses(kit, app, card)]),
        Node::space(),
        kit.section("Do"),
        does(kit, &entries(app, card)),
        Node::space(),
        art(kit, app, card),
        inspector::tags(kit, OWN, card, inner),
        Node::space(),
        inspector::copies(kit, &app.builder, OWN, card),
    ];
    Node::column(pad, Bias::START, said).outside(vec![
        Modifier::Padding(round, round, round, round),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Named(SCROLL.into()),
        Modifier::FillMaxWidth,
        Modifier::VerticalScrolled(kit.px(SCROLL_REACH), app.scrolled(SCROLL)),
        Modifier::Padding(pad, pad, pad, pad),
    ])
}

/// Something of it pressed. Whether it was its.
pub(crate) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let Some(card) = viewed(app).map(Cow::into_owned) else { return false };
    if let Some(key) = name.strip_prefix(DO) {
        let row = entries(app, &card).into_iter().find(|row| row.key == key);
        close(app);
        if let Some(does) = row.and_then(|row| row.does) {
            does(app);
        }
        return true;
    }
    match name {
        CLOSE | OUTSIDE => close(app),
        _ if asks::chose(app, name) => {}
        FULL => {
            close(app);
            showcase::open(app, &card);
        }
        _ => return read(app, drawn, (OWN, name), &card),
    }
    true
}

fn close(app: &mut App) {
    app.desk.viewing = None;
    app.scrolls.remove(SCROLL);
}
