//! The person's guide on their own site (`site/SitePublisher.kt`, `site/SiteSettings.kt`'s dialog): one guide at a time, put
//! up, updated and taken down **only by the person's click**: the dialog's yes ([`ask`]), and Settings › Your site's Update
//! and Take down. Nothing here runs by itself, and `neue-lanes`' `site_law.rs` names every file that may ask for it.
//!
//! GitHub is asked on a thread of its own. What it wrote is told to the window as it goes, so a guide half put up is known for
//! the app's when it is put up again.
//!
//! The guide of a deck whose list came whole from `YGOPRODeck` waits for a second yes ([`Whole`]), whichever press it goes up by: they ask
//! that their lists are not put up elsewhere. A yes is to that deck's list as it stood, and is asked for again once that changed.
//!
//! While a guide is up, or on its way, another repository or branch is not taken at once (B1651): it waits ([`Moves`]) until the person says
//! what becomes of the page at the old place, for Neue would else forget a page that stays public.
//!
//! What may be up is always known for up, so that it can be taken down (B426): a guide is written down as it is sent and no
//! sooner, one that will not come down is never forgotten, and one whose deck another device deleted is said (B678).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use neue_core::ai::evidence::ledger;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_review::{self, Against};
use neue_core::ai::report::book::{book_freshness, book_notes};
use neue_core::ai::report::reader_guide;
use neue_core::ai::web::one_line;
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::site::site_publish::{self, SiteState};
use neue_core::site::{git_blob, site_head};
use neue_core::sync::http::{Answer, Http, Request};
use neue_core::sync::sha256;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use crate::guide_page::{self, Known, Lists};
use crate::shell::{After, App, Dialog, Held, LASTS_MS, PageId, Waker};

/// The mark's files as the app carries them (`siteFile`), in [`site_head::ASSETS`]' order.
const FILES: [&[u8]; 5] = [
    include_bytes!("../../../../app/neue/src/commonMain/composeResources/files/site/favicon.svg"),
    include_bytes!("../../../../app/neue/src/commonMain/composeResources/files/site/favicon.ico"),
    include_bytes!("../../../../app/neue/src/commonMain/composeResources/files/site/apple-touch-icon.png"),
    include_bytes!("../../../../app/neue/src/commonMain/composeResources/files/site/mark-192.png"),
    include_bytes!("../../../../app/neue/src/commonMain/composeResources/files/site/mark-512.png"),
];

pub(crate) const NO_TOKEN: &str =
    "Save a token for the repository first (Settings \u{203a} Sharing & integrations \u{203a} Published guide).";
/// How GitHub answers a write to a name that a repository had before.
const MOVED: [i32; 4] = [301, 302, 307, 308];
const UNREACHED: &str = "The site could not be reached: GitHub did not answer.";

/// How the window reaches what a guide goes up with. A scene and a test that gives none reach nothing.
pub trait Reach: Send + Sync {
    /// The way to GitHub, and to nothing else.
    fn github(&self) -> Box<dyn Http + Send>;

    /// A card's picture by its address, kept here or fetched.
    fn picture(&self, url: &str) -> Option<Vec<u8>>;
}

/// What a thread of this told the window.
enum Told {
    /// What is known of the site is this from now on.
    State(Box<SiteState>),
    /// It ended, with what to say.
    Ended(String),
    /// The repository was read for the dialog opened as this many-th: the files in it that are not the app's, and why it could
    /// not be read.
    Foreign(u64, Vec<&'static str>, Option<String>),
    /// The place named as this many-th is the old one under the name GitHub gives it now.
    Renamed(u64),
}

/// Another place the person named while a guide is up at the one before.
pub(crate) struct Moves {
    /// Its repository.
    pub repo: String,
    /// Its branch.
    pub branch: String,
    turn: u64,
}

/// The deck whose guide the person is asked about.
struct Asking {
    deck: String,
    /// Which asking it is, so an answer meant for another is let go of.
    turn: u64,
    title: Option<String>,
    methodology: bool,
    review: Option<String>,
    /// Its chapters that were written on an older list of the deck, in words: for the person alone.
    older: Option<String>,
    foreign: Option<Vec<&'static str>>,
    foreign_problem: Option<String>,
}

/// A deck whose list came whole from `YGOPRODeck`, and the yes it waits for.
struct Came {
    deck: String,
    /// What a yes is to ([`SiteState::allowed`]).
    list: String,
    /// What its own notes say of where it came from.
    line: String,
    /// How many cards were changed since.
    changed: i32,
}

impl Came {
    /// None for a deck whose notes say nothing of it.
    fn of(app: &App, deck: &str, stored: &neue_store::decks::StoredDeck) -> Option<Self> {
        let said = kotlin::trim(&stored.entry.notes).strip_prefix(crate::tools::meta::FROM)?;
        // Its address stands before the dash, and says nothing to a reader.
        let said = said.split_once(" \u{2014} ").map_or("", |(_, said)| said);
        let list = &stored.entry.deck;
        let each = [&list.main, &list.extra, &list.side].map(|section| {
            let mut ids: Vec<i32> = section.iter().map(|id| id.0).collect();
            ids.sort_unstable();
            format!("{ids:?}")
        });
        Some(Came {
            deck: deck.to_string(),
            list: format!("{deck} {}", sha256::hex(each.join("\n").as_bytes())),
            line: one_line::joined(said).chars().take(300).collect::<String>().trim_end_matches('.').to_string(),
            changed: crate::library::changed_since_it_came(app, deck, list),
        })
    }
}

/// How the guide that is up stands to the one that is kept.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stands {
    /// As it went up, or nothing is up.
    Same,
    /// It was changed since.
    Behind,
    /// The deck was, whose list the page draws.
    OtherList,
    /// Its deck is no longer on this device.
    Orphan,
}

