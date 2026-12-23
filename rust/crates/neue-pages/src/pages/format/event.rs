//! The web as the event (`EventView.kt`): where it is won or lost. The room's shares; the match win against the whole of it;
//! what the field last read interrupts with; and a row for each deck: how far the person beats it, how much of its siding is
//! written, what it costs them and which way the roll goes. The numbers are Prep's own reading ([`crate::prep`]).
//!
//! Shootout's rates stand beside Prep's once its page has read them.

use neue_core::prep::event_odds::Reading;
use neue_core::prep::pct;
use neue_core::shootout::model::trial::Stratum;
use neue_core::siding::deck_siding::Turn;
use neue_core::stored::generated::{DeckWeb, PrepEvent, WebEntry};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use super::{Sheet, matchups};
use crate::faces::Slot;
use crate::field::{Field, Read};
use crate::pages::prep::{call_words, cut_words, next_words};
use crate::parts;
use crate::prep::{ALL_VERSIONS, Line, Prep};
use crate::shootout::Shootouts;
use crate::webs;

/// Reads the event as one of the person's decks, by its id; opens the plan against a deck, by its; and asks for the lists.
pub(super) const AS: &str = "format:as:";
pub(super) const SIDE: &str = "format:costs:";
pub(super) const READ: &str = "format:read";
/// Opens the shares for a deck of the field, by its id, where its own is read (`docs/improve/one-opponent.md`).
pub(super) const SHARE: &str = "format:room:";
/// The page's scrolling box.
pub(super) const SCROLL: &str = "scroll:format:event";

/// Under this many dp a deck's line stands as a few, and a card on it in dp.
const NARROW: f32 = 640.0;
const CARD: (f32, f32) = (20.0, 29.0);
/// Fewer games than this, and a match win is quiet.
const FEW: i32 = 5;
/// How many of the cards the field interrupts with are named.
const NAMED: usize = 6;
const DAY: i64 = 86_400_000;

/// The event this web is the field of: the one prepared for with `me`, else any; a bare one when there is none.
fn event_of(prep: &Prep, web: &DeckWeb, me: &str) -> PrepEvent {
    let events = || prep.doc().events.iter().filter(|e| e.web_id.as_deref() == Some(&*web.id));
    let with_me = events().find(|e| e.deck_id.as_deref() == Some(me));
    let found = with_me.or_else(|| events().next()).cloned();
    found.unwrap_or_else(|| neue_core::kotlinx::constant(r#"{"id":"","name":"","date":""}"#))
}

/// A share's source in a word (`sourceWord`).
fn source_word(entry: Option<&WebEntry>) -> Option<&'static str> {
    match entry?.share_source.as_deref()? {
        "tops" => Some("top cuts"),
        "estimate" => Some("estimate"),
        "hand" => Some("yours"),
        _ => None,
    }
}

/// The event, `width` pixels wide.
pub(super) fn view(sheet: &Sheet<'_>, web: &DeckWeb, decks: &[&StoredDeck], width: i32) -> Node {
    let (kit, app) = (sheet.kit, sheet.app);
    let gutter = sheet.gutter();
    let me = matchups::own(app, sheet.webs, sheet.page.read_as.as_deref()).and_then(|id| sheet.webs.deck(&id));
    let (Some(me), Some(prep)) = (me, app.held::<Prep>()) else {
        let line = "Mark the deck you play \u{2014} Mine, on its tile \u{2014} and the event is read from its side: your \
                    match win against each deck, and what each costs you.";
        return parts::empty(kit, "None of these decks is marked as yours.", line, None);
    };
    let width = width - 2 * gutter;
    let narrow = sheet.phone || (width as f32 / kit.density) < NARROW;
    let event = event_of(prep, web, &me.entry.id);
    let r = prep.odds(app, Some(me), Some(web), &event, ALL_VERSIONS);
    let mut lines = Vec::new();
    let mine: Vec<&&StoredDeck> = decks.iter().filter(|d| web.entry(&d.entry.id).is_some_and(|e| e.mine)).collect();
    if mine.len() > 1 {
        let tag = |d: &&&StoredDeck| {
            let press = Press::new(format!("{AS}{}", d.entry.id)).caption("Read as");
            kit.tag(&format!("\u{2605} {}", d.entry.name), d.entry.id == me.entry.id, None).pressing(press)
        };
        lines.push(Node::flow(kit.px(6.0), Along::Start, 0, mine.iter().map(tag).collect()));
    }
    lines.extend(room(sheet, web, event.other_share));
    lines.push(whole(sheet, &r, narrow));
    lines.push(interrupts(sheet));
    let costs = prep.lines(app, me, web, &event);
    let siding = webs::siding_of(app, me);
    if !narrow {
        lines.push(heads(sheet));
    }
    for line in costs.iter() {
        let Some(deck) = sheet.webs.deck(&line.deck) else { continue };
        let matchup = siding.against(Some(&deck.entry.id), Some(&deck.entry.name));
        let plans = matchup.map_or(0, |m| Turn::ENTRIES.iter().filter(|t| m.plan(**t).sided()).count());
        let rates = app.held::<Shootouts>().and_then(|s| s.rates(&me.entry.id, &line.deck));
        let judged = rates.and_then(|rates| {
            let of = |s| rates.iter().find(|(own, _)| *own == s).map(|(_, e)| e.value.round_ties_even() as i32);
            Some((of(Stratum::G1First)?, of(Stratum::G1Second)?))
        });
        let one = Against {
            deck,
            line,
            plans,
            source: source_word(web.entry(&line.deck)),
            call: call_words(&r, &line.deck),
            judged,
        };
        lines.push(if narrow { one.stacked(sheet) } else { one.across(sheet) });
    }
    lines.push(Node::space().with(Modifier::Height(kit.px(4.0))));
    let words = "Your match win against each deck is best of three from your logged games (Prep), with its 95% range. What \
                 it costs you is its share times the matches you lose to it, in points of your event's match win: the deck \
                 to work on first. Shares are of the room as you set them; a share taken from top cuts over-counts strong \
                 decks.";
    lines.push(kit.words(words, false, true));
    Node::column(kit.px(14.0), Bias::START, lines)
        .with(Modifier::Padding(0, 0, 0, kit.px(24.0)))
        .outside(vec![
            Modifier::Padding(gutter, 0, gutter, 0),
            Modifier::Width(width),
            Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(SCROLL)),
        ])
        .named(SCROLL)
}

