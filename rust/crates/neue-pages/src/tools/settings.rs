//! The app itself (`AiDeckTools`): its settings, its pages, the desk's own actions, and a question to the person.

use neue_core::ai::ai_settings::{self, FORMAT, Refused, SEARCH_EFFECTS};
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat::MODE_DUEL;
use neue_core::ai::held::held_now;
use neue_core::ai::memory::persona;
use neue_core::ai::{tool_spec, tool_tiers};
use neue_core::deck::play_choice::PlayChoice;
use neue_core::duel::ai::secrets;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{Element, Object, to_text};
use neue_core::kotlin;
use neue_core::kotlinx::Typed;
use neue_core::model::card::Format;
use neue_core::operator::{decision_log, operator_lock, operator_reach};
use neue_core::stored::generated::NeuePreferences;

use super::policy::page_name;
use super::{Answer, Desk, Group, Law, Reply, edits, files, must, units};
use crate::rules;
use crate::shell::{App, PageId};

/// `AiPrefs.MAX_NAME`.
const MAX_NAME: usize = 24;

/// The person's own actions that record them.
const RECORDS: [DeskAction; 4] =
    [DeskAction::PresentRecord, DeskAction::PresentMute, DeskAction::SeminarRecord, DeskAction::SeminarMark];

/// The tools for the app itself.
pub(super) struct Settings;

impl Group for Settings {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        Some(match name {
            "get_settings" => {
                let app = &desk.app;
                let play = rules::played(app).label();
                let said = ai_settings::describe(app.settings(), play, app.builder.prefs.search_effects);
                Answer::json(said, "Read the settings").into()
            }
            "set_setting" => {
                let value = tool_spec::element(i, "value").cloned().unwrap_or(Element::Null);
                must(i, "key").map_or_else(Reply::Threw, |key| set_setting(desk, key, &value))
            }
            "navigate" => must(i, "page").map(|page| navigate(desk.app, page)).into(),
            "run_action" => must(i, "action").map(|action| run_action(desk, action)).into(),
            "ask_user" => ask_user(desk, i),
            _ => return None,
        })
    }
}

fn navigate(app: &mut App, page: &str) -> Answer {
    let Some(p) = PageId::ALL.into_iter().find(|p| kotlin::equals_ignore_case(page_name(*p), page)) else {
        return Answer::fail(format!("Pages: {}.", PageId::ALL.map(page_name).join(", ")));
    };
    app.go(p, None);
    Answer::ok(format!("On {}.", p.title()), format!("Went to {}", p.title()))
}

fn run_action(desk: &mut Desk<'_>, name: &str) -> Answer {
    let found = DeskAction::ENTRIES.iter().copied().find(|a| kotlin::equals_ignore_case(a.name(), name));
    // What only the person does: a Shootout answer would be kept as theirs, and a move at the duel table logged as theirs.
    if let Some(action) = found.filter(|a| DeskAction::person_only().contains(a)) {
        let yours = if action.name().starts_with("SHOOTOUT_") {
            "A Shootout hand is yours to judge only when Shootout asks you."
        } else if action == DeskAction::WorldRun {
            "Run code in the World with world_run."
        } else if RECORDS.contains(&action) {
            "Only they start a recording."
        } else {
            "At the duel table, move your own seat with duel_act."
        };
        return Answer::fail(format!(
            "{name} is the person's own to do: what it answers, marks or moves is kept as theirs. {yours}"
        ));
    }
    let Some(action) = found.filter(|a| a.ai_may_run()) else {
        return Answer::fail(format!("No action {name}."));
    };
    let steps = matches!(action, DeskAction::Undo | DeskAction::Redo);
    // On the Duel page undo takes back the table's last move, maybe the person's: a take-back is theirs to give.
    if steps && desk.app.page() == PageId::Duel {
        return Answer::fail(format!(
            "{name} on the Duel page would take back a move at the table, maybe the person's: ask them for a take-back instead."
        ));
    }
    if steps && let Some(why) = steps_nothing(desk.app.page()) {
        return Answer::fail(format!("{name} {why}"));
    }
    if steps
        && desk.app.page() != PageId::Present
        && let Some(why) = edits::held_back(desk, action == DeskAction::Redo, 1)
            .or_else(|| edits::not_yours(desk, action == DeskAction::Redo))
    {
        return Answer::fail(why);
    }
    // It runs once this is answered, where the law could no longer be asked of what it changes ([`under_law`]).
    if desk.law().is_some() && operator_lock::action_changes(Some(action)) {
        return Answer::fail(format!("Run {name} with desk_action: it says what came of it, and asks the 30-day law."));
    }
    desk.app.run(action);
    let words = kotlin::lowercase(name).replace('_', " ");
    let mut letters = words.chars();
    let first = letters.next().map(|c| kotlin::uppercase(c.encode_utf8(&mut [0; 4]))).unwrap_or_default();
    Answer::ok(format!("Done: {name}."), first + letters.as_str())
}

