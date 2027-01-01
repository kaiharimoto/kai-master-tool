//! The search pop-out (`SearchStudio.kt`): the window given over to which card, in three columns. The filters, always open;
//! up to a thousand cards by name, the ones in view alone laid out; and the card read large, with everything that can be
//! done with it, into the deck or onto a list. It keeps a search of its own, begun from the pool's, and what it was asked
//! last while the app runs. Narrower than three columns, the filters and the card each come up over the results.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use neue_core::kotlin;
use neue_core::model::card::{Attribute, Card, CardCategory};
use neue_core::model::deck::DeckSection;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::effect_kinds;
use neue_core::stored::generated::CardList;
use neue_core::world::desk::avatar_status::grouped;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{CARD_RATIO, SCROLL_REACH, aspect_height};
use crate::card_menu;
use crate::desk::Input;
use crate::faces::{self, Shown, Slot};
use crate::filters::{Filling, Panel};
use crate::finder::{Answer, Facets, Finder, Question};
use crate::inspector::{self, attribute_words};
use crate::lists;
use crate::own_art::Artwork;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Held, Menu, Stands, choosing};

/// `STUDIO_LIMIT`: how many results it lists.
const LIMIT: usize = 1000;
/// How long a search waits for the next letter.
const PAUSE: Duration = Duration::from_millis(90);

/// What everything pressed on it begins with.
const OWN: &str = "studio:";
/// Its search.
pub const QUERY: &str = "studio:query";
/// Closed.
pub const DONE: &str = "studio:done";
/// A result, by its place.
pub const ROW: &str = "studio:row:";
/// The search reads the cards' text too.
const TEXT: &str = "studio:text";
/// Every card, or those on the list alone.
const ONLY: &str = "studio:only:";
/// A narrow window's filters brought out, and the results again.
const FILTERS: &str = "studio:filters";
const RESULTS: &str = "studio:results";
/// What each value of its filters begins with.
const FILTER: &str = "studio:filter:";
/// What the card read is filed under, and what it does, each narrowing the results to it.
const BY: &str = "studio:by:";
const ADD: &str = "studio:add";
const ADD_SIDE: &str = "studio:add-side";
const LIST: &str = "studio:list";

/// The boxes it scrolls.
const ROWS: &str = "scroll:dialog:studio:results";
const FACETS: &str = "scroll:dialog:studio:filters";
const READING: &str = "scroll:dialog:studio:card";

/// What the pop-out was last asked, while the app runs (`StudioMemory`).
#[derive(Clone)]
struct Asked {
    query: String,
    filter: Facets,
    only: bool,
}

struct Memory(Option<Asked>);

impl Held for Memory {
    fn make(_: &App) -> Self {
        Memory(None)
    }
}

/// The pop-out opened: over the cards for the deck, or for the list `list`, its search with the keys where `keys` says so.
pub(crate) fn open_with(app: &mut App, list: Option<String>, keys: bool) {
    let asked = app.with(|memory: &mut Memory, _| memory.0.clone()).unwrap_or_else(|| Asked {
        query: app.builder.query.clone(),
        filter: Arc::new(CardFilter { only_ids: None, ..(*app.builder.filter).clone() }),
        only: false,
    });
    app.builder.let_go_of_search();
    for scroll in [ROWS, FACETS, READING] {
        app.scrolls.remove(scroll);
    }
    // What was searched for last is chosen: typing begins anew, and an arrow keeps it (LATER 87).
    let writing = keys.then(|| {
        let mut writing = Writing::new(QUERY, &asked.query, false);
        writing.field.mark();
        writing
    });
    app.open_dialog(Studio {
        list,
        asked,
        writing,
        filling: Filling::default(),
        applied: RefCell::new(None),
        finder: RefCell::new(Finder::default()),
        settled: None,
        entered: false,
        picked: None,
        rows: false,
        filters_out: false,
        reading_out: false,
        laid: RefCell::new(Laid::default()),
    });
}