/// `SitePublisher`.
pub struct Site {
    state: SiteState,
    /// Whether what is kept could not be read yet, so that nothing is known of what is up.
    unread: bool,
    has_token: bool,
    secrets: Option<Secrets>,
    reach: Option<Arc<dyn Reach>>,
    asking: Option<Asking>,
    /// The deck the person is asked about once more.
    came: Option<Came>,
    /// The place that waits for the person's word on the guide at the old one.
    moves: Option<Moves>,
    turns: u64,
    /// What is under way, in words.
    working: Option<&'static str>,
    /// The last outcome, in words.
    said: Option<String>,
    stands: Stands,
    /// The decks deleted since the app opened: a guide of one never stays up, nor one on its way up when it was deleted.
    gone: Vec<String>,
    /// The decks another device deleted, as sync brought it: each said once, since `stands` says it from then on.
    gone_elsewhere: Vec<String>,
    /// What is said first if the guide of a deck that is gone, now coming down, is still up once that is over.
    still_up: Option<String>,
    told: (Sender<Told>, Receiver<Told>),
}

impl Held for Site {
    fn make(app: &App) -> Self {
        let kept = kept(app.folder.as_ref());
        Site {
            unread: kept.is_none(),
            state: kept.unwrap_or_else(|| site_publish::read(None)),
            has_token: false,
            secrets: None,
            reach: None,
            asking: None,
            came: None,
            moves: None,
            turns: 0,
            working: None,
            said: None,
            stands: Stands::Same,
            gone: Vec::new(),
            gone_elsewhere: Vec::new(),
            still_up: None,
            told: channel(),
        }
    }
}

/// What is kept of the site; none while it is there and cannot be read: what is up is not known then, and never written over
/// (B430).
fn kept(root: Option<&DataRoot>) -> Option<SiteState> {
    let kept = text(root, site_publish::STATE);
    let there = || root.is_some_and(|root| !root.is_none(site_publish::STATE));
    if kept.is_none() && there() { None } else { Some(site_publish::read(kept.as_deref())) }
}

const UNREAD: &str =
    "What is kept of your site is there but could not be read just now, so nothing was changed. Try again in a moment.";

/// A text file of the app's own; none where there is none.
fn text(root: Option<&DataRoot>, path: &str) -> Option<String> {
    String::from_utf8(root?.read(path).ok()?).ok()
}

/// `book(deckId)`: a deck's guide as it is stored.
fn book(app: &App, deck: &str) -> Option<GuideBook> {
    guide_book::read(text(app.folder.as_ref(), &format!("ai/{}", guide_book::path(deck))).as_deref())
}

fn stored(app: &App, deck: &str) -> Option<neue_store::decks::StoredDeck> {
    found(app, deck).ok().flatten()
}

/// The deck as it is in the library, none where it is not in it; an error where the library could not be asked, which says
/// nothing of the deck.
fn found(app: &App, deck: &str) -> Result<Option<neue_store::decks::StoredDeck>, ()> {
    neue_store::decks::by_id(app.library.as_deref().ok_or(())?, deck).map_err(|_| ())
}

