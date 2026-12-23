//! The webs of decks for the whole app (`web/Webs.kt`): the library of webs, read once and written on every change, and
//! everything done to a web that also touches the saved decks: a deck imported into a web, copied in from the library or out
//! to it, and removed with it. A web's decks are ordinary saved decks, each of one web: the builder edits them as any other,
//! and the Decks page leaves them to their web.
//!
//! A deck's siding is in its own payload. An edit to the plan of the deck on the builder is written into the builder's copy
//! as well, or its next save would write the old plan back.

use neue_core::deck::deck_groups_codec;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::prep::prep_plan;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, Turn};
use neue_core::siding::side_coverage::{self, SideCoverage};
use neue_core::stored::generated::{DeckWeb, WebLibrary};
use neue_core::web::deck_web;
use neue_core::web::web_codec::{self, WebFile, WebFileDeck};
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::Miniz;
use neue_core::ydk::ydk_codec::{self, YdkDocument};
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;

use crate::builder::BuilderState;
use crate::library::{self, Stamp, new_id, now};
use crate::prep;
use crate::shell::{App, Held, PageId};

/// What a web's page shows under its notes (`WebView`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// Its decks.
    #[default]
    Field,
    /// Your match win against each of them.
    Event,
    /// How yours side against them.
    Matchups,
}

impl View {
    /// In the order the page offers them.
    pub const ALL: [View; 3] = [View::Field, View::Event, View::Matchups];

    /// Its name.
    pub fn title(self) -> &'static str {
        match self {
            View::Field => "The field",
            View::Event => "The event",
            View::Matchups => "Matchups",
        }
    }
}

/// The deck asked to be sided, and against whom (`sidingDeckId`, `sidingAgainst`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// The deck sided; none for the builder's.
    pub deck: Option<String>,
    /// The opponent's deck, when it was asked for from a matchup.
    pub against: Option<String>,
    /// The deck on the builder as it was asked: another opened there since, and Siding sides that one.
    builder: Option<String>,
}

/// What the siding editor is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// The matchup: a web's deck by its id, one made by name by `m:` and its id, or the coverage; none for the first.
    pub selected: Option<String>,
    /// The turn being sided.
    pub turn: Turn,
}

impl Default for Editor {
    fn default() -> Self {
        Editor { selected: None, turn: Turn::First }
    }
}

/// The webs, and the saved decks as they were last read.
#[derive(Default)]
pub struct Webs {
    library: WebLibrary,
    /// Every saved deck, a web's or not, the last changed first.
    decks: Vec<StoredDeck>,
    /// The web open on the Format page.
    selected: Option<String>,
    /// What the web's page shows; kept, so Back from the editor returns to it.
    pub view: View,
    /// What Siding was asked for.
    pub asked: Asked,
    /// What the siding editor is on.
    pub editor: Editor,
    /// A copy to side out as the editor opens (Shootout's "Side it out"): the turn it was called in, and the card.
    pub siding_out: Option<(Turn, neue_core::model::card::CardId)>,
    /// What the decks were read from.
    from: Option<Stamp>,
    /// How many times the webs or the decks were made anew here: what is worked out from them is worked out again then.
    pub revision: u64,
}

impl Held for Webs {
    fn make(app: &App) -> Self {
        let mut webs = Webs::default();
        webs.library =
            app.library.as_ref().and_then(|l| prefs::webs(l).ok()).map(|read| read.value).unwrap_or_default();
        webs.reread(app);
        webs
    }
}

/// The web a deck was put in or taken out of could not be kept, or its deck could not.
type Kept<T> = Result<T, String>;

const NO_LIBRARY: &str = "there is no library to save it in";

impl Webs {
    /// The webs.
    pub fn library(&self) -> &WebLibrary {
        &self.library
    }

    /// The web open on the Format page: the one chosen, else the first.
    pub fn selected(&self) -> Option<&DeckWeb> {
        self.library.by_id(self.selected.as_deref()).or_else(|| self.library.webs.first())
    }

