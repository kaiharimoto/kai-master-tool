//! What a name in a guide opens (`CardViewer` as the reader opens it, `GuideReferenceOverlay`): the card large with its text,
//! or what the guide says of an archetype, and under either the passages of the guide that name it. What else can be done
//! with a card is the builder's own viewer's.

use neue_core::kotlin;
use neue_core::model::card::{Card, CardCategory};
use neue_kit::grounds::Ground;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::passages::{Passage, Topic};
use super::shelf::Books;
use crate::faces::{self, Shown, Slot};
use crate::shell::{After, App, Dialog, Stands};

const CLOSE: &str = "opened:close";
const PASSAGE: &str = "opened:passage:";
const SCROLL: &str = "scroll:dialog:opened";
/// A card's width for its height (`CARD_RATIO`).
const RATIO: f32 = 59.0 / 86.0;

/// A card or an archetype, opened from the guide.
pub struct Opened {
    topic: Topic,
    passages: Vec<Passage>,
}

impl Opened {
    /// `topic`, and where the guide names it.
    pub fn new(topic: Topic, passages: Vec<Passage>) -> Self {
        Opened { topic, passages }
    }

    /// `Passages`: each place that names it, under its chapter's name.
    fn places(&self, kit: &Kit) -> Option<Node> {
        if self.passages.is_empty() {
            return None;
        }
        let mut column = vec![kit.label("In this guide", true)];
        let mut before = "";
        for (i, passage) in self.passages.iter().enumerate() {
            if before != passage.group {
                let head = kit.words(&passage.heading, true, false);
                column.push(head.with(Modifier::Padding(0, kit.px(16.0), 0, 0)));
            }
            before = &passage.group;
            let words = kit.nu_text(&passage.excerpt, Role::Text, kit.colors.ink, Some(3), TextAlign::Left);
            let row = vec![words.weighted(1.0, true), kit.words("\u{2192}", false, false)];
            let row =
                Node::row(kit.px(16.0), Bias::CENTER, row).with(Modifier::Padding(0, kit.px(8.0), 0, kit.px(8.0)));
            let press = Press::new(format!("{PASSAGE}{i}")).caption("Go to passage");
            column.push(row.outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Press(press),
                Modifier::HeightIn(kit.line(), neue_kit::layout::INFINITY),
            ]));
        }
        Some(Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth))
    }

    fn head(kit: &Kit, app: &App, card: &Card) -> Node {
        let standing = app.builder.rules().standing(card, &app.builder.today);
        let heading = heading(kit, card, Some((standing.words, standing.blocked)));
        let close = kit.glyph("\u{d7}", false, false).pressing(Press::labelled(CLOSE, "Close"));
        let heading = heading.with(Modifier::Padding(0, 0, kit.px(12.0), 0)).weighted(1.0, true);
        Node::row(0, Bias::START, vec![heading, close]).with(Modifier::FillMaxWidth)
    }

    fn card(&self, kit: &Kit, app: &App, card: &Card, (width, height): (i32, i32)) -> Node {
        let text = kit.words(&self.topic.description, false, false);
        let (wide, tall) = (width as f32 / kit.density, height as f32 / kit.density);
        let shown = Shown { corner: app.builder.corner(&app.builder.marks(), card, None), ..Shown::default() };
        let art =
            |high: f32| faces::face(kit, &app.faces, Slot::Reader, card, kit.px(high * RATIO), kit.px(high), shown);
        let scrolled = |column: Vec<Node>, gap: f32| {
            Node::column(kit.px(gap), Bias::START, column)
                .with(Modifier::FillMaxWidth)
                .outside(vec![Modifier::FillMaxWidth, Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(SCROLL))])
        };
        let paper = |inside: Node, pad: f32| {
            let pad = kit.px(pad);
            inside.outside(vec![
                Modifier::Press(Press::hold()),
                Modifier::Ground(Ground::Paper(kit.colors.paper)),
                Modifier::Padding(pad, pad, pad, pad),
            ])
        };
        if tall > wide {
            let high = ((wide - 64.0) / RATIO).min(tall * 0.5);
            let middle = Node::stack((Bias::CENTER, Bias::START), vec![art(high)]).with(Modifier::FillMaxWidth);
            let mut column = vec![Self::head(kit, app, card), middle, text];
            column.extend(self.places(kit));
            let most = Modifier::HeightIn(0, kit.px(tall - 56.0));
            let sheet = scrolled(column, 16.0).outside(vec![most]).named(SCROLL);
            let around = kit.px(12.0);
            return paper(sheet, 16.0).outside(vec![Modifier::Padding(around, around, around, around)]);
        }
        let details = (wide * 0.4).min(480.0);
        let high = (tall * 0.88 - 64.0).min((wide * 0.94 - details - 96.0) / RATIO);
        let mut column = vec![Self::head(kit, app, card), text];
        column.extend(self.places(kit));
        let side = scrolled(column, 20.0)
            .outside(vec![Modifier::Width(kit.px(details)), Modifier::Height(kit.px(high))])
            .named(SCROLL);
        paper(Node::row(kit.px(32.0), Bias::START, vec![art(high), side]), 32.0)
    }
}

