//! The window's keys (`NeueKeys.kt`): one table, one place it is read, and one way every action goes, whether a key asked
//! for it, a menu, the palette or two fingers. What the window answers itself is here; the rest is asked of the page on
//! show, then of the others.

use neue_core::input::back_chain::{self, BackFlags, Unwind};
use neue_core::input::desk_menu_bar;
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskContext};
use neue_core::input::key_chord::KeyChord;

use super::Shell;
use super::app::App;
use super::commands;
use super::dialog::{self, After, Dialog};
use super::help::Help;
use super::page::{Drawn, Hold, PageId};
use super::palette::{self, Palette};
use super::pointer::scroll;
use super::rail::turned_by;
use crate::ai::hands;
use crate::chessy::stage;
use crate::desk::{Input, Outcome};
use crate::menus::Ask;
use crate::pages::duel::Duels;
use crate::seminars::Seminars;

/// A seminar is being recorded.
fn recording(app: &App) -> bool {
    app.held::<Seminars>().is_some_and(Seminars::recording)
}

/// Whether a field of Ai's panel takes the key: never one that something over the page has.
fn ai_takes(app: &mut App, (key, ctrl, shift, alt): (&str, bool, bool, bool)) -> bool {
    ai_is_written_in(app) && hands::key(app, key, (ctrl, alt, shift))
}

/// Whether a field of Ai's panel has the keys, and nothing stands over it that has them first.
fn ai_is_written_in(app: &App) -> bool {
    !app.overlaid() && app.desk.viewing.is_none() && hands::field(app).is_some()
}

/// How far a line is, in dp, where the keys scroll a dialog.
const LINE: f32 = 40.0;

/// `key` moving the newest dialog's words where there are more than its room holds: a line, a page but for a line, or to an end
/// (B1506). Whether they moved. A field in it has these keys for itself.
fn scrolls_a_dialog(app: &mut App, drawn: &Drawn<'_>, key: &str) -> bool {
    if app.top_dialog().is_none_or(|dialog| dialog.field().is_some()) {
        return false;
    }
    let Some((list, [_, top, _, foot])) = drawn.placed.wholes(dialog::SCROLLS).pop() else { return false };
    let (line, all) = (LINE * drawn.density, drawn.placed.scroll(&list).map_or(0.0, |(_, most)| most as f32));
    let by = match key {
        "up" => -line,
        "down" => line,
        "pageup" => line - (foot - top),
        "pagedown" => (foot - top) - line,
        "home" => -all,
        "end" => all,
        _ => return false,
    };
    scroll(app, drawn, &list, by)
}

impl Shell {
    /// What the page on show does while `chord` is held; none while something over it, or a field of Ai's panel, has the keys.
    fn begins_hold(&self, app: &App, chord: &KeyChord<'_>) -> Option<DeskAction> {
        let elsewhere = self.context(app).overlay_open || app.overlaid() || ai_is_written_in(app);
        self.shown().holds(app, chord).filter(|_| !elsewhere)
    }

    /// Whether `chord` is a Tab with no duel on the table: there is no other seat to sit at then, and it goes over the page's own
    /// words as it does everywhere.
    fn walks_an_empty_table(&self, app: &App, chord: &KeyChord<'_>) -> bool {
        let tab = chord.key == "tab" && !(chord.ctrl || chord.alt) && self.on == PageId::Duel;
        tab && app.held::<Duels>().is_none_or(|duels| duels.shown().is_none())
    }

    /// What a key does to the control the keys were walked to, before the table is read. On the builder that gives Enter to the pool
    /// and Space to the card, and nothing Tab reaches could be pressed (Kotlin's own fault, not kept). A menu goes by the arrows as
    /// well as by Tab, as a reader says of a menu.
    fn walks(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>) -> Option<Outcome> {
        let (Input::Key(key, false, false, false) | Input::Again(key, false, false, false)) = input else {
            return None;
        };
        match key {
            "up" | "down" if app.menu.is_some() => Some(self.step_focus(app, drawn, key == "up")),
            "enter" | "space" if app.palette.is_none() && self.led() => {
                self.press_focus(app, drawn, matches!(input, Input::Again(..)))
            }
            _ => None,
        }
    }