impl Site {
    /// `problem`: why nothing can be put up yet.
    fn problem(&self) -> Option<&'static str> {
        self.unread
            .then_some(UNREAD)
            .or_else(|| site_publish::repo_problem(&self.state.repo))
            .or_else(|| site_publish::branch_problem(&self.state.branch))
            .or_else(|| (!self.has_token || self.reach.is_none()).then_some(NO_TOKEN))
    }

    /// Whether what is kept is known, asked again when it was not.
    fn known(&mut self, app: &App) -> bool {
        if let Some(state) = self.unread.then(|| kept(app.folder.as_ref())).flatten() {
            (self.state, self.unread) = (state, false);
        }
        !self.unread
    }

    fn save(&mut self, app: &mut App, state: SiteState) {
        self.state = state;
        let (Some(root), Ok(text)) = (&app.folder, site_publish::write(&self.state)) else { return };
        let folder = site_publish::STATE.split('/').next().unwrap_or_default();
        if root.create_dir(folder).and_then(|()| root.write(site_publish::STATE, text.as_bytes())).is_err() {
            app.note("What is up on your site could not be written down on this device.");
        }
    }

    fn refresh(&mut self, app: &App) {
        let deck = &self.state.deck;
        let changed = || site_publish::behind(&self.state, book(app, deck).map_or(0, |book| book.updated_at));
        let canonical = |id| card_identity::canonical(id, |id| app.builder.cards.by_id(id));
        let other_list = || {
            stored(app, deck)
                .is_some_and(|stored| site_publish::deck_changed(&self.state, &stored.entry.deck, &canonical))
        };
        self.stands = match () {
            () if kotlin::is_blank(deck) => Stands::Same,
            () if matches!(found(app, deck), Ok(None)) => Stands::Orphan,
            () if changed() => Stands::Behind,
            () if other_list() => Stands::OtherList,
            () => Stands::Same,
        };
    }

    /// `does` on a thread of its own, if nothing else is under way.
    fn run(&mut self, app: &App, what: &'static str, does: impl FnOnce(&mut Errand) -> Outcome + Send + 'static) {
        if self.working.is_some() {
            return;
        }
        // Said where the thread ends without a word.
        let last = Told::Ended("The guide could not be made.".into());
        let Some(mut errand) = self.errand(app, Some(last)) else {
            self.said = Some(self.problem().unwrap_or(NO_TOKEN).to_string());
            return;
        };
        self.working = Some(what);
        let run = move || {
            let (Ok(words) | Err(words)) = does(&mut errand);
            errand.end.with(Told::Ended(words));
        };
        // Where no thread can be started, what was to run is let go of, and that is told.
        let _ = thread::Builder::new().name("the site".into()).spawn(run);
    }

    /// What a thread is sent with, which tells `last`, where there is one, as it ends unless it is given other words; none where nothing can be put up.
    fn errand(&self, app: &App, last: Option<Told>) -> Option<Errand> {
        if self.problem().is_some() {
            return None;
        }
        let (tell, waker) = (self.told.0.clone(), app.waker.clone());
        Some(Errand {
            state: self.state.clone(),
            token: self.secrets.as_ref()?.get(site_publish::TOKEN)?,
            http: self.reach.as_ref()?.github(),
            end: Ends { tell, waker, last },
        })
    }

    /// Asks GitHub whether the place that is named is the old one under another name, where there is a token to ask with.
    fn looks(&self, app: &App, moves: &Moves) {
        let same = moves.branch == self.state.branch && !kotlin::is_blank(&self.state.deck) && self.working.is_none();
        let Some(mut errand) = same.then(|| self.errand(app, None)).flatten() else { return };
        let (repo, turn) = (moves.repo.clone(), moves.turn);
        let run = move || {
            if errand.renamed_to(&repo) {
                errand.end.with(Told::Renamed(turn));
            }
        };
        let _ = thread::Builder::new().name("the site's name".into()).spawn(run);
    }

    fn publish(&mut self, app: &mut App, deck: &str) {
        if !self.known(app) {
            self.said = Some(UNREAD.to_string());
            return;
        }
        let known = found(app, deck)
            .map_err(|()| "The library could not be read just now. Try again in a moment.")
            .and_then(|stored| stored.ok_or("That deck is gone."));
        let known = known.and_then(|stored| Ok((stored, book(app, deck).ok_or("That deck has no guide yet.")?)));
        let (stored, book) = match known {
            Ok(known) => known,
            Err(why) => {
                self.said = Some(why.to_string());
                return;
            }
        };
        if let Some(came) = Came::of(app, deck, &stored).filter(|came| came.list != self.state.allowed) {
            self.came = Some(came);
            app.open_dialog(Whole);
            return;
        }
        // A deck that came back goes up as any other: this press is the later word.
        self.gone.retain(|gone| gone != deck);
        self.gone_elsewhere.retain(|gone| gone != deck);
        // The deck's own list from the library, so the page never depends on what the builder has open.
        let lists = Lists::of(app, deck, &stored.entry.deck, stored.extended.as_ref());
        let made = Making {
            deck: deck.to_string(),
            list: site_publish::listed(&stored.entry.deck),
            name: stored.entry.name,
            book: book.with_ids(),
            lists,
            known: Known::of(app),
            now: crate::library::now(),
        };
        let Some(reach) = self.reach.clone() else { return };
        self.run(app, "Publishing\u{2026}", move |errand| errand.publish(&made, &*reach));
    }

    fn take_down(&mut self, app: &App) {
        let now = crate::library::now();
        self.run(app, "Taking it down\u{2026}", move |errand| errand.take_down(now));
    }

    /// `forgetDeck(id)`.
    fn forget(&mut self, app: &mut App, deck: &str) {
        self.gone.push(deck.to_string());
        self.known(app);
        // What is under way is let finish: it may be this very guide going up.
        if self.working.is_none() {
            self.down_if_gone(app);
        }
    }

    /// `downIfGone()`: the guide that is up taken down when its deck is gone. Where it cannot be, the person is told, and
    /// Settings › Your site keeps its Take down.
    fn down_if_gone(&mut self, app: &mut App) {
        if kotlin::is_blank(&self.state.deck) || !self.gone.contains(&self.state.deck) {
            return;
        }
        // One that came back since, from a backup or another device, keeps its guide; one that cannot be looked for waits.
        let there = found(app, &self.state.deck);
        if there.is_err() {
            return;
        }
        if there.is_ok_and(|deck| deck.is_some()) {
            self.gone.retain(|gone| *gone != self.state.deck);
            return;
        }
        let still_up = format!(
            "\u{201c}{}\u{201d} is still up on your site, though its deck is gone. Take it down in \
             Settings \u{203a} Sharing & integrations \u{203a} Published guide.",
            self.state.title
        );
        if let Some(problem) = self.problem() {
            let words = format!("{still_up} {problem}");
            self.said = Some(words.clone());
            app.note_lasting(words, 12_000);
            return;
        }
        self.still_up = Some(still_up);
        self.take_down(app);
    }

    /// `tellOrphan()`: that a guide stays up though another device deleted its deck. A sync takes nothing down.
    fn tell_orphan(&mut self, app: &mut App) {
        let elsewhere = self.gone_elsewhere.iter().position(|gone| *gone == self.state.deck);
        let Some(at) = elsewhere.filter(|_| !kotlin::is_blank(&self.state.deck)) else { return };
        self.gone_elsewhere.swap_remove(at);
        self.stands = Stands::Orphan;
        let words = format!(
            "\u{201c}{}\u{201d} is still up on your site, though its deck was deleted on another device. Take it down in \
             Settings \u{203a} Sharing & integrations \u{203a} Published guide if you want it gone.",
            self.state.title
        );
        self.said = Some(words.clone());
        app.note_lasting(words, 12_000);
    }

    /// What was under way ended with `words`.
    fn ended(&mut self, app: &mut App, words: String) {
        self.working = None;
        let failed = self.still_up.take();
        let tried = failed.is_some();
        let (words, lasts) = match failed.filter(|_| self.gone.contains(&self.state.deck)) {
            Some(still_up) => (format!("{still_up} {words}"), 12_000),
            None => (words, LASTS_MS),
        };
        app.note_lasting(words.clone(), lasts);
        self.said = Some(words);
        self.refresh(app);
        // Deleted while its guide went up; one that would not come down is not tried again by itself.
        if !tried {
            self.down_if_gone(app);
        }
        if self.working.is_none() {
            self.tell_orphan(app);
            self.moves_on(app);
        }
    }

    /// The place that waited is taken, once nothing of the app's is up at the old one.
    fn moves_on(&mut self, app: &mut App) {
        if self.working.is_none()
            && kotlin::is_blank(&self.state.deck)
            && let Some(moves) = self.moves.take()
        {
            let place =
                if moves.repo == self.state.repo { format!("The branch {}", moves.branch) } else { moves.repo.clone() };
            self.moves_to(app, moves);
            let words = format!("{} {place} is used from now on.", self.said.take().unwrap_or_default());
            self.said = Some(kotlin::trim(&words).to_string());
            app.note(kotlin::trim(&words));
        }
    }

    /// Nothing that is known of one place is so of another, but the address of the same repository.
    fn moves_to(&mut self, app: &mut App, Moves { repo, branch, .. }: Moves) {
        let address = if repo == self.state.repo { self.state.address.clone() } else { String::new() };
        self.save(app, SiteState { repo, branch, address, ..site_publish::read(None) });
        self.refresh(app);
    }
}