/// `CardHeading`: the card's name, its kind, where it stands under the rules when `standing` is said, and its figures.
pub fn heading(kit: &Kit, card: &Card, standing: Option<(String, bool)>) -> Node {
    let small = |words: &str, quiet: bool| {
        let ink = if quiet { kit.colors.quiet } else { kit.colors.ink };
        kit.nu_text(words, Role::Label, ink, Some(2), TextAlign::Left)
    };
    let mut column = vec![
        kit.nu_text(&card.name, Role::Title, kit.colors.ink, Some(3), TextAlign::Left),
        small(&card.type_name, true),
    ];
    column.extend(standing.map(|(words, blocked)| small(&words, !blocked)));
    if card.category() == CardCategory::Monster {
        let or = |v: Option<i32>| v.map_or_else(|| "?".to_string(), |v| v.to_string());
        let mut figures = Vec::new();
        let level = if card.frame_type.contains("xyz") { "Rank" } else { "Level" };
        figures.extend(card.level.map(|v| kit.figure(level, &v.to_string())));
        figures.extend(card.link_value.map(|v| kit.figure("Link", &v.to_string())));
        figures.push(kit.figure("ATK", &or(card.atk)));
        if card.link_value.is_none() {
            figures.push(kit.figure("DEF", &or(card.def)));
        }
        figures.extend(card.pendulum_scale.map(|v| kit.figure("Scale", &v.to_string())));
        column.push(Node::row(kit.px(28.0), Bias::START, figures).with(Modifier::Padding(0, kit.px(4.0), 0, 0)));
    }
    Node::column(kit.px(tokens().grid.unit as f32 * 2.0), Bias::START, column)
}

impl Dialog for Opened {
    fn title(&self, _: &App) -> String {
        self.topic.name.clone()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(self.topic.description.clone()).filter(|d| !kotlin::is_blank(d) && self.topic.card.is_none())
    }

    fn stands(&self) -> Stands {
        if self.topic.card.is_some() { Stands::Own } else { Stands::Middle }
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        self.places(kit)
    }

    fn whole(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Node {
        match &self.topic.card {
            Some(card) => self.card(kit, app, card, window),
            None => Node::space(),
        }
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let passage = name.strip_prefix(PASSAGE).and_then(|i| self.passages.get(i.parse::<usize>().ok()?));
        if let Some(passage) = passage {
            let to = (passage.destination.clone(), passage.group.clone(), self.topic.id);
            app.with(|books: &mut Books, _| books.passage = Some(to));
        }
        self.put_away(app);
        After::Closes
    }

    fn put_away(&mut self, app: &mut App) {
        app.scrolls.remove(SCROLL);
    }
}
