//! Everything the window can be told by name (`NeuePalette.kt`): the palette's rows, and a phone's More. What a page has of
//! its own it says itself ([`Page::commands`], [`Page::more`]); what is here is the window's and the deck's, since the deck
//! being built is every page's. A row whose tool has not been brought over yet stands in its place and says so.

use neue_core::deck::play_choice::PlayChoice;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::form_factor::{FormFactor, ScreenOrientation};
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::search_query::SearchScope;
use neue_core::stored::generated::NeueTheme;

use super::app::App;
use super::menu::{Menu, Row};
use super::page::{Page, PageId};
use super::palette::Command;
use super::rail::turns;
use crate::ai::hands;
use crate::builder::{BuilderState, Selection};
use crate::deck_files::{self, Format, Which};
use crate::menus::{self, Ask};
use crate::{lists, offline, reader, rules, sets, updates};
use neue_core::ai::chat::{MODE_PRINCIPLES, MODE_REFACTOR, MODE_WRITE};

/// What Legality and Genesys are also called (`LEGALITY_WORDS`, `GENESYS_WORDS`).
const LEGALITY: &[&str] =
    &["issues", "banlist", "ban list", "F&L", "forbidden", "limited", "format", "legal", "check against"];
const GENESYS: &[&str] = &["genesys", "points", "format", "legal"];
const GUIDE: &[&str] =
    &["player's guide", "player\u{2019}s guide", "reader's guide", "reader\u{2019}s guide", "handbook"];

/// The most cards a search in the palette finds.
const CARDS: usize = 12;

/// A row whose tool is not here yet.
fn missing(group: &str, label: &str) -> Command {
    let said = format!("\u{201c}{label}\u{201d}");
    Command::new(group, label, move |app: &mut App| app.missing(&said))
}

/// The palette's rows for what is typed (`commands`): Go in the pages' own order, the page on show's own, the rest and App,
/// the other pages' own, then the cards it names.
pub(super) fn commands(app: &App, pages: &[Box<dyn Page>], on: PageId, query: &str) -> Vec<Command> {
    let words = neue_core::kotlin::trim(query).to_lowercase();
    let mut rows: Vec<Command> = PageId::ALL
        .into_iter()
        .map(|page| {
            let label = match page {
                PageId::World => "Ai World",
                PageId::Mapper => "Gameplay Mapper",
                page => page.title(),
            };
            Command::action("Go", label, turns(page))
        })
        .collect();
    rows.extend(pages.iter().filter(|page| page.id() == on).flat_map(|page| page.commands(app, true)));
    rows.extend(rest(app));
    for page in pages.iter().filter(|page| page.id() != on) {
        let name = if page.id() == PageId::World { "Ai World" } else { page.id().title() };
        // Its keys do something else here or nothing: the row names its page instead.
        rows.extend(page.commands(app, false).into_iter().map(|mut row| {
            row.hint = row.hint.map(|_| format!("on {name}"));
            row
        }));
    }
    rows.extend(assistant(app));
    rows.push(Command::new("App", "Report an issue \u{2192}", |app: &mut App| updates::report(app)));
    rows.retain(|row| row.answers(&words));
    if words.chars().count() >= 2 && app.builder.cards.size() > 0 {
        rows.extend(cards(&app.builder, query));
    }
    rows
}

