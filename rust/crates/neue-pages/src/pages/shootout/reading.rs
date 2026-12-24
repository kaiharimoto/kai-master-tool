//! Ai's reading of the deck as it is kept, every line of it the person's to change, and the results written into the deck's
//! guide (`ShootoutReadingView.kt`). Where the ratings start, and only that: no line here moves an answer.

use neue_core::kotlin::{equals_ignore_case, is_blank};
use neue_core::shootout::bench::shootout_write_up::WriteUpEntry;
use neue_core::shootout::store::shootout_priors::{MOST_STEPS, step_words};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::setup::READ;
use super::{PLAIN, PRIMARY, Sheet};
use crate::shell::{After, App, Dialog, Stands};
use crate::shootout::{Shootouts, Stand, read_problem};

/// A role's lean less, more, or on and off; a pair on and off: each by its place.
const LESS: &str = "shootout:lean:less:";
const MORE: &str = "shootout:lean:more:";
const LEAN: &str = "shootout:lean:turn:";
const PAIR: &str = "shootout:pair:turn:";
const READ_IT: &str = "shootout:read";
const PUT_AWAY: &str = "shootout:read:away";

pub(super) fn chose(app: &mut App, name: &str) -> bool {
    app.with(|s: &mut Shootouts, app| {
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
        let role = |s: &Shootouts, at: usize| s.stand.as_ref()?.roles.get(at).cloned();
        if let Some((at, by)) = at(LESS).map(|at| (at, -1)).or(at(MORE).map(|at| (at, 1))) {
            let Some(role) = role(s, at) else { return true };
            let step = lean(s, &role).map_or(0, |(step, _)| step);
            s.set_step(app, &role, step + by);
        } else if let Some(at) = at(LEAN) {
            if let Some(role) = role(s, at) {
                s.toggle_lean(app, &role);
            }
        } else if let Some(at) = at(PAIR) {
            let pair = s.priors.as_ref().and_then(|p| p.pairs.get(at)).map(|pair| (pair.a, pair.b));
            if let Some(pair) = pair {
                s.toggle_pair(app, pair);
            }
        } else if name == READ_IT {
            s.ask_to_read(app);
        } else if name == PUT_AWAY {
            s.clear_reading(app);
        } else {
            return false;
        }
        true
    })
}

/// A role's lean and whether it is on, as the reading has it.
fn lean(s: &Shootouts, role: &str) -> Option<(i32, bool)> {
    let leans = &s.priors.as_ref()?.leans;
    leans.iter().find(|l| equals_ignore_case(&l.role, role)).map(|l| (l.step, l.on))
}

impl Sheet<'_> {
    /// `AiReadingBlock`: none where Ai is off and never read the deck.
    pub fn reading_block(&self, stand: &Stand) -> Option<Node> {
        let (kit, s) = (self.kit, self.s);
        if !self.ai && s.priors.is_none() {
            return None;
        }
        let why = read_problem(self.app);
        let read = |words: &str| {
            if s.is_reading() {
                return kit.working(&format!("{} is reading the deck", self.name), None);
            }
            self.act_unless(words, PLAIN, READ_IT, why.is_some(), why.as_deref())
        };
        let mut page = vec![kit.label(&format!("{}'s reading of the deck", self.name), false)];
        let Some(p) = s.priors.as_ref().filter(|p| !p.is_empty()) else {
            let what = if stand.ungrouped() { "cards' roles" } else { "groups" };
            page.push(self.words(&format!(
                "Before the first hand, {} can read the cards and say which of the deck's {what} likely help a hand, and \
                 which cards likely work together. It only sets where the ratings start: your answers move them from \
                 there.",
                self.name
            )));
            page.push(read(&format!("Ask {} to read the deck", self.name)));
            return Some(self.held(READ, 8.0, page));
        };
        if !is_blank(&p.summary) {
            page.push(self.words(&p.summary));
        }
        if stand.ai_roles {
            let mut counts: Vec<(&str, usize)> = Vec::new();
            for pick in &p.roles {
                match counts.iter_mut().find(|(role, _)| *role == pick.role) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((&pick.role, 1)),
                }
            }
            let counts: Vec<String> = counts.iter().map(|(role, n)| format!("{role} {n}")).collect();
            let name = self.name;
            page.push(
                self.words(&format!("The deck has no groups, so {name} sorted its cards: {}.", counts.join(", "))),
            );
        }
        let down = self.px(6.0);
        let line = |row: Vec<Node>| {
            self.flow_middle((10.0, 4.0), row)
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
        };
        let mut lines: Vec<Node> =
            stand.roles.iter().enumerate().map(|(i, role)| line(self.lean_row(i, role))).collect();
        lines.extend(p.pairs.iter().enumerate().map(|(i, pair)| {
            let both = format!("{} + {}", self.card(pair.a), self.card(pair.b));
            let mut row = vec![self.lines(&both, !pair.on, 2)];
            if !is_blank(&pair.why) {
                row.push(self.quiet(&pair.why));
            }
            row.push(self.act(if pair.on { "Turn off" } else { "Turn on" }, PLAIN, format!("{PAIR}{i}")));
            line(row)
        }));
        page.push(self.column(0.0, lines));
        let does = vec![read("Read it again"), self.act("Put it away", PLAIN, PUT_AWAY)];
        page.push(self.flush(self.row(8.0, does)));
        page.push(self.quiet(
            "Where the ratings start, and only that: your answers move every number from there, and a lean that is wrong \
             is answered away. A pair is fitted first; it still has to earn its place.",
        ));
        Some(self.held(READ, 8.0, page))
    }

    /// `LeanRow`: a role's lean stepped down and up in words, why, and on or off.
    fn lean_row(&self, at: usize, role: &str) -> Vec<Node> {
        let kit = self.kit;
        let kept = self.s.priors.as_ref().and_then(|p| p.leans.iter().find(|l| equals_ignore_case(&l.role, role)));
        let (step, on) = kept.map_or((0, true), |l| (l.step, l.on));
        let glyph = |sign: &str, label: &str, prefix: &str, off: bool, why: &str| {
            kit.glyph(sign, off, false).pressing(Press::labelled(format!("{prefix}{at}"), label).unless(off, Some(why)))
        };
        let words = if on { step_words(step) } else { "off" };
        let colour = if on { kit.colors.ink } else { kit.colors.quiet };
        let said = kit.nu_text(words, Role::Text, colour, Some(1), TextAlign::Left);
        let said = Node::stack((Bias::CENTER, Bias::CENTER), vec![said]).with(Modifier::Width(self.px(96.0)));
        let steps = vec![
            glyph("−", "Lean less", LESS, step <= -MOST_STEPS, "The least it can lean"),
            said,
            glyph("+", "Lean more", MORE, step >= MOST_STEPS, "The most it can lean"),
        ];
        let mut row = vec![
            Node::stack((Bias::START, Bias::START), vec![self.lines(role, !on, 1)])
                .with(Modifier::Width(self.px(160.0))),
            self.row(4.0, steps),
        ];
        if let Some(why) = kept.map(|l| &l.why).filter(|why| !is_blank(why)) {
            row.push(self.quiet(why).outside(vec![Modifier::WidthIn(0, self.px(320.0))]));
        }
        if kept.is_some() {
            row.push(self.act(if on { "Turn off" } else { "Turn on" }, PLAIN, format!("{LEAN}{at}")));
        }
        row
    }
}