/// The same from a press: a finger's opens it without its keyboard.
pub(crate) fn open(app: &mut App, list: Option<String>) {
    let keys = !app.builder.form.touch();
    open_with(app, list, keys);
}

/// What the results' heights are of: the answer, their width and scale, and the list they say they are on.
type Of = (Arc<Question>, (i32, u32, u32), Vec<i32>);

/// A filter, the cards it is kept to besides, and the two together as one object.
type Applied = (Facets, Option<Vec<i32>>, Facets);

/// The results as they were last laid out.
#[derive(Default)]
struct Laid {
    of: Option<Of>,
    /// How tall each is.
    tall: Vec<i32>,
    /// Where each begins, and the end of the last, from the first's; and how much of them is in sight.
    tops: Vec<i32>,
    sight: i32,
    /// The room over the first of them.
    pad: i32,
}

/// The pop-out, open.
#[allow(clippy::struct_excessive_bools)] // Each is one thing that is up or waited for.
struct Studio {
    /// The list cards are being put on.
    list: Option<String>,
    asked: Asked,
    /// Its search, while it has the keys.
    writing: Option<Writing>,
    filling: Filling,
    /// The filter as it is asked: `asked.filter` and the list's cards, one object until either changes.
    applied: RefCell<Option<Applied>>,
    finder: RefCell<Finder>,
    /// The answer last looked at, for what was picked to be found in the next.
    settled: Option<Arc<Question>>,
    /// Enter was pressed on the search: the first result is read, and has the keys, as soon as there is one.
    entered: bool,
    /// The card read, by its passcode.
    picked: Option<i32>,
    /// Whether the results have the keys.
    rows: bool,
    /// On a narrow window, what is over the results.
    filters_out: bool,
    reading_out: bool,
    laid: RefCell<Laid>,
}

/// An action's look: the first of them, or one that cannot be done.
fn style(primary: bool, disabled: bool) -> ActionStyle {
    ActionStyle { primary, disabled, ..ActionStyle::default() }
}