/// The field in numbers (`FieldStrip`): each deck's share of the room, the person's in medium.
fn room(sheet: &Sheet<'_>, web: &DeckWeb, other: i32) -> Option<Node> {
    let kit = sheet.kit;
    let mut parts: Vec<Node> = web
        .entries
        .iter()
        .filter_map(|e| Some((e, e.share.filter(|s| *s > 0)?)))
        .map(|(e, share)| {
            let name = sheet.webs.deck(&e.deck_id).map_or("A deck", |d| d.entry.name.as_str());
            let star = if e.mine { "\u{2605} " } else { "" };
            kit.words(&format!("{star}{name} {share}%"), e.mine, false)
        })
        .collect();
    if other > 0 {
        parts.push(kit.words(&format!("The rest of the room {other}%"), false, false));
    }
    if parts.is_empty() {
        return None;
    }
    let shares = Node::flow(kit.px(tokens().grid.gutter as f32), Along::Start, 0, parts);
    Some(Node::column(0, Bias::START, vec![kit.label("The room", false), shares]))
}

/// The match win against the whole of the field, the cut, and what to practise next.
fn whole(sheet: &Sheet<'_>, r: &Reading, narrow: bool) -> Node {
    let kit = sheet.kit;
    let Some(i) = r.interval else {
        let words = "Give the decks their shares (a tile's menu) and your match win against the field stands here with its \
                     range.";
        return kit.words(words, false, true);
    };
    let range = format!("{}\u{2013}{} \u{b7} {} games", pct(i.low), pct(i.high), r.games);
    let figure =
        vec![kit.label("Your match win", true), kit.title(&pct(i.point), false), kit.words(&range, false, false)];
    let figure = Node::column(0, Bias::START, figure).with(Modifier::Width(kit.px(if narrow { 140.0 } else { 220.0 })));
    let said = [cut_words(r), next_words(r).map(|words| format!("{words}."))];
    let said = said.into_iter().flatten().map(|words| kit.words(&words, false, false)).collect();
    let said = Node::column(kit.px(4.0), Bias::START, said).weighted(1.0, true);
    Node::row(kit.px(16.0), Bias::CENTER, vec![figure, said]).with(Modifier::FillMaxWidth)
}

