//! The side column's card part (`Inspector.kt`'s `CardPart`, `docs/neue-ui/LAYOUT.md` §3): the card under the pointer
//! or the selected one, 140 wide at the column's edge with its copies and artwork beside it, its name, kind, standing and
//! figures under it, then its text, and the folds after: what it is filed under (`CardTags`), the copies in the deck
//! (`Copies`, `CardWorth`) and its artwork (`ArtSwitch`). With no card read, what the part is for, in words.

use neue_core::ai::meta::strategy_ratios;
use neue_core::duel::effects::fx_asks::INSPECTOR;
use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_words;
use neue_core::kotlin;
use neue_core::model::card::{Attribute, Card, CardCategory};
use neue_core::model::card_art;
use neue_core::model::card_identity;
use neue_core::model::deck::DeckSection;
use neue_core::model::unknown_card;
use neue_core::search::card_filter::CardFilter;
use neue_core::shootout::model::ratings::Estimate;
use neue_core::shootout::model::trial::Stratum;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::art_crop::ArtCrop;
use crate::art_library;
use crate::builder::{BuilderState, CARD_RATIO, CARD_SCROLL, SCROLL_REACH, flow, section_word};
use crate::faces::{self, Faces, Shown, Slot};
use crate::groups;
use crate::lists;
use crate::offline;
use crate::own_art::{self, Artwork};
use crate::pages;
use crate::questions;
use crate::shell::{App, Drawn, Menu, Row, choosing, keys};

/// `CARD_PART_CARD`: the card part's card, its words standing from 16 past it.
const CARD: f32 = 140.0;

/// `attributeWords`: an attribute as the inspector says it.
pub(crate) fn attribute_words(a: Attribute) -> &'static str {
    match a {
        Attribute::Dark => "Dark",
        Attribute::Light => "Light",
        Attribute::Earth => "Earth",
        Attribute::Water => "Water",
        Attribute::Fire => "Fire",
        Attribute::Wind => "Wind",
        Attribute::Divine => "Divine",
        Attribute::Unknown => "Unknown",
    }
}

/// `Words.percent`: a whole percentage with its sign, `>99%` and `<1%` at the ends.
pub(crate) fn percent(p: f64) -> String {
    let bare = groups::pct_bare(p);
    if bare == "--" { bare } else { format!("{bare}%") }
}

/// `DeckStatistics.openingHandOdds`: the chance of at least one of `copies` in a `hand`-card hand from `size` cards.
fn opening_hand_odds(copies: usize, size: usize, hand: usize) -> f64 {
    if copies == 0 || size == 0 || hand == 0 {
        return 0.0;
    }
    if copies >= size || hand >= size {
        return 1.0;
    }
    let mut none = 1.0_f64;
    for i in 0..hand {
        none *= (size - copies - i) as f64 / (size - i) as f64;
        if none <= 0.0 {
            return 1.0;
        }
    }
    1.0 - none
}

/// Words in a role, at most `lines` of them.
fn lines(kit: &Kit, text: &str, role: Role, quiet: bool, lines: usize) -> Node {
    let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(text, role, colour, Some(lines), TextAlign::Left)
}

/// A label over its value (`Column { Label; Words }`).
fn figure(kit: &Kit, label: &str, value: &str) -> Node {
    Node::column(0, Bias::START, vec![kit.label(label, false), lines(kit, value, Role::Text, false, 1)])
}

/// `Fold`: a section of the part with its name over it and `−` while it is open, and what it holds under it; `+` and nothing
/// while a press on its name keeps it shut.
fn fold(kit: &Kit, state: &BuilderState, (title, key): (&str, &str), content: impl FnOnce() -> Node) -> Node {
    let unit = tokens().grid.unit as f32;
    let open = !state.prefs.folded.iter().any(|shut| shut == key);
    let mark = kit.label(if open { "\u{2212}" } else { "+" }, true);
    let press = Press::new(format!("{FOLD}{key}")).caption(if open { "Fold" } else { "Unfold" });
    // Kotlin's head is pressed on its line alone, under the paper over it.
    let head = Node::row(0, Bias::CENTER, vec![kit.label(title, false).weighted(1.0, true), mark])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Height(kit.px(tokens().grid.line as f32)))
        .outside(vec![Modifier::Padding(0, kit.px(unit * 3.0), 0, 0), Modifier::Press(press)]);
    if !open {
        return Node::column(0, Bias::START, vec![head]).with(Modifier::FillMaxWidth);
    }
    let content = content();
    let body = Node::stack((Bias::START, Bias::START), vec![content])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(0, 0, 0, kit.px(unit * 2.0)));
    Node::column(0, Bias::START, vec![head, body]).with(Modifier::FillMaxWidth)
}