    /// Opens a web on the Format page.
    pub fn select(&mut self, id: &str) {
        self.selected = Some(id.to_string());
    }

    /// The saved decks read again when what they were read from has changed since. Whether it had.
    pub fn follow(&mut self, app: &App) -> bool {
        let stale = self.from.as_ref() != Some(&Stamp::of(app));
        if stale {
            self.reread(app);
        }
        stale
    }

    /// The saved decks read again.
    pub fn reread(&mut self, app: &App) {
        self.from = Some(Stamp::of(app));
        self.revision += 1;
        // Decks that cannot be read are shown as they were read before.
        if let Some(library) = &app.library
            && let Ok(all) = decks::all(library)
        {
            self.decks = all;
        }
    }

    /// Every saved deck, the last changed first.
    pub fn saved(&self) -> &[StoredDeck] {
        &self.decks
    }

    /// The saved deck called `id`.
    pub fn deck(&self, id: &str) -> Option<&StoredDeck> {
        self.decks.iter().find(|d| d.entry.id == id)
    }

    /// A web's decks in its order; one that is gone from the library is left out.
    pub fn decks_of(&self, web: &DeckWeb) -> Vec<&StoredDeck> {
        web.entries.iter().filter_map(|e| self.deck(&e.deck_id)).collect()
    }

    /// The saved decks in no web, the last changed first: what may be copied into one.
    pub fn loose(&self) -> impl Iterator<Item = &StoredDeck> {
        self.decks.iter().filter(|d| !self.library.holds(&d.entry.id))
    }

    fn commit(&mut self, app: &mut App, next: WebLibrary) {
        self.library = next;
        self.revision += 1;
        if let Some(Err(why)) = app.library.as_ref().map(|library| prefs::save_webs(library, &self.library)) {
            app.note(format!("The webs were not saved: {why:?}"));
        }
    }

    /// One web changed, its time with it.
    fn edit(&mut self, app: &mut App, id: &str, change: impl FnOnce(DeckWeb) -> DeckWeb) {
        let Some(web) = self.library.by_id(Some(id)).cloned() else { return };
        let mut web = change(web);
        web.updated_at_epoch_ms = now();
        let next = self.library.clone().with_web(web);
        self.commit(app, next);
    }

    /// `create`: a new web, opened.
    pub fn create(&mut self, app: &mut App, name: &str) -> String {
        let id = new_id();
        self.made(app, DeckWeb { id: id.clone(), name: name.to_string(), ..empty_web() });
        id
    }

    fn made(&mut self, app: &mut App, mut web: DeckWeb) {
        web.updated_at_epoch_ms = now();
        self.select(&web.id);
        let next = self.library.clone().with_web(web);
        self.commit(app, next);
    }

    /// `rename`.
    pub fn rename(&mut self, app: &mut App, web: &str, name: &str) {
        self.edit(app, web, |w| DeckWeb { name: name.to_string(), ..w });
    }

    /// `setNotes`.
    pub fn set_notes(&mut self, app: &mut App, web: &str, notes: &str) {
        self.edit(app, web, |w| DeckWeb { notes: notes.to_string(), ..w });
    }

    /// `star`: a deck of the web marked as one of the person's own.
    pub fn star(&mut self, app: &mut App, web: &str, deck: &str, mine: bool) {
        self.edit(app, web, |w| w.starred(deck, mine));
    }

    /// `share`: a deck's share of the field, the person's own number.
    pub fn share(&mut self, app: &mut App, web: &str, deck: &str, share: Option<i32>) {
        self.edit(app, web, |w| w.shared(deck, share, Some(deck_web::SOURCE_HAND)));
    }

    /// `move`.
    pub fn move_to(&mut self, app: &mut App, web: &str, deck: &str, index: i32) {
        self.edit(app, web, |w| w.moved(deck, index));
    }