/// The assistant's own, while it is on.
fn assistant(app: &App) -> Vec<Command> {
    if !hands::enabled(app) {
        return Vec::new();
    }
    let name = &app.settings().ai.name;
    let act = |label: String, action| Command::action(name, label, action);
    let does = |label: String, does: fn(&mut App)| Command::new(name, label, does);
    let missing = |label: String, what: &'static str| Command::new(name, label, move |app: &mut App| app.missing(what));
    vec![
        act(format!("{name}: open or close"), DeskAction::AiPanel),
        act(format!("{name}: speak to it"), DeskAction::AiVoice),
        act(format!("{name}: talk mode, a conversation out loud"), DeskAction::AiTalk),
        does(format!("{name}: new conversation"), hands::new_chat),
        missing(format!("{name}: set up a connection"), "Setting up a connection"),
        missing(format!("{name}'s brain: read and edit what it knows"), "Ai's brain"),
        does(format!("{name}'s context: how full it is, and make room"), hands::open_context),
        missing(format!("{name}'s test scores: questions with known answers"), "Ai's test scores").also(&[
            "trust",
            "accuracy",
            "benchmark",
            "eval",
        ]),
        does(format!("{name}: settings \u{2014} model, effort and the rest"), hands::open_settings),
        does(format!("{name}: Fine Tuning, teach it this deck"), |app| hands::teach(app, None)),
        does(format!("{name}: learn this deck from first principles"), |app| hands::teach(app, Some(MODE_PRINCIPLES))),
        does(format!("{name}: refactor this deck's teaching notes"), |app| hands::teach(app, Some(MODE_REFACTOR))),
        missing(format!("{name}: this deck's teaching notes"), "A deck's teaching notes"),
        does(format!("{name}: write the player's guide for this deck"), |app| hands::teach(app, Some(MODE_WRITE)))
            .also(&["write this deck's reader's guide", "player\u{2019}s guide"]),
        does(format!("{name}: learn about you"), hands::learn_about),
        missing(format!("{name}: your profile"), "Your profile"),
        missing(format!("{name}: what can you do?"), "Ai's show of what it can do"),
    ]
}

/// The cards `query` names, each added by its row, or to the Side Deck with Shift.
fn cards(state: &BuilderState, query: &str) -> Vec<Command> {
    let found = state.cards.search(query, &CardFilter::NONE, SearchScope::Names, CARDS, || false);
    let rows = found.cards.iter().map(|card| {
        let id = card.id;
        let hint = if state.remaining(card) > 0 { "Enter \u{b7} Shift Enter side" } else { "At the limit" };
        Command {
            hint: Some(hint.to_string()),
            alt: Some(std::rc::Rc::new(move |app: &mut App| add(app, id, true))),
            ..Command::new("Card", card.name.clone(), move |app: &mut App| {
                add(app, id, false);
                app.builder.selection = Some(Selection::InPool(id, 0));
                app.go(PageId::Builder, None);
            })
        }
    });
    rows.collect()
}

fn add(app: &mut App, id: CardId, side: bool) {
    if let Some(card) = app.builder.cards.by_id(id).cloned() {
        let section = if side { DeckSection::Side } else { card.required_section() };
        app.builder.add_card(&card, section);
    }
}

