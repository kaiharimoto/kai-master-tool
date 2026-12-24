//! The goldfish (`GoldfishPane.kt`, D.md §5): the open deck's end boards, a run on the one chosen with how far it is and its
//! Stop, and the result: the number, the lines as strips of art, the written effects it trusted and the cards it played as
//! inert. Every number opens its hands, and a hand opens as a replay on the duel's page, unsaved unless it is kept.

use neue_core::duel::effects::fx_library::FxEntry;
use neue_core::duel::effects::goldfish::end_board::{self, EndBoard};
use neue_core::duel::effects::goldfish::goldfish::{DESK_HANDS, GoldfishSetup, MOST_HANDS, PHONE_HANDS};
use neue_core::duel::effects::goldfish::goldfish_browse::{self as browse, HandPick};
use neue_core::duel::effects::goldfish::goldfish_result::{
    GoldfishDoc, GoldfishResult, HandEnd, HandOutcome, LineCount, MOST_TARGETS, NotComputable,
};
use neue_core::duel::effects::goldfish::target_draft::TargetDraft;
use neue_core::duel::effects::goldfish::words;
use neue_core::duel::mapper::compare::deck_coverage::DeckCoverage;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{CARD, REPAIR, Sheet, WRITE, target};
use crate::effects::coverage::{self, card_art, thumb};
use crate::effects::goldfish::{Editing, GoldfishRuns, PAGE, Shown};
use crate::effects::{Effects, goldfish_deck};
use crate::library::now;
use crate::pages::duel::replays::dated;
use crate::pages::rows::{List, hash};
use crate::pages::sheet::{CHOSEN, OPENS, PLAIN, PRIMARY};
use crate::shell::App;

/// Every press of the goldfish.
pub(super) const FISH: &str = "goldfish:";
const TARGET: &str = "goldfish:board:";
const EDIT: &str = "goldfish:edit:";
const DELETE: &str = "goldfish:delete:";
const SPARE: &str = "goldfish:spare";
const DROP: &str = "goldfish:drop";
const NEW: &str = "goldfish:new";
const FIRST: &str = "goldfish:first:";
const HANDS: &str = "goldfish:hands:";
const REROLL: &str = "goldfish:reroll";
const RUN: &str = "goldfish:run";
const STOP: &str = "goldfish:stop";
const CLOSE: &str = "goldfish:close";
const PICK: &str = "goldfish:pick:";
const PUT_AWAY: &str = "goldfish:put-away";
const LINE: &str = "goldfish:line:";
const LINES: &str = "goldfish:lines";
const HAND: &str = "goldfish:hand:";
const MORE: &str = "goldfish:more";
const KEEP: &str = "goldfish:keep";
const KEPT: &str = "goldfish:kept:";
/// The seed, as typed.
pub(super) const SEED_FIELD: &str = "effects:in:seed";
/// The result, and the hands listed under it: brought into sight when they come.
pub(super) const RESULT: &str = "goldfish:result";
pub(super) const LISTED: &str = "goldfish:listed";

/// The hand counts offered: a phone's own, the desk's, and two larger runs.
const COUNTS: [i32; 4] = [PHONE_HANDS, DESK_HANDS, 5_000, MOST_HANDS];
/// How many lines before all of them are asked for.
const FEW: usize = 6;
/// How wide a strip's cards are, on a desk and on a phone.
const STRIP: (f32, f32) = (44.0, 36.0);

fn runs(app: &App) -> Option<&GoldfishRuns> {
    app.held::<GoldfishRuns>()
}

fn count(n: usize) -> String {
    words::count(i32::try_from(n).unwrap_or(i32::MAX))
}

/// The device's own number of hands.
fn own_hands(app: &App) -> i32 {
    if app.builder.form.phone() { PHONE_HANDS } else { DESK_HANDS }
}

