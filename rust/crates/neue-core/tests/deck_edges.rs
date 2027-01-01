//! What no kept answer held of a deck's rules, its groups and its history: each was a small mistake planted in the code that every lane let
//! through (`tools/mistakes`, 31 December 2026). Every card is made up.

use neue_core::deck::card_marks::CardFailures;
use neue_core::deck::deck_dependents::{self, Of};
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::deck_history;
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::deck_statistics::DeckStatistics;
use neue_core::deck::deck_validator::{self, DeckValidation, IssueSeverity};
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::deck::{genesys_rules, legality};
use neue_core::model::card::{Attribute, Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::model::unknown_card;
use neue_core::search::card_filter::MonsterFrame;
use neue_core::search::effect_kinds::{self, EffectKind};
use neue_core::search::search_query::SearchQuery;

const TODAY: &str = "2026-12-31";

/// The `n`th made-up monster, out in both regions.
fn card(n: i32) -> Card {
    Card {
        id: CardId(900_000_000 + n),
        name: format!("Lantern {n}"),
        type_name: "Effect Monster".into(),
        frame_type: "effect".into(),
        formats: vec!["TCG".into(), "OCG".into()],
        tcg_date: Some("2020-01-01".into()),
        ocg_date: Some("2020-01-01".into()),
        ..Card::default()
    }
}

/// `count` cards of the pool, three of each.
fn ids(count: usize) -> Vec<CardId> {
    (0..count).map(|i| CardId(900_000_001 + i32::try_from(i / 3).expect("few"))).collect()
}

fn errors(v: &DeckValidation) -> Vec<&str> {
    v.issues.iter().filter(|i| i.severity == IssueSeverity::Error).map(|i| i.message.as_str()).collect()
}

fn checked(deck: &Deck, pool: &[Card]) -> DeckValidation {
    deck_validator::validate(deck, |id| pool.iter().find(|c| c.id == id), Format::Tcg, Some(TODAY), None)
}

/// A deck as large as it may be is legal, and one card more is not; forty is no word of advice, and forty-one is.
#[test]
fn a_deck_may_be_as_large_as_its_largest() {
    let pool: Vec<Card> = (1..30).map(card).collect();
    let main = |n: usize| checked(&Deck::default().with(DeckSection::Main, ids(n)), &pool);
    assert!(errors(&main(60)).is_empty(), "{:?}", main(60).issues);
    assert_eq!(errors(&main(61)), ["Main Deck has 61 cards, maximum is 60."]);
    assert!(main(40).issues.is_empty(), "{:?}", main(40).issues);
    assert_eq!(main(41).issues.len(), 1, "that forty is best: {:?}", main(41).issues);
}

/// Of a number the card list does not know nobody can say where it goes: anywhere.
#[test]
fn a_number_nobody_knows_goes_anywhere() {
    let unknown = unknown_card::of(CardId(900_009_999), DeckSection::Main);
    for section in DeckSection::ENTRIES {
        assert!(deck_validator::section_accepts(&unknown, section), "{section:?}");
    }
    assert!(!deck_validator::section_accepts(&card(1), DeckSection::Extra));
}

/// Fifteen is a whole Side Deck.
#[test]
fn a_side_deck_of_fifteen_is_whole() {
    let pool: Vec<Card> = (1..40).map(card).collect();
    let deck = Deck::default().with(DeckSection::Main, ids(40));
    let side = |n: usize| (0..n).map(|i| CardId(900_000_020 + i32::try_from(i).expect("few"))).collect::<Vec<_>>();
    assert!(errors(&checked(&deck.with(DeckSection::Side, side(15)), &pool)).is_empty());
    assert_eq!(
        errors(&checked(&deck.with(DeckSection::Side, side(16)), &pool)),
        ["Side Deck has 16 cards, maximum is 15."]
    );
}

/// What is wrong is said once: of a number nobody knows however many copies there are, and of a card that can be in no deck without a
/// word about when it comes out.
#[test]
fn one_fault_is_said_once() {
    let mut pool: Vec<Card> = (1..20).map(card).collect();
    let unknown = CardId(900_009_999);
    let main = [ids(40), vec![unknown; 3]].concat();
    let said = checked(&Deck::default().with(DeckSection::Main, main), &pool);
    assert_eq!(errors(&said), ["Passcode 900009999 is not in the card database."]);
    let token = Card { frame_type: "token".into(), tcg_date: Some("2027-05-01".into()), ..card(77) };
    pool.push(token.clone());
    let main = [ids(40), vec![token.id]].concat();
    let said = checked(&Deck::default().with(DeckSection::Main, main), &pool);
    assert_eq!(errors(&said), ["Lantern 77 cannot be included in a deck."]);
}

/// A deck that costs what Genesys allows, and no more, is legal; one point is "1 point".
#[test]
fn a_genesys_deck_may_cost_its_cap() {
    let pool: Vec<Card> = (1..30).map(|n| Card { genesys_points: Some(i32::from(n == 1) * 5), ..card(n) }).collect();
    let deck = Deck::default().with(DeckSection::Main, ids(40));
    let cards = |id: CardId| pool.iter().find(|c| c.id == id);
    let costs = |cap: i32| {
        let rules = DeckRules { genesys_cap: Some(cap), ..DeckRules::default() };
        (errors(&rules.validate(&deck, cards, TODAY)).len(), genesys_rules::check(&deck, cards, cap))
    };
    let (faults, at) = costs(15);
    assert_eq!((faults, at.points, at.legal(), at.over()), (0, 15, true, 0));
    assert!(at.problems.is_empty(), "{:?}", at.problems);
    let (faults, past) = costs(14);
    assert_eq!((faults, past.legal(), past.over(), past.problems.len()), (1, false, 1, 1));
    let rules = DeckRules { genesys_cap: Some(100), ..DeckRules::default() };
    let words = |points: i32| rules.standing(&Card { genesys_points: Some(points), ..card(1) }, TODAY).words;
    assert_eq!([words(0), words(1), words(2)], ["Genesys · 0 points", "Genesys · 1 point", "Genesys · 2 points"]);
}

/// Of a card with no release data nothing is known, whatever else is said of it: it is never called illegal.
#[test]
fn what_nobody_knows_of_a_release_is_unknown() {
    let bare = Card { formats: Vec::new(), absent_from: ["TCG".to_string()].into(), ..card(1) };
    assert_eq!(legality::release(&bare, Format::Tcg, Some(TODAY)), legality::Release::Unknown);
    assert_eq!(legality::problem(&bare, Format::Tcg, Some(TODAY)), None);
    for (text, is) in [("2026-12-31", true), ("2026-12-3x", false), ("2026/12/31", false), ("----------", false)] {
        assert_eq!(legality::is_date(text), is, "{text}");
    }
}

/// The dated list goes by its own name, with no more of it than says which it is.
#[test]
fn a_list_goes_by_its_name() {
    let of = |name: &str| DeckRules { list_name: Some(name.into()), ..DeckRules::default() }.list_word();
    assert_eq!(of("October 2026 Lists of the TCG"), "October 2026 list");
    assert_eq!(of("October 2026"), "October 2026 list");
    assert_eq!(of("Our Listing"), "Our Listing list");
}

fn grouped(assigned: &[(i32, &str)]) -> DeckGroups {
    let group = |id: &str, order: i32| DeckGroup { id: id.into(), name: id.into(), color: order, order };
    DeckGroups {
        groups: vec![group("a", 0), group("b", 1)],
        assignments: assigned.iter().map(|(n, of)| (CardId(*n), (*of).to_string())).collect(),
        fitted: Vec::new(),
    }
}

/// The same cards in the same groups are the same groups, in whatever order they were put there, and nothing else is.
#[test]
fn groups_are_known_by_who_is_in_them() {
    let one = grouped(&[(1, "a"), (2, "b")]);
    assert_eq!(one, grouped(&[(2, "b"), (1, "a")]));
    for other in [
        grouped(&[(1, "a")]),
        grouped(&[(1, "a"), (2, "a")]),
        grouped(&[(1, "a"), (3, "b")]),
        grouped(&[(1, "a"), (2, "b"), (3, "b")]),
        DeckGroups { fitted: vec![CardId(1)], ..one.clone() },
        DeckGroups { groups: one.groups[..1].to_vec(), ..one.clone() },
    ] {
        assert_ne!(one, other);
    }
}

/// Another printing takes its card's group: once, however often it is asked, and never one that is there no more.
#[test]
fn a_printing_takes_the_group_of_its_card() {
    let canonical = |id: CardId| CardId(id.0 % 100);
    let one = grouped(&[(1, "a"), (2, "gone")]);
    let spread = one.projected_onto(&[CardId(101), CardId(101), CardId(1), CardId(102)], canonical);
    assert_eq!(spread.assignments, [(1, "a"), (2, "gone"), (101, "a")].map(|(n, of)| (CardId(n), of.to_string())));
    assert_eq!(spread.projected_onto(&[CardId(101), CardId(1)], canonical).assignments, spread.assignments);
}

/// A group being made stands last among the others while it is, with its cards, and has a name before it is given one.
#[test]
fn a_group_being_made_is_shown_last() {
    let groups = grouped(&[(1, "a"), (2, "b")]);
    let mut draft = GroupDraft { editing: None, name: "  ".into(), color: 4, selection: Vec::new() };
    draft.toggle(&[CardId(2), CardId(3)]);
    let shown = draft.shown(&groups);
    let last = shown.ordered().last().copied().cloned().expect("a group");
    assert_eq!((last.name.as_str(), last.color, shown.groups.len()), ("New group", 4, 3));
    for (id, of) in [(1, "a"), (2, last.id.as_str()), (3, last.id.as_str())] {
        assert_eq!(shown.group_of(CardId(id)), Some(of), "{id}");
    }
    draft.name = "Hand traps".into();
    assert_eq!(draft.shown(&groups).ordered().last().expect("a group").name, "Hand traps");
}

/// Another artwork of a card that comes in where the first went out of another part of the deck is a move, and no change of artwork.
#[test]
fn another_artwork_in_another_part_of_the_deck_is_a_move() {
    let name = |id: CardId| (id.0 < 900_000_003).then(|| "Lantern Keeper".to_string());
    let (one, other) = (CardId(900_000_001), CardId(900_000_002));
    let told = |after: &Deck| {
        let before = Deck::default().with(DeckSection::Main, vec![one]);
        deck_history::describe(&before, after, false, false, false, name)
    };
    assert_eq!(told(&Deck::default().with(DeckSection::Side, vec![other])), "Moved Lantern Keeper to side");
    assert_eq!(told(&Deck::default().with(DeckSection::Main, vec![other])), "Another artwork of Lantern Keeper");
}

/// The attributes stand as the game counts them, and the archetypes with the most cards first.
#[test]
fn a_decks_figures_stand_in_their_order() {
    let every = [
        Attribute::Divine,
        Attribute::Wind,
        Attribute::Fire,
        Attribute::Water,
        Attribute::Earth,
        Attribute::Light,
        Attribute::Dark,
    ];
    let of = |n: usize| if n == 0 { "Reed" } else { "Loom" };
    let pool: Vec<Card> = every
        .iter()
        .enumerate()
        .map(|(i, a)| Card { attribute: *a, archetype: Some(of(i).into()), ..card(1 + i32::try_from(i).expect("few")) })
        .collect();
    let deck = Deck::default().with(DeckSection::Main, pool.iter().map(|c| c.id).collect());
    let figures = DeckStatistics::of(&deck, |id| pool.iter().find(|c| c.id == id), DeckSection::Main);
    let stands: Vec<Attribute> = figures.by_attribute.iter().map(|(a, _)| *a).collect();
    assert_eq!(stands, every.into_iter().rev().collect::<Vec<_>>());
    assert_eq!(figures.by_archetype, [("Loom".to_string(), 6), ("Reed".to_string(), 1)]);
}

/// A monster that is a Pendulum too is found by either word.
#[test]
fn a_pendulum_is_what_else_it_is() {
    for (kind, frame) in [
        (MonsterFrame::Ritual, "ritual_pendulum"),
        (MonsterFrame::Fusion, "fusion_pendulum"),
        (MonsterFrame::Synchro, "synchro_pendulum"),
        (MonsterFrame::Xyz, "XYZ_pendulum"),
    ] {
        let of = Card { frame_type: frame.into(), ..card(1) };
        assert!(kind.matches(&of) && MonsterFrame::Pendulum.matches(&of), "{frame}");
        assert!(!kind.matches(&Card { type_name: "Spell Card".into(), ..of }), "{frame}, on a Spell");
    }
}

/// How far apart the two halves of an effect may stand to be one: a hundred letters for a return to the hand, sixty for damage.
#[test]
fn an_effects_halves_may_stand_so_far_apart() {
    let does =
        |kind: EffectKind, text: String| effect_kinds::of(&Card { description: text, ..card(1) }).contains(&kind);
    for (far, is) in [(100, true), (101, false)] {
        assert_eq!(does(EffectKind::Bounce, format!("return{}to the hand", " ".repeat(far))), is, "{far}");
    }
    for (far, is) in [(60, true), (61, false)] {
        let text = format!("inflict{}damage to your opponent", " ".repeat(far));
        assert_eq!(does(EffectKind::Burn, text), is, "{far}");
    }
}

/// Two decks fail alike whatever order their cards were found in.
#[test]
fn failures_are_alike_by_card_and_words() {
    let pool: Vec<Card> = (1..4).map(|n| Card { frame_type: "token".into(), ..card(n) }).collect();
    let of = |ids: &[i32]| {
        let main = ids.iter().map(|n| CardId(900_000_000 + n)).collect();
        let deck = Deck::default().with(DeckSection::Main, main);
        CardFailures::of_validation(&checked(&deck, &pool), |id| pool.iter().find(|c| c.id == id))
    };
    assert_eq!(of(&[1, 2]), of(&[2, 1]));
    assert_ne!(of(&[1, 2]), of(&[1, 3]));
    assert_ne!(of(&[1, 2]), of(&[1]));
}

/// In Genesys the region is the TCG whatever was chosen before it, and what the rules have to say of themselves is said there too.
#[test]
fn genesys_is_the_tcgs_and_says_its_note() {
    let rules = DeckRules {
        format: Format::Ocg,
        genesys_cap: Some(100),
        note: Some("The list of that day is not here.".into()),
        ..DeckRules::default()
    };
    let abroad = Card { formats: vec!["OCG".into()], absent_from: ["TCG".to_string()].into(), ..card(1) };
    assert_eq!(rules.standing(&abroad, TODAY).words, "Not in the TCG");
    let v = rules.validate(&Deck::default(), |_| None, TODAY);
    assert!(v.issues.iter().any(|i| i.message == "The list of that day is not here."), "{:?}", v.issues);
}

/// A card whose last copy went is told of for one use alone, whichever it is, and six names are all said.
#[test]
fn any_use_of_a_card_is_a_use() {
    let none = Of { card: card(1), combos: Vec::new(), plays: Vec::new(), boards: 0 };
    assert!(!none.any());
    let names = |n: usize| (1..=n).map(|i| format!("Line {i}")).collect::<Vec<_>>();
    let (combo, play) = (Of { combos: names(1), ..none.clone() }, Of { plays: names(1), ..none.clone() });
    assert!(combo.any() && play.any() && Of { boards: 1, ..none.clone() }.any());
    let said = |n: usize| deck_dependents::report(&[Of { plays: names(n), ..none.clone() }]);
    assert!(said(6).ends_with("Line 6)") && said(7).ends_with("Line 6, \u{2026})"), "{}", said(7));
    assert!(!said(1).contains("combos:"), "{}", said(1));
}

/// "Draws" is a draw only of cards.
#[test]
fn a_draw_is_of_cards() {
    let draws =
        |text: &str| effect_kinds::of(&Card { description: text.into(), ..card(1) }).contains(&EffectKind::Draw);
    assert!(draws("Your opponent draws 1 card.") && draws("Draw 2 cards."));
    assert!(!draws("When the night draws near: gain 100 LP."));
}

/// A quotation still open is what is being typed, so the bare word before it is whole.
#[test]
fn a_word_before_an_open_quotation_is_whole() {
    let query = SearchQuery::parse("text:keep \"reed lan");
    assert_eq!((query.partial.as_deref(), query.words.as_slice()), (None, ["keep".to_string()].as_slice()));
}