type Outcome = Result<String, String>;

/// Tells the window that a thread ended, whatever it ended with.
struct Ends {
    tell: Sender<Told>,
    waker: Waker,
    last: Option<Told>,
}

impl Ends {
    /// What is told as it ends.
    fn with(&mut self, told: Told) {
        self.last = Some(told);
    }

    fn say(&self, told: Told) {
        // The app may have closed; then there is no one to tell.
        let _ = self.tell.send(told);
        self.waker.wake();
    }
}

impl Drop for Ends {
    fn drop(&mut self) {
        if let Some(last) = self.last.take() {
            self.say(last);
        }
    }
}

/// What a guide's page is made from.
struct Making {
    deck: String,
    /// The deck's list, as what is kept of the site has it.
    list: String,
    name: String,
    book: GuideBook,
    lists: Lists,
    known: Known,
    now: i64,
}

/// One going to GitHub: what it knows of the site, and the token it goes with.
struct Errand {
    state: SiteState,
    token: String,
    http: Box<dyn Http + Send>,
    end: Ends,
}

/// The mark's files by their names, and a hash of them all.
fn mark() -> (Vec<(&'static str, &'static [u8])>, String) {
    let files: Vec<_> = site_head::ASSETS.iter().copied().zip(FILES).collect();
    let each: Vec<String> = files.iter().map(|(name, bytes)| format!("{name} {}", sha256::hex(bytes))).collect();
    (files, sha256::hex(each.join("\n").as_bytes()))
}

fn body(answer: &Answer) -> String {
    String::from_utf8_lossy(&answer.body).into_owned()
}

impl Errand {
    /// What is known of the site is this from now on, kept as it goes.
    fn keep(&mut self, change: impl FnOnce(&mut SiteState)) {
        change(&mut self.state);
        self.end.say(Told::State(Box::new(self.state.clone())));
    }

    fn ask(&self, method: &'static str, path: &str, says: Option<String>) -> Result<Answer, String> {
        let branch = says.is_none().then_some(self.state.branch.as_str());
        let mut request = Request::new(method, site_publish::contents_url(&self.state.repo, path, branch));
        request.headers = site_publish::headers(&self.token).into();
        if let Some(says) = says {
            request.content_type = Some("application/json".into());
            request.body = says.into_bytes();
        }
        let answer = self.http.send(&request).map_err(|_| UNREACHED.to_string())?;
        // What is looked for is sent on by itself, and what is written is not. GitHub sends it on where a repository was given another name: to
        // itself, and nowhere else does the token go.
        let itself = format!("{}/", site_publish::API);
        match answer.on.as_deref().filter(|on| MOVED.contains(&answer.status) && on.starts_with(&itself)) {
            Some(on) if method == "PUT" => {
                request.url = on.to_string();
                self.http.send(&request).map_err(|_| UNREACHED.to_string())
            }
            _ => Ok(answer),
        }
    }

    fn failure(&self, answer: &Answer) -> String {
        site_publish::failure(answer.status, &body(answer), &self.state)
    }

    /// What GitHub calls the repository `repo` whatever its name: one it had before leads to the same.
    fn number(&self, repo: &str) -> Option<String> {
        let mut request = Request::new("GET", format!("{}/repos/{repo}", site_publish::API));
        request.headers = site_publish::headers(&self.token).into();
        let answer = self.http.send(&request).ok().filter(|answer| answer.status == 200)?;
        match json::parse_strict(&body(&answer)).ok()?.as_object()?.get("id")? {
            Element::Primitive { content, .. } => Some(content.clone()),
            _ => None,
        }
    }

    /// Whether `repo` is the old place under another name.
    fn renamed_to(&self, repo: &str) -> bool {
        self.number(&self.state.repo).is_some_and(|was| self.number(repo) == Some(was))
    }

    /// Git's hash of the repository's `path`; none where there is no such file.
    fn there(&self, path: &str) -> Result<Option<String>, String> {
        let answer = self.ask("GET", path, None)?;
        match answer.status {
            200 => Ok(site_publish::sha_in(&body(&answer))),
            404 => Ok(None),
            _ => Err(self.failure(&answer)),
        }
    }