/// Why nobody but the person steps back or on again on `page`, after the action's name: on Siding it is what the person did, and on the
/// others there is nothing of the page's to step. None where the deck, a presentation or a table stands.
pub fn steps_nothing(page: PageId) -> Option<&'static str> {
    match page {
        PageId::Builder | PageId::Present | PageId::Duel => None,
        PageId::Siding => Some(
            "on Siding would take back what the person did to their plans: write a plan with set_siding_plan, or go to the \
             builder to step the deck.",
        ),
        _ => Some("does nothing on this page: the deck's steps are taken on the builder. Go there first."),
    }
}

/// A setting's path, as it was and as it would be, as JSON.
type Changes = Vec<(String, Option<String>, String)>;

/// `operatorSetting`: why these are the person's to change, when it is Claude at the desk who does. Asked before anything is done or anybody
/// asked; what is done is asked after, and written down, by [`under_law`] round every call.
fn refused(desk: &Desk<'_>, changes: &Changes) -> Option<String> {
    desk.law().filter(|_| !changes.is_empty())?.settings(desk.app, changes)
}

fn content(value: &Element) -> Option<&str> {
    // `(value as? JsonPrimitive)?.content`: a null is a primitive that says "null".
    if matches!(value, Element::Null) { Some("null") } else { value.content() }
}

fn set_setting(desk: &mut Desk<'_>, key: &str, value: &Element) -> Reply {
    let quoted = |word: &str| to_text(&Element::string(word));
    if key == FORMAT {
        let Some(play) = content(value).and_then(PlayChoice::parse) else {
            return Answer::fail("format is TCG, OCG or Genesys.").into();
        };
        let was = rules::played(desk.app).label();
        let change = vec![(key.to_string(), Some(quoted(was)), quoted(play.label()))];
        if let Some(why) = refused(desk, &change) {
            return Answer::fail(why).into();
        }
        rules::play(desk.app, play);
        return Answer::ok(format!("Playing {}.", play.label()), format!("Set to {}", play.label())).into();
    }
    if key == SEARCH_EFFECTS {
        let on = match content(value) {
            Some("true") => true,
            Some("false") => false,
            _ => return Answer::fail("searchEffects is true or false.").into(),
        };
        let was = desk.app.builder.prefs.search_effects;
        let change = vec![(key.to_string(), Some(was.to_string()), on.to_string())];
        if let Some(why) = refused(desk, &change) {
            return Answer::fail(why).into();
        }
        desk.app.builder.prefs.search_effects = on;
        let word = if on { "on" } else { "off" };
        return Answer::ok(format!("Searching card text: {on}."), format!("Card text search {word}")).into();
    }
    let next = match ai_settings::set(desk.app.settings(), key, value) {
        Ok(next) => next,
        Err(Refused::Said(why)) => return Answer::fail(why).into(),
        // Kotlin says the decoder's own words when they are short, which are its library's.
        Err(Refused::Value) => return Answer::fail(format!("That value does not fit {key}.")).into(),
    };
    let changes = if desk.law().is_some() { moved(desk.app.settings(), &next) } else { Vec::new() };
    if let Some(why) = refused(desk, &changes) {
        return Answer::fail(why).into();
    }
    // Never onto a connection that may do more than the one this run is on: only the person lifts a ceiling.
    if key == "ai.active"
        && let Some(to) = next.ai.connection()
    {
        let from = desk.talk.run_connection.as_ref().or_else(|| desk.prefs().connection());
        let from = from.map(|on| held_now(on, desk.prefs()));
        if let Some(why) = tool_tiers::switch_refusal(from.as_ref(), to) {
            return Answer::fail(why).into();
        }
    }
    // A new name goes through the rename, so the voice's file follows it too.
    if key == "ai.name" {
        rename(desk, &next.ai.name);
        let name = &next.ai.name;
        return Answer::ok(format!("Your name is now {name}."), format!("Renamed to {name}")).into();
    }
    if key == "ai.enabled" && !next.ai.enabled {
        let name = desk.name();
        let asked = Asked::Confirm {
            title: format!("Turn {name} off?"),
            detail: format!(
                "{name} and everything about it will be hidden until you turn it on again in Settings \u{203a} Assistant \u{203a} Connections."
            ),
            action: "set_setting".into(),
            whole: String::new(),
        };
        let (key, value) = (key.to_string(), value.clone());
        return Reply::Asks(
            asked,
            Box::new(move |desk, said| {
                if said == Said::Confirmed(true) {
                    apply(desk, &key, &value)
                } else {
                    Answer::fail(format!("The person kept {} on.", desk.name())).into()
                }
            }),
        );
    }
    apply(desk, key, value)
}