impl Studio {
    fn of_list<'a>(&self, app: &'a App) -> Option<&'a CardList> {
        lists::list(app.settings(), self.list.as_deref())
    }

    /// What it asks of the pool now.
    fn question(&self, app: &App) -> Question {
        let only = self.of_list(app).filter(|_| self.asked.only).map(|list| list.ids.clone());
        let mut applied = self.applied.borrow_mut();
        let same = |(filter, of, _): &Applied| Arc::ptr_eq(filter, &self.asked.filter) && *of == only;
        if !applied.as_ref().is_some_and(same) {
            let facets = CardFilter { only_ids: only.clone(), ..(*self.asked.filter).clone() };
            *applied = Some((Arc::clone(&self.asked.filter), only, Arc::new(facets)));
        }
        let facets = applied.as_ref().map_or(&self.asked.filter, |(.., facets)| facets);
        app.builder.asks(&self.asked.query, facets, LIMIT)
    }

    /// What was found of what is asked now; none while it is being looked for.
    fn found(&self, app: &App) -> Option<(Arc<Question>, Answer)> {
        let question = self.question(app);
        let mut finder = self.finder.borrow_mut();
        if app.builder.away.is_none() {
            finder.here(question);
        } else if !finder.answers(&question) {
            return None;
        }
        Some((Arc::clone(finder.asked()?), finder.answer()?.clone()))
    }

    /// The card read: the one picked while it is among those found, else the first of them.
    fn reading<'a>(&self, app: &'a App, found: &Answer) -> Option<&'a Card> {
        let id = found.ids.iter().find(|id| Some(id.0) == self.picked).or(found.ids.first())?;
        app.builder.cards.by_id(*id)
    }

    /// The filter another one.
    fn narrow_to(&mut self, filter: CardFilter<'static>) {
        self.asked.filter = Arc::new(filter);
        self.filling.follow(&self.asked.filter);
    }

    fn panel(&self, kit: &Kit, app: &App, pad: f32) -> Node {
        let rules = app.builder.rules();
        let panel = Panel {
            kit,
            index: &app.builder.cards,
            filter: &self.asked.filter,
            rules: &rules,
            today: &app.builder.today,
            filling: &self.filling,
            prefix: FILTER,
        };
        scrolled(kit, app, FACETS, pad, panel.draw())
    }

    /// `n`, or `n of m` past the most listed.
    fn count(found: Option<&Answer>) -> String {
        let whole = |n: usize| grouped(i64::try_from(n).unwrap_or(i64::MAX));
        match found {
            None => "Searching\u{2026}".into(),
            Some(found) if found.ids.len() < found.matched => {
                format!("{} of {}", found.ids.len(), whole(found.matched))
            }
            Some(found) => whole(found.matched),
        }
    }

    fn text(kit: &Kit, app: &App, tip: bool) -> Node {
        let on = app.builder.prefs.search_effects;
        let press = Press::new(TEXT).caption(if on { "Turn off" } else { "Turn on" });
        let press = if tip { press.tip("Also match the words printed on the card", None) } else { press };
        kit.toggle(on, "Text", true).pressing(press)
    }

    fn only(&self, kit: &Kit, list: &CardList) -> Node {
        let words = ["Every card".to_string(), format!("On the list \u{b7} {}", list.ids.len())];
        let choice = words.iter().enumerate().map(|(i, words)| {
            let chosen = self.asked.only == (i == 1);
            kit.chosen_word(words, chosen, chosen).pressing(Press::new(format!("{ONLY}{i}")))
        });
        kit.across(0, choice.collect())
    }

    /// What stands over the results: its search, how many were found, and what they are of.
    fn head(&self, kit: &Kit, app: &App, found: Option<&Answer>, narrow: bool) -> Node {
        let px = |dp: f32| kit.px(dp);
        let list = self.of_list(app);
        let (said, caret) = parts::written(self.writing.as_ref(), QUERY, &self.asked.query);
        let field = |node: Node| node.pressing(Press::field(QUERY)).weighted(1.0, true);
        let done = kit.action("Done", style(true, false)).pressing(Press::new(DONE));
        let count = kit.label(&Self::count(found), false);
        if !narrow {
            let name = list.map_or("Search".into(), |list| format!("Adding to {}", list.name));
            let placeholder = "A name, or words from the text \u{2014} name: and text: choose one";
            let mut row = vec![kit.label(&name, false), field(kit.title_field(said, placeholder, caret)), count];
            row.push(Self::text(kit, app, true));
            row.extend(list.map(|list| self.only(kit, list)));
            row.push(done);
            return Node::row(px(20.0), Bias::CENTER, row).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(px(72.0)),
                Modifier::Padding(px(32.0), 0, px(32.0), 0),
            ]);
        }
        let placeholder = list.map_or("A name, or text:".into(), |list| format!("Add to {}", list.name));
        let asks = vec![field(kit.field_typed(said, None, &placeholder, caret, None)), done];
        let asks = Node::row(px(8.0), Bias::CENTER, asks)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(px(12.0), px(8.0), px(12.0), 0)]);
        let facets = self.asked.filter.active_facet_count();
        let words = if facets > 0 { format!("Filters ({facets})") } else { "Filters".into() };
        let mut row = vec![count, Self::text(kit, app, false)];
        row.push(kit.action(&words, ActionStyle::default()).pressing(Press::new(FILTERS)));
        row.extend(list.map(|list| self.only(kit, list)));
        let row = Node::flow(px(12.0), Along::Start, px(8.0), row)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(px(12.0), px(8.0), px(12.0), px(8.0))]);
        Node::column(0, Bias::START, vec![asks, row]).with(Modifier::FillMaxWidth)
    }

    /// The results, `width` × `height` pixels of them.
    fn results(&self, kit: &Kit, app: &App, found: &(Arc<Question>, Answer), narrow: bool, size: (i32, i32)) -> Node {
        let (width, height) = size;
        let px = |dp: f32| kit.px(dp);
        let state = &app.builder;
        let (asked, found) = found;
        let list = self.of_list(app);
        if found.ids.is_empty() {
            let bare = self.asked.only && list.is_some_and(|list| list.ids.is_empty());
            let (title, words) = if bare {
                ("Nothing on it yet.", "Show every card, choose one, and put it on the list from the reading pane.")
            } else {
                ("No matches.", "Try fewer words, or turn off a filter.")
            };
            let title = kit.nu_text(title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
            return Node::column(px(8.0), Bias::START, vec![title, kit.words(words, false, false)])
                .outside(vec![Modifier::Padding(px(32.0), px(32.0), px(32.0), px(32.0))]);
        }
        let cards: Vec<&Card> = found.ids.iter().filter_map(|id| state.cards.by_id(*id)).collect();
        let reading = self.reading(app, found).map(|card| card.id);
        let on = list.map(|list| list.ids.as_slice()).unwrap_or_default();
        let (pad, gap) = (px(if narrow { 12.0 } else { 24.0 }), px(6.0));
        let across = (width - 2 * pad).max(1);
        let rows = Rows { kit, across, thumb: px(34.0), gap: px(12.0) };
        let mut laid = self.laid.borrow_mut();
        let scale = (across, kit.density.to_bits(), kit.text_scale.to_bits());
        let same = |(of, at, list): &Of| Arc::ptr_eq(of, asked) && *at == scale && list == on;
        if !laid.of.as_ref().is_some_and(same) {
            laid.tall = rows.heights(&cards, on);
            laid.of = Some((Arc::clone(asked), scale, on.to_vec()));
        }
        // The one read is in the wider ink, so it may have a line more.
        let chosen = cards.iter().position(|card| Some(card.id) == reading);
        let own = chosen.map(|at| rows.height(cards[at], true, on.contains(&cards[at].id.0)));
        let mut tops = Vec::with_capacity(cards.len() + 1);
        let mut y = 0;
        for i in 0..cards.len() {
            tops.push(y);
            y += gap + if Some(i) == chosen { own.unwrap_or_default() } else { laid.tall[i] };
        }
        tops.push(y);
        let total = y - gap + 2 * pad;
        let from = app.scrolled(ROWS).clamp(0, (total - height).max(0)) - pad;
        let marks = state.marks();
        let first = tops.partition_point(|top| *top <= from).saturating_sub(1);
        let shown = (first..cards.len()).take_while(|i| tops[*i] < from + height);
        let (mut at, mut nodes) = (Vec::new(), Vec::new());
        for i in shown {
            let (card, chosen) = (cards[i], Some(i) == chosen);
            let shown = Shown {
                corner: state.corner(&marks, card, None),
                copies: state.copies_in_deck(card),
                ..Shown::default()
            };
            let thumb = rows.thumb;
            let face = faces::face(kit, &app.faces, Slot::Found(card.id.0), card, thumb, aspect_height(thumb), shown);
            let press = Press::new(format!("{ROW}{i}")).caption("Read").with_menu();
            nodes.push(
                rows.row(face, card, chosen, on.contains(&card.id.0))
                    .outside(vec![Modifier::Width(across), Modifier::Press(press)]),
            );
            at.push((pad, pad + tops[i]));
        }
        (laid.tops, laid.sight, laid.pad) = (tops, height, pad);
        let content = Node::place(at, nodes).outside(vec![Modifier::Width(width), Modifier::Height(total.max(height))]);
        content.outside(vec![
            Modifier::Named(ROWS.into()),
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::VerticalScrolled(px(SCROLL_REACH), app.scrolled(ROWS)),
        ])
    }

    /// The card read large (`Reading`), `width` × `height` pixels: the side column's parts, and what can be done with it.
    fn reader(&self, kit: &Kit, app: &App, card: &Card, (width, height): (i32, i32)) -> Node {
        let px = |dp: f32| kit.px(dp);
        let state = &app.builder;
        let inner = width - 2 * px(24.0);
        let (wide, high) = (width as f32 / kit.density, height as f32 / kit.density);
        let across = px((wide - 48.0).max(1.0).min(high * 0.45 * CARD_RATIO));
        let shown = Shown { corner: state.corner(&state.marks(), card, None), ..Shown::default() };
        let art = state.artworks.get(&card.id.0).copied().unwrap_or_else(|| Artwork::printed(card));
        let mut said = vec![
            faces::face(kit, &app.faces, Slot::Read, card, across, aspect_height(across), shown),
            inspector::art_switch(kit, art, state.form.touch()),
            inspector::heading(kit, state, card, false),
        ];
        // The add first, or the list's when cards are being put on one.
        let home = card.required_section();
        let list = self.of_list(app).or_else(|| lists::active(app.settings()));
        let onto = match list {
            None => "Put on a new list".to_string(),
            Some(list) if list.ids.contains(&card.id.0) => format!("Take off {}", list.name),
            Some(list) => format!("Put on {}", list.name),
        };
        let adding = self.list.is_some();
        let listed = || kit.action(&onto, style(adding, false)).pressing(Press::new(LIST));
        let mut does = Vec::new();
        if adding && list.is_some() {
            does.push(listed());
        }
        for (words, name, section, primary) in [
            (format!("Add to {} deck", home.display_name().to_lowercase()), ADD, home, true),
            ("Add to side".to_string(), ADD_SIDE, DeckSection::Side, false),
        ] {
            let why = card_menu::no_room(state, card, section);
            let press = Press::new(name).unless(why.is_some(), why.as_deref());
            does.push(kit.action(&words, style(primary, why.is_some())).pressing(press));
        }
        if !adding {
            does.push(listed());
        }
        said.push(Node::flow(px(8.0), Along::Start, px(8.0), does).with(Modifier::Width(inner)));
        let text = if kotlin::is_blank(&card.description) { "No card text." } else { &card.description };
        let chooses = choosing::chooses_of(kit, state.chosen.as_ref(), format!("{OWN}words:{}", card.id.0));
        said.push(kit.words(text, false, false).outside(vec![chooses]));
        let by = |part: String, words: &str, on: bool| {
            let style = ActionStyle { toggled: Some(on), ..ActionStyle::default() };
            let press = Press::new(format!("{BY}{part}")).caption("Filter");
            kit.action(words, style).outside(vec![Modifier::Height(px(24.0))]).pressing(press)
        };
        let group = |label: &str, chips: Vec<Node>| {
            let chips = Node::flow(px(4.0), Along::Start, px(4.0), chips).with(Modifier::Width(inner));
            Node::column(px(6.0), Bias::START, vec![kit.label(label, true), chips])
        };
        let f = &self.asked.filter;
        let monster = card.category() == CardCategory::Monster;
        let mut filed = Vec::new();
        if let Some(race) = &card.race {
            let among = if monster { &f.races } else { &f.properties };
            filed.push(by("race".into(), race, among.contains(race)));
        }
        if monster && card.attribute != Attribute::Unknown {
            let words = attribute_words(card.attribute);
            filed.push(by("attribute".into(), words, f.attributes.contains(&card.attribute)));
        }
        filed.extend(card.archetype.as_ref().map(|a| by("archetype".into(), a, f.archetypes.contains(a))));
        said.push(group("Filed under", filed));
        let kinds = effect_kinds::of(card);
        if !kinds.is_empty() {
            let chips = kinds.iter().enumerate();
            let chips = chips.map(|(i, kind)| by(format!("kind:{i}"), kind.label(), f.effects.contains(kind)));
            said.push(group("What it does", chips.collect()));
        }
        said.push(Node::space().with(Modifier::Height(px(tokens().grid.line as f32))));
        said.push(inspector::copies(kit, state, OWN, card));
        scrolled(kit, app, READING, 24.0, Node::column(px(16.0), Bias::START, said))
    }

    /// The row `at` read, and kept in sight.
    fn step_to(&mut self, app: &mut App, ids: &[i32], at: usize) {
        self.picked = ids.get(at).copied();
        let laid = self.laid.borrow();
        let (Some(top), Some(end)) = (laid.tops.get(at), laid.tops.get(at + 1)) else { return };
        let from = app.scrolled(ROWS) - laid.pad;
        if *end <= from || *top >= from + laid.sight {
            app.scrolls.insert(ROWS.into(), *top as f32);
        }
    }

    /// The card read narrows the results to what is pressed of it.
    fn by(&self, card: &Card, part: &str) -> Option<CardFilter<'static>> {
        fn put<T: PartialEq + Clone>(set: &mut Vec<T>, item: &T) {
            if !set.contains(item) {
                set.push(item.clone());
            }
        }
        let mut f = (*self.asked.filter).clone();
        match part {
            "race" if card.category() == CardCategory::Monster => put(&mut f.races, card.race.as_ref()?),
            "race" => put(&mut f.properties, card.race.as_ref()?),
            "attribute" => put(&mut f.attributes, &card.attribute),
            "archetype" => put(&mut f.archetypes, card.archetype.as_ref()?),
            kind => {
                let at = kind.strip_prefix("kind:")?.parse::<usize>().ok()?;
                put(&mut f.effects, effect_kinds::of(card).get(at)?);
            }
        }
        Some(f)
    }

    /// An input while something of it has the keys. Whether it was taken.
    fn takes(&mut self, input: &Input<'_>) -> bool {
        if let Some(writing) = &mut self.writing {
            match writing.takes(input) {
                Wrote::Nothing => return false,
                Wrote::Moved => {}
                // Enter searches at once and leaves the search with the keys, until there is a result to have them.
                Wrote::Done => self.entered = true,
                Wrote::Changed => self.asked.query = writing.field.text().to_string(),
            }
            return true;
        }
        let (took, next) = self.filling.takes(&self.asked.filter, input);
        if let Some(next) = next {
            self.narrow_to(next);
        }
        took
    }
}