    /// `learnAddress()`: the site's own address from the repository's `CNAME`, once. A nicety: where it cannot be read the
    /// guide goes up without it.
    fn learn_address(&mut self) {
        if !kotlin::is_blank(&self.state.address) {
            return;
        }
        let answer = self.ask("GET", "CNAME", None).ok().filter(|answer| answer.status == 200);
        let address = answer.map(|answer| site_publish::address_from(site_publish::text_in(&body(&answer)).as_deref()));
        if let Some(address) = address.filter(|address| !address.is_empty()) {
            self.keep(|state| state.address = address);
        }
    }

    /// `upload(page, message, path)`: `holds` written to the repository's `path`, over the one there. `guide`, a deck and its
    /// guide's title, is the one that is up from the moment it goes out: an answer that is lost, or the server's own trouble,
    /// does not say that it was not taken. Only a plain refusal does, and then the one before it still is.
    fn upload(&mut self, holds: &[u8], message: &str, path: &str, guide: Option<(&str, &str)>) -> Result<(), String> {
        let sha = self.there(path)?;
        let says = site_publish::put_body(message, holds, &self.state.branch, sha.as_deref());
        let was = (self.state.deck.clone(), self.state.title.clone(), self.state.page_hash.clone());
        if let Some((deck, title)) = guide {
            self.keep(|state| (state.deck, state.title, state.page_hash) = (deck.into(), title.into(), String::new()));
        }
        let answer = self.ask("PUT", path, Some(says))?;
        if !(200..=201).contains(&answer.status) {
            if guide.is_some() && answer.status < 500 {
                self.keep(|state| (state.deck, state.title, state.page_hash) = was);
            }
            return Err(self.failure(&answer));
        }
        let sha = git_blob::sha(holds);
        self.keep(|state| {
            let written = &mut state.written.0;
            match written.iter_mut().find(|(name, _)| name == path) {
                Some((_, kept)) => *kept = sha,
                None => written.push((path.to_string(), sha)),
            }
        });
        Ok(())
    }

    /// `putMark()`: the outside mark's files beside the page, only when they are not the ones written last.
    fn put_mark(&mut self) -> Result<(), String> {
        let (files, hash) = mark();
        if hash == self.state.assets_hash {
            return Ok(());
        }
        for (name, bytes) in files {
            self.upload(bytes, &format!("The guide's icon: {name}"), name, None)?;
        }
        self.keep(|state| state.assets_hash = hash);
        Ok(())
    }

    /// `publishNow(deckId)`.
    fn publish(&mut self, made: &Making, reach: &dyn Reach) -> Outcome {
        let shared = site_publish::book_for(&made.book);
        let title = if kotlin::is_blank(&made.book.title) { &made.name } else { &made.book.title };
        // The site's own address first, so the head can name its picture whole.
        self.learn_address();
        let pictures = |url: &str| reach.picture(url);
        let page = guide_page::html(&made.known, &shared, &made.lists, &site_publish::notes(), made.now, &pictures)?;
        let page = site_head::into(&page, title, &site_head::description(title, &made.name), &self.state.address);
        let hash = sha256::hex(page.as_bytes());
        let read = made.book.updated_at;
        if hash == self.state.page_hash && self.state.deck == made.deck {
            self.put_mark()?;
            self.keep(|state| (state.book_at, state.list) = (read, made.list.clone()));
            return Ok(format!("Already up to date at {}.", site_publish::shown_at(&self.state)));
        }
        self.upload(page.as_bytes(), &site_publish::message(title), site_publish::PAGE, Some((&made.deck, title)))?;
        self.keep(|state| {
            (state.published_at, state.book_at, state.page_hash) = (made.now, read, hash);
            state.list.clone_from(&made.list);
        });
        let icon = self.put_mark();
        let at = site_publish::shown_at(&self.state);
        if let Err(why) = icon {
            return Err(format!("\u{201c}{title}\u{201d} is up at {at}, but its icon is not: {why}"));
        }
        Ok(format!("Published \u{201c}{title}\u{201d} at {at}. It shows there in a minute or two."))
    }

    /// `takeDownNow()`: the placeholder goes back up, wearing the mark as well.
    fn take_down(&mut self, now: i64) -> Outcome {
        let about = site_head::description("Guide", "");
        let page = site_head::into(site_publish::PLACEHOLDER, "Guide", &about, &self.state.address);
        self.upload(page.as_bytes(), site_publish::TAKE_DOWN, site_publish::PAGE, None)?;
        let hash = sha256::hex(page.as_bytes());
        self.keep(|state| {
            (state.deck, state.title, state.allowed) = (String::new(), String::new(), String::new());
            (state.published_at, state.book_at, state.page_hash) = (now, 0, hash);
            state.list = String::new();
        });
        let icon = self.put_mark();
        let at = site_publish::shown_at(&self.state);
        if let Err(why) = icon {
            return Err(format!("The guide is taken down at {at}, but the icon could not be written: {why}"));
        }
        Ok(format!(
            "Taken down: {at} shows the placeholder in a minute or two. The icon files stay, so the address keeps its icon."
        ))
    }

    /// `checkForeign()`: the files Publish would write over that this app did not write, and why one could not be read.
    fn foreign(&self) -> (Vec<&'static str>, Option<String>) {
        let (files, hash) = mark();
        let mut names = vec![site_publish::PAGE];
        if hash != self.state.assets_hash {
            names.extend(site_head::ASSETS);
        }
        let ours: Vec<_> = files.iter().map(|(name, bytes)| ((*name).to_string(), git_blob::sha(bytes))).collect();
        let (mut there, mut problem) = (Vec::new(), None);
        for name in &names {
            match self.there(name) {
                Ok(Some(sha)) => there.push(((*name).to_string(), sha)),
                Ok(None) => {}
                Err(why) => problem = Some(why),
            }
        }
        (site_publish::foreign(&names, &there, &self.state, &ours), problem)
    }
}