/// `Amount`: `−  3  +` for a count of copies, each glyph read by what it does and pressed as `name` and its sign.
fn amount(kit: &Kit, name: &str, count: usize, max: usize) -> Node {
    let line = kit.px(tokens().grid.line as f32);
    let value = kit.nu_text(&count.to_string(), Role::Text, kit.colors.ink, Some(1), TextAlign::Center);
    Node::row(
        0,
        Bias::CENTER,
        vec![
            kit.glyph("\u{2212}", count == 0, false).pressing(
                Press::labelled(format!("{name}:less"), "Remove one").unless(count == 0, Some("None to remove")),
            ),
            value.with(Modifier::WidthIn(line, INFINITY)),
            kit.glyph("+", count >= max, false).pressing(
                Press::labelled(format!("{name}:more"), "Add one").unless(count >= max, Some("No more allowed")),
            ),
        ],
    )
}

/// `Copies`: the copies in the deck against the card's limit, a stepper for each section it can go in, the chance of
/// opening it, and the group it is in. What of it is pressed is called `own` and its part, as in [`chose`].
pub(crate) fn copies(kit: &Kit, state: &BuilderState, own: &str, card: &Card) -> Node {
    let unit = tokens().grid.unit as f32;
    let home = card.required_section();
    let limit = state.rules().copy_limit(card);
    let total = state.copies_in_deck(card);
    let mut children = vec![Node::row(
        0,
        Bias::CENTER,
        vec![
            kit.label("Copies in the deck", false).weighted(1.0, true),
            kit.nu_text(
                &format!("{total} of {limit}"),
                if total > limit { Role::TextMedium } else { Role::Text },
                kit.colors.ink,
                Some(1),
                TextAlign::Left,
            ),
        ],
    )];
    for section in [home, DeckSection::Side] {
        let count = state.copies_in(card, section);
        let max = (count + limit).saturating_sub(total).max(count).min(3);
        children.push(Node::row(
            0,
            Bias::CENTER,
            vec![
                kit.words(&format!("{} deck", section.display_name()), false, false).weighted(1.0, true),
                amount(kit, &format!("{own}copies:{}", section_word(section)), count, max),
            ],
        ));
    }
    // Every printing of the card is a copy you can draw.
    let printings = card.passcodes();
    let in_main = state.deck.main.iter().filter(|id| printings.contains(id)).count();
    let size = state.deck.main.len();
    if home == DeckSection::Main && in_main > 0 && size > 0 {
        children.push(kit.words(
            &format!(
                "Opening hand in {size} {} \u{b7} {} going first \u{b7} {} going second",
                if size == 1 { "card" } else { "cards" },
                percent(opening_hand_odds(in_main, size, 5)),
                percent(opening_hand_odds(in_main, size, 6)),
            ),
            false,
            false,
        ));
    }
    let groups = &state.groups.groups;
    if !groups.groups.is_empty() {
        let current = groups::group_of(groups, card.id)
            .and_then(|id| groups.groups.iter().find(|g| g.id == id))
            .map_or("No group".to_string(), |g| g.name.clone());
        let press = Press::new(format!("{own}group")).caption("Choose the group");
        let menu = kit.choice_menu(&current).outside(vec![Modifier::Describes("group".into()), Modifier::Press(press)]);
        children.push(Node::row(
            kit.px(unit * 3.0),
            Bias::CENTER,
            vec![kit.label("Group", false).weighted(1.0, true), menu],
        ));
    }
    Node::column(kit.px(unit * 3.0), Bias::START, children).with(Modifier::FillMaxWidth)
}

/// The column's own Hide, wherever its first line ends.
pub(crate) fn hidden(kit: &Kit) -> Node {
    let press = Press::new(HIDE)
        .caption("Hide the card's details")
        .tip("Hide the card's details", keys(DeskAction::ToggleInspector).as_deref());
    kit.action("Hide", ActionStyle::default()).pressing(press)
}