/// `content` in a box of its own that scrolls, `pad` round it.
fn scrolled(kit: &Kit, app: &App, name: &str, pad: f32, content: Node) -> Node {
    let pad = kit.px(pad);
    content.with(Modifier::FillMaxWidth).outside(vec![
        Modifier::Named(name.into()),
        Modifier::FillMaxSize,
        Modifier::VerticalScrolled(kit.px(SCROLL_REACH), app.scrolled(name)),
        Modifier::Padding(pad, pad, pad, pad),
    ])
}

/// How a row of the results is laid out.
struct Rows<'a> {
    kit: &'a Kit,
    across: i32,
    thumb: i32,
    gap: i32,
}

impl Rows<'_> {
    fn said(&self, card: &Card, chosen: bool) -> Node {
        let kind = self.kit.nu_text(&card.type_name, Role::Label, self.kit.colors.quiet, Some(2), TextAlign::Left);
        Node::column(0, Bias::START, vec![self.kit.words(&card.name, chosen, false), kind])
    }

    fn row(&self, face: Node, card: &Card, chosen: bool, listed: bool) -> Node {
        let mut parts = vec![face, self.said(card, chosen).weighted(1.0, true)];
        if listed {
            parts.push(self.kit.label("On list", true));
        }
        Node::row(self.gap, Bias::CENTER, parts)
    }

    /// How wide a row's words may be.
    fn room(&self, listed: bool) -> i32 {
        let on = if listed { self.gap + self.kit.width_of("On list", Role::Label) } else { 0 };
        (self.across - self.thumb - self.gap - on).max(1)
    }

    fn height(&self, card: &Card, chosen: bool, listed: bool) -> i32 {
        let words = measure(&self.said(card, chosen), Constraints::up_to(self.room(listed), INFINITY));
        words.bounds.height.max(aspect_height(self.thumb))
    }

    /// Every row's height with none of them read: only a name or a kind long enough to run past its line is measured.
    fn heights(&self, cards: &[&Card], on: &[i32]) -> Vec<i32> {
        let rooms = [self.room(false), self.room(true)];
        // A label grows the most of the three where a phone sets letters by its table.
        let em = 16.0 * self.kit.sp(Role::Label);
        let mut line = None;
        cards
            .iter()
            .map(|card| {
                let listed = on.contains(&card.id.0);
                let longest = card.name.chars().count().max(card.type_name.chars().count());
                if longest as f32 * em <= rooms[usize::from(listed)] as f32 {
                    return *line.get_or_insert_with(|| self.height(card, false, listed));
                }
                self.height(card, false, listed)
            })
            .collect()
    }
}