    /// A key: what the shortcut table says it does where it was pressed, else the field's that has the keys.
    pub(super) fn key(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        let (Input::Key(key, ctrl, shift, alt) | Input::Again(key, ctrl, shift, alt)) = input else {
            return Outcome::default();
        };
        // `+` is Shift and `=` on most layouts; zoom means the same either way (`DeskKeys.chord`).
        let chord = KeyChord { key, ctrl, shift: shift && key != "equals", alt };
        if stage::plays(app) {
            // Esc alone: a key meant for what was being typed is never the page's.
            let first = matches!(input, Input::Key(..)) && key == "escape" && !(ctrl || shift || alt);
            return if first { self.run(app, drawn, DeskAction::Dismiss) } else { Outcome::taken() };
        }
        // The key's own repeats while what it started lasts are nothing.
        if self.holding.iter().any(|(held, _)| held == key) {
            return Outcome::taken();
        }
        if let Some(action) = self.begins_hold(app, &chord) {
            return self.hold(app, drawn, key, action);
        }
        if let Some(outcome) = self.walks(app, drawn, input) {
            return outcome;
        }
        // A field of Ai's panel has the keys before the page does, and nothing over the page has them.
        if ai_takes(app, (key, ctrl, shift, alt)) {
            return Outcome::done();
        }
        let row = desk_shortcuts::resolve_shortcut(&chord, &self.context(app));
        if let Some(row) = row.filter(|_| !self.walks_an_empty_table(app, &chord)) {
            // The key's own repeats are nothing but where a row says they are.
            if matches!(input, Input::Again(..)) && !row.repeatable {
                return Outcome::taken();
            }
            if row.hold {
                return self.hold(app, drawn, key, row.action);
            }
            if !self.echo.admit(row.action, time, false) {
                return Outcome::taken();
            }
            return self.run_at(app, drawn, row.action, time);
        }
        let mut held = (key, ctrl, shift, alt);
        if let Some(outcome) = self.edit_key(app, drawn, &mut held) {
            return outcome;
        }
        if held != (key, ctrl, shift, alt) && ai_takes(app, held) {
            return Outcome::done();
        }
        let (key, ctrl, shift, alt) = held;
        let chord = KeyChord { key, ctrl, shift: shift && key != "equals", alt };
        let input = match input {
            Input::Key(..) => Input::Key(key, ctrl, shift, alt),
            _ => Input::Again(key, ctrl, shift, alt),
        };
        if app.palette.is_some() {
            return self.palette_key(app, &chord);
        }
        if key == "tab" && !ctrl && !alt {
            // A page that walks its own fields by Tab does so first.
            if !app.overlaid() {
                let outcome = self.shown_mut().input(app, drawn, input, time);
                if outcome.handled {
                    return outcome;
                }
            }
            return self.step_focus(app, drawn, shift);
        }
        let kept = app.dialogs.last().filter(|_| app.menu.is_none()).and_then(|dialog| dialog.keeps());
        if kept.is_some() {
            let under = DeskContext { overlay_open: false, ..self.context(app) };
            let row = desk_shortcuts::resolve_shortcut(&chord, &under).filter(|row| Some(row.action) == kept);
            if let Some(row) = row {
                let runs = !matches!(input, Input::Again(..)) && self.echo.admit(row.action, time, false);
                return if runs { self.run_at(app, drawn, row.action, time) } else { Outcome::taken() };
            }
        }
        let paste = ctrl && !alt && key == "v";
        let save = ctrl && !alt && key == "s";
        if save
            && app.menu.is_none()
            && app.with_dialog(|dialog, app| dialog.saves(app).map_or((After::Stays, false), |after| (after, true)))
                == Some(true)
        {
            return Outcome::done();
        }
        let keyed = |dialog: &mut dyn Dialog, app: &mut App| {
            // A field of its own has the paste.
            if paste && dialog.field().is_none() {
                return dialog.pastes(app);
            }
            dialog.chorded(app, &chord) || dialog.key(app, key)
        };
        if app.menu.is_none()
            && let Some(took) = app.with_dialog(|dialog, app| {
                let took = keyed(dialog, app);
                (if dialog.over() { After::Closes } else { After::Stays }, took)
            })
        {
            let held = ctrl || shift || alt;
            let moves = !(took || held) && scrolls_a_dialog(app, drawn, key);
            return if took || moves { Outcome::done() } else { Outcome::default() };
        }
        // A key of what is written in Ai's panel is a letter of it, whatever the page beside it does by that key: it is not taken,
        // and comes again as the words it types.
        if app.covered() || ai_is_written_in(app) {
            return Outcome::default();
        }
        self.page_key(app, drawn, input, (time, paste))
    }