/// This one key set on the settings as they are now: what the person changed while they were asked stands (B427).
fn apply(desk: &mut Desk<'_>, key: &str, value: &Element) -> Reply {
    let Ok(next) = ai_settings::set(desk.app.settings(), key, value) else {
        return Answer::fail(format!(
            "{key} was not set: it no longer fits the settings, which were changed meanwhile. Read them again with get_settings."
        ))
        .into();
    };
    let flat = ai_settings::flatten(&next);
    let shown = flat.iter().find(|(k, _)| k == key).map_or(value, |(_, v)| v);
    let shown = to_text(shown);
    desk.app.update_settings(|s| *s = next);
    Answer::ok(format!("{key} is now {shown}."), format!("Set {key} to {shown}")).into()
}

/// Every setting that is not what it was, by the path to its own value (`ClaudeSettings.changes`): one inside another is
/// named by both, as a patch of Claude's names it.
fn moved(was: &NeuePreferences, will: &NeuePreferences) -> Changes {
    let tree = |prefs: &NeuePreferences| match prefs.write(&operator_reach::JSON) {
        Ok(Element::Object(tree)) => tree,
        _ => Object::default(),
    };
    let changes = decision_log::changes(&tree(was), &tree(will), 0);
    changes.into_iter().map(|c| (c.path, c.before, c.after)).collect()
}

/// The settings as an action finds them, with the two that are kept beside them.
struct Before(NeuePreferences, Format, bool);

impl Before {
    fn of(app: &App) -> Self {
        Self(app.settings().clone(), app.builder.format, app.builder.prefs.search_effects)
    }

    /// What is not as it was.
    fn moved(&self, app: &App) -> Changes {
        // A call that waits comes by here at every pass.
        let mut all = if self.0 == *app.settings() { Changes::new() } else { moved(&self.0, app.settings()) };
        let (was, now) = (&PlayChoice::of(self.1, self.0.genesys), &rules::played(app));
        if was != now {
            let quoted = |of: &PlayChoice| to_text(&Element::string(of.label()));
            all.push((FORMAT.to_string(), Some(quoted(was)), quoted(now)));
        }
        let now = app.builder.prefs.search_effects;
        if self.2 != now {
            all.push((SEARCH_EFFECTS.to_string(), Some(self.2.to_string()), now.to_string()));
        }
        all
    }

    /// All of it as it was, but for [`PLACES`]: the person stands where they stand.
    fn put_back(self, app: &mut App) {
        app.builder.format = self.1;
        app.builder.prefs.search_effects = self.2;
        app.update_settings(|s| {
            let now = std::mem::replace(s, self.0);
            (s.ai.panel_open, s.world.open, s.present.open) = (now.ai.panel_open, now.world.open, now.present.open);
        });
    }
}

/// The settings that say where the person is in the app, and nothing they decided, each with why. Every other that an action changes is a
/// decision, one that is added later among them.
pub const PLACES: [(&str, &str); 3] = [
    ("ai.panelOpen", "Ai's panel opens for whoever speaks to it"),
    ("world.open", "the World that is on its page, as another is made or opened"),
    ("present.open", "the presentation that is on its page, the same"),
];

/// What `does` does by Claude's hand, held to what the person decided of their settings (LATER 77 and 80). Only doing it tells which it
/// changes, so the `law` is asked after it, of all that moved but [`PLACES`]: where one is the person's to change every one of them is put
/// back. What stands is written down as Claude's before it is said to be done, or is put back too.
///
/// # Errors
///
/// Why the settings are as they were, and what came of the rest, which stands.
pub fn under_law<H, T>(
    host: &mut H,
    app: fn(&mut H) -> &mut App,
    law: &dyn Law,
    does: impl FnOnce(&mut H) -> T,
) -> Result<T, (String, T)> {
    let before = Before::of(app(host));
    let done = does(host);
    let app = app(host);
    let mut changes = before.moved(app);
    changes.retain(|(path, ..)| PLACES.iter().all(|(place, _)| place != path));
    if changes.is_empty() {
        return Ok(done);
    }
    let not_kept = |why| format!("Claude's change of a setting could not be written down: {why}.");
    let why = match law.settings(app, &changes) {
        Some(why) => why,
        None => match law.kept(app, &changes) {
            Ok(()) => return Ok(done),
            Err(why) => not_kept(why),
        },
    };
    let mut paths: Vec<&str> = changes.iter().map(|(path, ..)| path.as_str()).collect();
    paths.dedup();
    let why = format!("{why} Put back as it was: {}.", paths.join(", "));
    before.put_back(app);
    Err((why, done))
}