/// What the field interrupts with (`FieldBlock`), from the lists last read.
fn interrupts(sheet: &Sheet<'_>) -> Node {
    let (kit, app) = (sheet.kit, sheet.app);
    let words = |words: &str, quiet: bool| kit.words(words, false, quiet);
    let field = app.held::<Field>();
    let read = field.and_then(Field::read);
    let mut lines = vec![kit.label("What the field interrupts with", false)];
    if let (Some(read), Some(field)) = (read, field) {
        let o = &read.profile.field;
        lines.push(words(
            &format!(
                "It opens a hand trap or a negate {} of the time going first (five cards) and {} going second; two or more \
                 {} and {}.",
                pct(o.one5),
                pct(o.one6),
                pct(o.two5),
                pct(o.two6)
            ),
            false,
        ));
        let most: Vec<String> = read
            .profile
            .interaction()
            .iter()
            .take(NAMED)
            .map(|c| {
                let card = app.builder.cards.by_id(c.card);
                let name = card.map_or_else(|| format!("#{}", c.card.0), |card| card.name.clone());
                format!("{name} {}", pct(c.share))
            })
            .collect();
        if !most.is_empty() {
            let most = format!("Most played: {}", most.join(" \u{b7} "));
            lines.push(kit.nu_text(&most, Role::Text, kit.colors.ink, Some(2), TextAlign::Left));
        }
        lines.push(words(&from_words(read, (field.clock)()), true));
    } else {
        let none = "Read the field to see the hand traps and negates of every list that topped lately, and how often it \
                    opens them.";
        lines.push(words(none, true));
    }
    let reading = field.is_some_and(|f| f.reading);
    lines.extend(field.and_then(|f| f.problem.as_deref()).map(|why| words(why, false)));
    let label = match (reading, read) {
        (true, _) => "Reading\u{2026}",
        (_, None) => "Read the field",
        _ => "Read again",
    };
    let press = Press::new(READ).unless(reading, Some("Reading YGOPRODeck"));
    let action = kit.action(label, ActionStyle { disabled: reading, ..ActionStyle::default() }).pressing(press);
    let pad = kit.px(12.0);
    let said = Node::column(kit.px(4.0), Bias::START, lines).weighted(1.0, true);
    Node::row(kit.px(16.0), Bias::START, vec![said, action])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(pad, pad, pad, pad))
}

/// Which lists it was read from, and when.
fn from_words(read: &Read, now: i64) -> String {
    let s = &read.snapshot;
    let ago = match (now - s.read_at) / DAY {
        ..=0 => "today".to_string(),
        1 => "yesterday".to_string(),
        days => format!("{days} days ago"),
    };
    format!(
        "From {} {} lists that topped (tier {}+, {} days, YGOPRODeck), read {ago}. Counts only: the share of lists, \
         weighted by result.",
        s.lists.len(),
        s.format,
        s.tier,
        s.days
    )
}

fn heads(sheet: &Sheet<'_>) -> Node {
    let kit = sheet.kit;
    let head = |words: &str| kit.label(words, true);
    let cells = vec![
        head("Deck").weighted(1.4, true),
        head("Share").with(Modifier::Width(kit.px(88.0))),
        head("Your match win").weighted(1.2, true),
        head("Siding").with(Modifier::Width(kit.px(96.0))),
        head("Costs you").with(Modifier::Width(kit.px(88.0))),
        head("Win the roll").weighted(1.0, true),
    ];
    Node::row(kit.px(12.0), Bias::CENTER, cells).with(Modifier::FillMaxWidth)
}

/// A deck of the field, as its line says it.
struct Against<'a> {
    deck: &'a StoredDeck,
    line: &'a Line,
    /// How many of its two plans are written.
    plans: usize,
    source: Option<&'static str>,
    call: Option<String>,
    /// Its game 1 win rates on Shootout, first and second, once its page has read both.
    judged: Option<(i32, i32)>,
}