    /// A key no row of the table has here, handed to the page on show, but Ctrl V where decks are and no field has the keys: a deck
    /// copied elsewhere.
    ///
    /// Ctrl Z is the builder's by Kotlin's table: elsewhere it did nothing and said nothing (B1564).
    fn page_key(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, (time, paste): (i64, bool)) -> Outcome {
        if paste && matches!(self.on, PageId::Builder | PageId::Decks) {
            app.asked.push(Ask::PasteDeck);
            return Outcome::done();
        }
        let writes = self.field(app).is_some();
        let outcome = self.shown_mut().input(app, drawn, input, time);
        let again = match input {
            Input::Key("z", true, again, false) => Some(again),
            Input::Key("y", true, false, false) => Some(true),
            _ => None,
        };
        match again.filter(|_| !(outcome.handled || writes || app.guest || self.on == PageId::Builder)) {
            Some(again) => nothing_to_step(app, again),
            None => outcome,
        }
    }

    /// A held row's key gone down: what it starts lasts until the key comes up. One no page holds is done as any other.
    fn hold(&mut self, app: &mut App, drawn: &Drawn<'_>, key: &str, action: DeskAction) -> Outcome {
        self.holding.push((key.to_string(), action));
        self.held_by_a_page(app, Hold::Key(action), true).unwrap_or_else(|| self.run(app, drawn, action))
    }

    /// The page on show asked first, then the others: what is let go of may have been taken hold of on one turned from.
    pub(super) fn held_by_a_page(&mut self, app: &mut App, what: Hold<'_>, down: bool) -> Option<Outcome> {
        let shown = self.at(self.on);
        let others = (0..self.pages.len()).filter(|at| *at != shown);
        std::iter::once(shown).chain(others).find_map(|at| self.pages[at].hold(app, what, down))
    }

    /// A key come up, or every key let go of (`keysLost`): what a held one started ends here.
    pub fn let_go(&mut self, app: &mut App, key: Option<&str>) -> Outcome {
        let up = |held: &str| key.is_none_or(|key| key == held);
        let ended: Vec<DeskAction> =
            self.holding.extract_if(.., |(held, _)| up(held)).map(|(_, action)| action).collect();
        let mut outcome = Outcome::default();
        for action in ended {
            outcome.handled = true;
            if let Some(done) = self.held_by_a_page(app, Hold::Key(action), false) {
                outcome.with(done);
            }
        }
        outcome
    }

    /// An action chosen from the system's menu (`runFromMenu`): only where its key would have worked, and once a press.
    pub(super) fn chosen(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction, time: i64) -> Outcome {
        if stage::plays(app) && action != DeskAction::Dismiss {
            return Outcome::taken();
        }
        if !desk_menu_bar::enabled(action, &self.context(app)) || !self.echo.admit(action, time, true) {
            return Outcome::default();
        }
        self.run_at(app, drawn, action, time)
    }

    /// What is on screen, as the shortcut table reads it (`deskContext`).
    pub(super) fn context(&self, app: &App) -> DeskContext {
        let mut context = DeskContext {
            text_input_focused: self.field(app).is_some(),
            on_builder: self.on == PageId::Builder,
            ai: hands::enabled(app),
            ..DeskContext::default()
        };
        self.shown().scope(app, &mut context);
        context.overlay_open |= app.covered();
        context
    }

    /// The palette's own keys: its list's, and its field's.
    fn palette_key(&mut self, app: &mut App, chord: &KeyChord<'_>) -> Outcome {
        let touch = app.builder.form.touch();
        let Some(open) = &mut app.palette else { return Outcome::default() };
        match chord.key {
            "up" | "down" => {
                let by = if chord.key == "up" { -1 } else { 1 };
                if let Some(down) = open.step(by, touch) {
                    app.scrolls.insert(palette::LIST.to_string(), down * self.hands.density);
                }
            }
            "enter" => {
                let at = open.at;
                choose_command(app, at, chord.shift);
            }
            key => {
                let was = open.field.text().to_string();
                if chord.ctrl || chord.alt || !open.field.key(key) {
                    return Outcome::default();
                }
                if open.field.text() != was {
                    self.search_again(app);
                }
            }
        }
        Outcome::done()
    }