/// The side column put away.
pub const HIDE: &str = "column:hide";

/// The side column's card part (`CardPart`), `width` pixels wide, the column's Hide at the end of its first line when it
/// holds the card alone.
pub fn card_part(kit: &Kit, state: &BuilderState, faces: &Faces, width: i32, hide: bool) -> Node {
    let grid = tokens().grid;
    let unit = grid.unit as f32;
    let mut children = Vec::new();
    if hide {
        children.push(
            Node::row(0, Bias::CENTER, vec![Node::space().weighted(1.0, true), hidden(kit)])
                .with(Modifier::FillMaxWidth)
                .outside(vec![state.zen.quiet()]),
        );
    }
    match state.read() {
        None => {
            let empty = desk_words::inspector_empty(state.form.touch());
            let says = [kit.title("Nothing here.", false), kit.words(empty, false, true)];
            children.extend(says.map(|words| words.outside(vec![state.zen.quiet()])));
        }
        Some(card) if unknown_card::holds(&card) => {
            children.push(unknown(kit, state, INSPECT, &card).outside(vec![state.zen.quiet()]));
        }
        Some(card) => children.extend(read(kit, state, faces, &card, width)),
    }
    // `fillMaxSize().verticalScroll(…)`: what the card says laid out whole, the column's height of it shown.
    Node::column(kit.px(unit * 2.0), Bias::START, children)
        .with(Modifier::Named(CARD_SCROLL.into()))
        .with(Modifier::FillMaxSize)
        .with(Modifier::VerticalScrolled(kit.px(SCROLL_REACH), state.scrolled.get().card))
        .outside(vec![state.zen.away()])
}

/// `UnknownRead`: a number the card list does not know: the number, why it is one, the card list fetched anew, and its copies.
pub(crate) fn unknown(kit: &Kit, state: &BuilderState, own: &str, card: &Card) -> Node {
    let words = if state.fetching { "Updating cards" } else { "Update cards" };
    let press = Press::new(format!("{own}{UPDATE}")).unless(state.fetching, Some("Asking YGOPRODeck"));
    let said = vec![
        heading(kit, state, card, false),
        kit.words(&card.description, false, false),
        kit.action(words, ActionStyle { disabled: state.fetching, ..ActionStyle::default() })
            .pressing(press)
            .outside(vec![kit.flush_start()]),
        copies(kit, state, own, card),
    ];
    Node::column(kit.px(16.0), Bias::START, said).with(Modifier::FillMaxWidth)
}

/// The card list fetched anew, beside a number it does not know.
const UPDATE: &str = "update-cards";

