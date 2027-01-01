//! Lists of cards kept for consideration, and what the pool is drawn from (`NeueState.kt`'s lists and "like this",
//! `PoolPane.kt`'s `ListsRow`): every card, one of the lists, or the cards most like one. A list is the pool's filter's own
//! `only_ids`, kept in step with the settings, so whatever else is asked of the pool is asked of the list.

use std::collections::HashMap;
use std::sync::Arc;

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::touch_metrics::CHIP_GAP;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::card_likeness::{self, Room};
use neue_core::settings::card_lists;
use neue_core::stored::generated::{CardList, NeuePreferences};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;

use crate::builder::{BuilderState, flow};
use crate::shell::{App, Command, Held, Menu, Row, SETS, keys};
use crate::work::{Came, Work};

/// The pool's tags: every card, the cards like one, and each list by its id; a new list, and cards added to the one shown.
pub const ALL: &str = "pool:all";
/// The cards like one.
pub const LIKE: &str = "pool:like";
/// A list, by its id.
pub const LIST: &str = "pool:list:";
/// A new list.
pub const NEW: &str = "pool:new-list";
/// Cards added to the list shown.
pub const ADD: &str = "pool:add-cards";

/// `LIKE_LIMIT`: the most cards "like this" shows.
const LIKE_LIMIT: usize = 30;
/// `CardLikeness.similar`'s own floor.
const LIKE_FLOOR: f64 = 0.2;

/// The cards most like a card or a group (`Likeness`): shown in a list's place until it is put away, and never kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Likeness {
    /// What it is called.
    pub label: String,
    /// Its cards, the likest first.
    pub ids: Vec<i32>,
}

/// The list called `id`.
pub fn list<'a>(settings: &'a NeuePreferences, id: Option<&str>) -> Option<&'a CardList> {
    settings.card_lists.iter().find(|list| Some(list.id.as_str()) == id)
}

/// The list a card goes on (`activeList`): the one last used, else the one shown, else the first.
pub fn active(settings: &NeuePreferences) -> Option<&CardList> {
    list(settings, settings.active_list.as_deref())
        .or_else(|| list(settings, settings.pool_list.as_deref()))
        .or_else(|| settings.card_lists.first())
}

/// A new list with nothing on it, the one cards go on from now (`newList`); its id.
pub fn new(app: &mut App) -> String {
    let lists = &app.settings().card_lists;
    let made = CardList { id: card_lists::new_id(lists), name: card_lists::new_name(lists), ids: Vec::new() };
    let id = made.id.clone();
    app.update_settings(|s| {
        s.active_list = Some(made.id.clone());
        s.card_lists.push(made);
    });
    id
}

/// The list `id` deleted, and shown no more.
pub fn delete(app: &mut App, id: &str) {
    app.update_settings(|s| {
        s.card_lists.retain(|list| list.id != id);
        s.pool_list.take_if(|shown| shown == id);
        s.active_list.take_if(|active| active == id);
    });
}

/// `card` put on the list `id`, a new one for none, or taken off it; the note says which (`toggleOnList`).
pub fn toggle(app: &mut App, card: &Card, id: Option<&str>) {
    let id = id.map_or_else(|| new(app), String::from);
    let Some(before) = list(app.settings(), Some(&id)).cloned() else { return };
    let on = before.ids.contains(&card.id.0);
    app.update_settings(|s| {
        s.card_lists = card_lists::replace(&s.card_lists, &card_lists::toggle(&before, card.id.0));
        s.active_list = Some(id);
    });
    let (name, to) = (&card.name, &before.name);
    app.note(if on { format!("Took {name} off {to}") } else { format!("Put {name} on {to}") });
}

/// The cards like one put away: the pool shows what it did before them, a list or every card.
pub(crate) fn unlike(app: &mut App) {
    app.builder.likeness = None;
    app.with(|likening: &mut Likening, _| likening.0 = None);
}

/// The pool showing the list `id`, or every card (`showList`).
pub fn show(app: &mut App, id: Option<String>) {
    unlike(app);
    app.update_settings(|s| {
        if id.is_some() {
            s.active_list.clone_from(&id);
        }
        s.pool_list = id;
    });
}

/// The search pop-out over the cards for the list `id`, or for the deck, its search with the keys or without.
pub fn fill(app: &mut App, id: Option<String>, keys: bool) {
    crate::studio::open_with(app, id, keys);
}