/// The hand counts to choose from, the one in use among them.
fn counts(hands: i32) -> Vec<i32> {
    let mut all = COUNTS.to_vec();
    all.push(hands);
    all.sort_unstable();
    all.dedup();
    all
}

/// What the goldfish can play of the open deck.
pub(super) fn coverage_of(app: &App) -> Option<DeckCoverage> {
    let e = app.held::<Effects>().filter(|e| e.loaded)?;
    Some(e.today(app).coverage.clone())
}

/// The hands a press under [`PICK`] stands for.
fn pick_of(name: &str) -> Option<HandPick> {
    Some(match name {
        "reached" => HandPick::End(HandEnd::Reached),
        "no-line" => HandPick::End(HandEnd::NoLine),
        "undecided" => HandPick::End(HandEnd::Undecided),
        "held" => HandPick::HeldUnknown,
        "touched" => HandPick::TouchedUnknown,
        _ => return None,
    })
}

/// The run asked for.
fn run(app: &mut App) {
    if !app.held::<Effects>().is_some_and(|e| e.loaded) {
        return;
    }
    let (deck, own) = (goldfish_deck(app), own_hands(app));
    app.with(|g: &mut GoldfishRuns, app| {
        let Some(target) = g.chosen().cloned() else { return };
        let setup = GoldfishSetup {
            first: g.first,
            hands: g.hands.unwrap_or(own),
            seed: g.seed(),
            ..GoldfishSetup::new(deck, target)
        };
        g.start(app, setup);
    });
}

/// What a press on the goldfish does. Whether it was one of its.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    if target::chose(app, name) {
        return true;
    }
    let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
    let with = |app: &mut App, does: &dyn Fn(&mut GoldfishRuns)| app.with(|g: &mut GoldfishRuns, _| does(g));
    match name {
        SPARE => with(app, &|g| g.deleting = None),
        DROP => app.with(|g: &mut GoldfishRuns, app| {
            if let Some(id) = g.deleting.take() {
                g.drop_target(app, &id);
            }
        }),
        NEW => with(app, &|g| {
            let by = "person".to_string();
            g.editing = Some(Editing { id: None, draft: TargetDraft::default(), by, picking: None });
        }),
        REROLL => {
            let clock = now().wrapping_mul(1_000_003);
            with(app, &|g| g.reroll(clock));
        }
        RUN => run(app),
        STOP => with(app, &GoldfishRuns::stop),
        CLOSE => with(app, &|g| (g.shown, g.picked) = (None, None)),
        PUT_AWAY => with(app, &|g| g.pick(None)),
        LINES => with(app, &|g| g.all_lines = !g.all_lines),
        MORE => with(app, &|g| g.listed += PAGE),
        KEEP => app.with(|g: &mut GoldfishRuns, app| g.keep(app)),
        _ => {
            if let Some(id) = name.strip_prefix(TARGET) {
                with(app, &|g| g.target_id = Some(id.to_string()));
            } else if let Some(id) = name.strip_prefix(DELETE) {
                with(app, &|g| g.deleting = Some(id.to_string()));
            } else if let Some(id) = name.strip_prefix(EDIT) {
                with(app, &|g| {
                    let board = g.doc().and_then(|doc| doc.target(id));
                    let editing = board.map(|board| Editing {
                        id: Some(board.id.clone()),
                        draft: TargetDraft::of(board),
                        by: board.by.clone(),
                        picking: None,
                    });
                    g.editing = editing;
                });
            } else if let Some(i) = at(FIRST) {
                with(app, &|g| g.first = i == 0);
            } else if let Some(i) = at(HANDS) {
                let own = own_hands(app);
                with(app, &|g| g.hands = counts(g.hands.unwrap_or(own)).get(i).copied());
            } else if let Some(pick) = name.strip_prefix(PICK).and_then(pick_of) {
                with(app, &|g| g.pick(Some(pick)));
            } else if let Some(i) = at(LINE) {
                with(app, &|g| g.pick(i32::try_from(i).ok().map(HandPick::Line)));
            } else if let Some(k) = at(HAND).and_then(|k| i32::try_from(k).ok()) {
                app.with(|g: &mut GoldfishRuns, app| g.open(app, k));
            } else if let Some(i) = at(KEPT) {
                let deck = goldfish_deck(app);
                with(app, &|g| {
                    let r = g.doc().and_then(|doc| browse::newest_first(&doc.results).get(i).copied().cloned());
                    if let Some(r) = r {
                        g.show(&r, &deck);
                    }
                });
            } else {
                return false;
            }
        }
    }
    true
}