    /// `add`: a file's deck saved as a new one and put at the end of the web. Its id.
    ///
    /// # Errors
    ///
    /// The library cannot be written, said in words.
    pub fn add(&mut self, app: &mut App, web: &str, name: &str, document: &YdkDocument) -> Kept<String> {
        let name = if kotlin::is_blank(name) { "Imported deck" } else { name };
        let id = keep(app, name, &document.deck, document.extended.as_ref(), "")?;
        self.edit(app, web, |w| w.with(deck_web::entry_of(&id, false, None)));
        self.reread(app);
        Ok(id)
    }

    /// A deck of the web known by its name alone: the one there already by that name, whatever its capitals, else a new one
    /// with no cards yet. Its id. `me` is the person's deck it is named for: never the opponent itself, so a mirror is a deck
    /// of its own; and what that deck has written against the name is against the web's deck from now on, its three cards
    /// with it. Not Kotlin's (`docs/improve/one-opponent.md`).
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn expect(&mut self, app: &mut App, web: &str, name: &str, me: Option<&str>) -> Kept<String> {
        let id = self.by_name(app, web, name, me)?;
        if let Some(me) = me {
            self.take_up(app, me, &id)?;
        }
        Ok(id)
    }

    /// The same with nothing linked to it: for one opponent among several of a name, which its own caller links.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn by_name(&mut self, app: &mut App, web: &str, name: &str, me: Option<&str>) -> Kept<String> {
        let plain = |name: &str| kotlin::lowercase(kotlin::trim(name));
        let there = self.library.by_id(Some(web)).map(|w| self.decks_of(w)).unwrap_or_default();
        let same = |d: &&&StoredDeck| Some(&*d.entry.id) != me && plain(&d.entry.name) == plain(name);
        match there.iter().find(same) {
            Some(deck) => Ok(deck.entry.id.clone()),
            None => self.add(app, web, kotlin::trim(name), &YdkDocument::default()),
        }
    }

    /// What the deck `me` wrote against the name of the web's `deck` linked to it, and its three cards put with that deck.
    fn take_up(&mut self, app: &mut App, me: &str, deck: &str) -> Kept<()> {
        let (Some(mine), Some(them)) = (self.deck(me), self.deck(deck)) else { return Ok(()) };
        let siding = siding_of(app, mine);
        let Some(matchup) = siding.against(Some(deck), Some(&them.entry.name)).cloned() else { return Ok(()) };
        self.know_by(app, deck, &matchup.covers);
        if matchup.deck_id.is_some() {
            return Ok(());
        }
        self.save_siding(app, me, &siding.with_matchup(Matchup { deck_id: Some(deck.to_string()), ..matchup }))
    }

    /// The cards a deck of a web is known by while it has none of its own, unless some were chosen for it already.
    pub fn know_by(&mut self, app: &mut App, deck: &str, cards: &[CardId]) {
        let bare = self.deck(deck).is_some_and(|d| d.entry.deck.total_cards() == 0);
        if bare && !cards.is_empty() && library::covers(app, deck).is_empty() {
            library::set_covers(app, deck, Some(cards.iter().map(|id| id.0).collect()));
            self.reread(app);
        }
    }

    /// A deck of a web called `name` from now on, its cards and all it holds as they were. What the person's decks wrote
    /// against its old name alone is linked to it first, or it would be lost with the name.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn rename_deck(&mut self, app: &mut App, deck: &str, name: &str) -> Kept<()> {
        let web = self.library.web_of(Some(deck)).map(|w| w.id.clone());
        let ours =
            |d: &&StoredDeck| d.entry.id != deck && self.field_of(app, &d.entry.id).map(|w| &w.id) == web.as_ref();
        let ours: Vec<String> = self.decks.iter().filter(ours).map(|d| d.entry.id.clone()).collect();
        for me in ours {
            self.take_up(app, &me, deck)?;
        }
        let library = app.library.as_ref().ok_or(NO_LIBRARY)?;
        decks::rename(library, deck, name, now()).map_err(|why| why.to_string())?;
        self.reread(app);
        Ok(())
    }

    /// `addFromLibrary`: a copy of a saved deck at the end of the web; the library keeps its own.
    ///
    /// # Errors
    ///
    /// The deck is gone, or the library cannot be written.
    pub fn add_from_library(&mut self, app: &mut App, web: &str, deck: &str) -> Kept<String> {
        let stored = self.deck(deck).ok_or("the deck is gone")?.clone();
        let document = YdkDocument { deck: stored.entry.deck, extended: stored.extended, ..YdkDocument::default() };
        let id = self.add(app, web, &stored.entry.name, &document)?;
        library::carry(app, deck, &id);
        Ok(id)
    }

    /// `copyToLibrary`: a web's deck copied out, as a deck of its own.
    ///
    /// # Errors
    ///
    /// The deck is gone, or the library cannot be written.
    pub fn copy_to_library(&mut self, app: &mut App, deck: &str) -> Kept<String> {
        let stored = self.deck(deck).ok_or("the deck is gone")?.clone();
        let entry = &stored.entry;
        let id = keep(app, &entry.name, &entry.deck, stored.extended.as_ref(), &entry.notes)?;
        library::carry(app, deck, &id);
        self.reread(app);
        Ok(id)
    }

    /// `remove`: a deck out of its web and out of the library, since a web's deck is nowhere else.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn remove(&mut self, app: &mut App, web: &str, deck: &str) -> Kept<()> {
        self.edit(app, web, |w| w.without(deck));
        let gone = forget(app, deck);
        self.reread(app);
        gone
    }

    /// `delete`: a web, and every deck in it.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn delete(&mut self, app: &mut App, id: &str) -> Kept<()> {
        let Some(web) = self.library.by_id(Some(id)).cloned() else { return Ok(()) };
        let next = self.library.clone().remove(id);
        self.commit(app, next);
        self.selected = self.selected.take().filter(|s| s != id);
        let gone = web.entries.iter().try_for_each(|e| forget(app, &e.deck_id));
        self.reread(app);
        gone
    }

    /// `side`: the Siding page opened on `deck`, against `against` when given.
    pub fn side(&mut self, app: &mut App, deck: &str, against: Option<&str>) {
        if let Some(web) = self.library.web_of(Some(deck)).map(|w| w.id.clone()) {
            self.selected = Some(web);
        }
        self.asked = Asked {
            deck: Some(deck.to_string()),
            against: against.map(String::from),
            builder: app.builder.deck_id.clone(),
        };
        app.go(PageId::Siding, None);
    }

    /// The siding editor opened on what was asked for: the first matchup, going first, unless one was named.
    pub fn begin(&mut self, app: &App) {
        if self.asked.deck.is_some() && self.asked.builder != app.builder.deck_id {
            self.asked = Asked::default();
        }
        self.editor.selected = self.asked.against.clone();
        self.editor.turn = Turn::First;
    }

    /// `saveSiding`: a deck's plans written into its saved copy, its cards and every other key as they were saved, and into
    /// the builder's payload while the deck is on it.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn save_siding(&mut self, app: &mut App, deck: &str, siding: &DeckSiding) -> Kept<()> {
        if app.builder.deck_id.as_deref() == Some(deck) {
            let value = (!siding.matchups.is_empty()).then(|| deck_siding::node(siding));
            put_extended(&mut app.builder, deck_siding::KEY, value);
        }
        let library = app.library.as_ref().ok_or(NO_LIBRARY)?;
        let stored = decks::by_id(library, deck).map_err(|why| why.to_string())?.ok_or("the deck is gone")?;
        let entry = &stored.entry;
        let extended = deck_siding::write(stored.extended.as_ref(), siding);
        decks::save(library, deck, &entry.name, &entry.deck, extended.as_ref(), &entry.notes, now())
            .map_err(|why| format!("{why:?}"))?;
        self.reread(app);
        Ok(())
    }

    /// The field a deck is sided against: the web it is in, else that of the event prepared for, whichever of the person's
    /// decks it is, so that an opponent met with one of them is there with the next. Once its day is past, an event's field
    /// is only the deck's that was taken there.
    pub fn field_of(&self, app: &App, deck: &str) -> Option<&DeckWeb> {
        self.library.web_of(Some(deck)).or_else(|| {
            let prep = app.held::<crate::prep::Prep>()?;
            let event = prep.active()?;
            let past = prep_plan::days_between(Some(&prep.today()), Some(&event.date)).is_some_and(|days| days < 0);
            let taken = event.deck_id.as_deref() == Some(deck);
            self.library.by_id(event.web_id.as_deref()).filter(|_| taken || !past)
        })
    }

    /// Whose side a field is read from when what was opened is one of its decks known by its name alone, which has nothing to
    /// side: the deck taken to the event of that field, else the first of the person's own there. None for any other deck.
    pub fn player_of<'a>(&'a self, app: &'a App, deck: &str) -> Option<&'a str> {
        let has_cards = |id: &str| self.deck(id).is_some_and(|d| d.entry.deck.total_cards() > 0);
        // The person's own is one they are about to build, and no opponent.
        let theirs = |web: &&DeckWeb| web.entry(deck).is_some_and(|e| !e.mine) && !has_cards(deck);
        let web = self.library.web_of(Some(deck)).filter(theirs)?;
        self.taken_to(app, web).into_iter().chain(web.mine().map(|e| e.deck_id.as_str())).find(|id| has_cards(id))
    }

    /// The deck taken to the event whose field a web is, when that is the event prepared for.
    pub fn taken_to<'a>(&self, app: &'a App, web: &DeckWeb) -> Option<&'a str> {
        let event = app.held::<crate::prep::Prep>()?.active()?;
        event.deck_id.as_deref().filter(|_| event.web_id.as_deref() == Some(&*web.id))
    }

    /// `coverage`: a deck's Side Deck across its field: its web's other decks at their shares, then the opponents made by
    /// name, with no share, each with its saved plans.
    pub fn coverage(&self, app: &App, me: &StoredDeck) -> SideCoverage {
        let web = self.field_of(app, &me.entry.id);
        let siding = siding_of(app, me);
        let mut found: Vec<&str> = Vec::new();
        let mut field = Vec::new();
        for (web, deck) in web.iter().flat_map(|w| self.decks_of(w).into_iter().map(move |d| (*w, d))) {
            if deck.entry.id == me.entry.id {
                continue;
            }
            let matchup = siding.against(Some(&deck.entry.id), Some(&deck.entry.name));
            found.extend(matchup.map(|m| m.id.as_str()));
            field.push(side_coverage::Opponent {
                name: deck.entry.name.clone(),
                share: web.entry(&deck.entry.id).and_then(|e| e.share).unwrap_or(0),
                matchup: matchup.cloned(),
            });
        }
        let loose = siding.matchups.iter().filter(|m| !found.contains(&m.id.as_str()));
        field.extend(loose.map(|m| side_coverage::Opponent {
            name: m.name.clone(),
            share: 0,
            matchup: Some(m.clone()),
        }));
        side_coverage::of(deck_of(app, me), &field, |id| app.builder.cards.by_id(id).map(Card::is_extra_deck))
    }

    /// `fileText`: a web as a `.ydkw`, every deck as its `.ydkx`, groups and all.
    ///
    /// # Errors
    ///
    /// A deck's payload holds a number that is not finite.
    pub fn file_text(&self, web: &DeckWeb) -> Kept<String> {
        let decks = self.decks_of(web).into_iter().map(|stored| {
            let entry = web.entry(&stored.entry.id);
            WebFileDeck {
                id: stored.entry.id.clone(),
                name: stored.entry.name.clone(),
                document: YdkDocument {
                    deck: stored.entry.deck.clone(),
                    extended: stored.extended.clone(),
                    ..YdkDocument::default()
                },
                mine: entry.is_some_and(|e| e.mine),
                share: entry.and_then(|e| e.share),
            }
        });
        let file = WebFile { name: web.name.clone(), notes: web.notes.clone(), decks: decks.collect() };
        web_codec::write(&file).map_err(|why| format!("{why:?}"))
    }

    /// `open`: a `.ydkw`'s web made anew, each of its decks a new deck, so the same file opened twice is two webs, and a
    /// plan against another deck of the file follows it to its new id. The web's name and how many decks it has, or none
    /// when the words hold no web.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn open(&mut self, app: &mut App, text: &str) -> Kept<Option<(String, usize)>> {
        let Some(file) = web_codec::read(text) else { return Ok(None) };
        let made: Vec<String> = file.decks.iter().map(|_| new_id()).collect();
        let ids: Vec<(&str, &str)> = file.decks.iter().zip(&made).map(|(d, to)| (d.id.as_str(), to.as_str())).collect();
        let library = app.library.as_ref().ok_or(NO_LIBRARY)?;
        let mut entries = Vec::new();
        for (deck, (_, id)) in file.decks.iter().zip(&ids) {
            let extended = deck_siding::remap(deck.document.extended.as_ref(), &ids);
            decks::save(library, id, &deck.name, &deck.document.deck, extended.as_ref(), "", now())
                .map_err(|why| format!("{why:?}"))?;
            entries.push(deck_web::entry_of(id, deck.mine, deck.share));
        }
        let (name, size) = (file.name.clone(), entries.len());
        self.made(app, DeckWeb { id: new_id(), name: file.name, notes: file.notes, entries, ..empty_web() });
        self.reread(app);
        Ok(Some((name, size)))
    }
}