/// The list shown put away, or the one cards go on shown, a new one if there is none (`SHOW_LIST`).
pub(crate) fn turn(app: &mut App) {
    if app.settings().pool_list.is_some() {
        show(app, None);
        return;
    }
    let id = active(app.settings()).map(|list| list.id.clone());
    let id = id.unwrap_or_else(|| new(app));
    show(app, Some(id));
    if app.page() != crate::shell::PageId::Builder {
        app.go(crate::shell::PageId::Builder, None);
    }
    app.update_settings(|s| s.pool_visible = true);
    app.builder.bring_pool();
}

/// The palette's row for a new list.
pub(crate) fn command() -> Command {
    Command::new("Cards", "New list of cards", begin).kais(SETS)
}

/// A new list, shown.
pub(crate) fn begin(app: &mut App) {
    let id = new(app);
    show(app, Some(id));
}

/// A search for the cards most like some, under way.
struct Likening(Option<(String, Work<Vec<i32>>)>);

impl Held for Likening {
    fn make(_: &App) -> Self {
        Likening(None)
    }
}

/// The cards of the pool most like `targets` looked for, to be shown in the pool as `label` (`showLike`): only those the
/// rules in force let into the deck, under the points left (those of `freed`, a copy that would go, come back), and none
/// already at its limit.
pub fn show_like(app: &mut App, targets: Vec<Card>, label: String, freed: Option<&Card>) {
    if targets.is_empty() {
        return;
    }
    let state = &app.builder;
    let pool = Arc::clone(&state.cards);
    let (rules, today, deck) = (state.rules(), state.today.clone(), state.deck.clone());
    let back = freed.and_then(|card| card.genesys_points).unwrap_or(0);
    let begun = Work::begin("likeness", app.waker.clone(), move |_, tell| {
        let find = |id: CardId| pool.by_id(id);
        let mut held: HashMap<CardId, i32> = HashMap::new();
        for id in deck.main.iter().chain(&deck.extra).chain(&deck.side) {
            *held.entry(card_identity::canonical(*id, find)).or_default() += 1;
        }
        let left = rules.points(&deck, find).map(|points| points.cap - points.points + back);
        let room = Room { rules: Some(&rules), today, points_left: left, held };
        let targets: Vec<&Card> = targets.iter().collect();
        let like = card_likeness::similar(&targets, pool.cards(), &room, LIKE_LIMIT, LIKE_FLOOR);
        tell.say(like.iter().map(|like| like.card.id.0).collect());
    });
    match begun {
        Ok(work) => app.with(|likening: &mut Likening, _| likening.0 = Some((label, work))),
        Err(why) => app.note(why),
    }
}

/// What the pool is drawn from made what the settings say (`PoolSource`), and what came of a search for likes. Whether it
/// changed.
pub(crate) fn follow(app: &mut App) -> bool {
    if app.held::<Likening>().is_some_and(|likening| likening.0.is_some()) {
        let came = app.with(|likening: &mut Likening, _| {
            let came = likening.0.as_ref().and_then(|(label, work)| work.next().map(|came| (label.clone(), came)));
            if came.is_some() {
                likening.0 = None;
            }
            came
        });
        match came {
            Some((label, Came::Found(ids))) => {
                if ids.is_empty() {
                    app.note("Nothing like it that the rules in force let in");
                }
                app.builder.likeness = Some(Likeness { label, ids });
            }
            Some((_, Came::Died(why))) => app.failed(format!("The search for cards like it stopped: {why}")),
            Some((_, Came::Over)) | None => {}
        }
    }
    let settings = app.settings();
    let shown = list(settings, settings.pool_list.as_deref()).map(|list| &list.ids);
    let state = &app.builder;
    let ranked = state.likeness.as_ref().map(|like| &like.ids);
    let wanted = ranked.or(shown);
    let same = |has: &Option<Vec<i32>>, wants: Option<&Vec<i32>>| has.as_ref() == wants;
    if same(&state.filter.only_ids, wanted) && same(&state.filter.ranked, ranked) {
        return false;
    }
    let filter = CardFilter { only_ids: wanted.cloned(), ranked: ranked.cloned(), ..(*state.filter).clone() };
    app.builder.set_filter(filter);
    true
}

