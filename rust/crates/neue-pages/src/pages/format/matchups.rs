//! A web's matchups (`Matchups.kt`), from the side of the decks the person plays: a row for each deck of the field, what is
//! done against it going first and going second in a line each, and a way in to the plan.

use neue_core::kotlin;
use neue_core::siding::deck_siding::{Matchup, SidePlan, Turn};
use neue_core::stored::generated::DeckWeb;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use super::Sheet;
use crate::faces::Slot;
use crate::parts;
use crate::siding_guide;
use crate::webs::{self, Webs};

/// The table's width, in dp, under which each opponent is a few lines and not a row.
const TABLE: f32 = 560.0;
/// Reads the matchups from the side of one of the person's decks, by its id.
pub(super) const OWN: &str = "format:own:";
/// Opens the plan against a deck, by its id.
pub(super) const SIDE: &str = "format:side:";
/// The guide a player prints.
pub(super) const GUIDE: &str = "format:guide";
/// The table's scrolling box.
pub(super) const SCROLL: &str = "scroll:format:matchups";

/// A card in a row, in dp.
const CARD: (f32, f32) = (22.0, 32.0);

/// The deck the matchups are read from the side of: `wanted` while it is still one of the person's in the web, else the
/// first of theirs.
pub(super) fn own(webs: &Webs, wanted: Option<&str>) -> Option<String> {
    let web = webs.selected()?;
    let mine: Vec<&str> = web.mine().map(|e| e.deck_id.as_str()).filter(|id| webs.deck(id).is_some()).collect();
    mine.iter().find(|id| Some(**id) == wanted).or_else(|| mine.first()).map(|id| (*id).to_string())
}

/// The table, `width` pixels wide.
pub(super) fn table(sheet: &Sheet<'_>, web: &DeckWeb, decks: &[&StoredDeck], width: i32) -> Node {
    let (kit, app) = (sheet.kit, sheet.app);
    let gutter = sheet.gutter();
    let Some(me) = own(sheet.webs, sheet.page.own.as_deref()).and_then(|id| sheet.webs.deck(&id)) else {
        let line = "Star the decks you play \u{2014} the \u{2606} on a tile \u{2014} and how each sides against the \
                    field is listed here.";
        return parts::empty(kit, "None of these decks is marked as yours.", line, None);
    };
    let siding = webs::siding_of(app, me);
    let opponents: Vec<&StoredDeck> = decks.iter().copied().filter(|d| d.entry.id != me.entry.id).collect();
    let against = |o: &StoredDeck| siding.against(Some(&o.entry.id), Some(&o.entry.name));
    let written: usize = opponents
        .iter()
        .filter_map(|o| against(o))
        .map(|m| Turn::ENTRIES.iter().filter(|t| m.plan(**t).sided()).count())
        .sum();
    let mine: Vec<&StoredDeck> =
        decks.iter().copied().filter(|d| web.entry(&d.entry.id).is_some_and(|e| e.mine)).collect();
    let own_name = |d: &StoredDeck| format!("\u{2605} {}", d.entry.name);
    let mut top: Vec<Node> = if mine.len() > 1 {
        let tag = |d: &&StoredDeck| {
            let press = Press::new(format!("{OWN}{}", d.entry.id)).caption("Side as");
            kit.tag(&own_name(d), d.entry.id == me.entry.id, None).pressing(press)
        };
        mine.iter().map(tag).collect()
    } else {
        vec![kit.label(&own_name(me), false)]
    };
    let unit = kit.px(8.0);
    let plans = format!("{written} of {} plans written", opponents.len() * 2);
    top.push(kit.words(&plans, false, false).with(Modifier::Padding(unit, 0, unit, 0)));
    top.push(siding_guide::button(kit, app, GUIDE));
    let gap = kit.px(6.0);
    // A name beside two plans has no room on an upright tablet: a phone's rows are for it too.
    let stacked = sheet.phone || parts::under(kit, width, TABLE);
    let mut lines = vec![Node::flow(gap, Along::Start, gap, top)];
    if opponents.is_empty() {
        lines.push(kit.words("There is nobody else in this web to side against yet.", false, true));
    } else if !stacked {
        lines.push(heads(kit));
    }
    for o in opponents {
        let matchup = against(o);
        let share = web.entry(&o.entry.id).and_then(|e| e.share);
        let started = matchup.is_some_and(Matchup::started);
        let does = if started { "Open" } else { "Start" };
        let press = Press::new(format!("{SIDE}{}", o.entry.id)).told(format!("{does} siding against {}", o.entry.name));
        let open = kit.action(does, ActionStyle::default()).pressing(press);
        let who = who(sheet, o, share);
        let plan = |turn: Turn| matchup.map(|m| m.plan(turn));
        lines.push(if stacked {
            let pad = kit.px(10.0);
            let said = Turn::ENTRIES.map(|t| summary(kit, Some(t.title()), plan(t)));
            let [first, second] = said;
            Node::column(unit, Bias::START, vec![who.outside(vec![Modifier::FillMaxWidth]), first, second, open])
                .with(Modifier::FillMaxWidth)
                .with(Modifier::Padding(pad, pad, pad, pad))
        } else {
            let mut cells = vec![who.weighted(1.3, true)];
            cells.extend(Turn::ENTRIES.map(|t| cell(kit, summary(kit, None, plan(t)))));
            cells.push(last(kit, Some(open)));
            let down = kit.px(4.0);
            Node::row(0, Bias::CENTER, cells).with(Modifier::FillMaxWidth).with(Modifier::Padding(0, down, 0, down))
        });
    }
    let lines = Node::column(kit.px(12.0), Bias::START, lines).with(Modifier::Padding(0, 0, 0, kit.px(24.0)));
    let place = vec![Modifier::Padding(gutter, 0, gutter, 0), Modifier::Width(width - 2 * gutter)];
    if sheet.phone {
        // In the page, which scrolls.
        return lines.outside(place);
    }
    let scrolls = Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(SCROLL));
    lines.outside(place.into_iter().chain([scrolls]).collect()).named(SCROLL)
}