/// A new matchup's id (`"m-${Random.nextLong().toULong().toString(36)}"`).
pub fn new_matchup() -> String {
    let id = new_id().replace('-', "");
    let mut n = u64::from_str_radix(&id[..16], 16).unwrap_or(0);
    let mut out = Vec::new();
    while n > 0 || out.is_empty() {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    format!("m-{}", out.iter().rev().collect::<String>())
}

/// A web with nothing in it.
fn empty_web() -> DeckWeb {
    DeckWeb {
        id: String::new(),
        name: String::new(),
        notes: String::new(),
        entries: Vec::new(),
        updated_at_epoch_ms: 0,
    }
}

/// A deck saved as a new one. Its id.
fn keep(app: &App, name: &str, deck: &Deck, extended: Option<&Object>, notes: &str) -> Kept<String> {
    let library = app.library.as_ref().ok_or(NO_LIBRARY)?;
    let id = new_id();
    decks::save(library, &id, name, deck, extended, notes, now()).map_err(|why| format!("{why:?}"))?;
    Ok(id)
}

fn forget(app: &App, deck: &str) -> Kept<()> {
    let library = app.library.as_ref().ok_or(NO_LIBRARY)?;
    decks::delete(library, deck).map_err(|why| why.to_string())
}

/// `putExtended`: one key of the builder's payload set, or taken out with none: not an edit to the deck, so nothing to undo
/// and nothing unsaved.
fn put_extended(state: &mut BuilderState, key: &str, value: Option<Element>) {
    let mut next = Object::default();
    for (k, v) in state.extended.iter().flat_map(Object::entries).filter(|(k, _)| *k != key) {
        next.put(k, v.clone());
    }
    if let Some(value) = value {
        next.put(key, value);
    }
    state.extended = (!next.is_empty()).then_some(next);
}

/// A deck's cards as they stand (`deckOf`): the builder's while the deck is on it, else the saved ones.
pub fn deck_of<'a>(app: &'a App, stored: &'a StoredDeck) -> &'a Deck {
    if app.builder.deck_id.as_deref() == Some(&*stored.entry.id) { &app.builder.deck } else { &stored.entry.deck }
}

/// A deck's payload as it stands (`extendedOf`), by the same rule: the builder's groups may be newer than the saved ones.
pub fn extended_of(app: &App, stored: &StoredDeck) -> Option<Object> {
    let state = &app.builder;
    if state.deck_id.as_deref() == Some(&*stored.entry.id) {
        deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups())
    } else {
        stored.extended.clone()
    }
}