/// What the pool may be drawn from (`ListsRow`), `width` pixels of it: every card, the cards like one, each list, a new
/// one, and cards for the one shown.
pub(crate) fn row(kit: &Kit, state: &BuilderState, width: i32) -> Node {
    let touch = state.form.touch();
    let shown = &state.lists.shown;
    let gap = kit.px(if touch { CHIP_GAP as f32 } else { 4.0 });
    let tag = |words: &str, chosen: bool, count: Option<usize>, press: Press| {
        let count = count.map(|count| count.to_string());
        let tag = kit.tag(words, chosen, count.as_deref());
        // A finger's tags are as tall as they are; the desk's a size down.
        if touch { tag } else { tag.with(Modifier::Height(kit.px(24.0))) }.pressing(press)
    };
    let like = state.likeness.as_ref();
    let every = shown.is_none() && like.is_none();
    let mut tags = vec![tag("All cards", every, None, Press::new(ALL).caption("Every card"))];
    tags.extend(like.map(|like| tag(&like.label, true, Some(like.ids.len()), Press::new(LIKE).caption("Every card"))));
    let tip = if touch {
        "Hold to add cards to it or delete it"
    } else {
        "Right-click to add cards to it or delete it. L puts the card you are reading on it"
    };
    tags.extend(state.lists.all.iter().map(|list| {
        let on = shown.as_deref() == Some(list.id.as_str());
        let press = Press::new(format!("{LIST}{}", list.id)).tip(tip, None).with_menu();
        let press = press.caption(if on { "Every card" } else { "Show" });
        tag(&list.name, on, Some(list.ids.len()), press)
    }));
    tags.push(kit.action("New list", ActionStyle::default()).pressing(Press::new(NEW)));
    if shown.is_some() {
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        tags.push(kit.action("Add cards", goes).pressing(Press::new(ADD)));
    }
    flow(gap, width, tags)
}

/// A list's own menu, `at` a point: cards for it, the pool showing it or not, and it deleted.
pub(crate) fn menu(app: &App, id: &str, at: (f32, f32)) -> Option<Menu> {
    let list = list(app.settings(), Some(id))?;
    let on = app.settings().pool_list.as_deref() == Some(id);
    let own = || id.to_string();
    let (add, shows, gone) = (own(), own(), own());
    let hint = keys(DeskAction::ShowList).unwrap_or_default();
    let rows = vec![
        Row::new("add", "Add cards\u{2026}", move |app: &mut App| crate::studio::open(app, Some(add.clone()))),
        Row::new("show", if on { "Show every card" } else { "Show in the pool" }, move |app: &mut App| {
            show(app, (!on).then(|| shows.clone()));
        })
        .hint(hint),
        Row::new("delete", format!("Delete \u{201c}{}\u{201d}", list.name), move |app: &mut App| delete(app, &gone))
            .apart(true),
    ];
    Some(Menu::new("list", at, rows))
}

/// `card` on each list or off it (`listEntries`), the one cards go on first and marked with its key.
pub(crate) fn entries(app: &App, card: &Card) -> Vec<Row> {
    let settings = app.settings();
    let key = keys(DeskAction::ListCard).unwrap_or_default();
    let put = |id: Option<String>, card: Card| move |app: &mut App| toggle(app, &card, id.as_deref());
    if settings.card_lists.is_empty() {
        return vec![Row::new("list-new", "Put on a new list", put(None, card.clone())).hint(key).apart(true)];
    }
    let first = active(settings).map(|list| list.id.clone());
    let mut lists: Vec<&CardList> = settings.card_lists.iter().collect();
    lists.sort_by_key(|list| Some(&list.id) != first.as_ref());
    let row = |(i, list): (usize, &CardList)| {
        let words = if list.ids.contains(&card.id.0) { "Take off" } else { "Put on" };
        let does = put(Some(list.id.clone()), card.clone());
        let row = Row::new(format!("list-{i}"), format!("{words} {}", list.name), does).apart(i == 0);
        if Some(&list.id) == first.as_ref() { row.hint(key.clone()) } else { row }
    };
    lists.into_iter().enumerate().map(row).collect()
}

/// The lists as the pool draws them: what of the settings the builder's page reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    /// Every list.
    pub all: Vec<CardList>,
    /// The id of the one shown, while it is there.
    pub shown: Option<String>,
}

impl Lists {
    /// Those of the settings.
    pub fn of(settings: &NeuePreferences) -> Self {
        let shown = list(settings, settings.pool_list.as_deref()).map(|list| list.id.clone());
        Lists { all: settings.card_lists.clone(), shown }
    }

    /// The one shown.
    pub fn showing(&self) -> Option<&CardList> {
        self.all.iter().find(|list| Some(&list.id) == self.shown.as_ref())
    }
}