fn cell(kit: &Kit, inside: Node) -> Node {
    let across = kit.px(12.0);
    Node::stack((Bias::START, Bias::START), vec![inside])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(across, 0, across, 0))
        .weighted(1.0, true)
}

fn last(kit: &Kit, action: Option<Node>) -> Node {
    Node::stack((Bias::END, Bias::CENTER), action.into_iter().collect()).with(Modifier::Width(kit.px(96.0)))
}

fn heads(kit: &Kit) -> Node {
    let across = kit.px(12.0);
    let turn = |words: &str| {
        kit.label(words, false).outside(vec![Modifier::Padding(across, 0, across, 0)]).weighted(1.0, true)
    };
    let against = kit.label("Against", false).weighted(1.3, true);
    let cells = vec![against, turn("When you go first"), turn("When you go second"), last(kit, None)];
    Node::row(0, Bias::CENTER, cells).with(Modifier::FillMaxWidth).with(Modifier::Padding(0, kit.px(4.0), 0, 0))
}

/// An opponent: its faces, its name and its share.
fn who(sheet: &Sheet<'_>, o: &StoredDeck, share: Option<i32>) -> Node {
    let kit = sheet.kit;
    let faces = parts::known_by(sheet.app, o)
        .into_iter()
        .map(|card| parts::small(kit, sheet.app, Slot::Mark(card.id.0), card, CARD));
    let mut said = vec![kit.nu_text(&o.entry.name, Role::TextMedium, kit.colors.ink, Some(2), TextAlign::Left)];
    said.extend(share.map(|s| kit.words(&format!("{s}% of the field"), false, true)));
    Node::row(
        kit.px(10.0),
        Bias::CENTER,
        vec![Node::row(kit.px(2.0), Bias::START, faces.collect()), Node::column(0, Bias::START, said)],
    )
}

/// A turn's plan in a line, or that there is none yet.
fn summary(kit: &Kit, turn: Option<&str>, plan: Option<&SidePlan>) -> Node {
    let mut line: Vec<Node> = turn.map(|t| kit.label(t, false)).into_iter().collect();
    line.push(match plan.filter(|p| p.sided() || !kotlin::is_blank(&p.note)) {
        None => {
            let (across, down) = (kit.px(8.0), kit.px(3.0));
            kit.words("Not sided yet", false, true).with(Modifier::Padding(across, down, across, down))
        }
        Some(p) => kit.nu_text(&plan_words(p), Role::Text, kit.colors.ink, Some(2), TextAlign::Left),
    });
    Node::row(kit.px(8.0), Bias::CENTER, line)
}

/// `3 out · 3 in · “why”`, the reason's first line and no more than sixty letters of it.
fn plan_words(p: &SidePlan) -> String {
    let counts = format!("{} out \u{b7} {} in", p.out.len(), p.into.len());
    if kotlin::is_blank(&p.note) {
        return counts;
    }
    let first = kotlin::lines(&p.note).first().copied().unwrap_or_default();
    let units: Vec<u16> = first.encode_utf16().take(60).collect();
    let more = if kotlin::length(&p.note) > 60 { "\u{2026}" } else { "" };
    format!("{counts} \u{b7} \u{201c}{}{more}\u{201d}", String::from_utf16_lossy(&units))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::CardId;

    #[test]
    fn a_plan_is_said_with_the_first_line_of_its_reason() {
        let plan = |note: &str| SidePlan { out: vec![CardId(1); 3], note: note.into(), ..SidePlan::default() };
        assert_eq!(plan_words(&plan(" ")), "3 out \u{b7} 0 in");
        assert_eq!(plan_words(&plan("why\nmore")), "3 out \u{b7} 0 in \u{b7} \u{201c}why\u{201d}");
        let long = "a".repeat(61);
        let said = format!("3 out \u{b7} 0 in \u{b7} \u{201c}{}\u{2026}\u{201d}", "a".repeat(60));
        assert_eq!(plan_words(&plan(&long)), said);
        assert!(!plan_words(&plan(&"a".repeat(60))).contains('\u{2026}'));
    }
}
