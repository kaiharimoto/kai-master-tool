//! The deck's sets of groups (`GroupSetMenu.kt`): several ways of grouping one deck, one of them in use. The button beside
//! Groups opens them, a phone's More and the palette too; the one in use is the deck's own groups, so an older app reads it.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};

use crate::builder::BuilderState;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Command, Dialog, Field, Menu, Row};

/// The button beside Groups.
pub const SETS: &str = "action:sets";
/// What a set of groups is also looked for by (`SET_WORDS`).
const WORDS: &[&str] = &["groups", "set", "sets", "grouping", "breakdown", "view"];

const NAME: &str = "set:name";
const CANCEL: &str = "set:cancel";
const DONE: &str = "set:done";

/// The set in use, by name, opening the rest (`GroupSetButton`): its name `width` dp at the most, quiet while the groups are
/// off.
pub(crate) fn button(kit: &Kit, state: &BuilderState, width: f32) -> Node {
    let off = (!state.groups_on).then_some(false);
    let style = ActionStyle { opens: true, toggled: off, ..ActionStyle::default() };
    let press = Press::new(SETS)
        .caption("Sets")
        .tip("Sets of groups: other ways of grouping this deck, one in use at a time", None);
    // Its words are quiet while the groups are off, and it is no switch for that.
    let name = kit.action(&state.groups.sets.current().name, style).is(Is::a(What::Opens)).pressing(press);
    Node::stack((Bias::START, Bias::START), vec![name]).with(Modifier::WidthIn(0, kit.px(width + 16.0)))
}

/// Every set to choose, then a new one, a copy, and the one in use renamed or deleted (`groupSetMenu`).
pub fn menu(app: &App, at: (f32, f32)) -> Menu {
    let state = &app.builder;
    let sets = &state.groups.sets;
    let current = sets.current();
    let mut rows = vec![Row::head("Sets of groups")];
    rows.extend(sets.sets.iter().map(|set| {
        let hint = match set.groups.groups.len() {
            _ if set.id == current.id => "In use".to_string(),
            1 => "1 group".to_string(),
            groups => format!("{groups} groups"),
        };
        let id = set.id.clone();
        Row::new(format!("use-{}", set.id), set.name.clone(), move |app: &mut App| app.builder.use_group_set(&id))
            .hint(hint)
    }));
    let (id, named) = (current.id.clone(), format!("\u{201c}{}\u{201d}", current.name));
    rows.extend([
        Row::new("new", "New set", |app: &mut App| app.builder.add_group_set(false)).hint("No groups").apart(true),
        Row::new("copy", format!("Copy {named}"), |app: &mut App| app.builder.add_group_set(true)).hint("To change"),
        Row::new("rename", format!("Rename {named}\u{2026}"), rename),
        Row::new("delete", format!("Delete {named}"), move |app: &mut App| app.builder.delete_group_set(&id))
            .unless(sets.sets.len() < 2, "A deck keeps one set"),
    ]);
    Menu::new("sets", at, rows)
}

/// The palette's rows: every other set to use, and what may be done with the one in use.
pub(crate) fn commands(app: &App) -> Vec<Command> {
    let sets = &app.builder.groups.sets;
    let others = sets.sets.iter().filter(|set| set.id != sets.current().id).map(|set| {
        let (id, label) = (set.id.clone(), format!("Use the set of groups \u{201c}{}\u{201d}", set.name));
        Command::new("Deck", label, move |app: &mut App| app.builder.use_group_set(&id))
    });
    let mut rows: Vec<Command> = others.collect();
    rows.extend([
        Command::new("Deck", "New set of groups", |app: &mut App| app.builder.add_group_set(false)),
        Command::new("Deck", "Copy this set of groups", |app: &mut App| app.builder.add_group_set(true)),
        Command::new("Deck", "Rename this set of groups", rename),
    ]);
    rows.into_iter().map(|row| row.also(WORDS)).collect()
}

/// The set in use given another name.
fn rename(app: &mut App) {
    let set = app.builder.groups.sets.current();
    let dialog = Rename { id: set.id.clone(), writing: Writing::new(NAME, &set.name, false), over: false };
    app.open_dialog(dialog);
}

/// The name of a set, asked for (`GroupSetRenameDialog`): its field has the keys from the first.
struct Rename {
    id: String,
    writing: Writing,
    /// Enter was pressed on a name.
    over: bool,
}

impl Rename {
    fn blank(&self) -> bool {
        neue_core::kotlin::is_blank(self.writing.field.text())
    }

    /// The name given, unless it is blank. Whether it was.
    fn save(&self, app: &mut App) -> bool {
        if !self.blank() {
            app.builder.rename_group_set(&self.id, self.writing.field.text());
        }
        !self.blank()
    }

    fn takes(&mut self, input: &Input<'_>) -> Wrote {
        self.writing.takes(input)
    }
}

impl Dialog for Rename {
    fn title(&self, _: &App) -> String {
        "Rename the set".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("A name for this way of grouping the deck".into())
    }

    fn width(&self) -> f32 {
        384.0
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let (said, caret) = parts::written(Some(&self.writing), NAME, "");
        let field = kit.field_typed(said, Some("Name"), "", caret, None);
        Some(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME))]))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let blank = self.blank();
        let style = ActionStyle { primary: true, disabled: blank, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Rename the set", style).pressing(Press::new(DONE).unless(blank, Some("Give it a name"))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CANCEL => After::Closes,
            DONE if self.save(app) => After::Closes,
            _ => After::Stays,
        }
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words)) != Wrote::Nothing
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        let wrote = self.takes(&Input::Key(key, false, false, false));
        self.over = wrote == Wrote::Done && self.save(app);
        wrote != Wrote::Nothing
    }

    fn over(&self) -> bool {
        self.over
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words)) != Wrote::Nothing
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        change(&mut self.writing.field);
        true
    }

    fn field(&self) -> Option<&str> {
        Some(self.writing.field.text())
    }
}
