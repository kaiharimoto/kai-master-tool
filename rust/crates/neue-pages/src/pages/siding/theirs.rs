//! How the opponent sides against this deck (`TheirPlan`), from their own plan in the web, for the turn that answers the one
//! being sided: what they bring in is what will be faced, so it is large; what they take out is small and dimmed. Under it
//! their deck by its groups.

use neue_core::ai::meta::field_profile::StrategyProfile;
use neue_core::deck::deck_groups_codec;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::prep::pct;
use neue_core::siding::deck_siding::{Turn, counted};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use super::{SIDE_AS, Sheet};
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::field::Field;
use crate::parts;
use crate::webs;

/// How long a name is at least before a strategy is looked for by it, and how many of its cards are drafted.
const LEAST: usize = 3;
const DRAFTED: usize = 6;

/// Their plan, `width` pixels wide.
pub(super) fn plan(sheet: &Sheet<'_>, width: i32) -> Node {
    let kit = sheet.kit;
    let pad = kit.px(16.0);
    let parts = if let Some(theirs) = sheet.model.their_deck() {
        sided(sheet, theirs, width - 2 * pad)
    } else {
        let line = if sheet.model.web.is_some() {
            "Only a deck of this web, or a matchup linked to a decklist, can show its own plan against you."
        } else {
            "Link this matchup to a decklist (Link a decklist, beside its name) to see how it sides against you."
        };
        let mut parts = vec![kit.section("How they side against you"), kit.words(line, false, true)];
        parts.extend(drafted(sheet, width - 2 * pad));
        parts
    };
    Node::column(kit.px(14.0), Bias::START, parts)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(pad, pad, pad, pad))
}

/// What lists of the opponent's name side (`TheirPlan`'s draft), from the field last read: what they keep in their Side
/// Decks, never a plan against this deck.
fn drafted(sheet: &Sheet<'_>, width: i32) -> Vec<Node> {
    let field = sheet.app.held::<Field>().and_then(Field::read);
    let name = sheet.model.name();
    let name = kotlin::trim(&name).to_string();
    let Some(field) = field.filter(|_| kotlin::length(&name) >= LEAST) else { return Vec::new() };
    let all = &field.profile.strategies;
    let near = |s: &&StrategyProfile| {
        kotlin::contains_ignore_case(&s.name, &name) || kotlin::contains_ignore_case(&name, &s.name)
    };
    let found = all.iter().find(|s| kotlin::equals_ignore_case(&s.name, &name)).or_else(|| all.iter().find(near));
    let Some(strategy) = found.filter(|s| !s.side.is_empty()) else { return Vec::new() };
    let side = &strategy.side[..strategy.side.len().min(DRAFTED)];
    let cards: Vec<(CardId, usize)> =
        side.iter().map(|c| (c.card, (c.mean.round_ties_even() as usize).max(1))).collect();
    let line = format!("drafted from {} {} lists' Side Decks", strategy.lists, strategy.name);
    let shares: Vec<String> = side.iter().map(|c| format!("{} {}", sheet.card_name(c.card), pct(c.share))).collect();
    let said = format!("{}. A draft: what those lists side, not how they side against you.", shares.join(" \u{b7} "));
    vec![cards_in(sheet, ("They may bring in", &line), &cards, 3, false, width), sheet.kit.words(&said, false, true)]
}

fn sided(sheet: &Sheet<'_>, theirs: &StoredDeck, width: i32) -> Vec<Node> {
    let (kit, app, model) = (sheet.kit, sheet.app, &sheet.model);
    let name = &theirs.entry.name;
    let siding = webs::siding_of(app, theirs);
    let me = &model.me.entry;
    let turn = model.turn.theirs();
    let plan = siding.against(Some(&me.id), Some(&me.name)).map(|m| m.plan(turn).clone());
    let (mine, back) =
        if model.turn == Turn::First { ("You go first", "They go second") } else { ("You go second", "They go first") };
    let turns = vec![kit.words(mine, true, false), kit.words("\u{2192}", false, false), kit.words(back, false, false)];
    let head = vec![
        kit.label(&format!("How {name} sides against you"), false),
        Node::row(kit.px(8.0), Bias::CENTER, turns),
        kit.words("Follows the turn you are siding.", false, true),
    ];
    let mut parts = vec![Node::column(kit.px(6.0), Bias::START, head)];
    match plan.filter(|p| p.sided() || !kotlin::is_blank(&p.note)) {
        None => {
            parts.push(kit.words(&format!("{name} has no plan against you for this turn yet."), false, true));
            let side = kit.action(&format!("Side as {name}"), ActionStyle::default());
            parts.push(side.pressing(Press::new(SIDE_AS)));
        }
        Some(plan) => {
            let grid = |title: &str, line: &str, cards: &[CardId], across: usize, out: bool| {
                cards_in(sheet, (title, line), &counted(cards), across, out, width)
            };
            parts.push(grid("They bring in", "what you will face", &plan.into, 3, false));
            parts.push(grid("They take out", "less to play around", &plan.out, 4, true));
            if !kotlin::is_blank(&plan.note) {
                parts.push(kit.words(&format!("\u{201c}{}\u{201d}", plan.note), false, false));
            }
        }
    }
    parts.extend(by_group(sheet, theirs));
    parts
}