/// What the part says of `card`, in its order.
fn read(kit: &Kit, state: &BuilderState, faces: &Faces, card: &Card, column: i32) -> Vec<Node> {
    let unit = tokens().grid.unit as f32;
    let width = kit.px(CARD);
    // `aspectRatio(CARD_RATIO)`: the height that goes with the width, rounded.
    let height = kotlin_round(width as f32 / CARD_RATIO);
    let shown = Shown { corner: state.corner(&state.marks(), card, None), shines: true, ..Shown::default() };
    let face = faces::face(kit, faces, Slot::Inspector, card, width, height, shown);
    let art = state.artworks.get(&card.id.0).copied().unwrap_or_else(|| Artwork::printed(card));
    let beside = Node::column(
        kit.px(unit * 2.0),
        Bias::START,
        vec![
            figure(
                kit,
                "Copies in the deck",
                &format!("{} of {}", state.copies_in_deck(card), { state.rules().copy_limit(card) }),
            ),
            figure(kit, "Artwork", &format!("{} / {}", art.at, art.of)),
        ],
    )
    .outside(vec![state.zen.quiet(), Modifier::Padding(kit.px(tokens().grid.gutter as f32), 0, 0, 0)]);
    let mut kind: Vec<String> = Vec::new();
    if let Some(race) = card.race.as_ref().filter(|r| !kotlin::is_blank(r)) {
        kind.push(race.clone());
    }
    if card.attribute != Attribute::Unknown {
        kind.push(attribute_words(card.attribute).to_string());
    }
    if let Some(level) = card.level {
        kind.push(format!("{}{level}", if card.frame_type.contains("xyz") { "Rank " } else { "Level " }));
    }
    if let Some(link) = card.link_value {
        kind.push(format!("Link {link}"));
    }
    if kind.is_empty() {
        kind.push(card.type_name.clone());
    }
    let rules = state.rules();
    let standing = rules.standing(card, &state.today);
    let mut says = vec![
        lines(kit, &card.name, Role::Text, false, 3),
        lines(kit, &kind.join(" \u{b7} "), Role::Label, false, 2),
        lines(kit, &standing.words, Role::Label, !standing.blocked, 2),
    ];
    if card.category() == CardCategory::Monster {
        let figure = |v: Option<i32>| v.map_or("?".to_string(), |v| v.to_string());
        let mut numbers = vec![format!("ATK {}", figure(card.atk))];
        if card.link_value.is_none() {
            numbers.push(format!("DEF {}", figure(card.def)));
        }
        says.push(lines(kit, &numbers.join("  "), Role::Text, false, 1));
    }
    let text = if kotlin::is_blank(&card.description) { "No card text." } else { &card.description };
    let art = artwork(kit, state, card, art);
    let mut folds = vec![
        fold(kit, state, ("Details", "details"), || tags(kit, INSPECT, card, column)),
        fold(kit, state, ("In the deck", "deck"), || in_the_deck(kit, state, card)),
    ];
    let written = state.effect.as_ref().and_then(|w| w.of(&state.cards, card));
    folds.extend(
        written.map(|w| fold(kit, state, ("Effect as code", "effects"), || w.node(kit, &state.cards, card, INSPECTOR))),
    );
    folds.push(fold(kit, state, ("Artwork", "art"), || art));
    // In zen the card stays a moment longer than what is written about it.
    let quiet = |node: Node| node.outside(vec![state.zen.quiet()]);
    vec![
        Node::row(0, Bias::START, vec![face, beside]),
        quiet(Node::column(kit.px(unit), Bias::START, says)),
        quiet(kit.words(text, false, false).outside(vec![choosing::chooses_of(
            kit,
            state.chosen.as_ref(),
            format!("{INSPECT}words:{}", card.id.0),
        )])),
        Node::column(0, Bias::START, folds)
            .outside(vec![state.zen.quiet(), Modifier::Padding(0, kit.px(unit * 2.0), 0, 0)]),
    ]
}

/// What a card is filed under, each a question (`CardTags`): its race, its attribute and its archetype, a press on one
/// searching the pool by it.
pub(crate) fn tags(kit: &Kit, own: &str, card: &Card, width: i32) -> Node {
    let tag = |part: &str, words: &str| {
        kit.tag(words, false, None).pressing(Press::new(format!("{own}{part}")).caption("Search"))
    };
    let mut tags = Vec::new();
    tags.extend(card.race.as_ref().map(|race| tag("race", race)));
    if card.category() == CardCategory::Monster {
        tags.push(tag("attribute", attribute_words(card.attribute)));
    }
    tags.extend(card.archetype.as_ref().map(|archetype| tag("archetype", archetype)));
    Node::column(kit.px(12.0), Bias::START, vec![flow(kit.px(6.0), width, tags)])
}

/// The card in this deck: its copies, the deck's questions at a copy fewer and one more, and what it is worth (`CardWorth`):
/// how the field plays it, the cards like it, its history on the lists, Shootout's numbers for it, and the 41st card's
/// paired run, offered while the Main Deck holds one or two copies.
fn in_the_deck(kit: &Kit, state: &BuilderState, card: &Card) -> Node {
    let mut worth = vec![copies(kit, state, INSPECT, card)];
    worth.extend(questions::in_this_deck(kit, state, card));
    worth.extend(of_the_field(state, card).map(|line| kit.words(&line, false, false)));
    worth.push(kit.action("Cards like this", ActionStyle::default()).pressing(Press::new(format!("{INSPECT}like"))));
    worth.extend(state.on_the_lists(card).map(|line| kit.words(&format!("On the lists: {line}"), false, false)));
    if card.required_section() == DeckSection::Main {
        let lookup = |id| state.cards.by_id(id);
        let canonical = card_identity::canonical(card.id, lookup);
        let held = state.deck.main.iter().filter(|id| card_identity::canonical(**id, lookup) == canonical).count();
        let more = (1..=2).contains(&held).then(|| {
            kit.action("One more copy, on the same hands", ActionStyle::default())
                .pressing(Press::new(format!("{INSPECT}one-more")))
        });
        let judged = state.judged.as_ref().map(|judged| judged_worth(kit, judged, canonical.0)).unwrap_or_default();
        worth.push(Node::column(kit.px(6.0), Bias::START, judged.into_iter().chain(more).collect()));
    }
    Node::column(kit.px(16.0), Bias::START, worth)
}