    /// Words typed: the palette's, the newest dialog's, or the page's.
    pub(super) fn typed(&mut self, app: &mut App, drawn: &Drawn<'_>, words: &str, time: i64) -> Outcome {
        // What a held key would type is nothing either.
        if !self.holding.is_empty() {
            return Outcome::taken();
        }
        if let Some(open) = &mut app.palette {
            if !open.field.typed(words) {
                return Outcome::default();
            }
            self.search_again(app);
            return Outcome::done();
        }
        if let Some(took) = app.with_dialog(|dialog, app| (After::Stays, dialog.typed(app, words))) {
            return if took { Outcome::done() } else { Outcome::default() };
        }
        if hands::typed(app, words) {
            return Outcome::done();
        }
        self.shown_mut().input(app, drawn, Input::Typed(words), time)
    }

    /// The whole of what the field that has the keys says, as an input method holds it.
    pub(super) fn said(&mut self, app: &mut App, drawn: &Drawn<'_>, words: &str, time: i64) -> Outcome {
        if let Some(open) = &mut app.palette {
            if open.field.text() == words {
                return Outcome::default();
            }
            open.field = super::Field::new(words);
            self.search_again(app);
            return Outcome::done();
        }
        if let Some(took) = app.with_dialog(|dialog, app| (After::Stays, dialog.said(app, words))) {
            return if took { Outcome::done() } else { Outcome::default() };
        }
        if hands::field(app).is_some() {
            return if hands::said(app, words) { Outcome::done() } else { Outcome::default() };
        }
        self.shown_mut().input(app, drawn, Input::Query(words), time)
    }

    /// The palette's rows for what its field says now, the keys on the first of them.
    fn search_again(&self, app: &mut App) {
        let query = app.palette.as_ref().map(|open| open.field.text().to_string()).unwrap_or_default();
        let rows = commands::commands(app, &self.pages, self.on, &query);
        app.scrolls.remove(palette::LIST);
        if let Some(open) = &mut app.palette {
            (open.rows, open.at) = (rows, 0);
        }
    }

    /// One of the desk's actions done at `time`: zen's clock is asked for it.
    pub(super) fn run_at(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction, time: i64) -> Outcome {
        if action == DeskAction::Zen {
            self.zen_now(app, time);
            return Outcome::done();
        }
        self.run(app, drawn, action)
    }

    /// One of the desk's actions done (`run(action)`), however it was asked for.
    pub fn run(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        // `TableKeys`: a friend's page has the duel's keys and no others.
        // A new duel and a turn solved are the app's own, and its dialogs with them.
        let own = matches!(action, DeskAction::DuelNew | DeskAction::DuelSolve);
        let duels = action.name().starts_with("DUEL_") && !own;
        let theirs = duels || matches!(action, DeskAction::Dismiss | DeskAction::Undo | DeskAction::Redo);
        if app.guest && !theirs {
            return Outcome::default();
        }
        if crate::GUESTS_ALONE && action != DeskAction::Dismiss {
            return self.asked(app, drawn, action);
        }
        if let Some(page) = turned_by(action) {
            self.go(app, page, None);
            return Outcome::done();
        }
        match action {
            DeskAction::Palette if !crate::GUESTS_ALONE => {
                app.scrolls.remove(palette::LIST);
                app.palette = match app.palette {
                    Some(_) => None,
                    None => Some(Palette::new(commands::commands(app, &self.pages, self.on, ""))),
                };
            }
            DeskAction::Help if !crate::GUESTS_ALONE => {
                // Open already (`helpOpen = true`), it stays the one it is.
                let title = Help.title(app);
                if !app.dialogs.iter().any(|dialog| dialog.title(app) == title) {
                    app.scrolls.remove(super::help::SCROLL);
                    app.open_dialog(Help);
                }
            }
            // Chessy goes back to the chat box first.
            DeskAction::Dismiss if stage::back(app) => {}
            DeskAction::Dismiss => {
                let mut flags = BackFlags {
                    top: app.covered() || hands::goes_back(app),
                    immersive: app.immersive(),
                    ..BackFlags::default()
                };
                self.shown().unwinds(app, &mut flags);
                if let Some(what) = back_chain::esc(&flags) {
                    self.unwind(app, what);
                }
            }
            DeskAction::ZoomIn => app.update_settings(|s| *s = s.clone().zoomed_in()),
            DeskAction::ZoomOut => app.update_settings(|s| *s = s.clone().zoomed_out()),
            DeskAction::ZoomReset => app.update_settings(|s| s.scale = 1.0),
            DeskAction::ToggleTheme => app.toggle_theme(),
            DeskAction::Immersive => self.immerse(app),
            DeskAction::AiPanel => hands::toggle(app),
            DeskAction::AiVoice => crate::ai::hearing::speak(app),
            DeskAction::AiTalk => crate::ai::hearing::talk(app),
            // What is recording is stopped and marked from here; else the dialog that begins one.
            DeskAction::SeminarRecord if recording(app) => app.with(|s: &mut Seminars, app| s.stop(app)),
            DeskAction::SeminarRecord if !crate::GUESTS_ALONE => crate::ai::seminar::start::open(app),
            DeskAction::SeminarMark if recording(app) => app.with(|s: &mut Seminars, app| s.mark(app)),
            DeskAction::GuideEditor if !crate::GUESTS_ALONE => crate::reader::page::turn_suggesting(app),
            // There is no moment to mark while none is recorded.
            DeskAction::SeminarMark => {}
            _ => return self.asked(app, drawn, action),
        }
        Outcome::done()
    }

