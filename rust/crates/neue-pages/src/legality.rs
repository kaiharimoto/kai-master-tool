//! The Legality drawer (`Drawers.kt`): what fails the deck and what is worth a look, each with the way to the card. What it
//! is checked against is chosen there too (`LegalityRules.kt`), which comes with the builder's own slice (R7.2): here it is
//! today's list of the format the deck is built for.

use neue_core::deck::deck_validator::{DeckIssue, IssueSeverity};
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{BuilderState, Selection, section_word};
use crate::shell::{After, App, Dialog, Stands};

/// What Show is called: `show:<section>:<card>`.
const SHOW: &str = "show:";

/// The drawer.
pub(crate) struct Legality;

/// Its title, which is how it is known to be open.
pub(crate) const TITLE: &str = "Legality";

impl Dialog for Legality {
    fn title(&self, _: &App) -> String {
        TITLE.to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("What the deck is checked against, and what fails it.".to_string())
    }

    fn stands(&self) -> Stands {
        Stands::Right
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let state = &app.builder;
        let issues = state.issues();
        if issues.is_empty() {
            let line = format!("In {}.", state.rules().words());
            return Some(empty(kit, "Legal.", &line));
        }
        let kinds = [(IssueSeverity::Error, "Not legal"), (IssueSeverity::Warning, "Worth a look")];
        let parts = kinds.into_iter().flat_map(|(severity, heading)| {
            let rows: Vec<&DeckIssue> = issues.iter().filter(|issue| issue.severity == severity).collect();
            if rows.is_empty() { Vec::new() } else { listed(kit, state, &rows, heading) }
        });
        Some(Node::column(0, Bias::START, parts.collect()))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        let Some((section, id)) = name.strip_prefix(SHOW).and_then(|rest| rest.split_once(':')) else {
            return After::Stays;
        };
        let section = SECTIONS.into_iter().find(|s| section_word(*s) == section);
        if let (Some(section), Ok(id)) = (section, id.parse::<i32>()) {
            let at = app.builder.deck.section(section).iter().position(|card| card.0 == id);
            if let Some(at) = at.filter(|_| app.builder.cards.by_id(CardId(id)).is_some()) {
                app.builder.selection = Some(Selection::InDeck(CardId(id), section, at));
            }
        }
        After::Closes
    }
}

const SECTIONS: [DeckSection; 3] = [DeckSection::Main, DeckSection::Extra, DeckSection::Side];

/// Nothing to list (`EmptyState`): the verdict, and a line under it.
fn empty(kit: &Kit, title: &str, line: &str) -> Node {
    let grid = tokens().grid;
    let title = kit
        .nu_text(title, Role::Title, kit.colors.ink, Some(3), TextAlign::Left)
        .outside(vec![Modifier::WidthIn(0, kit.px(672.0))]);
    let line = kit.words(line, false, false).outside(vec![Modifier::WidthIn(0, kit.px(448.0))]);
    let (across, down) = (kit.px(grid.margin as f32), kit.px((grid.line * 2) as f32));
    Node::column(kit.px((grid.unit * 2) as f32), Bias::START, vec![title, line])
        .with(Modifier::Padding(across, down, across, down))
}

/// One severity's issues under its name and their count: a failure said in ink, a note in quiet (`IssueRows`).
fn listed(kit: &Kit, state: &BuilderState, issues: &[&DeckIssue], heading: &str) -> Vec<Node> {
    let grid = tokens().grid;
    let (across, down) = (kit.px(grid.margin as f32), kit.px((grid.unit * 2) as f32));
    let line = |row: Node| row.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)]);
    let count = kit.label(&issues.len().to_string(), true);
    let mut out = vec![line(Node::row(0, Bias::CENTER, vec![kit.label(heading, false).weighted(1.0, true), count]))];
    for issue in issues {
        let failed = issue.severity == IssueSeverity::Error;
        let said = kit
            .label(if failed { "Failed" } else { "Note" }, !failed)
            .outside(vec![Modifier::Width(kit.px((grid.module / 2) as f32)), Modifier::Padding(0, kit.px(2.0), 0, 0)]);
        let words = kit.nu_text(&issue.message, Role::Text, kit.colors.ink, Some(3), TextAlign::Left);
        let mut row = vec![said, words.weighted(1.0, true)];
        if let Some((section, id)) = held(state, issue) {
            let show = kit.action("Show", ActionStyle { goes: true, ..ActionStyle::default() });
            let press = Press::new(format!("{SHOW}{}:{}", section_word(section), id.0));
            row.push(show.outside(vec![Modifier::Press(press)]));
        }
        out.push(line(Node::row(kit.px(grid.gutter as f32), Bias::START, row)));
    }
    out
}

/// Where the deck holds the card an issue is of: the section it names, else the first that has it (`showInDeck`).
fn held(state: &BuilderState, issue: &DeckIssue) -> Option<(DeckSection, CardId)> {
    let id = issue.card?;
    let found = || SECTIONS.into_iter().find(|s| state.deck.section(*s).contains(&id));
    issue.section.or_else(found).map(|section| (section, id))
}

/// The standing's words in the bar, and what a pointer hears of them (`Standing`, compact).
pub(crate) fn standing(kit: &Kit, state: &BuilderState, keys: Option<&str>) -> Node {
    let rules = state.rules();
    let words = rules.words();
    let (issues, notes) = state.failing();
    let tip = match (issues, notes) {
        (0, 0) => format!("Legal in {words}. Click to choose what it is checked against"),
        (0, 1) => format!("Legal in {words}, with a note. Click to read"),
        (0, notes) => format!("Legal in {words}, with {notes} notes. Click to read"),
        (1, _) => format!("An issue stop this deck being played in {words}. Click to read them"),
        (issues, _) => format!("{issues} issues stop this deck being played in {words}. Click to read them"),
    };
    let mark = kit.label(&state.standing(), issues == 0);
    let press = Press::new(STANDING).caption("Legality").tip(&tip, keys);
    Node::row(kit.px(tokens().grid.unit as f32), Bias::CENTER, vec![mark]).pressing(press)
}

/// What the standing in the bar is called.
pub(crate) const STANDING: &str = "action:legality";
