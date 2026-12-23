//! The library of replays (`DuelReplay.kt`'s `ReplayLibrary`): the duel in play kept as one, one opened, or one let go.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::duels::Duels;
use super::replays::{self, ReplayInfo};
use crate::desk::Input;
use crate::parts::{Writing, Wrote, written};
use crate::shell::{After, App, Dialog};

const TITLE: &str = "Replays";
const NAME: &str = "duel:library:name";
const KEEP: &str = "duel:library:keep";
const WATCH: &str = "duel:library:watch:";
const DELETE: &str = "duel:library:delete:";

/// "Replays".
#[derive(Default)]
struct Library {
    /// What the duel in play is to be called.
    name: String,
    writing: Option<Writing>,
}

/// Opens it, once, over the duel whose holder is `duels`.
pub(super) fn open(app: &mut App, duels: &mut Duels) {
    let titled = |d: &dyn Dialog| d.title(app) == TITLE;
    if app.top_dialog().is_some_and(titled) {
        return;
    }
    duels.load_replays();
    app.open_dialog(Library::default());
}

impl Library {
    fn wrote(&mut self, app: &mut App, wrote: Wrote) -> bool {
        let Some(writing) = &self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Changed => self.name = writing.field.text().to_string(),
            Wrote::Done => {
                self.keep(app);
                self.writing = Some(Writing::new(NAME, "", false));
            }
        }
        true
    }

    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        self.wrote(app, wrote)
    }

    fn keep(&mut self, app: &mut App) {
        let name = std::mem::take(&mut self.name);
        told(app, |duels, app| duels.save_replay(app, &name));
    }

    /// The duel in play, and what it is kept as.
    fn in_play(&self, kit: &Kit) -> Node {
        let (said, caret) = written(self.writing.as_ref(), NAME, &self.name);
        let field = kit
            .field_typed(said, Some("The duel in play"), "Its name", caret, None)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME))])
            .named(NAME);
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let keep = kit.action("Keep the duel", primary).pressing(Press::new(KEEP));
        Node::row(kit.px((tokens().grid.unit * 2) as f32), Bias::END, vec![field.weighted(1.0, true), keep])
            .with(Modifier::FillMaxWidth)
    }
}

/// Something done to the duel by the dialog, and what it has to say said over the dialog.
fn told<R>(app: &mut App, does: impl FnOnce(&mut Duels, &mut App) -> R) -> R {
    app.with(|duels: &mut Duels, app| {
        let answer = does(duels, app);
        for words in duels.unsaid.drain(..).chain(duels.problem.take()) {
            app.note(words);
        }
        answer
    })
}

fn row(kit: &Kit, app: &App, r: &ReplayInfo) -> Node {
    let unit = tokens().grid.unit as f32;
    let mut about = vec![replays::dated(app, r.saved), format!("{} steps", r.entries)];
    about.extend((!r.decks.is_empty()).then(|| r.decks.clone()));
    about.extend(r.parent.as_ref().map(|_| "a what-if".to_string()));
    let said = vec![kit.words(&r.name, false, false), kit.words(&about.join(" \u{b7} "), false, true)];
    let goes = ActionStyle { goes: true, ..ActionStyle::default() };
    let deletes = kit.action("Delete", ActionStyle::default());
    Node::row(
        kit.px(unit * 2.0),
        Bias::CENTER,
        vec![
            Node::column(0, Bias::START, said).weighted(1.0, true),
            deletes.pressing(Press::new(format!("{DELETE}{}", r.id))),
            kit.action("Watch", goes).pressing(Press::new(format!("{WATCH}{}", r.id))),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(unit), 0, kit.px(unit))])
}

impl Dialog for Library {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "Every duel can be kept and watched again, a step, a phase or a turn at a time, either way \u{2014} \
                     and edited, noted, or played on from any point.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let duels = app.held::<Duels>()?;
        // Between its parts the space doubles.
        let mut parts = Vec::new();
        if duels.game.is_some() {
            parts.extend([self.in_play(kit), Node::space()]);
        }
        let library = &duels.library;
        if library.replays.is_empty() {
            parts.push(kit.words("No replays yet. Keep a duel above and it is here to watch.", false, true));
        }
        let rows = library.replays.iter().map(|r| row(kit, app, r)).collect();
        parts.push(Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth));
        if library.unread > 0 {
            let what = if library.unread == 1 { "One replay" } else { "Some replays" };
            let words = format!(
                "{what} in duel/replays cannot be read by this version ({}). Each file is left as it is.",
                library.unread
            );
            parts.push(kit.words(&words, false, true));
        }
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if name == NAME {
            self.writing = Some(Writing::new(NAME, &self.name, false));
        } else if name == KEEP {
            self.keep(app);
        } else if let Some(id) = name.strip_prefix(DELETE) {
            told(app, |duels, _| duels.delete_replay(id));
        } else if let Some(id) = name.strip_prefix(WATCH)
            && told(app, |duels, _| duels.open_replay(id, None))
        {
            return After::Closes;
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