impl Against<'_> {
    /// `round(cost).toInt()`.
    fn cost(&self) -> i32 {
        self.line.cost.round_ties_even() as i32
    }

    fn name(&self, sheet: &Sheet<'_>) -> Node {
        let kit = sheet.kit;
        let mut row: Vec<Node> = parts::known_by(sheet.app, self.deck)
            .into_iter()
            .take(2)
            .map(|card| parts::small(kit, sheet.app, Slot::Mark(card.id.0), card, CARD))
            .collect();
        let name = kit.nu_text(&self.deck.entry.name, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
        row.push(name.weighted(1.0, true));
        Node::row(kit.px(8.0), Bias::CENTER, row)
    }

    fn win(&self, sheet: &Sheet<'_>) -> Node {
        let (kit, l) = (sheet.kit, self.line);
        let words = format!("{} ({}\u{2013}{}) \u{b7} {} games", pct(l.win), pct(l.low), pct(l.high), l.games);
        // A line and a square stood here once (`RangeLine`); the figures say it, and its room is kept.
        let room = Node::space().with(Modifier::FillMaxWidth).with(Modifier::Height(kit.px(10.0)));
        let mut said = vec![room, kit.words_line(&words, l.games < FEW, TextAlign::Left)];
        said.extend(self.judged.map(|(first, second)| {
            let words = format!("Shootout, Game 1: {first}% first \u{b7} {second}% second");
            kit.words_line(&words, true, TextAlign::Left)
        }));
        Node::column(kit.px(2.0), Bias::START, said)
    }

    fn siding(&self, sheet: &Sheet<'_>, words: &str) -> Node {
        sheet.kit.action(words, ActionStyle::default()).pressing(Press::new(format!("{SIDE}{}", self.deck.entry.id)))
    }

    /// Its share of the room, which a press changes.
    fn share(&self, sheet: &Sheet<'_>, words: &str) -> Node {
        let press = Press::new(format!("{SHARE}{}", self.deck.entry.id)).caption("Change its share");
        sheet.kit.choice_menu(words).pressing(press)
    }

    /// Its line, a few under one another.
    fn stacked(&self, sheet: &Sheet<'_>) -> Node {
        let kit = sheet.kit;
        let source = self.source.map(|w| format!(" ({w})")).unwrap_or_default();
        let share = self.line.share;
        let words = format!(
            "{share}% of the room{source} \u{b7} costs you {} points \u{b7} {} of 2 plans",
            self.cost(),
            self.plans
        );
        let mut lines = vec![
            self.name(sheet).with(Modifier::FillMaxWidth),
            kit.words(&words, false, false),
            self.win(sheet).with(Modifier::FillMaxWidth),
        ];
        lines.extend(self.call.as_ref().map(|call| kit.words(&format!("Win the roll: {call}"), false, false)));
        let siding = self.siding(sheet, if self.plans > 0 { "Siding" } else { "Write the plans" });
        lines.push(Node::row(kit.px(16.0), Bias::CENTER, vec![siding, self.share(sheet, "Share")]));
        let pad = kit.px(10.0);
        Node::column(kit.px(6.0), Bias::START, lines)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(pad, pad, pad, pad))
    }

    /// Its line, across the page.
    fn across(&self, sheet: &Sheet<'_>) -> Node {
        let kit = sheet.kit;
        let mut share = vec![self.share(sheet, &format!("{}%", self.line.share))];
        share.extend(self.source.map(|w| kit.words_line(w, true, TextAlign::Left)));
        let cost = if self.line.share == 0 { "--".to_string() } else { format!("\u{2212}{}", self.cost()) };
        let call = self.call.as_deref().unwrap_or("");
        let siding = self.siding(sheet, &format!("{} of 2", self.plans));
        let cells = vec![
            self.name(sheet).weighted(1.4, true),
            Node::column(0, Bias::START, share).with(Modifier::Width(kit.px(88.0))),
            self.win(sheet).weighted(1.2, true),
            Node::stack((Bias::START, Bias::START), vec![siding]).with(Modifier::Width(kit.px(96.0))),
            kit.words(&cost, false, false).with(Modifier::Width(kit.px(88.0))),
            kit.nu_text(call, Role::Text, kit.colors.ink, Some(2), TextAlign::Left).weighted(1.0, true),
        ];
        let down = kit.px(6.0);
        Node::row(kit.px(12.0), Bias::CENTER, cells)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(0, down, 0, down))
    }
}