/// `reviewSummary(deckId, book)`: how far the person's own review of the guide got. It never goes up itself.
fn review(app: &App, deck: &str, book: &GuideBook, held: Option<&Deck>) -> Option<String> {
    let path = format!("ai/{}", book_notes::path(deck));
    let root = app.folder.as_ref()?;
    let raw = text(Some(root), &path);
    if raw.is_none() && !root.list("ai/guides").is_ok_and(|names| names.iter().any(|name| path.ends_with(name))) {
        return None;
    }
    let notes = book_notes::read(raw.as_deref());
    let unread = !notes.review_storage_readable() || !notes.unread_reviews.is_empty() || !notes.unread.is_empty();
    if raw.is_none() || unread {
        return Some("Some review records could not be checked.".to_string());
    }
    if kotlin::is_blank(&notes.review_scope) && notes.reviews.is_empty() {
        return None;
    }
    let Some(held) = held else { return Some("Check the saved deck before publishing.".to_string()) };
    let taught = text(Some(root), &format!("ai/{}", ai_memory::path(MemoryKind::Guide, Some(deck))));
    let taught = taught.filter(|notes| !kotlin::is_blank(notes)).map(|notes| reader_guide::hash_of(&notes));
    let print = ledger::fingerprint(held, Some(&|id| app.builder.cards.by_id(id)));
    let against =
        Against { deck_print: &print, deck: Some(held), teaching_hash: taught.as_deref(), now: crate::library::now() };
    let Ok(items) = guide_review::scan(book, &notes, against) else {
        return Some("Review status unavailable.".to_string());
    };
    let (open, stale) = (items.iter().filter(|i| !i.complete).count(), items.iter().filter(|i| i.stale).count());
    Some(match open {
        0 => "Review record complete when this dialog opened. Recheck after a sync or edit.".to_string(),
        open => format!("Review Center \u{b7} {open} open, including {stale} changed since review."),
    })
}

/// The chapters that go up and were written on an older list of the deck, as the reader marks them.
fn older(app: &App, book: &GuideBook, held: &Deck) -> Option<String> {
    let print = ledger::fingerprint(held, Some(&|id| app.builder.cards.by_id(id)));
    let of = book_freshness::of(&site_publish::book_for(book), Some(&print), None, &[ledger::fingerprint_v1(held)]);
    site_publish::on_an_older_list(book, &of.older_deck)
}

// ---- what the app asks of it -----------------------------------------------------------------------------------------

/// GitHub and the pictures are reached with `reach` from now on, and the token is in `secrets`.
pub fn reached_by(app: &mut App, reach: Arc<dyn Reach>, secrets: Secrets) {
    app.with(|site: &mut Site, app| {
        site.has_token = secrets.get(site_publish::TOKEN).is_some();
        (site.reach, site.secrets) = (Some(reach), Some(secrets));
        site.refresh(app);
    });
}

/// What the threads told, taken in. Whether anything did.
pub fn follow(app: &mut App) -> bool {
    if app.held::<Site>().is_none_or(|site| site.reach.is_none()) {
        return false;
    }
    app.with(|site: &mut Site, app| {
        let mut any = false;
        while let Ok(told) = site.told.1.try_recv() {
            any = true;
            match told {
                // The person may have named another repository meanwhile: what was written to the last is not on it.
                Told::State(state) => {
                    if (&state.repo, &state.branch) == (&site.state.repo, &site.state.branch) {
                        site.save(app, *state);
                    }
                }
                Told::Ended(words) => site.ended(app, words),
                Told::Foreign(turn, foreign, problem) => {
                    if let Some(asking) = site.asking.as_mut().filter(|asking| asking.turn == turn) {
                        (asking.foreign, asking.foreign_problem) = (Some(foreign), problem);
                    }
                }
                Told::Renamed(turn) => {
                    if site.working.is_none()
                        && let Some(moves) = site.moves.take_if(|moves| moves.turn == turn)
                    {
                        let state = SiteState { repo: moves.repo, ..site.state.clone() };
                        site.save(app, state);
                        site.said = Some(
                            "It is the same repository under its new name: your guide is still known there.".into(),
                        );
                    }
                }
            }
        }
        any
    })
}

/// Asks the person whether `deck`'s guide goes up (`SitePublisher.asking`): the reader's Publish, and nothing else, calls it.
pub fn ask(app: &mut App, deck: &str) {
    let guide = book(app, deck);
    let held = stored(app, deck).map(|stored| stored.entry.deck);
    let review = guide.as_ref().and_then(|book| review(app, deck, book, held.as_ref()));
    let older = guide.as_ref().zip(held.as_ref()).and_then(|(book, held)| older(app, book, held));
    app.with(|site: &mut Site, app| {
        site.known(app);
        site.turns += 1;
        let turn = site.turns;
        site.asking = Some(Asking {
            deck: deck.to_string(),
            turn,
            title: guide.as_ref().map(|book| book.title.clone()),
            methodology: guide.is_some_and(|book| !kotlin::is_blank(&book.methodology)),
            review,
            older,
            // With nothing to read it from there is nothing to say of it.
            foreign: Some(Vec::new()),
            foreign_problem: None,
        });
        let last = Told::Foreign(turn, Vec::new(), Some("The repository could not be read.".into()));
        let Some(mut errand) = site.errand(app, Some(last)) else { return };
        if let Some(asking) = &mut site.asking {
            asking.foreign = None;
        }
        let run = move || {
            let (foreign, problem) = errand.foreign();
            errand.end.with(Told::Foreign(turn, foreign, problem));
        };
        let _ = thread::Builder::new().name("the site's files".into()).spawn(run);
    });
    app.open_dialog(Publish);
}