impl Dialog for Studio {
    fn title(&self, _: &App) -> String {
        "Search".into()
    }

    fn stands(&self) -> Stands {
        Stands::Whole
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn whole(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let px = |dp: f32| kit.px(dp);
        let wide = width as f32 / kit.density;
        // Which list it adds to, and whether only what is on it is shown, stand beside the search.
        let least = if self.of_list(app).is_some() { 960.0 } else { 760.0 };
        let (narrow, compact) = (parts::under(kit, width, least), wide < 1150.0);
        let found = self.found(app);
        let answer = found.as_ref().map(|(_, answer)| answer);
        let reading = answer.and_then(|answer| self.reading(app, answer));
        if narrow && (self.filters_out || self.reading_out && reading.is_some()) {
            let words = if self.filters_out { "Filters" } else { "Card" };
            let back = kit.action("Results", style(true, false)).pressing(Press::new(RESULTS));
            let head = Node::row(px(8.0), Bias::CENTER, vec![kit.label(words, true).weighted(1.0, true), back]);
            let head = head.outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(px(56.0)),
                Modifier::Padding(px(12.0), 0, px(12.0), 0),
            ]);
            let room = (width, height - px(56.0));
            let over = match reading.filter(|_| !self.filters_out) {
                Some(card) => self.reader(kit, app, card, room),
                None => self.panel(kit, app, 16.0),
            };
            return Node::column(0, Bias::START, vec![head, over.weighted(1.0, true)]);
        }
        let head = self.head(kit, app, answer, narrow);
        let tall = height - measure(&head, Constraints::up_to(width, INFINITY)).bounds.height;
        let gap = px(if compact { 12.0 } else { tokens().grid.pane as f32 });
        let (filters, reader) = if compact { (px(wide * 0.22), px(wide * 0.28)) } else { (px(340.0), px(420.0)) };
        let across = if narrow { width } else { (width - filters - reader - 2 * gap).max(1) };
        let results = found.as_ref().map(|found| self.results(kit, app, found, narrow, (across, tall)));
        let results = Node::stack((Bias::START, Bias::START), results.into_iter().collect())
            .outside(vec![Modifier::Width(across), Modifier::Height(tall)]);
        if narrow {
            return Node::column(0, Bias::START, vec![head, results]);
        }
        let own = |node: Node, width: i32| node.outside(vec![Modifier::Width(width), Modifier::Height(tall)]);
        let card = reading.map_or_else(Node::space, |card| self.reader(kit, app, card, (reader, tall)));
        let columns = vec![own(self.panel(kit, app, 24.0), filters), results, own(card, reader)];
        Node::column(0, Bias::START, vec![head, Node::row(gap, Bias::START, columns)])
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        self.writing = None;
        if let Some(part) = name.strip_prefix(FILTER) {
            self.rows = false;
            if let Some(next) = self.filling.chose(&self.asked.filter, &app.builder.today, part) {
                self.narrow_to(next);
            }
            return After::Stays;
        }
        self.filling.let_go();
        let found = self.found(app).map(|(_, found)| found);
        if let Some(at) = name.strip_prefix(ROW).and_then(|at| at.parse::<usize>().ok()) {
            self.picked = found.and_then(|found| found.ids.get(at).map(|id| id.0));
            (self.rows, self.reading_out) = (true, true);
            app.scrolls.remove(READING);
            return After::Stays;
        }
        match name {
            QUERY => {
                self.rows = false;
                self.writing = Some(Writing::new(QUERY, &self.asked.query, false));
                return After::Stays;
            }
            DONE => return After::Closes,
            TEXT => {
                app.builder.prefs.search_effects = !app.builder.prefs.search_effects;
                return After::Stays;
            }
            FILTERS => {
                self.filters_out = true;
                return After::Stays;
            }
            RESULTS => {
                (self.filters_out, self.reading_out, self.rows) = (false, false, true);
                return After::Stays;
            }
            _ => {}
        }
        if let Some(only) = name.strip_prefix(ONLY) {
            self.asked.only = only == "1";
            return After::Stays;
        }
        let Some(card) = found.and_then(|found| self.reading(app, &found).cloned()) else { return After::Stays };
        if let Some(part) = name.strip_prefix(BY) {
            if let Some(next) = self.by(&card, part) {
                self.narrow_to(next);
                self.reading_out = false;
            }
            return After::Stays;
        }
        match name {
            ADD | ADD_SIDE => {
                card_menu::add(&mut app.builder, &card, name == ADD_SIDE);
            }
            LIST => {
                let list = self.of_list(app).or_else(|| lists::active(app.settings()));
                let list = list.map(|list| list.id.clone());
                lists::toggle(app, &card, list.as_deref());
            }
            _ => {
                inspector::chose(app, drawn, (OWN, name), &card);
            }
        }
        After::Stays
    }

    fn opens_menu(&mut self, app: &mut App, _: &Drawn<'_>, name: &str, at: (f32, f32)) {
        let Some((_, found)) = self.found(app) else { return };
        let row = name.strip_prefix(ROW).and_then(|row| row.parse::<usize>().ok());
        let card = row.and_then(|row| found.ids.get(row)).and_then(|id| app.builder.cards.by_id(*id));
        if let Some(card) = card {
            let menu = Menu::new("card", at, card_menu::of_the_pool(app, card));
            app.menu = Some(menu);
        }
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        if self.writing.is_some() || self.filling.field().is_some() {
            return self.takes(&Input::Key(key, false, false, false));
        }
        let Some((_, found)) = self.found(app).filter(|_| self.rows) else { return false };
        let ids: Vec<i32> = found.ids.iter().map(|id| id.0).collect();
        let at = ids.iter().position(|id| Some(*id) == self.picked).unwrap_or(0);
        match key {
            "up" => self.step_to(app, &ids, at.saturating_sub(1)),
            "down" => self.step_to(app, &ids, (at + 1).min(ids.len().saturating_sub(1))),
            // Read: a narrow window's comes up over the results, and the keys are the card's.
            "enter" => (self.rows, self.reading_out) = (false, true),
            _ => return false,
        }
        true
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change) || self.filling.edits(change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text()).or_else(|| self.filling.field())
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let mut heard = false;
        if let Some(waker) = &app.builder.away {
            let question = self.question(app);
            let finder = self.finder.get_mut();
            heard = finder.hear();
            finder.away(question, if self.entered { Duration::ZERO } else { PAUSE }, waker);
        }
        let (asked, only) = (&self.asked, self.asked.only);
        app.with(|memory: &mut Memory, _| {
            let same = |kept: &Asked| {
                kept.query == asked.query && Arc::ptr_eq(&kept.filter, &asked.filter) && kept.only == only
            };
            if !memory.0.as_ref().is_some_and(same) {
                memory.0 = Some(asked.clone());
            }
        });
        let Some((asked, found)) = self.found(app) else { return heard };
        let fresh = !self.settled.as_ref().is_some_and(|seen| Arc::ptr_eq(seen, &asked));
        if !fresh && !self.entered {
            return heard;
        }
        if fresh && self.settled.replace(asked).is_some() {
            app.scrolls.remove(ROWS);
        }
        let first = found.ids.first().map(|id| id.0);
        if std::mem::take(&mut self.entered) {
            self.picked = first;
            if first.is_some() {
                (self.rows, self.writing) = (true, None);
                app.scrolls.remove(ROWS);
            }
        } else if !found.ids.iter().any(|id| Some(id.0) == self.picked) {
            (self.picked, self.reading_out) = (first, false);
        }
        true
    }
}