/// What the presses of the side column's card begin with; the card opened large and the pop-out have words of their own.
pub(crate) const INSPECT: &str = "inspect:";
/// A fold of it, open or shut.
const FOLD: &str = "inspect:fold:";

/// Something of a card read beside the deck pressed: `name` begins with `own`. Whether it was one of them.
pub(crate) fn chose(app: &mut App, drawn: &Drawn<'_>, (own, name): (&str, &str), card: &Card) -> bool {
    let art = match name {
        ART_BACK => Some(-1),
        ART_ON => Some(1),
        _ => None,
    };
    if let Some(by) = art {
        own_art::step(app, card, by);
        return true;
    }
    let part = match (name, name.strip_prefix(own)) {
        (ART_REMOVE, _) => {
            own_art::ask_remove(app, card);
            return true;
        }
        (ART_AGAIN, _) => {
            art_library::again(app, card);
            return true;
        }
        (ART_OWN, _) => {
            ArtCrop::open(app, card, None);
            return true;
        }
        (_, Some(part)) => part,
        (_, None) => return false,
    };
    // A question asked of the pool: the card's own word for it, and nothing else asked.
    let by = match part {
        "race" => card.race.is_some().then(|| CardFilter::of_type(card, CardFilter::NONE.format)),
        "attribute" => Some(CardFilter { attributes: vec![card.attribute], ..CardFilter::NONE }),
        "archetype" => card.archetype.clone().map(|name| CardFilter { archetypes: vec![name], ..CardFilter::NONE }),
        _ => None,
    };
    if let Some(filter) = by {
        app.builder.set_filter(filter);
        return true;
    }
    match part {
        UPDATE => offline::update(app),
        "group" => app.menu = Some(group_menu(app, drawn.under_choice(name), card)),
        "like" => {
            let state = &app.builder;
            let find = |id| state.cards.by_id(id);
            let canonical = card_identity::canonical(card.id, find);
            let every = [&state.deck.main, &state.deck.extra, &state.deck.side];
            let held = every.into_iter().flatten().any(|id| card_identity::canonical(*id, find) == canonical);
            lists::show_like(app, vec![card.clone()], format!("Like {}", card.name), held.then_some(card));
        }
        "one-more" => pages::compare_change(app, DeckChange { out: None, into: Some(card.id.0), copies: 1 }),
        _ => {
            if let Some(key) = part.strip_prefix("fold:") {
                let folded = &mut app.builder.prefs.folded;
                match folded.iter().position(|shut| shut == key) {
                    Some(at) => drop(folded.remove(at)),
                    None => folded.push(key.to_string()),
                }
                return true;
            }
            let Some((place, sign)) = part.strip_prefix("copies:").and_then(|part| part.split_once(':')) else {
                return false;
            };
            let sections = [DeckSection::Main, DeckSection::Extra, DeckSection::Side];
            let Some(section) = sections.into_iter().find(|s| section_word(*s) == place) else { return false };
            let count = app.builder.copies_in(card, section) as i32;
            app.builder.set_count(card, section, if sign == "more" { count + 1 } else { count - 1 });
        }
    }
    true
}

/// The group a card is in, chosen (`Choice.menu`): none, or each by its name.
fn group_menu(app: &App, at: (f32, f32), card: &Card) -> Menu {
    let groups = &app.builder.groups.groups;
    let current = groups.group_of(card.id);
    let put = |id: Option<String>, name: &str| {
        let (key, card) = (id.clone().unwrap_or_else(|| "none".into()), card.id);
        let chosen = id.as_deref() == current;
        Row::new(key, name, move |app: &mut App| app.builder.assign_card_to_group(card, id.as_deref())).chosen(chosen)
    };
    let mut rows = vec![put(None, "No group")];
    rows.extend(groups.ordered().into_iter().map(|group| put(Some(group.id.clone()), &group.name)));
    Menu::new("group", at, rows)
}