/// The deck's, the pool's and the window's own rows, in Kotlin's order.
fn rest(app: &App) -> Vec<Command> {
    let (settings, state) = (app.settings(), &app.builder);
    let act = Command::action;
    let touch = state.form.touch();
    let writes = |label: &str, format: Format| {
        Command::new("Deck", label, move |app: &mut App| deck_files::export(app, &Which::Builder, format))
    };
    let hide = |shown: bool, what: &str| format!("{} the {what} deck", if shown { "Hide" } else { "Show" });
    let mut rows = vec![
        act("Deck", "Save", DeskAction::Save),
        act("Deck", "New deck", DeskAction::NewDeck),
        act("Deck", "Import a .ydk or .ydkx", DeskAction::Import),
        act("Deck", "Export", DeskAction::Export),
        writes("Export as a .ydk file", Format::Ydk),
        writes("Export as a .ydkx file, with groups", Format::Ydkx),
        writes("Copy the YDKe code", Format::Ydke),
        writes("Copy the decklist as text", Format::Text),
        Command::new("Deck", "Read this deck's guide", |app: &mut App| reader::page::open(app, None)).also(GUIDE),
        writes("Show the deck as a QR code to scan", Format::Qr),
        Command::new("Deck", hide(settings.extra_visible, "extra"), |app: &mut App| {
            app.update_settings(|s| s.extra_visible = !s.extra_visible);
        }),
        Command::new("Deck", hide(settings.side_visible, "side"), |app: &mut App| {
            app.update_settings(|s| s.side_visible = !s.side_visible);
        }),
        Command::new("Deck", if state.prefs.foil { "Foil off" } else { "Foil on" }, |app: &mut App| {
            app.builder.prefs.foil = !app.builder.prefs.foil;
        }),
        act("Deck", "Undo", DeskAction::Undo),
        act("Deck", "Redo", DeskAction::Redo),
        act("Deck", "Legality", DeskAction::Issues).also(LEGALITY),
        act("Deck", "Groups", DeskAction::Groups),
        act("App", "Zen, now", DeskAction::Zen),
        Command::new(
            "App",
            if settings.auto_zen { "Zen by itself: off" } else { "Zen by itself: on" },
            |app: &mut App| app.update_settings(|s| s.auto_zen = !s.auto_zen),
        ),
        act("Card", "Next artwork", DeskAction::NextArt),
        act("Cards", "Advanced search", DeskAction::AdvancedSearch),
        act("Cards", "Put the card on the list, or take it off", DeskAction::ListCard),
        act(
            "Cards",
            if settings.pool_list.is_some() { "Show every card in the pool" } else { "Show the list in the pool" },
            DeskAction::ShowList,
        ),
        lists::command(),
        act("Deck", "New group", DeskAction::NewGroup),
    ];
    rows.extend(sets::commands(app));
    let now = rules::played(app);
    rows.extend(PlayChoice::ENTRIES.into_iter().filter(|choice| *choice != now).map(|choice| {
        let words: &'static [&'static str] = match choice {
            PlayChoice::Tcg => &["format", "region", "TCG", "play"],
            PlayChoice::Ocg => &["format", "region", "OCG", "play"],
            PlayChoice::Genesys => GENESYS,
        };
        let label = format!("Play {}", choice.label());
        Command::new("Deck", label, move |app: &mut App| rules::play(app, choice)).also(words)
    }));
    let paper = settings.theme == NeueTheme::Paper;
    rows.extend([
        act("App", if paper { "Switch to ink (dark)" } else { "Switch to paper (light)" }, DeskAction::ToggleTheme),
        act("App", "Show or hide the pool", DeskAction::TogglePool),
        act("App", "Show or hide the inspector", DeskAction::ToggleInspector),
        act("App", if app.immersive() { "Leave immersive mode" } else { "Immersive mode" }, DeskAction::Immersive),
        act("Deck", "Screenshot of the deck", DeskAction::Screenshot),
        act("App", "Larger interface", DeskAction::ZoomIn),
        act("App", "Smaller interface", DeskAction::ZoomOut),
        act("App", "Keyboard shortcuts", DeskAction::Help),
        Command::new("App", "Check for updates", |app: &mut App| updates::check(app, true)),
        missing("App", "Show frame times"),
    ]);
    if touch {
        let next = orientation(state).next().label();
        let ask = |label: &str, ask: Ask| Command::new("Deck", label, move |app: &mut App| app.asked.push(ask.clone()));
        let mut rotate = ask(&format!("Rotate the screen: {next}"), Ask::Rotate);
        rotate.group = "App".to_string();
        rows.extend([
            rotate,
            ask("Scan a deck's QR code", Ask::ScanCamera),
            ask("Import a picture of a QR code", Ask::ScanPicture),
        ]);
    }
    rows.push(Command::new("App", "Refresh the card pool", |app: &mut App| offline::update(app)));
    if !touch {
        // A seminar is recorded on a desk alone.
        rows.push(
            act("Seminar", "Record a seminar", DeskAction::SeminarRecord)
                .also(&["record", "teach", "lesson", "explain"]),
        );
        rows.push(
            Command::new(
                "Seminar",
                "Seminars: read, write out or delete the ones kept",
                crate::ai::seminar::list::open,
            )
            .also(&["transcribe", "recordings"]),
        );
    }
    rows
}