    /// An action that is a page's: the one on show is asked first, then the others in the index's order.
    fn asked(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        let shown = self.at(self.on);
        // A step on the duel's page, Present's, Siding's (B1564) and Shootout's (B1726) is of what stands there: with nothing of
        // theirs to step, the deck's is not taken in its place (`NeueKeys.run`).
        let steps = matches!(action, DeskAction::Undo | DeskAction::Redo);
        if steps && matches!(self.on, PageId::Duel | PageId::Present | PageId::Siding | PageId::Shootout) {
            let outcome = self.pages[shown].run(app, drawn, action);
            return if outcome.handled { outcome } else { Outcome::done() };
        }
        // The deck's own steps are taken where the deck is seen to go, and nowhere else (B1564).
        if steps && self.on != PageId::Builder {
            return nothing_to_step(app, action == DeskAction::Redo);
        }
        let others = (0..self.pages.len()).filter(|at| *at != shown);
        for at in std::iter::once(shown).chain(others) {
            let had = self.pages[at].field(app).is_some();
            let outcome = self.pages[at].run(app, drawn, action);
            if outcome.handled {
                // One field has the keys: a search asked for by its key takes them from Ai's box.
                if !had && self.pages[at].field(app).is_some() {
                    hands::lets_go(app);
                }
                return outcome;
            }
        }
        self.passed_by = Some(action);
        // Another page's own keys do nothing away from it, as in Kotlin (`runPresent` with no presentation open).
        Outcome::done()
    }

    /// Back, a phone's: one thing put away, or the builder turned to from another page. Whether there was anything; the
    /// system goes home when there was not.
    pub fn back(&mut self, app: &mut App) -> bool {
        if stage::back(app) {
            return true;
        }
        let Some(what) = self.next_back(app) else { return false };
        self.unwind(app, what);
        app.follow_builder();
        true
    }

    /// Whether Back has anything to put away.
    pub fn may_go_back(&self, app: &App) -> bool {
        stage::covers(app) || self.next_back(app).is_some()
    }

    /// What Back puts away next, if anything.
    fn next_back(&self, app: &App) -> Option<Unwind> {
        let mut flags = BackFlags {
            top: app.covered() || hands::goes_back(app),
            immersive: app.immersive(),
            off_builder: self.on != PageId::Builder,
            ..BackFlags::default()
        };
        self.shown().unwinds(app, &mut flags);
        back_chain::back(&flags)
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::Immersive => self.immerse(app),
            Unwind::Top => {
                if !app.dismiss_top() {
                    self.shown_mut().unwind(app, Unwind::Top);
                }
            }
            Unwind::ToBuilder => {
                if !self.shown_mut().leaves(app) {
                    self.go(app, PageId::Builder, None);
                }
            }
            what => self.shown_mut().unwind(app, what),
        }
    }
}

/// The palette's row `at` done, or its other when `alt` and it has one; the palette closes first.
pub(super) fn choose_command(app: &mut App, at: usize, alt: bool) {
    let Some(row) = app.palette.as_ref().and_then(|open| open.rows.get(at)).cloned() else { return };
    app.palette = None;
    let does = row.alt.filter(|_| alt).unwrap_or(row.does);
    does(app);
}

/// Said where a step is asked for on a page that has none of its own.
pub(crate) fn nothing_to_step(app: &mut App, again: bool) -> Outcome {
    app.note(format!("Nothing to {} on this page.", if again { "redo" } else { "undo" }));
    Outcome::done()
}