/// The card's name, what it is, where it stands and its figures (`CardHeading`), the figures further apart when `large`.
pub(crate) fn heading(kit: &Kit, state: &BuilderState, card: &Card, large: bool) -> Node {
    let standing = state.rules().standing(card, &state.today);
    let mut said = vec![
        kit.nu_text(&card.name, Role::Title, kit.colors.ink, Some(3), TextAlign::Left).is(Is::a(What::Heading)),
        lines(kit, &card.type_name, Role::Label, true, 2),
    ];
    // Nothing is known of where a number stands.
    if !unknown_card::holds(card) {
        said.push(lines(kit, &standing.words, Role::Label, !standing.blocked, 2));
    }
    let figures = figures(card);
    if !figures.is_empty() {
        let figures = figures.iter().map(|(label, value)| kit.figure(label, value)).collect();
        let row = Node::row(kit.px(figures_apart(large)), Bias::START, figures);
        said.push(row.outside(vec![Modifier::Padding(0, kit.px(4.0), 0, 0)]));
    }
    Node::column(kit.px(8.0), Bias::START, said)
}

fn figures_apart(large: bool) -> f32 {
    if large { 40.0 } else { 28.0 }
}

/// A monster's figures, each with what it is; none for another card.
fn figures(card: &Card) -> Vec<(&'static str, String)> {
    if card.category() != CardCategory::Monster {
        return Vec::new();
    }
    let number = |v: Option<i32>| v.map_or("?".to_string(), |v| v.to_string());
    let rank = if card.frame_type.contains("xyz") { "Rank" } else { "Level" };
    let mut figures = Vec::new();
    figures.extend(card.level.map(|level| (rank, level.to_string())));
    figures.extend(card.link_value.map(|link| ("Link", link.to_string())));
    figures.push(("ATK", number(card.atk)));
    if card.link_value.is_none() {
        figures.push(("DEF", number(card.def)));
    }
    figures.extend(card.pendulum_scale.map(|scale| ("Scale", scale.to_string())));
    figures
}

/// The least width [`heading`] is whole in: its longest word, or its figures beside each other.
pub(crate) fn heading_least(kit: &Kit, state: &BuilderState, card: &Card, large: bool) -> i32 {
    let longest = |text: &str, role: Role| text.split(' ').map(|word| kit.width_of(word, role)).max().unwrap_or(0);
    let standing = state.rules().standing(card, &state.today).words;
    let words = [(card.name.as_str(), Role::Title), (&card.type_name, Role::Label), (&standing, Role::Label)];
    let words = words.into_iter().map(|(text, role)| longest(text, role)).max().unwrap_or(0);
    let row = figures(card)
        .iter()
        .map(|(label, value)| kit.width_of(label, Role::Label).max(kit.width_of(value, Role::Text)))
        .reduce(|row, one| row + kit.px(figures_apart(large)) + one);
    words.max(row.unwrap_or(0))
}

/// Shootout's number per copy in each situation the person's hands have rated, with one more copy's; nothing for a card they
/// hold none of.
fn judged_worth(kit: &Kit, judged: &crate::shootout::Judged, card: i32) -> Vec<Node> {
    use neue_core::shootout::bench::shootout_words as words;
    let r = &judged.results;
    let Some(row) = r.cards.iter().find(|c| c.card == card) else { return Vec::new() };
    let wide = |node: Node, dp: f32| node.outside(vec![Modifier::Width(kit.px(dp))]);
    let against = judged.opponent.as_ref().map(|name| format!(" against {name}")).unwrap_or_default();
    let head = vec![
        kit.label(&format!("Shootout{against}"), false).weighted(1.0, true),
        wide(kit.label("Per copy", true), 96.0),
        wide(kit.label("1 more", true), 56.0),
    ];
    let mut out = vec![Node::row(0, Bias::CENTER, head)];
    let of = |rows: &[(Stratum, Estimate)], s| rows.iter().find(|(own, _)| *own == s).map(|(_, e)| *e);
    for stratum in &r.strata {
        let Some((_, cell)) = row.cells.iter().find(|(s, _)| s == stratum) else { continue };
        let mut line = vec![lines(kit, words::stratum(*stratum), Role::Text, false, 1).weighted(1.0, true)];
        if cell.trials == 0 {
            line.push(wide(lines(kit, "unrated", Role::Text, true, 1), 152.0));
        } else {
            let half = words::points(cell.estimate.half_width95());
            let half = half.strip_prefix('+').unwrap_or(&half);
            let worth = format!("{} ±{half}", words::points(cell.estimate.value));
            let more = of(&row.next, *stratum).map(|e| words::points(e.value)).unwrap_or_default();
            line.push(wide(lines(kit, &worth, Role::Text, false, 1), 96.0));
            line.push(wide(lines(kit, &more, Role::Text, false, 1), 56.0));
        }
        out.push(Node::row(0, Bias::CENTER, line));
    }
    let what = "Points of win chance from your Shootout answers, with the 95 % range; 1 more is a further copy in another \
                card's place.";
    out.push(kit.words(what, false, true));
    out
}

