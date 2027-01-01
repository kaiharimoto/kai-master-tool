//! The siding guide a player prints (`pages/GuideExport.kt`): the core's own sheet, gathered from a deck's plans as they stand, its
//! opponents' own plans against it, and its Side Deck across the field. Making it is one of the reader's
//! [`exports`]: the pictures it prints are waited for, and it is written away from the window.

use std::collections::HashMap;
use std::rc::Rc;

use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::siding::deck_siding::{Matchup, SidePlan, Turn};
use neue_core::siding::siding_guide::{self, GuideCard, GuideContent, GuideMatchup, GuidePlan, GuideStyle, GuideTurn};
use neue_core::ydk::deck_qr::Miniz;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::Node;
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;
use skia_safe::Image;

use crate::decklist_pdf;
use crate::parts::known_by;
use crate::reader::exports;
use crate::shell::App;
use crate::webs::{self, Webs};

/// `PICTURE_WIDTH`: how many pixels wide a card is printed.
const PRINTED: i32 = 150;

/// The way to it (`GuideButton`), which says when it is being made.
pub(crate) fn button(kit: &Kit, app: &App, name: &str) -> Node {
    let making = exports::siding(app);
    let style = ActionStyle { primary: true, disabled: making, ..ActionStyle::default() };
    let words = if making { "Making the guide\u{2026}" } else { "Siding guide \u{b7} PDF" };
    kit.action(words, style).pressing(Press::new(name).unless(making, Some("The guide is being made")))
}

/// `deliver(…)`: the guide of the deck `me` made and offered to be kept: against the other decks of `web`, or, for a deck sided on
/// its own, against those its plans are linked to alone. From the Siding page the linked are read in a web too.
pub(crate) fn deliver(app: &mut App, me: &str, linked: bool) {
    if exports::siding(app) {
        return;
    }
    let Some(content) = content(app, me, linked) else { return };
    let style = if app.settings().siding_view == "list" { GuideStyle::List } else { GuideStyle::Art };
    // The number of the picture each card it prints wears.
    let mut worn: HashMap<CardId, i32> = HashMap::new();
    for id in printed(&content, style) {
        if app.builder.cards.by_id(id).is_some() {
            worn.insert(id, app.faces.worn(id.0));
        }
    }
    let name = format!("{} \u{b7} siding guide.pdf", exports::safe(&content.deck_name));
    let wanted = worn.values().copied().collect();
    exports::siding_guide(app, wanted, move |faces| Some((name, write(&content, &worn, faces, style)?)));
}

/// Every card whose picture is printed: the opponents' faces, and in the art's style those of the plans.
fn printed(content: &GuideContent, style: GuideStyle) -> Vec<CardId> {
    let mut out: Vec<CardId> = Vec::new();
    for matchup in &content.matchups {
        out.extend(&matchup.covers);
        if style == GuideStyle::Art {
            let plans = matchup.turns.iter().flat_map(|turn| [&turn.plan, &turn.theirs]).flatten();
            out.extend(plans.flat_map(|plan| plan.out.iter().chain(&plan.into)).map(|card| card.id));
        }
    }
    out
}

fn write(
    content: &GuideContent,
    worn: &HashMap<CardId, i32>,
    faces: &HashMap<i32, Image>,
    style: GuideStyle,
) -> Option<Vec<u8>> {
    let image = |id: CardId| exports::print(faces.get(worn.get(&id)?)?, PRINTED);
    Some(siding_guide::write(content, &decklist_pdf::faces()?, &image, Some(Rc::new(Miniz)), style))
}

/// Everything it prints: every other deck a matchup, written or not yet, so that it is also a list of what is left to do; and
/// every plan against a deck outside them.
pub fn content(app: &App, me: &str, linked: bool) -> Option<GuideContent> {
    let webs = app.held::<Webs>()?;
    // From the Siding page, the field that page stands in; from Format, the web.
    let field = if linked { webs.sided_in(app, me) } else { webs.library().web_of(Some(me)) };
    let (web, me) = (field, webs.deck(me)?);
    // One plan for each opponent: a second one that nobody sides by is not printed beside it.
    let siding = webs.used_in(app, me, web).0;
    let mut opponents = web.map(|web| webs.decks_of(web)).unwrap_or_default();
    if linked {
        let named = |deck: &&StoredDeck| siding.matchups.iter().any(|m| m.deck_id.as_ref() == Some(&deck.entry.id));
        let more: Vec<_> = webs.saved().iter().filter(named).collect();
        for deck in more {
            if opponents.iter().all(|o| o.entry.id != deck.entry.id) {
                opponents.push(deck);
            }
        }
    }
    opponents.retain(|deck| deck.entry.id != me.entry.id);
    let name = |id: CardId| app.builder.cards.by_id(id).map_or_else(|| format!("#{}", id.0), |card| card.name.clone());
    let cards = |ids: &[CardId]| {
        let card = |(id, n)| GuideCard { id, name: name(id), count: i32::try_from(n).unwrap_or(i32::MAX) };
        card_identity::listed(ids, |id| app.builder.cards.by_id(id)).into_iter().map(card).collect()
    };
    let printed = |p: &SidePlan| GuidePlan { out: cards(&p.out), into: cards(&p.into), note: p.note.clone() };
    let turns = |ours: Option<&Matchup>, theirs: Option<&Matchup>| {
        let turn = |turn: Turn| GuideTurn {
            turn,
            plan: ours.map(|m| printed(m.plan(turn))),
            theirs: theirs.map(|m| printed(m.plan(turn.theirs()))),
        };
        Turn::ENTRIES.map(turn).into()
    };
    let against = |o: &StoredDeck| siding.against(Some(&o.entry.id), Some(&o.entry.name));
    let mut matchups: Vec<GuideMatchup> = opponents
        .iter()
        .map(|o| {
            let (ours, answers) = (against(o), webs::siding_of(app, o));
            GuideMatchup {
                name: o.entry.name.clone(),
                share: web.and_then(|web| web.entry(&o.entry.id)?.share),
                note: ours.map(|m| m.note.clone()).unwrap_or_default(),
                covers: known_by(app, o).iter().map(|card| card.id).collect(),
                turns: turns(ours, answers.against(Some(&me.entry.id), Some(&me.entry.name))),
            }
        })
        .collect();
    let said = |m: &&Matchup| m.started();
    let loose = siding.matchups.iter().filter(|m| opponents.iter().all(|o| against(o) != Some(*m)));
    matchups.extend(loose.filter(said).map(|m| GuideMatchup {
        name: m.name.clone(),
        share: None,
        note: m.note.clone(),
        covers: m.covers.clone(),
        turns: turns(Some(m), None),
    }));
    let deck = webs::deck_of(app, me);
    Some(GuideContent {
        deck_name: me.entry.name.clone(),
        web_name: web.map(|web| web.name.clone()).unwrap_or_default(),
        counts: [&deck.main, &deck.extra, &deck.side].map(|cards| cards.len().to_string()).join(" \u{b7} "),
        matchups,
        web_notes: web.map(|web| web.notes.clone()).unwrap_or_default(),
        coverage: webs.covers(app, me, web).guide_lines(name),
    })
}