/// The deck `id` was deleted: a guide of it that is up comes down, since the person can no longer reach it to take it down.
pub fn forget_deck(app: &mut App, id: &str) {
    app.with(|site: &mut Site, app| site.forget(app, id));
}

/// The deck `id` was deleted on another device, and a sync brought that here (B678). What is up stays up, since nobody at this
/// device asked for it to come down, and the person is told where to take it down.
pub fn deleted_elsewhere(app: &mut App, id: &str) {
    app.with(|site: &mut Site, app| {
        site.gone_elsewhere.push(id.to_string());
        site.known(app);
        if site.working.is_none() {
            site.tell_orphan(app);
        }
    });
}

/// What Settings shows of the site.
pub(crate) struct Shown<'a> {
    /// What is kept of it.
    pub state: &'a SiteState,
    /// Whether a token is saved here.
    pub has_token: bool,
    /// Why nothing can be put up yet.
    pub problem: Option<&'static str>,
    /// What is under way.
    pub working: Option<&'static str>,
    /// The last outcome.
    pub said: Option<&'a str>,
    /// How the guide that is up stands to the one that is kept.
    pub stands: Stands,
    /// Whether what is kept of it could not be read yet.
    pub unread: bool,
    /// The place that waits for the person's word.
    pub moves: Option<&'a Moves>,
}

/// Whether a guide is going up or coming down.
pub fn busy(app: &App) -> bool {
    app.held::<Site>().is_some_and(|site| site.working.is_some())
}

/// The site as it is, once something made it.
pub(crate) fn shown(app: &App) -> Option<Shown<'_>> {
    app.held::<Site>().map(|site| Shown {
        state: &site.state,
        has_token: site.has_token,
        problem: site.problem(),
        working: site.working,
        said: site.said.as_deref(),
        stands: site.stands,
        unread: site.unread,
        moves: site.moves.as_ref(),
    })
}

/// Reads again whether the guide that is up has changed since: Settings does as it opens.
pub(crate) fn refresh(app: &mut App) {
    app.with(|site: &mut Site, app| {
        if site.unread && site.known(app) && site.working.is_none() {
            site.down_if_gone(app);
        }
        site.refresh(app);
    });
}

/// `setRepo(typed, branch)`: another place, which forgets what was up on the last one; while a guide is up there, or on its way, it waits for
/// the person's word ([`Moves`]), and a name that is none is not taken. Kotlin forgets it at once.
pub(crate) fn set_repo(app: &mut App, typed: &str, branch: &str) {
    let repo = site_publish::repo_of(typed).to_string();
    let branch = if kotlin::is_blank(branch) { "main" } else { kotlin::trim(branch) }.to_string();
    app.with(|site: &mut Site, app| {
        if !site.known(app) {
            app.note(UNREAD);
            return;
        }
        // The place that is used, named again: a slip before it is put right.
        if (&repo, &branch) == (&site.state.repo, &site.state.branch) {
            site.moves = None;
            return;
        }
        // GitHub takes a name in large and small letters for the same one.
        if branch == site.state.branch && repo.eq_ignore_ascii_case(&site.state.repo) {
            let state = SiteState { repo, ..site.state.clone() };
            site.save(app, state);
            site.moves = None;
            return;
        }
        let waits = site.working.is_some() || !kotlin::is_blank(&site.state.deck);
        if waits && site_publish::repo_problem(&repo).or_else(|| site_publish::branch_problem(&branch)).is_some() {
            return;
        }
        site.turns += 1;
        let moves = Moves { repo, branch, turn: site.turns };
        if !waits {
            site.moves = None;
            return site.moves_to(app, moves);
        }
        site.looks(app, &moves);
        site.moves = Some(moves);
    });
}

/// The place that waits is let go of, and the old one stays.
pub(crate) fn stays(app: &mut App) {
    app.with(|site: &mut Site, _| site.moves = None);
}

/// The person leaves the page where it is, and it is no longer Neue's: the place that waited is taken.
pub(crate) fn leaves_it(app: &mut App) {
    app.with(|site: &mut Site, app| {
        if site.working.is_some() {
            return;
        }
        let Some(moves) = site.moves.take() else { return };
        let (title, at) = (site.state.title.clone(), site_publish::shown_at(&site.state));
        site.moves_to(app, moves);
        let words = format!(
            "\u{201c}{title}\u{201d} stays public at {at}. Neue no longer knows of it: take it down on GitHub."
        );
        site.said = Some(words.clone());
        app.note(words);
    });
}

/// `setToken(token)`: kept with the app's secrets; none taken away. Whether it was: why not is said.
pub(crate) fn set_token(app: &mut App, token: &str) -> bool {
    let token = kotlin::trim(token).to_string();
    app.with(|site: &mut Site, app| {
        let Some(secrets) = &site.secrets else { return false };
        let kept = if token.is_empty() {
            secrets.remove(site_publish::TOKEN)
        } else {
            secrets.put(site_publish::TOKEN, &token)
        };
        let is_kept = kept.is_ok();
        match kept {
            Ok(()) => site.has_token = !token.is_empty(),
            Err(why) => app.note_lasting(why, 10_000),
        }
        is_kept
    })
}

/// The person's Update, of the guide that is up.
pub(crate) fn update(app: &mut App) {
    app.with(|site: &mut Site, app| {
        let deck = site.state.deck.clone();
        site.publish(app, &deck);
    });
}

/// The person's Take down.
pub(crate) fn take_down(app: &mut App) {
    app.with(|site: &mut Site, app| site.take_down(app));
}