/// A line of the write-up, by its place.
const LINE: &str = "writeup:line:";
const CANCEL: &str = "writeup:cancel";
const WRITE: &str = "writeup:write";

/// `WriteUpDialog`: every line the results would write into the guide, each kept or left, and what it rests on.
pub(super) struct WriteUp {
    deck: String,
    lines: Vec<(WriteUpEntry, bool)>,
}

impl WriteUp {
    /// What the results would write, offered; nothing where they call nothing, and a note says so.
    pub fn offer(s: &Shootouts, app: &mut App) {
        if let Some(lines) = s.write_up(app) {
            let lines = lines.into_iter().map(|line| (line, true)).collect();
            app.open_dialog(WriteUp { deck: s.deck_name.clone(), lines });
        }
    }

    fn chosen(&self) -> usize {
        self.lines.iter().filter(|(_, on)| *on).count()
    }
}

impl Dialog for WriteUp {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, _: &App) -> String {
        format!("Into the guide of {}", self.deck)
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "What the hands have called, each line written from the results with its proof kept beside the guide. A \
                     change to the deck marks them stale; writing again replaces these lines.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        READ
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let grid = tokens().grid;
        let line = |(i, (line, on)): (usize, &(WriteUpEntry, bool))| {
            let turn = if *on { "Turn off" } else { "Turn on" };
            let press = Press { label: Some("Write".into()), ..Press::new(format!("{LINE}{i}")).caption(turn) };
            let said = vec![
                kit.words(&line.text, false, false),
                kit.words(&format!("Proof: Shootout · {}", line.proof.excerpt), false, true),
            ];
            let row = vec![
                kit.toggle(*on, "Write", true).pressing(press),
                Node::column(0, Bias::START, said).weighted(1.0, true),
            ];
            Node::row(kit.px((grid.unit * 2) as f32), Bias::START, row)
                .outside(vec![Modifier::FillMaxWidth, kit.flush_start()])
        };
        let lines = self.lines.iter().enumerate().map(line);
        Some(Node::column(kit.px(grid.line as f32), Bias::START, lines.collect()))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let n = self.chosen();
        let words = format!("Write {n} line{}", if n == 1 { "" } else { "s" });
        let style = ActionStyle { disabled: n == 0, ..PRIMARY };
        vec![
            kit.action("Cancel", PLAIN).pressing(Press::new(CANCEL)),
            kit.action(&words, style).pressing(Press::new(WRITE).unless(n == 0, Some("Turn on a line to write"))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let Some(at) = name.strip_prefix(LINE).and_then(|at| at.parse::<usize>().ok()) {
            if let Some((_, on)) = self.lines.get_mut(at) {
                *on = !*on;
            }
            return After::Stays;
        }
        if name == WRITE {
            let chosen: Vec<WriteUpEntry> =
                self.lines.iter().filter(|(_, on)| *on).map(|(line, _)| line.clone()).collect();
            app.with(|s: &mut Shootouts, app| s.keep_write_up(app, &chosen));
        }
        if name == WRITE || name == CANCEL { After::Closes } else { After::Stays }
    }
}
