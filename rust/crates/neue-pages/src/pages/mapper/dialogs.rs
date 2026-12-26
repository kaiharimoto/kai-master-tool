//! What a phone opens over the page where a desk has it beside the list: the board or the starter chosen, the weights and
//! filters, and mapping again.

use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use super::{
    BEST, BOARDS, FIELD, NAME, NAME_FIELD, PLAY, RUN, RUN_STARTERS, Sheet, chose, chosen_row, kept, refusal, wrote,
};
use crate::desk::Input;
use crate::mapper::{Mappers, Tab};
use crate::pages::sheet::{PLAIN, PRIMARY};
use crate::parts::{self, Writing};
use crate::shell::{After, App, Dialog, Drawn};

/// The board chosen, or the starter.
pub(super) struct Inspect;

impl Dialog for Inspect {
    fn title(&self, app: &App) -> String {
        let library = app.held::<Mappers>().is_none_or(|m| m.tab == Tab::Library);
        if library { "The board".into() } else { "The starter".into() }
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let sheet = Sheet { phone: true, ..Sheet::of(kit, app, None)? };
        let m = sheet.m;
        if m.tab == Tab::Library {
            Some(sheet.board_inspector(m.side().library.by_key(m.selected.as_deref()?)?))
        } else {
            Some(sheet.starter_inspector(&chosen_row(m)?))
        }
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        chose(app, Some(drawn), name);
        // What turns the page to a list or to the duel is seen under it.
        let turns = name == BOARDS || name.starts_with(PLAY);
        if name.starts_with(BEST) {
            return After::Stays;
        }
        if turns { After::Closes } else { After::Stays }
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|m: &mut Mappers, _| m.inspecting = false);
    }
}

/// The weights and filters.
#[derive(Default)]
pub(super) struct Tune {
    writing: Option<Writing>,
}

impl Dialog for Tune {
    fn title(&self, _: &App) -> String {
        "Weights and filters".into()
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        Some(Sheet { phone: true, ..Sheet::of(kit, app, self.writing.as_ref())? }.query_panel())
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        press(app, drawn, &mut self.writing, name);
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        wrote(app, &mut self.writing, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        wrote(app, &mut self.writing, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        wrote(app, &mut self.writing, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut crate::shell::Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|m: &mut Mappers, _| (m.tuning, m.naming) = (false, None));
    }
}

/// `Map again`: the hands and the seed, and the two runs.
#[derive(Default)]
pub(super) struct Again {
    writing: Option<Writing>,
}

impl Dialog for Again {
    fn title(&self, _: &App) -> String {
        "Map again".into()
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        Some(Sheet::of(kit, app, self.writing.as_ref())?.run_settings())
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let Some(sheet) = Sheet::of(kit, app, None) else { return Vec::new() };
        let why = refusal(app, sheet.m);
        vec![
            sheet.unless("Map the starters", PLAIN, RUN_STARTERS, why.as_deref()),
            sheet.unless("Map hands", PRIMARY, RUN, why.as_deref()),
        ]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        press(app, drawn, &mut self.writing, name);
        if name == RUN || name == RUN_STARTERS { After::Closes } else { After::Stays }
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        wrote(app, &mut self.writing, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        wrote(app, &mut self.writing, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        wrote(app, &mut self.writing, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut crate::shell::Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|m: &mut Mappers, _| m.run_settings = false);
    }
}

/// A press in one of them that may put the keys in a field.
fn press(app: &mut App, drawn: &Drawn<'_>, writing: &mut Option<Writing>, name: &str) {
    *writing = None;
    if name.starts_with(FIELD) {
        *writing = Some(Writing::new(name, &kept(app, name).unwrap_or_default(), false));
        return;
    }
    chose(app, Some(drawn), name);
    if name == NAME {
        *writing = Some(Writing::new(NAME_FIELD, &kept(app, NAME_FIELD).unwrap_or_default(), false));
    }
}