// ---- the person's yes ------------------------------------------------------------------------------------------------

const CANCEL: &str = "site:cancel";
const YES: &str = "site:publish";
/// To where the repository and the token are said.
const SET_UP: &str = "site:set-up";

/// `SitePublishDialog`: where, in place of what, what goes and what stays.
struct Publish;

impl Publish {
    /// Why it cannot be pressed now.
    fn off(site: &Site, asking: &Asking) -> Option<&'static str> {
        site.problem().or(site.working).or_else(|| match () {
            () if asking.title.is_none() => Some("This deck has no guide yet"),
            () if asking.foreign.is_none() => Some("Reading the repository"),
            () => None,
        })
    }
}

impl Dialog for Publish {
    fn title(&self, _: &App) -> String {
        "Publish the guide".to_string()
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let site = app.held::<Site>()?;
        let asking = site.asking.as_ref()?;
        let state = &site.state;
        let title = asking.title.as_deref().filter(|title| !kotlin::is_blank(title)).unwrap_or("this guide");
        let mut said = Vec::new();
        if kotlin::is_blank(&state.repo) {
            said.push(kit.words(
                "A guide goes up at a place of your own at GitHub. Set it up once, in Settings \u{203a} Sharing & integrations \
                 \u{203a} Published guide, and then press Publish again.",
                true,
                false,
            ));
        } else if let Some(problem) = site.problem() {
            said.push(kit.words(problem, true, false));
        } else {
            let place = match () {
                () if state.deck == asking.deck => ", over the copy there now.".to_string(),
                () if !kotlin::is_blank(&state.deck) => format!(", in place of \u{201c}{}\u{201d}.", state.title),
                () => ".".to_string(),
            };
            let at = site_publish::shown_at(state);
            said.push(kit.words(&format!("\u{201c}{title}\u{201d} goes up at {at}{place}"), false, false));
        }
        let replacing = asking.foreign.as_deref().map(site_publish::replacing).filter(|words| !words.is_empty());
        said.extend(replacing.map(|words| kit.words(&words, true, false)));
        said.extend(asking.foreign_problem.as_deref().map(|words| kit.words(words, false, true)));
        said.extend(asking.older.as_deref().map(|words| kit.words(words, true, false)));
        said.extend(asking.review.as_deref().map(|words| kit.words(words, true, false)));
        if asking.methodology {
            said.push(kit.words("Includes the public Methodology text.", false, true));
        }
        let stays = [
            "The published page includes the finished chapters, artwork, fonts and pictures.",
            "Notes, highlights, private review records and Heavy Swarm's chapters stay out of the public guide.",
            "Anyone with the address can read it. Where the guide quotes a course someone sells, check they are happy for it \
             to be public.",
        ];
        said.push(Node::column(0, Bias::START, stays.map(|words| kit.words(words, false, true)).into()));
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, said))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let cancel = kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL));
        let Some((site, asking)) = app.held::<Site>().and_then(|site| Some((site, site.asking.as_ref()?))) else {
            return vec![cancel];
        };
        let off = Self::off(site, asking);
        if site.problem().is_some() && !site.unread {
            let goes = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
            return vec![cancel, kit.action("Set it up", goes).pressing(Press::new(SET_UP))];
        }
        let words = if site.state.deck == asking.deck { "Update the guide" } else { "Publish the guide" };
        let style = ActionStyle { primary: true, disabled: off.is_some(), ..ActionStyle::default() };
        vec![cancel, kit.action(words, style).pressing(Press::new(YES).unless(off.is_some(), off))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        app.with(|site: &mut Site, app| {
            let Some(asking) = site.asking.take() else { return };
            if name == YES && Self::off(site, &asking).is_none() {
                site.publish(app, &asking.deck);
            }
        });
        if name == SET_UP {
            app.go(PageId::Settings, Some(SettingsTopic::Site.name().into()));
        }
        After::Closes
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|site: &mut Site, _| site.asking = None);
    }
}

const NO: &str = "site:not-whole";
const ALL_THE_SAME: &str = "site:whole";

/// Asked before a list that came whole from `YGOPRODeck` goes up, by the reader's Publish or by Settings' Update.
struct Whole;

impl Dialog for Whole {
    fn title(&self, _: &App) -> String {
        "Publish a list from YGOPRODeck?".to_string()
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let came = app.held::<Site>()?.came.as_ref()?;
        let from = if came.line.is_empty() { String::new() } else { format!(": {}", came.line) };
        let mut said = vec![
            format!("This deck came from YGOPRODeck{from}."),
            "They ask apps not to put their deck lists up on other sites, and may shut out one that does. Neue would then get no cards and no pictures from there."
                .to_string(),
            "The guide shows the whole list to anyone with the address. Publish it only if this is your own deck, or if they \
             have said yes."
                .to_string(),
        ];
        match came.changed {
            0 => {}
            1 => said.push("You have changed 1 card since.".to_string()),
            n => said.push(format!("You have changed {n} cards since.")),
        }
        let said = said.iter().map(|words| kit.words(words, false, false)).collect();
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, said))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        // Neither is the one to press.
        let action = |words, name| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
        vec![action("Cancel", NO), action("Publish all the same", ALL_THE_SAME)]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        app.with(|site: &mut Site, app| {
            let Some(came) = site.came.take().filter(|_| name == ALL_THE_SAME) else { return };
            if site.working.is_some() {
                app.note("Your site is busy just now, so nothing went up. Try again in a moment.");
                return;
            }
            let state = SiteState { allowed: came.list, ..site.state.clone() };
            site.save(app, state);
            site.publish(app, &came.deck);
        });
        After::Closes
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|site: &mut Site, _| site.came = None);
    }
}
