//! What runs inside a window (`DeskApps.kt`): the desktop draws the frame and asks here what goes in it, what tools its bar
//! carries, what the bar says after its name, and the phone's line about it. **The one seam between the desktop and the
//! programs**: Files, the Editor and the Terminal are the desktop's own, and an app Ai made is `app_window`'s; the Browser,
//! Thoughts and Effects say they are not here until they are brought over.

use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_kit::layout::{Bias, Modifier, Node};

use super::view::View;
use crate::shell::not_here;
use crate::world::LineKind;

impl View<'_> {
    /// `DeskApps.Content`: a window's body, `size` pixels.
    pub(super) fn content(&self, app: &AppRef, size: (i32, i32)) -> Node {
        match app {
            AppRef::BuiltIn(BuiltInApp::Files) => self.files(size),
            AppRef::BuiltIn(BuiltInApp::Editor) => self.editor(size),
            AppRef::BuiltIn(BuiltInApp::Terminal) => self.terminal(size),
            AppRef::BuiltIn(BuiltInApp::Library) => self.library(size),
            AppRef::BuiltIn(BuiltInApp::Instruments) => self.instruments(size),
            AppRef::BuiltIn(BuiltInApp::Thoughts) => self.thoughts(size),
            AppRef::BuiltIn(BuiltInApp::Browser) => self.browser(size),
            AppRef::Made(slug) => self.app_window(slug, size),
            AppRef::BuiltIn(_) => {
                let name = self.worlds.desk.title(&app.key());
                let pad = self.px(12.0);
                let said = self.kit.words(&not_here(&name), false, false);
                Node::stack((Bias::START, Bias::START), vec![said]).with(Modifier::Padding(pad, pad, pad, pad))
            }
        }
    }

    /// `DeskApps.Tools`: a window's own tools, in its bar.
    pub(super) fn tools(&self, app: &AppRef) -> Vec<Node> {
        match app {
            AppRef::BuiltIn(BuiltInApp::Files) => self.files_tools(),
            AppRef::BuiltIn(BuiltInApp::Terminal) => self.terminal_tools(),
            AppRef::BuiltIn(_) => Vec::new(),
            AppRef::Made(slug) => self.app_tools(slug),
        }
    }

    /// `DeskApps.context`: what the bar says after the app's name.
    pub(super) fn context(&self, app: &AppRef) -> Option<String> {
        let worlds = self.worlds;
        match app {
            AppRef::BuiltIn(BuiltInApp::Editor) => worlds.editor_path.clone(),
            AppRef::BuiltIn(BuiltInApp::Terminal) => worlds.running().map(str::to_string).or_else(|| {
                let last = worlds.terminal.iter().rev().find(|line| line.kind == LineKind::Command)?;
                Some(last.text.split_once(' ').map_or(last.text.as_str(), |(_, rest)| rest).to_string())
            }),
            AppRef::BuiltIn(BuiltInApp::Browser) => super::browser::context(worlds),
            AppRef::BuiltIn(BuiltInApp::Files) => worlds.open.as_ref().map(|w| w.title.clone()),
            AppRef::BuiltIn(BuiltInApp::Library) => worlds.library.opened.as_ref().map(|o| o.doc.title.clone()),
            AppRef::BuiltIn(BuiltInApp::Effects) => {
                Some(self.app.builder.name.clone()).filter(|name| !neue_core::kotlin::is_blank(name))
            }
            AppRef::BuiltIn(_) => None,
            AppRef::Made(slug) => worlds.desk.apps.iter().find(|a| a.slug == *slug).map(|a| format!("v{}", a.version)),
        }
    }

    /// `DeskApps.summary`: the phone's one line about an open app.
    pub(super) fn summary(&self, app: &AppRef) -> String {
        let worlds = self.worlds;
        match app {
            AppRef::BuiltIn(BuiltInApp::Editor) => super::editor::summary(worlds),
            AppRef::BuiltIn(BuiltInApp::Terminal) => super::terminal::summary(worlds),
            AppRef::BuiltIn(BuiltInApp::Files) => format!("{} files", worlds.files.len()),
            AppRef::BuiltIn(BuiltInApp::Browser) => super::browser::summary(worlds),
            AppRef::BuiltIn(BuiltInApp::Library) => {
                worlds.library.opened.as_ref().map_or_else(|| "Everything Ai knows".into(), |o| o.doc.title.clone())
            }
            AppRef::BuiltIn(BuiltInApp::Instruments) => "Engineered studies, as forms".into(),
            AppRef::BuiltIn(BuiltInApp::Thoughts) => super::thoughts::summary(&worlds.talk),
            AppRef::BuiltIn(BuiltInApp::Effects) => not_here(&worlds.desk.title(&app.key())),
            AppRef::Made(slug) => {
                worlds.desk.apps.iter().find(|a| a.slug == *slug).map(|a| a.description.clone()).unwrap_or_default()
            }
        }
    }
}