/// A deck's plans as they stand (`sidingOf`).
pub fn siding_of(app: &App, stored: &StoredDeck) -> DeckSiding {
    let state = &app.builder;
    let builders = state.deck_id.as_deref() == Some(&*stored.entry.id);
    deck_siding::read(if builders { state.extended.as_ref() } else { stored.extended.as_ref() })
}

/// The webs read, for the pages that show them without asking (`load`): once the library is there.
pub fn start(app: &mut App) {
    app.with(|_: &mut Webs, _| ());
    prep::start(app);
}

/// The web of the deck on the builder, and the deck's id.
pub fn on_builder(app: &App) -> Option<(&DeckWeb, &str)> {
    let id = app.builder.deck_id.as_deref()?;
    let web = app.held::<Webs>()?.library.web_of(Some(id))?;
    Some((web, id))
}

/// The saved decks read again, by every page that shows them.
pub fn reread(app: &mut App) {
    app.with(|webs: &mut Webs, app| webs.reread(app));
    library::reread(app);
}

/// A file the person chose, called `name`, for the web `into`, or for none (`openFile`): a `.ydkw` is a new web, a deck's
/// file a deck of the web it was asked for.
pub fn file(app: &mut App, into: Option<&str>, name: &str, text: &str) {
    if web_codec::is_web(text) {
        open_text(app, text);
        return;
    }
    let Some(into) = into else {
        app.note("That is a deck, not a web: open a web first, then Import deck");
        return;
    };
    // `substringBeforeLast('.')`.
    let base = name.rfind('.').map_or(name, |at| &name[..at]).to_string();
    add_deck(app, into, &base, &ydk_codec::parse(text).document);
}