/// `AiState.rename`: a new name, which the voice's file and the conversation on screen learn too.
fn rename(desk: &mut Desk<'_>, to: &str) {
    let old = desk.prefs().name.clone();
    let clean = units(kotlin::trim(to), MAX_NAME);
    let clean = if kotlin::is_blank(&clean) { persona::DEFAULT_NAME.to_string() } else { clean };
    if clean == old {
        return;
    }
    if let Some(soul) = files::read(desk.app, persona::FILE) {
        // Its voice is left under the old name when it cannot be written; the name itself is a setting.
        let _ = files::write(desk.app, persona::FILE, &persona::rename(&soul, &old, &clean));
    }
    desk.app.update_settings(|s| s.ai.name.clone_from(&clean));
    if desk.talk.session.as_ref().is_some_and(|s| !s.turns.is_empty()) {
        desk.talk.renamed = Some(clean);
    }
}

/// `askUser`.
fn ask_user(desk: &mut Desk<'_>, i: &Object) -> Reply {
    let question = match must(i, "question") {
        Ok(question) => question.to_string(),
        Err(why) => return Reply::Threw(why),
    };
    let options = tool_spec::strings(i, "options");
    let multiple = tool_spec::bool(i, "multiple").unwrap_or(false);
    let index = &desk.app.builder.cards;
    // The cards a question is about, shown as their art.
    let words = tool_spec::strings(i, "cards");
    let cards: Vec<_> = words
        .iter()
        .take(6)
        .filter_map(|w| match card_words::resolve(w, index) {
            Resolved::Found { card, .. } => Some((card.id, card.name.clone())),
            Resolved::Unknown { .. } => None,
        })
        .collect();
    // At the duel table "No response" is always one of the answers, and five of Ai's own at most, so that it has a digit.
    let duel = desk.mode() == Some(MODE_DUEL);
    let mut offered: Vec<String> = options.iter().take(6).cloned().collect();
    if duel && !options.iter().any(|o| kotlin::equals_ignore_case(o, "No response")) {
        offered.truncate(5);
        offered.push("No response".into());
    }
    let heard: Vec<String> = tool_spec::strings(i, "heard")
        .iter()
        .map(|h| kotlin::trim(h).to_string())
        .filter(|h| !h.is_empty())
        .take(8)
        .collect();
    // At its own table its hidden cards stay out of the question as out of its words, and a hidden card's art is not shown;
    // the answer is handed back as Ai wrote the options.
    let ai_seat = desk.app.settings().duel.ai_seat;
    let table = if duel { crate::pages::duel::seen_by_both(desk.app) } else { None };
    let answered = |question: String, said: &str| {
        Answer::ok(
            format!("The person answered: {said}"),
            format!("{} \u{2192} {}", units(&question, 70), units(said, 90)),
        )
        .into()
    };
    let told = |said: Said| match said {
        Said::Words(words) => words,
        Said::Confirmed(yes) => if yes { "yes" } else { "no" }.to_string(),
    };
    let Some((state, catalog)) = table else {
        let asked = Asked::Question {
            question: question.clone(),
            options: offered,
            multiple,
            cards: cards.into_iter().map(|(id, _)| id).collect(),
            heard,
        };
        return Reply::Asks(asked, Box::new(move |_, said| answered(question, &told(said))));
    };
    let hide = |words: &str| secrets::redact(words, &state, 1 - ai_seat, ai_seat, catalog.as_ref());
    let options = secrets::options(&offered, &state, 1 - ai_seat, ai_seat, catalog.as_ref());
    let asked = Asked::Question {
        question: hide(&question).text,
        options: options.shown.clone(),
        multiple,
        cards: cards.into_iter().filter(|(_, name)| !hide(name).changed()).map(|(id, _)| id).collect(),
        heard: heard.iter().map(|h| hide(h).text).collect(),
    };
    Reply::Asks(asked, Box::new(move |_, said| answered(question, &secrets::answer(&told(said), &options))))
}
