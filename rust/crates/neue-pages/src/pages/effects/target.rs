//! The end-board editor (`GoldfishPane.kt`'s `TargetEditor`): what a first turn is to leave, place by place, picked by the
//! deck's own art or by kind, then read back in words before it is kept.

use neue_core::duel::effects::goldfish::end_board;
use neue_core::duel::effects::goldfish::target_draft::{self, BoardPlace, MOST, Need, NeedKind, Needed, TargetDraft};
use neue_core::model::card::CardId;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::{INSIDE, Sheet};
use crate::effects::coverage::card_art;
use crate::effects::goldfish::{Editing, GoldfishRuns};
use crate::library::{base36, now};
use crate::pages::sheet::{PLAIN, PRIMARY};
use crate::shell::App;

const CANCEL: &str = "goldfish:cancel";
const SAVE: &str = "goldfish:save";
const ADD: &str = "goldfish:add:";
const ART: &str = "goldfish:art:";
const KIND: &str = "goldfish:kind:";
const NEED: &str = "goldfish:need:";
const TAKE: &str = "goldfish:take:";
const ANY: &str = "goldfish:any:";
const SET: &str = "goldfish:set:";
const STOPS: &str = "goldfish:interruptions:";
const UNKEEP: &str = "goldfish:unkeep:";
/// The board's name, as typed.
pub(super) const NAME_FIELD: &str = "effects:in:board";

fn index(p: BoardPlace) -> usize {
    BoardPlace::ENTRIES.iter().position(|e| *e == p).unwrap_or(0)
}

/// The draft changed.
fn change(app: &mut App, to: impl FnOnce(&TargetDraft) -> TargetDraft) {
    app.with(|g: &mut GoldfishRuns, _| {
        if let Some(e) = &mut g.editing {
            e.draft = to(&e.draft);
        }
    });
}

/// The board named, as it is typed.
pub(super) fn call(app: &mut App, said: &str) {
    let mut long = 0;
    let fits = said.chars().take_while(|c| {
        long += c.len_utf16();
        long <= 120
    });
    let name: String = fits.collect();
    change(app, |d| TargetDraft { name, ..d.clone() });
}

/// Kept, as the person's.
fn save(app: &mut App) {
    app.with(|g: &mut GoldfishRuns, app| {
        let (Some(e), Some(deck)) = (g.editing.take(), app.builder.deck_id.clone()) else { return };
        if e.draft.problem().is_some() {
            g.editing = Some(e);
            return;
        }
        let at = now();
        let id = e.id.unwrap_or_else(|| format!("t{}", base36(at.unsigned_abs())));
        let name = |c: i32| crate::mapper::runs::name(app, c);
        let board = e.draft.board(&id, &deck, "person", at, &name);
        g.put_target(app, board);
    });
}

/// What a press in the editor does. Whether it was one of its.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    // A place, and what follows it.
    let of = |prefix: &str| {
        let (place, rest) = name.strip_prefix(prefix)?.split_once(':')?;
        Some((*BoardPlace::ENTRIES.get(place.parse::<usize>().ok()?)?, rest))
    };
    let step = |by: i32, sign: &str| (by + if sign == "+" { 1 } else { -1 }).clamp(0, MOST);
    if name == CANCEL {
        app.with(|g: &mut GoldfishRuns, _| g.editing = None);
    } else if name == SAVE {
        save(app);
    } else if let Some((place, _)) = of(ADD) {
        app.with(|g: &mut GoldfishRuns, _| {
            if let Some(e) = &mut g.editing {
                e.picking = if e.picking == Some(place) { None } else { Some(place) };
            }
        });
    } else if let Some((place, Ok(code))) = of(ART).map(|(p, code)| (p, code.parse())) {
        change(app, |d| d.add(place, &Needed::Card(code)));
    } else if let Some((place, Ok(i))) = of(KIND).map(|(p, i)| (p, i.parse::<usize>())) {
        if let Some(kind) = NeedKind::offered(place).get(i) {
            change(app, |d| d.add(place, &Needed::Kind(*kind)));
        }
    } else if let Some((place, rest)) = of(NEED) {
        // One more or one fewer, never none: that is what × is for.
        let (Some(i), sign) = (rest.get(..rest.len() - 1).and_then(|i| i.parse::<usize>().ok()), rest.ends_with('+'))
        else {
            return false;
        };
        change(app, |d| match d.section(place).needs.get(i) {
            Some(need) => d.count(place, &need.what, (need.n + if sign { 1 } else { -1 }).clamp(1, MOST)),
            None => d.clone(),
        });
    } else if let Some((place, Ok(i))) = of(TAKE).map(|(p, i)| (p, i.parse::<usize>())) {
        change(app, |d| d.section(place).needs.get(i).map_or_else(|| d.clone(), |need| d.remove(place, &need.what)));
    } else if let Some((place, on)) = of(ANY) {
        change(app, |d| d.any_one(place, on == "on"));
    } else if let Some(sign) = name.strip_prefix(SET) {
        change(app, |d| TargetDraft { set: step(d.set, sign), ..d.clone() });
    } else if let Some(sign) = name.strip_prefix(STOPS) {
        change(app, |d| TargetDraft { interruptions: step(d.interruptions, sign), ..d.clone() });
    } else if let Some(Ok(at)) = name.strip_prefix(UNKEEP).map(str::parse::<usize>) {
        change(app, |d| {
            let mut kept = d.kept.clone();
            if at < kept.len() {
                kept.remove(at);
            }
            TargetDraft { kept, ..d.clone() }
        });
    } else {
        return false;
    }
    true
}

