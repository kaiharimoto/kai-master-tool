//! The deck's groups in numbers (`GroupSlides.kt`): four slides, a line a group, that turn by themselves while the person
//! has them do so, nobody's pointer rests on them and somebody is there. They stand where Groups' own menu stood.

use neue_core::deck::group_stats::{self, GroupReport};
use neue_core::layout::pane_budget;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::groups::DEFAULT_HAND;
use crate::inspector::percent;
use crate::library;
use crate::markers::{self, PALETTES};
use crate::shell::{After, App, Dialog, Menu, Row, Stands};

/// How long a slide stands before the next, in milliseconds (`TURN_MS`).
pub const TURN_MS: i64 = 6_000;

const BEFORE: &str = "slides:previous";
const AFTER: &str = "slides:next";
const AUTO: &str = "slides:auto";

/// What each slide says over its lines, and under them.
const SLIDES: [(&str, &str); 4] = [
    ("Share of the main deck", "Ungrouped is what no group claims."),
    (
        "Going first and second",
        "The chance of at least one: five cards going first, six going second (the fainter bar).",
    ),
    ("Expected in a hand", "How many of each a five-card hand holds, on average."),
    (
        "Two or more",
        "The chance of two or more in five cards: a flood of bricks or garnets, a second answer for hand traps.",
    ),
];

/// Groups' own menu in the side column (`groupsMore`): Share of the deck, and the palettes, the one in use in medium.
pub(crate) fn menu(app: &App, at: (f32, f32)) -> Menu {
    let now = markers::palette(&app.builder.prefs.group_palette);
    let share = Row::new("share", "Share of the deck", move |app: &mut App| app.open_dialog(Slides::at(at)))
        .hint("Each group's count and share");
    let mut rows = vec![share, Row::head(format!("Palette: {}", now.name)).apart(true)];
    rows.extend(PALETTES.iter().map(|palette| {
        let choose = |app: &mut App| app.builder.prefs.group_palette = palette.id.to_string();
        Row::new(palette.id, palette.name, choose).chosen(palette.id == now.id)
    }));
    Menu::new("groups", at, rows)
}

/// The slides, open.
struct Slides {
    at: (i32, i32),
    slide: usize,
    /// When the slide on show is to turn; none until the time is known, or while it is not to.
    turns: Option<i64>,
}

impl Slides {
    fn at(at: (f32, f32)) -> Self {
        Slides { at: (at.0 as i32, at.1 as i32), slide: 0, turns: None }
    }

    /// `by` slides on, round the ends; the one that comes stands its whole time.
    fn turn(&mut self, by: usize) {
        self.slide = (self.slide + by) % SLIDES.len();
        self.turns = None;
    }
}

/// Each line of a slide: what it is, and its figure.
fn lines(report: &GroupReport, slide: usize) -> Vec<(String, String)> {
    let share = |cards: i32| {
        let of = f64::from(cards) / f64::from(report.main_size.max(1));
        format!("{cards} \u{b7} {}", percent(of))
    };
    let mut lines: Vec<(String, String)> = report
        .groups
        .iter()
        .map(|g| {
            let figure = match slide {
                0 => share(g.main),
                1 => format!("{} \u{b7} {}", percent(g.opening), percent(g.opening_second)),
                2 => library::fixed(g.expected, 2),
                _ => percent(g.flood),
            };
            (g.name.clone(), figure)
        })
        .collect();
    if slide == 0 {
        lines.push(("Ungrouped".into(), share(report.ungrouped_main)));
    }
    lines
}

impl Dialog for Slides {
    fn title(&self, _: &App) -> String {
        "Share of the deck".into()
    }

    fn width(&self) -> f32 {
        pane_budget::COLUMN as f32
    }

    fn stands(&self) -> Stands {
        Stands::At(self.at.0, self.at.1)
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let state = &app.builder;
        let report = group_stats::of(&state.deck, &state.groups.groups, |id| state.cards.by_id(id), DEFAULT_HAND);
        if report.groups.is_empty() {
            return None;
        }
        let gap = kit.px((tokens().grid.unit * 2) as f32);
        let words =
            |said: &str, most: usize| kit.nu_text(said, Role::Text, kit.colors.ink, Some(most), TextAlign::Left);
        let (title, note) = SLIDES[self.slide];
        let auto = app.settings().slides_autoplay;
        let head = vec![
            kit.nu_text(title, Role::Label, kit.colors.ink, Some(2), TextAlign::Left).weighted(1.0, true),
            kit.label(&format!("{} / {}", self.slide + 1, SLIDES.len()), true),
            kit.glyph("\u{2039}", false, false).pressing(Press::labelled(BEFORE, "Previous")),
            kit.glyph("\u{203a}", false, false).pressing(Press::labelled(AFTER, "Next")),
            kit.toggle(auto, "Auto", true).pressing(Press::new(AUTO).caption(if auto {
                "Turn off"
            } else {
                "Turn on"
            })),
        ];
        let mut rows = vec![Node::row(gap, Bias::CENTER, head).with(Modifier::FillMaxWidth)];
        rows.extend(lines(&report, self.slide).into_iter().map(|(name, figure)| {
            // A long name wraps; its figure keeps its line.
            Node::row(gap, Bias::CENTER, vec![words(&name, 3).weighted(1.0, true), words(&figure, 1)])
                .outside(vec![Modifier::FillMaxWidth, Modifier::HeightIn(kit.px(tokens().grid.line as f32), INFINITY)])
        }));
        let above = kit.px(tokens().grid.unit as f32);
        rows.push(kit.words(note, false, true).outside(vec![Modifier::Padding(0, above, 0, 0)]));
        Some(Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            BEFORE => self.turn(SLIDES.len() - 1),
            AFTER => self.turn(1),
            AUTO => {
                app.update_settings(|s| s.slides_autoplay = !s.slides_autoplay);
                self.turns = None;
            }
            _ => {}
        }
        After::Stays
    }

    fn ambient(&self, _: &App) -> Option<i64> {
        self.turns
    }

    fn lives(&mut self, app: &mut App, rested: bool, time: i64) -> bool {
        if rested || !app.settings().slides_autoplay {
            self.turns = None;
            return false;
        }
        let due = *self.turns.get_or_insert(time + TURN_MS);
        // Nobody there: it holds the one shown, and turns once somebody is back.
        if time < due || !app.ambient.awake(time) {
            return false;
        }
        self.turn(1);
        self.turns = Some(time + TURN_MS);
        true
    }
}