/// A deck's code read for the web `into` (`scanInto`), under the name it carried.
pub fn code(app: &mut App, into: &str, text: &str) {
    match deck_exports::read_codes(text, &Miniz) {
        None => app.note("That code holds no deck"),
        Some(found) => {
            let name = found.name.as_deref().unwrap_or(crate::imports::SCANNED);
            add_deck(app, into, name, &found.parsed.document);
        }
    }
}

/// A deck read put in the web `into`, and said.
pub fn add_deck(app: &mut App, into: &str, name: &str, document: &YdkDocument) {
    let (web, added) = app.with(|webs: &mut Webs, app| {
        let web = webs.library.by_id(Some(into)).map(|w| w.name.clone()).unwrap_or_default();
        (web, webs.add(app, into, name, document))
    });
    app.note(match added {
        Ok(_) => format!("Added \u{201c}{name}\u{201d} to {web}"),
        Err(why) => format!("The deck was not added: {why}"),
    });
    library::reread(app);
}

/// A `.ydkw`'s words opened, and the Format page turned to with it.
pub fn open_text(app: &mut App, text: &str) {
    let opened = app.with(|webs: &mut Webs, app| webs.open(app, text));
    match opened {
        Ok(Some((name, size))) => {
            app.go(PageId::Format, None);
            app.note(format!("Opened \u{201c}{name}\u{201d}: {size} decks"));
        }
        Ok(None) => app.note("That file holds no web"),
        Err(why) => app.note(format!("The web was not opened: {why}")),
    }
    library::reread(app);
}