/// Their deck by its groups, in words: what they play, as they sorted it.
fn by_group(sheet: &Sheet<'_>, theirs: &StoredDeck) -> Vec<Node> {
    let (kit, app) = (sheet.kit, sheet.app);
    let groups = deck_groups_codec::read(webs::extended_of(app, theirs).as_ref()).groups;
    if groups.groups.is_empty() {
        return Vec::new();
    }
    let cards = &app.builder.cards;
    let deck = webs::deck_of(app, theirs);
    let held: Vec<CardId> = deck.main.iter().chain(&deck.extra).copied().collect();
    // By card, whatever printing their list holds.
    let of = |id: CardId| {
        groups.group_of(id).or_else(|| groups.group_of(card_identity::canonical(id, |id| cards.by_id(id))))
    };
    let mut out = vec![
        Node::space().with(Modifier::Height(kit.px(12.0))),
        kit.label(&format!("{}, by its groups", theirs.entry.name), false),
    ];
    for group in groups.ordered() {
        let mut names: Vec<&str> = Vec::new();
        for id in held.iter().filter(|id| of(**id) == Some(group.id.as_str())) {
            if let Some(card) = cards.by_id(*id).filter(|card| !names.contains(&card.name.as_str())) {
                names.push(&card.name);
            }
        }
        let names = if names.is_empty() { "no cards".to_string() } else { names.join(" \u{b7} ") };
        out.push(kit.words(&format!("{} \u{b7} {names}", group.name), false, false));
    }
    out
}

/// Cards in a grid `across` wide (`CardGrid`): a picture for every copy, or in the list's words each card once under it.
fn cards_in(
    sheet: &Sheet<'_>,
    (title, line): (&str, &str),
    cards: &[(CardId, usize)],
    across: usize,
    out: bool,
    width: i32,
) -> Node {
    let (kit, app, art) = (sheet.kit, sheet.app, sheet.art());
    let shown: Vec<(CardId, usize)> =
        if art { cards.iter().flat_map(|(id, n)| std::iter::repeat_n((*id, 1), *n)).collect() } else { cards.to_vec() };
    let gap = kit.px(8.0);
    let mut said = vec![Node::column(0, Bias::START, vec![kit.label(title, false), kit.words(line, false, true)])];
    if shown.is_empty() {
        said.push(kit.words("Nothing", false, true));
    }
    let columns = i32::try_from(across).unwrap_or(1);
    let wide = parts::shares(width - gap * (columns - 1), columns);
    // By name alone where a picture is not to be had: in a square this small none can be read.
    let across_dp = wide.first().map_or(0.0, |width| *width as f32 / kit.density);
    let lacks = |id: &CardId| {
        let card = app.builder.cards.by_id(*id);
        card.is_some_and(|card| app.faces.nameless(Slot::Side(id.0), card, across_dp))
    };
    if cards.iter().filter(|(id, _)| lacks(id)).count() > 0 {
        said.extend(cards.iter().map(|(id, n)| kit.words(&format!("{} \u{d7}{n}", sheet.card_name(*id)), false, out)));
        return Node::column(kit.px(4.0), Bias::START, said);
    }
    for row in shown.chunks(across.max(1)) {
        let cells = row.iter().zip(&wide).map(|((id, n), width)| {
            let width = *width;
            let height = kotlin_round(width as f32 / CARD_RATIO);
            let known = app.builder.cards.by_id(*id);
            let corner = known.and_then(|card| app.builder.plainly(card));
            let dimmed = Shown { dimmed: out, corner, ..Shown::default() };
            let mut cell = vec![match known {
                Some(card) => faces::face(kit, &app.faces, Slot::Side(card.id.0), card, width, height, dimmed),
                None => Node::space().with(Modifier::Width(width)).with(Modifier::Height(height)),
            }];
            if !art {
                let ink = if out { kit.colors.quiet } else { kit.colors.ink };
                let said = format!("\u{d7}{n} {}", sheet.card_name(*id));
                cell.push(kit.nu_text(&said, Role::Label, ink, Some(3), TextAlign::Left));
            }
            Node::column(kit.px(4.0), Bias::START, cell).with(Modifier::Width(width))
        });
        said.push(Node::row(gap, Bias::START, cells.collect()));
    }
    Node::column(gap, Bias::START, said)
}
