//! Where a thing opens on the desktop (`Opening.kt`), and a line typed at the Terminal (`TerminalApp.kt`'s `runLine`), run as
//! the person's own. One place, so Files, the Terminal's `open`, a notice and the launcher agree.

use neue_core::kotlin;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::browser_tabs::Opening;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::terminal_command::{self, HELP, TerminalCommand};
use neue_core::world::world::YOU;
use neue_core::world::world_codec::{LANG_JS, LANG_PY};
use neue_core::world::world_limits::RUN_SECONDS;

use super::{LineKind, Worlds};
use crate::shell::App;

/// The kinds of file that open as a page rather than in the Editor.
const PAGES: [&str; 8] = ["md", "png", "jpg", "jpeg", "gif", "webp", "csv", "json"];
/// `cat` prints at most this many lines.
const CAT_LINES: usize = 400;

/// `opensAsPage(path)`.
pub fn opens_as_page(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ending)| PAGES.contains(&kotlin::lowercase(ending).as_str()))
}

impl Worlds {
    /// `openFile(path)`: opened where it belongs: the Editor, or a page.
    pub fn open_file(&mut self, app: &mut App, path: &str) {
        if opens_as_page(path) {
            self.open_address(&WorldAddress::File(path.to_string()));
        } else {
            self.open_in_editor(app, path);
        }
    }

    /// `openInEditor(path)`: in the Editor, the person's unsaved edit to the file there saved first.
    pub fn open_in_editor(&mut self, app: &mut App, path: &str) {
        if self.editor_path.as_deref() != Some(path) && !self.is_typing() {
            self.save_editor(app);
            self.show_file(Some(path.to_string()));
        }
        self.desk.open(&BuiltInApp::Editor.app());
    }

    /// `openAddress(address)`: an app is a window of its own; anything else a page, in the tab that shows it already or a new
    /// one, with the Browser brought forward.
    pub fn open_address(&mut self, address: &WorldAddress) {
        if let WorldAddress::App(slug) = address {
            return self.desk.open(&AppRef::Made(slug.clone()));
        }
        let text = address.format();
        let tabs = &self.desk.desk.tabs;
        let next = match tabs.showing(&text) {
            Some(there) => tabs.select(&there.id),
            None => tabs.open(&text, &Opening { at: self.now(), by: YOU, turn: 0, select: true, group: None }),
        };
        self.desk.apply(&DeskOp::Tabs(next));
        if let WorldAddress::Board(id) = address {
            self.selected_board = Some(id.clone());
        }
        self.desk.open(&BuiltInApp::Browser.app());
    }

    /// `runLine(line)`: a line typed at the Terminal.
    pub fn type_line(&mut self, app: &mut App, line: &str) {
        let command = terminal_command::parse(line);
        if command == TerminalCommand::Blank {
            return;
        }
        self.desk.history.push(line);
        self.line(LineKind::Command, kotlin::trim(line));
        let begun = match command {
            TerminalCommand::Blank => Ok(()),
            TerminalCommand::Wrong(why) => Err(why),
            TerminalCommand::Clear => {
                // What was typed comes after, there as here.
                let gone = self.terminal.len() - 1;
                self.terminal.drain(..gone);
                self.forgotten += gone as u64;
                Ok(())
            }
            TerminalCommand::Help => {
                for (form, what) in HELP {
                    self.line(LineKind::Note, format!("{form:<20}{what}"));
                }
                Ok(())
            }
            TerminalCommand::Run(path) => self.run(app, Some(&path), None, None, RUN_SECONDS, YOU),
            TerminalCommand::Js(code) => self.run(app, None, Some(&code), Some(LANG_JS), RUN_SECONDS, YOU),
            TerminalCommand::Py(code) => self.run(app, None, Some(&code), Some(LANG_PY), RUN_SECONDS, YOU),
            TerminalCommand::Tool(name, args) => self.tool(app, &name, &args, YOU),
            TerminalCommand::Open(address) => {
                self.open_address(&address);
                Ok(())
            }
            TerminalCommand::Ls(path) => {
                self.list_files(path.as_deref());
                Ok(())
            }
            TerminalCommand::Cat(path) => self.print_file(&path),
        };
        if let Err(why) = begun {
            self.line(LineKind::Err, why);
        }
    }

    fn list_files(&mut self, path: Option<&str>) {
        let under = path.map(|p| format!("{}/", p.trim_end_matches('/')));
        let there = |f: &&String| under.as_ref().is_none_or(|u| f.starts_with(u));
        let shown: Vec<String> = self.files.iter().filter(there).cloned().collect();
        if shown.is_empty() {
            let none = under.map_or_else(|| "No files yet.".to_string(), |u| format!("Nothing under {u}"));
            self.line(LineKind::Note, none);
        }
        for file in shown {
            self.line(LineKind::Out, file);
        }
    }

    fn print_file(&mut self, path: &str) -> Result<(), String> {
        let text = self.peek(path).ok_or_else(|| format!("There is no {path}."))?;
        let all = kotlin::lines(&text);
        for line in all.iter().take(CAT_LINES) {
            self.line(LineKind::Out, *line);
        }
        if all.len() > CAT_LINES {
            let more = all.len() - CAT_LINES;
            self.line(LineKind::Note, format!("\u{2026} {more} more lines: open {path} in the Editor"));
        }
        Ok(())
    }
}