/// `n` of a run's hands, as a share.
fn share(n: i32, r: &GoldfishResult) -> String {
    words::pct(f64::from(n) / f64::from(r.hands.max(1)))
}

impl Sheet<'_> {
    /// A block's parts, two units apart.
    fn block(&self, parts: Vec<Node>) -> Node {
        self.column(8.0, parts).with(Modifier::FillMaxWidth)
    }

    /// Words as wide as is left on their line.
    fn wide(&self, words: &str, quiet: bool, lines: usize) -> Node {
        self.lines(words, quiet, lines).weighted(1.0, true)
    }

    /// A row that wraps, its words at the edge.
    fn wrapped(&self, parts: Vec<Node>) -> Node {
        self.flush(self.flow((16.0, 8.0), parts))
    }

    /// `GoldfishPane`, on a page `width` pixels wide.
    pub fn goldfish(&self, width: i32) -> Node {
        let b = &self.app.builder;
        let name = if kotlin::is_blank(&b.name) { "Untitled deck" } else { &b.name };
        let says = "Deals hands from a seed and searches the written effects for a line to an end board you name, in one \
                    turn with no opponent. Cards with no written effect are played as inert, so the number is a lower \
                    bound.";
        let mut parts =
            vec![self.column(4.0, vec![self.label("The goldfish"), self.medium(name, Some(1)), self.words(says)])];
        if b.deck.main.is_empty() && b.deck.extra.is_empty() && b.deck.side.is_empty() {
            parts.push(self.words("Open a deck in the builder: the goldfish deals its hands."));
        } else if b.deck_id.is_none() {
            parts.push(self.words("Save the deck first: its end boards and the results you keep are kept with it."));
        } else if let Some(g) = runs(self.app) {
            if let Some(editing) = &g.editing {
                parts.push(self.target_editor(editing, width));
            } else {
                if let Some(coverage) = coverage_of(self.app) {
                    parts.push(coverage::strip(self.kit, self.app, &coverage));
                } else {
                    parts.push(self.kit.working("Reading the library", None));
                }
                let empty = GoldfishDoc::default();
                let doc = g.doc().unwrap_or(&empty);
                parts.push(self.targets(g, doc));
                parts.push(self.run_controls(g));
                parts.extend(g.shown.as_ref().map(|shown| self.result(g, shown, width - 2 * self.px(super::INSIDE))));
                parts.push(self.kept(g, doc));
            }
        }
        // Blocks two lines apart, where rules stood between them.
        self.column(tokens().grid.line as f32 * 2.0, parts).with(Modifier::FillMaxWidth)
    }

    /// `Targets`: the deck's end boards, the one a run uses in Medium.
    fn targets(&self, g: &GoldfishRuns, doc: &GoldfishDoc) -> Node {
        let mut parts = vec![self.label("End boards")];
        if g.unread() {
            parts.push(self.medium(
                "This deck's end boards and results could not be read. Their file is left as it is, and nothing is \
                 written over it.",
                None,
            ));
        } else if doc.targets.is_empty() {
            let none = "No end board yet. Make one: what the deck wants on the table after its first turn.";
            parts.push(self.quiet(none));
        }
        let chosen = g.chosen().map(|t| t.id.as_str());
        parts.extend(doc.targets.iter().map(|t| self.target(g, t, chosen == Some(&*t.id))));
        let full = doc.targets.len() >= MOST_TARGETS;
        let why = if g.unread() {
            Some("This deck's file could not be read".to_string())
        } else {
            full.then(|| format!("At most {MOST_TARGETS} end boards a deck: delete one first"))
        };
        parts.push(self.flush(self.unless("New end board", PLAIN, NEW, why.as_deref())));
        self.block(parts)
    }

    fn target(&self, g: &GoldfishRuns, t: &EndBoard, on: bool) -> Node {
        let named = if on { self.medium(&t.name, Some(2)) } else { self.lines(&t.name, false, 2) };
        let mut head = vec![named.weighted(1.0, true)];
        if t.by == "ai" {
            head.push(self.faint(&format!("{}'s", self.app.settings().ai.name)));
        }
        let reads = end_board::words(t, &|c| self.name(c));
        let mut parts = vec![self.line(8.0, head), self.words(&reads)];
        if g.deleting.as_ref() == Some(&t.id) {
            let ask = format!("Delete \u{201c}{}\u{201d}? Kept results keep their copy of it.", t.name);
            parts.push(self.line(
                8.0,
                vec![
                    self.medium(&ask, None).weighted(1.0, true),
                    self.act("Cancel", PLAIN, SPARE),
                    self.act("Delete", PRIMARY, DROP),
                ],
            ));
        } else {
            let row = vec![
                self.act("Edit", PLAIN, format!("{EDIT}{}", t.id)),
                self.act("Delete", OPENS, format!("{DELETE}{}", t.id)),
            ];
            parts.push(self.flush(self.row(0.0, row)));
        }
        let press = Press::new(format!("{TARGET}{}", t.id));
        self.chosen(self.column(4.0, parts), if on { press } else { press.caption("Run this one") })
    }

    /// A row to press, as wide as the page, a unit of it above and below.
    fn chosen(&self, node: Node, press: Press) -> Node {
        let down = self.px(4.0);
        node.outside(vec![Modifier::FillMaxWidth, Modifier::Press(press), Modifier::Padding(0, down, 0, down)])
    }

    /// `RunControls`.
    fn run_controls(&self, g: &GoldfishRuns) -> Node {
        let hands = g.hands.unwrap_or(own_hands(self.app));
        let all = counts(hands);
        let said: Vec<String> = all.iter().map(|n| words::count(*n)).collect();
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        let seed = self.dense(SEED_FIELD, &g.seed_text, "1").outside(vec![Modifier::Width(self.px(120.0))]);
        let reroll = self.said("Re-roll", PLAIN, REROLL, "Another seed: the next run deals other hands");
        let mut parts = vec![
            self.label("Run"),
            self.wrapped(vec![
                self.choice_row(Some(usize::from(!g.first)), &["Going first", "Going second"], FIRST),
                self.choice_row(all.iter().position(|n| *n == hands), &said, HANDS),
                self.row(8.0, vec![self.label("Seed"), seed, reroll]),
            ]),
            self.quiet(&format!(
                "The same seed deals the same hands everywhere. {} hands, at most {}.",
                words::count(hands),
                words::count(MOST_HANDS)
            )),
        ];
        if let Some(s) = g.running() {
            let going = if s.first { "first" } else { "second" };
            let running = format!(
                "Running \u{201c}{}\u{201d}: going {going}, {} hands, seed {}",
                s.target.name,
                words::count(s.hands),
                s.seed
            );
            parts.push(self.lines(&running, false, 2));
            let p = g.progress();
            let share = p.filter(|p| p.total > 0).map(|p| words::pct(f64::from(p.done) / f64::from(p.total)));
            let far = p.map(|p| browse::progress_words(&p));
            let working = self.kit.working(share.as_deref().unwrap_or("Starting\u{2026}"), far.as_deref());
            parts.push(self.line(16.0, vec![working.weighted(1.0, true), self.act("Stop", PLAIN, STOP)]));
        } else {
            let why = if g.chosen().is_none() {
                Some("Make an end board first")
            } else if self.m.loaded {
                None
            } else {
                Some("The library of written effects is still being read")
            };
            parts.push(self.flush(self.unless("Run", PRIMARY, RUN, why)));
        }
        parts.extend(g.said.as_ref().map(|said| self.words(said)));
        parts.extend(g.refusal.as_ref().map(|no| self.refusal(no)));
        self.block(parts)
    }

    /// `Refusal`: why a run could not start, and the cards it needs.
    fn refusal(&self, no: &NotComputable) -> Node {
        let mut parts = vec![self.label("Not computable yet"), self.medium(&no.why, None)];
        if !no.cards.is_empty() {
            parts.push(self.strip(&no.cards, (56.0, 44.0)));
            parts.push(
                self.write_these(&no.cards, &format!("the cards the end board \u{201c}{}\u{201d} needs", no.name)),
            );
        }
        self.block(parts)
    }

    /// `WriteThese`, with what it would take beside it.
    fn write_these(&self, cards: &[i32], what: &str) -> Node {
        let offer = self.m.offer(self.app, cards, what, self.app.builder.deck_id.as_deref());
        self.flush(self.line(8.0, vec![self.go(&offer, WRITE, PLAIN), self.quiet_cost(&offer).weighted(1.0, true)]))
    }

    /// `ArtStrip`: cards' art in a row that wraps, each opening the card.
    fn strip(&self, cards: &[i32], (desk, phone): (f32, f32)) -> Node {
        let width = if self.phone { phone } else { desk };
        self.flow((4.0, 4.0), cards.iter().map(|code| self.opens(*code, width)).collect())
    }

    /// A card that opens.
    pub(super) fn opens(&self, code: i32, width: f32) -> Node {
        card_art(self.kit, self.app, code, width, false, ("Open", &format!("{CARD}{code}")))
    }

    // ---- the result -------------------------------------------------------------------------------------------------

    /// `ResultView`.
    fn result(&self, g: &GoldfishRuns, s: &Shown, width: i32) -> Node {
        let (r, b) = (&s.result, &self.app.builder);
        let named = self.wide(&format!("\u{201c}{}\u{201d}", r.target.name), false, 1);
        let head = self.label(if s.kept { "Kept result" } else { "Result" });
        let mut parts = vec![self.line(8.0, vec![head, named, self.act("Close", PLAIN, CLOSE)])];
        if s.deck_id == b.deck_id {
            let stale = self.stale(r);
            if !stale.is_empty() {
                let words = format!("Stale: {}. Run it again for today's number.", stale.join(", and "));
                parts.push(self.medium(&words, None));
            }
        }
        // The number large and plain; what follows it, the cards played as inert, in the words' own size.
        let copies = |code: i32| {
            let of = |id: &&CardId| crate::effects::canonical(self.app, id.0) == code;
            i32::try_from(b.deck.main.iter().filter(of).count()).unwrap_or(i32::MAX)
        };
        let headline = words::headline(r, &|c| self.name(c), &copies);
        let cut = headline.find(". ").map_or(headline.len(), |at| at + 1);
        parts.push(self.title(&headline[..cut], 6));
        if cut < headline.len() {
            parts.push(self.lines(kotlin::trim(&headline[cut..]), false, 12));
        }
        parts.push(self.ends(g, r));
        if let Some(pick @ HandPick::End(_)) = g.picked {
            parts.push(self.hand_list(g, s, pick, width));
        }
        parts.push(self.found(g, s, width));
        parts.push(self.trust(r));
        if !r.unknown.is_empty() {
            parts.push(self.inert(g, s, width));
        }
        parts.extend(r.not_computable.iter().map(|no| self.words(&no.why)));
        if !s.kept {
            let seconds = kotlin::double_to_string((r.ms / 100) as f64 / 10.0);
            let why = if s.deck_id.is_none() {
                Some("Save the deck first")
            } else if g.unread() {
                Some("This deck's file could not be read")
            } else {
                None
            };
            let says = format!("Kept with the deck, its seed beside it, to compare with the next run. {seconds} s.");
            let row = vec![self.unless("Keep this result", PLAIN, KEEP, why), self.quiet(&says).weighted(1.0, true)];
            parts.push(self.flush(self.line(8.0, row)));
        }
        self.column(16.0, parts).with(Modifier::FillMaxWidth).named(RESULT)
    }

    /// Reached, no line and undecided, each with its share and its count: a press lists its hands.
    fn ends(&self, g: &GoldfishRuns, r: &GoldfishResult) -> Node {
        let ends = [(HandEnd::Reached, "reached"), (HandEnd::NoLine, "no-line"), (HandEnd::Undecided, "undecided")];
        let shares = ends.map(|(end, name)| {
            let pick = HandPick::End(end);
            let n = browse::count(r, pick);
            let words = format!("{} {}", browse::end_words(end), share(n, r));
            let style = ActionStyle { toggled: Some(g.picked == Some(pick)), ..PLAIN };
            let act = self.said(&words, style, format!("{PICK}{name}"), "List these hands");
            self.row(0.0, vec![act, self.faint(&words::count(n))])
        });
        self.wrapped(shares.into())
    }

    /// What of a run is no longer so of the open deck.
    fn stale(&self, r: &GoldfishResult) -> Vec<&'static str> {
        let today = self.m.today(self.app);
        browse::stale(r, &today.deck.fingerprint, &today.library, &today.deck.also)
    }

    /// `Lines`: the lines found, each with the hands it reached.
    fn found(&self, g: &GoldfishRuns, s: &Shown, width: i32) -> Node {
        let r = &s.result;
        let mut parts = vec![self.label("Lines"), self.lines(&words::lines(r), false, 4)];
        let few = if g.all_lines { r.lines.len() } else { FEW };
        for (i, line) in r.lines.iter().take(few).enumerate() {
            let pick = HandPick::Line(i32::try_from(i).unwrap_or(i32::MAX));
            let on = g.picked == Some(pick);
            let hands = format!("{} hands \u{b7} {}", words::count(line.count), share(line.count, r));
            let mut row = vec![if on { self.medium(&hands, Some(1)) } else { self.lines(&hands, false, 1) }];
            if !line.touches.is_empty() {
                let names: Vec<String> = line.touches.iter().map(|c| self.name(*c)).collect();
                row.push(self.quiet(&format!("touches {}, unknown", names.join(", "))));
            }
            let mut said = self.line_strip(line);
            said.push(self.row(8.0, row));
            let press = Press::new(format!("{LINE}{i}")).caption("List these hands");
            parts.push(self.chosen(self.column(4.0, said), press));
            if on {
                parts.push(self.hand_list(g, s, pick, width));
            }
        }
        if r.lines.len() > FEW {
            let words = if g.all_lines { "Fewer lines".to_string() } else { format!("All {} lines", r.lines.len()) };
            parts.push(self.flush(self.act(&words, PLAIN, LINES)));
        }
        self.block(parts)
    }

    /// `LineStrip`: a line as its cards' art in order, an arrow between, its words under it.
    fn line_strip(&self, line: &LineCount) -> Vec<Node> {
        let cards = &self.app.builder.cards;
        // A result kept before a line carried its cards: they are read off its words' names.
        let codes: Vec<i32> = if !line.cards.is_empty() {
            line.cards.clone()
        } else if line.skeleton == "as dealt" {
            Vec::new()
        } else {
            let names = line.skeleton.split(" \u{2192} ").map(|part| part.strip_prefix("Set ").unwrap_or(part));
            names.filter_map(|name| Some(cards.by_name(name)?.id.0)).collect()
        };
        if codes.is_empty() {
            return vec![self.lines(&line.skeleton, false, 3)];
        }
        let width = if self.phone { STRIP.1 } else { STRIP.0 };
        let mut art = Vec::new();
        for (i, code) in codes.iter().enumerate() {
            if i > 0 {
                art.push(self.quiet("\u{2192}"));
            }
            art.push(self.opens(*code, width));
        }
        vec![self.flow((4.0, 4.0), art), self.lines(&line.skeleton, true, 3)]
    }

    /// `HandList`: the hands `pick` stands for, a page at a time, each its cards' art.
    fn hand_list(&self, g: &GoldfishRuns, s: &Shown, pick: HandPick, width: i32) -> Node {
        let r = &s.result;
        let hands = browse::hands(r, pick);
        let title = self.medium(&browse::title(r, pick), Some(3)).weighted(1.0, true);
        let mut parts = vec![
            self.line(8.0, vec![title, self.act("Close", PLAIN, PUT_AWAY)]),
            self.words(browse::explain(pick)),
            match &s.setup {
                Err(why) => self.medium(why, None),
                Ok(_) => self.quiet(
                    "Press a hand to watch it as a replay on the Duel page: the deal, then its line a step at a time.",
                ),
            },
        ];
        let of = hash((self.kit.density.to_bits(), self.kit.text_scale.to_bits(), self.phone));
        let width = width - self.px(16.0);
        let list = List { name: "goldfish:rows", of, width, gap: self.px(8.0) };
        // A row is as tall as its two lines and its cards, whichever they are.
        let id = |i: usize| Some(hash(&hands[i].hand));
        let many = hands.len().min(g.listed);
        parts.extend(self.m.rows.list(&list, many, id, |i| self.hand_row(g, s, hands[i])));
        if hands.len() > g.listed {
            let more = format!("{} more \u{2014} show {PAGE} more", count(hands.len() - g.listed));
            parts.push(self.flush(self.act(&more, PLAIN, MORE)));
        }
        if hands.is_empty() {
            parts.push(self.quiet("No hands."));
        }
        let (gutter, down) = (self.px(16.0), self.px(8.0));
        let list =
            self.column(8.0, parts).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(gutter, down, 0, down)]);
        list.named(LISTED)
    }

    /// `HandRow`: a hand, which a press opens as a replay.
    fn hand_row(&self, g: &GoldfishRuns, s: &Shown, hand: &HandOutcome) -> Node {
        let width = if self.phone { 30.0 } else { 44.0 };
        let opening = g.opening() == Some(hand.index);
        let ends = if opening { "Opening\u{2026}" } else { browse::end_words(hand.end) };
        let named = vec![self.lines(&browse::hand_name(hand), false, 1), self.faint(ends)];
        let named = self.column(0.0, named).outside(vec![Modifier::WidthIn(self.px(64.0), INFINITY)]);
        let cards = hand.hand.iter().map(|code| {
            thumb(self.kit, self.app, *code, width).unwrap_or_else(|| {
                let (w, h) = coverage::size(self.kit, width);
                Node::space().with(Modifier::Width(w)).with(Modifier::Height(h))
            })
        });
        let cards = Node::row(self.px(3.0), Bias::START, cards.collect()).weighted(1.0, true);
        let why = match &s.setup {
            Err(why) => Some(why.as_str()),
            Ok(_) => g.opening().is_some().then_some("Another hand is opening"),
        };
        let press = Press::new(format!("{HAND}{}", hand.index)).caption("Watch it as a replay");
        self.chosen(self.row(8.0, vec![named, cards]), press.unless(why.is_some(), why))
    }

    /// `Trust`: the written effects the run used, and those with warnings open, accepted here with why.
    fn trust(&self, r: &GoldfishResult) -> Node {
        let mut parts =
            vec![self.label("Written effects it used"), self.lines(&words::trust(r, &|c| self.name(c)), false, 8)];
        if !r.used.is_empty() {
            parts.push(self.strip(&r.used, STRIP));
        }
        for code in &r.warned {
            let entry = self.m.shelf().entry(&self.app.builder.cards, *code);
            let open = entry.map(FxEntry::open).unwrap_or_default();
            let says = if open.is_empty() {
                "Its warnings are settled: the next run says so.".to_string()
            } else {
                let n = open.len();
                let s = if n == 1 { "" } else { "s" };
                format!("{n} open warning{s}: accept with why if it is right, or repair it.")
            };
            let said = self.column(0.0, vec![self.medium(&self.name(*code), Some(1)), self.words(&says)]);
            let mut row = vec![self.line(8.0, vec![self.opens(*code, 36.0), said.weighted(1.0, true)])];
            row.extend(open.iter().map(|found| self.warning_row(*code, found)));
            if !open.is_empty() && self.app.settings().ai.enabled {
                row.push(self.flush(self.act("Repair it", PLAIN, format!("{REPAIR}{code}"))));
            }
            parts.push(self.padded(self.column(4.0, row), 0.0, 8.0));
        }
        self.block(parts)
    }

    /// `Inert`: the cards played as inert, and how many hands held one.
    fn inert(&self, g: &GoldfishRuns, s: &Shown, width: i32) -> Node {
        let r = &s.result;
        let n = r.unknown.len();
        let (cards, have) = if n == 1 { ("card", "has") } else { ("cards", "have") };
        let says = format!(
            "{n} {cards} of the deck {have} no written effect the goldfish trusts: never activated, summoned or used as \
             material."
        );
        let act = |words: String, pick: HandPick, name: &str| {
            let style = if g.picked == Some(pick) { CHOSEN } else { ActionStyle { toggled: Some(false), ..PLAIN } };
            self.act(&words, style, format!("{PICK}{name}"))
        };
        let mut row =
            vec![act(format!("{} hands held one", words::count(r.held_unknown)), HandPick::HeldUnknown, "held")];
        if r.touched_unknown > 0 {
            let words = format!("{} reached through one", words::count(r.touched_unknown));
            row.push(act(words, HandPick::TouchedUnknown, "touched"));
        }
        let mut parts =
            vec![self.label("Played as inert"), self.lines(&says, false, 4), self.flush(self.row(0.0, row))];
        if let Some(pick @ (HandPick::HeldUnknown | HandPick::TouchedUnknown)) = g.picked {
            parts.push(self.hand_list(g, s, pick, width));
        }
        parts.push(self.strip(&r.unknown, STRIP));
        let what = format!("the cards the goldfish played as inert in {}", self.app.builder.name);
        parts.push(self.write_these(&r.unknown, &what));
        self.block(parts)
    }

    /// `Kept`: the results kept, the newest first.
    fn kept(&self, g: &GoldfishRuns, doc: &GoldfishDoc) -> Node {
        let mut parts = vec![self.label("Kept results")];
        if doc.results.is_empty() {
            parts.push(self.quiet("A result you keep stays here with its seed, to set beside the next run."));
        }
        for (i, r) in browse::newest_first(&doc.results).into_iter().enumerate() {
            let stale = self.stale(r);
            let on = g.shown.as_ref().is_some_and(|s| s.result == *r);
            let kept = browse::kept_words(r);
            let mut when: Vec<String> = Vec::new();
            when.extend((r.at > 0).then(|| dated(self.app, r.at)));
            when.extend((!stale.is_empty()).then(|| format!("stale: {}", stale.join(", "))));
            let when = if when.is_empty() { "kept".to_string() } else { when.join(" \u{b7} ") };
            let said = vec![
                if on { self.medium(&kept, Some(2)) } else { self.lines(&kept, false, 2) },
                if stale.is_empty() { self.quiet(&when) } else { self.words(&when) },
            ];
            let press = Press::new(format!("{KEPT}{i}")).caption("Show it");
            parts.push(self.chosen(self.column(0.0, said), press));
        }
        self.block(parts)
    }
}