impl Sheet<'_> {
    /// `TargetEditor`, on a page `width` pixels wide.
    pub fn target_editor(&self, e: &Editing, width: i32) -> Node {
        let d = &e.draft;
        let name = |c: i32| self.name(c);
        let mut head = vec![self.label(if e.id.is_none() { "New end board" } else { "Edit end board" })];
        if e.by == "ai" {
            let ai = &self.app.settings().ai.name;
            head.push(self.quiet(&format!("{ai} named this one. Saved here, it is yours.")));
        }
        head.push(self.field(NAME_FIELD, &d.name, None, &d.suggested_name(&name), Modifier::FillMaxWidth));
        let mut parts = vec![self.column(4.0, head).with(Modifier::FillMaxWidth)];
        parts.extend(BoardPlace::ENTRIES.iter().map(|p| self.place(e, *p, width)));
        let set = "Face-down in your Spell & Trap Zones at the turn's end.";
        parts.push(self.counted("Set Spells and Traps", set, d.set, SET));
        let stops = "Counted from the written effects on the board, never guessed: an effect usable on their turn that \
                     negates, or destroys, banishes or returns a card of theirs \u{2014} one per once-per-turn.";
        parts.push(self.counted("Interruptions", stops, d.interruptions, STOPS));
        if !d.kept.is_empty() {
            let mut also = vec![self.label("Also, as written")];
            also.extend(d.kept.iter().enumerate().map(|(i, cond)| {
                let words = self.words(&end_board::cond_words(cond, &name)).weighted(1.0, true);
                self.line(8.0, vec![words, self.act("Remove", PLAIN, format!("{UNKEEP}{i}"))])
            }));
            parts.push(self.column(4.0, also).with(Modifier::FillMaxWidth));
        }
        parts.push(self.words(&if d.conditions() == 0 {
            "Nothing asked yet.".to_string()
        } else {
            format!("Reads: {}.", end_board::words(&d.board("", "", "person", 0, &name), &name))
        }));
        let problem = d.problem();
        let ends = vec![
            Node::space().weighted(1.0, true),
            self.row(
                8.0,
                vec![self.act("Cancel", PLAIN, CANCEL), self.unless("Save", PRIMARY, SAVE, problem.as_deref())],
            ),
        ];
        parts.push(self.line(0.0, ends));
        self.column(24.0, parts).with(Modifier::FillMaxWidth)
    }

    /// How many of `what`, stepped, and what that counts.
    fn counted(&self, what: &str, says: &str, n: i32, name: &str) -> Node {
        let said = self.column(0.0, vec![self.lines(what, false, 1), self.quiet(says)]).weighted(1.0, true);
        self.line(16.0, vec![said, self.amount(&n.to_string(), name, what, (n <= 0, n >= MOST), true)])
    }

    /// `PlaceEditor`: a place's needs, "any one of these", and Add with its picker.
    fn place(&self, e: &Editing, p: BoardPlace, width: i32) -> Node {
        let (s, at) = (e.draft.section(p), index(p));
        let picking = e.picking == Some(p);
        let add = self.act(if picking { "Done" } else { "Add" }, PLAIN, format!("{ADD}{at}:"));
        let mut parts = vec![self.line(8.0, vec![self.label(p.words()).weighted(1.0, true), add])];
        for (i, need) in s.needs.iter().enumerate() {
            let art = match need.what {
                Needed::Card(code) => self.opens(code, 36.0),
                _ => Node::space().with(Modifier::Width(self.px(36.0))).with(Modifier::Height(self.px(52.0))),
            };
            let words = target_draft::need_words(&Need { n: 1, ..need.clone() }, &|c| self.name(c));
            let words = words.strip_prefix("1 ").unwrap_or(&words).to_string();
            let ends = (need.n <= 1, need.n >= MOST);
            let take = Press::labelled(format!("{TAKE}{at}:{i}"), "Take it out");
            parts.push(self.line(
                8.0,
                vec![
                    art,
                    self.lines(&words, false, 2).weighted(1.0, true),
                    self.amount(&need.n.to_string(), &format!("{NEED}{at}:{i}"), &words, ends, true),
                    self.kit.glyph("\u{d7}", false, false).pressing(take),
                ],
            ));
        }
        if s.needs.len() >= 2 {
            let any = "Any one of these is enough";
            let ways =
                [(true, "On", "on", "Turn on"), (false, "Off", "off", "Turn off")].map(|(state, word, way, does)| {
                    let on = state == s.any_one;
                    let press = Press::new(format!("{ANY}{at}:{way}"));
                    self.kit.chosen_word(word, on, on).pressing(if on { press } else { press.caption(does) })
                });
            let toggle = self.row(0.0, ways.into()).outside(vec![Modifier::Describes(any.to_string())]);
            parts.push(self.row(8.0, vec![self.words(any), toggle]));
        }
        if picking {
            parts.push(self.picker(&s.needs, p, width));
        }
        self.column(8.0, parts).with(Modifier::FillMaxWidth)
    }

    /// The deck's cards to pick from, and the kinds a place can ask for.
    fn picker(&self, needs: &[Need], p: BoardPlace, width: i32) -> Node {
        let (deck, at) = (&self.app.builder.deck, index(p));
        let mut cards: Vec<i32> = Vec::new();
        let from: &[&Vec<CardId>] = match p {
            BoardPlace::Field => &[&deck.extra, &deck.main],
            BoardPlace::Hand => &[&deck.main],
            _ => &[&deck.main, &deck.extra],
        };
        for id in from.iter().copied().flatten() {
            let card = crate::effects::canonical(self.app, id.0);
            if !cards.contains(&card) {
                cards.push(card);
            }
        }
        let gutter = 16.0;
        let room = width as f32 / self.kit.density - 2.0 * INSIDE - gutter;
        let across = if self.phone { 5.0 } else { 8.0 };
        let wide = ((room - 4.0 * (across - 1.0)) / across).clamp(40.0, 64.0);
        let art = cards.iter().map(|code| {
            let had = needs.iter().any(|need| need.what == Needed::Card(*code));
            let caption = if had { "One more" } else { "Add it" };
            card_art(self.kit, self.app, *code, wide, had, (caption, &format!("{ART}{at}:{code}")))
        });
        let art = self.flow((4.0, 4.0), art.collect());
        let kinds = NeedKind::offered(p).iter().enumerate().map(|(i, kind)| {
            let had = needs.iter().any(|need| need.what == Needed::Kind(*kind));
            let style = ActionStyle { toggled: Some(had), ..PLAIN };
            self.said(&format!("Any {}", kind.words().0), style, format!("{KIND}{at}:{i}"), "Add it")
        });
        let kinds = self.flush(self.flow((0.0, 0.0), kinds.collect()));
        let parts = vec![self.quiet("Pick by art: the deck's cards. Or a kind, below."), art, kinds];
        Node::column(self.px(8.0), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(self.px(gutter), 0, 0, 0)])
    }
}