/// How the lists of the field last read that are like the deck play a card (`CardWorth`); none for a deck like none of them.
fn of_the_field(state: &BuilderState, card: &Card) -> Option<String> {
    let field = state.like.as_ref()?;
    let canonical = card_identity::canonical(card.id, |id| state.cards.by_id(id));
    let home = Some(card.required_section()).filter(|s| *s != DeckSection::Side).unwrap_or(DeckSection::Main);
    let row = field.row(canonical, home).or_else(|| field.row(canonical, DeckSection::Side));
    let line =
        row.map_or_else(|| format!("in none of {} lists", field.lists), |row| strategy_ratios::line(row, field.lists));
    let sided = row.is_some_and(|row| row.section == DeckSection::Side);
    Some(format!("Field: {line} like yours ({}){}", field.name, if sided { ", sided" } else { "" }))
}

/// What the artwork's own controls are called: a step back, a step on, the person's own picture off the card, and one added.
pub const ART_BACK: &str = "art:back";
/// A step on.
pub const ART_ON: &str = "art:on";
/// The person's own picture deleted.
pub const ART_REMOVE: &str = "art:remove";
/// A picture of the person's own added.
pub const ART_OWN: &str = "art:own";
/// The picture shown asked for again.
pub const ART_AGAIN: &str = "art:again";

/// All there is to do to the picture `card` is drawn with: [`art_switch`], and the way to a newer one of the same (B1580), where there is
/// anybody to ask.
pub(crate) fn artwork(kit: &Kit, state: &BuilderState, card: &Card, art: Artwork) -> Node {
    let switch = art_switch(kit, art, state.form.touch());
    let Some(asked) = &state.asks_again else { return switch };
    let shown = card_art::arts(card).get(art.at - 1).map(|id| id.0);
    let why = if art.own {
        Some("This picture is your own")
    } else {
        shown.is_some_and(|id| asked.contains(&id)).then_some("Asking for it")
    };
    let press = Press::new(ART_AGAIN).unless(why.is_some(), why);
    let again = kit.action("Get picture again", ActionStyle::default()).pressing(press);
    Node::column(0, Bias::START, vec![switch, again])
}

/// Which of a card's artworks is drawn, and a step either way (`ArtSwitch`). On a finger's screen taking a picture off is
/// not beside the arrows.
pub(crate) fn art_switch(kit: &Kit, art: Artwork, touch: bool) -> Node {
    let unit = tokens().grid.unit as f32;
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let counted = if art.of > 1 { format!("{} / {}", art.at, art.of) } else { "1".to_string() };
    let mut said = vec![kit.label("Artwork", false), lines(kit, &counted, Role::Text, false, 1).weighted(1.0, true)];
    if art.own && !touch {
        said.push(kit.action("Remove", opens).pressing(Press::new(ART_REMOVE)));
    }
    said.push(kit.action("Your own", opens).pressing(Press::new(ART_OWN)));
    if art.of > 1 {
        said.push(kit.glyph("\u{2039}", false, false).pressing(Press::labelled(ART_BACK, "Previous art")));
        said.push(kit.glyph("\u{203a}", false, false).pressing(Press::labelled(ART_ON, "Next art")));
    }
    let row = Node::row(kit.px(unit * 2.0), Bias::CENTER, said).with(Modifier::FillMaxWidth);
    row.with(Modifier::Height(kit.px(if touch { 40.0 } else { 32.0 })))
}