/// The way the screen may turn now (`NeueState.orientation`).
fn orientation(state: &BuilderState) -> ScreenOrientation {
    let form = if state.form.phone() { FormFactor::Phone } else { FormFactor::Tablet };
    ScreenOrientation::resolve(state.prefs.orientation.as_deref(), form, false)
}

/// A phone's More (`phoneMenu`): every tool a desk has room for, under the thumb. A menu one of its rows opens stands where
/// it stood.
pub(super) fn phone_menu(app: &App, page: &dyn Page, at: (f32, f32)) -> Menu {
    let state = &app.builder;
    let own = page.more(app, at);
    let go = |key: &str, label: &str, hint: &str, page: PageId| {
        Row::new(key, label, move |app: &mut App| app.go(page, None)).hint(hint)
    };
    let act = |key: &str, label: &str, action: DeskAction| Row::new(key, label, move |app: &mut App| app.run(action));
    let now = orientation(state);
    let mut rows = own.first;
    rows.push(act("search", "Search cards and commands", DeskAction::Palette).hint("Search").apart(own.apart));
    rows.push(
        Row::new("companion", "Duel Companion", |app: &mut App| app.asked.push(Ask::Companion))
            .hint("Life points, timer and cards"),
    );
    if hands::enabled(app) {
        let name = app.settings().ai.name.clone();
        let missing =
            |key: &str, label: String, what: &'static str| Row::new(key, label, move |app: &mut App| app.missing(what));
        rows.push(Row::new("ai", name.clone(), |app: &mut App| hands::set_open(app, true)).hint("Your assistant"));
        rows.push(missing("ai-brain", format!("Look into {name}"), "Ai's brain").hint("What it knows"));
        rows.push(missing("ai-scores", format!("{name}'s test scores"), "Ai's test scores").hint("Known answers"));
    }
    rows.push(act("studio", "Advanced search", DeskAction::AdvancedSearch));
    rows.push(go("present", "Present", "Deck profiles as slides", PageId::Present));
    rows.push(go("duel", "Duel", "The duel simulator", PageId::Duel));
    rows.push(go("world", "Ai World", "Ai's own computer, watched", PageId::World));
    rows.push(go("shootout", "Shootout", "Hands judged, cards rated", PageId::Shootout));
    rows.push(go("mapper", "Gameplay Mapper", "The end boards a deck can make", PageId::Mapper));
    rows.extend(own.then);
    rows.push(menus::save(app));
    rows.push(menus::auto_save(app));
    rows.push(act("new", "New deck", DeskAction::NewDeck));
    rows.extend(own.last);
    rows.extend(menus::files(app, at));
    rows.push(
        Row::new("rotate", format!("Rotate: {}", now.next().label()), |app: &mut App| app.asked.push(Ask::Rotate))
            .hint(format!("Now {}", now.label()))
            .apart(true),
    );
    let full = if app.immersive() { "Leave full screen" } else { "Full screen" };
    rows.push(act("full", full, DeskAction::Immersive));
    let paper = app.settings().theme == NeueTheme::Paper;
    rows.push(Row::new(
        "theme",
        if paper { "Ink, the dark theme" } else { "Paper, the light theme" },
        App::toggle_theme,
    ));
    rows.push(act("gestures", "Gestures", DeskAction::Help));
    let newer = updates::available(app).map(|release| format!("Update to {}", release.version_name));
    rows.push(
        Row::new("updates", newer.unwrap_or_else(|| "Check for updates".to_string()), |app: &mut App| {
            updates::ask(app);
        })
        .hint(format!("v{}", app.version))
        .apart(true),
    );
    Menu::new("more", at, rows)
}
