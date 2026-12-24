//! What the World's parts are drawn from, and what several of them are made of.

use neue_core::ai::avatar::expression::Expression;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_grid;
use neue_core::world::desk::geometry::{DeskArea, DeskRect};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;

use super::World;
use crate::ai_face;
use crate::parts;
use crate::shell::App;
use crate::world::Worlds;

/// The page as one drawing of it reads it.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub kit: &'a Kit,
    pub app: &'a App,
    pub page: &'a World,
    pub worlds: &'a Worlds,
}

/// The key of a built-in app (`altKey`).
pub(super) fn key_of(app: BuiltInApp) -> DeskAction {
    match app {
        BuiltInApp::Files => DeskAction::WorldAppFiles,
        BuiltInApp::Editor => DeskAction::WorldAppEditor,
        BuiltInApp::Terminal => DeskAction::WorldAppTerminal,
        BuiltInApp::Browser => DeskAction::WorldAppBrowser,
        BuiltInApp::Thoughts => DeskAction::WorldAppThoughts,
        BuiltInApp::Instruments => DeskAction::WorldAppInstruments,
        BuiltInApp::Library => DeskAction::WorldAppLibrary,
        BuiltInApp::Effects => DeskAction::WorldAppEffects,
    }
}

/// `titleHeight(finger)`, dp.
pub(super) fn title_height(finger: bool) -> f32 {
    if finger { 40.0 } else { 32.0 }
}

/// `taskbarHeight(finger)`, dp.
pub(super) fn taskbar_height(finger: bool) -> f32 {
    if finger { 48.0 } else { 44.0 }
}

/// Where windows stand on a desktop `width` × `height` pixels, with `apps` of Ai's.
pub(super) fn area((width, height): (i32, i32), density: f32, apps: usize) -> DeskArea {
    let dp = |px: i32| f64::from(px as f32 / density);
    let full = DeskRect::new(0.0, 0.0, dp(width), dp(height));
    desk_grid::area(&DeskArea { full, ..DeskArea::LAPTOP }, i32::try_from(apps).unwrap_or(i32::MAX))
}

impl View<'_> {
    pub(super) fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    /// Whether a finger is what it is worked with (`LocalTouchFirst`).
    pub(super) fn finger(&self) -> bool {
        self.app.builder.form.touch()
    }

    pub(super) fn phone(&self) -> bool {
        self.app.builder.form.phone()
    }

    /// Whether Ai is on.
    pub(super) fn ai(&self) -> bool {
        self.app.settings().ai.enabled
    }

    /// An action that says its name with `press`.
    pub(super) fn act(&self, words: &str, style: ActionStyle, press: Press) -> Node {
        self.kit.action(words, style).pressing(press)
    }

    /// The same, where it starts a line.
    pub(super) fn act_flush(&self, words: &str, style: ActionStyle, press: Press) -> Node {
        self.kit.action(words, style).outside(vec![self.kit.flush_start(), Modifier::Press(press)])
    }

    /// `AiMark`: Ai's face `dp` wide, still. In Chessy's time its room alone: her line there is drawn with the names (R7.8e).
    pub(super) fn mark(&self, dp: f32) -> Node {
        let side = self.px(dp);
        let ai = &self.app.settings().ai;
        let chessy = ai.persona == "chessy";
        let face = if chessy { Node::space() } else { ai_face::mark(self.kit, dp, Expression::Idle, &ai.name) };
        face.outside(vec![Modifier::Named("world:mark".into()), Modifier::Width(side), Modifier::Height(side)])
    }

    /// A line to write on called `name`, `placeholder` while it says nothing.
    pub(super) fn field(&self, name: &str, label: Option<&str>, placeholder: &str) -> Node {
        let kept = self.page.drafts.get(name).map_or("", String::as_str);
        let (said, caret) = parts::written(self.page.writing.as_ref(), name, kept);
        self.kit.field_typed(said, label, placeholder, caret, None).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(name.into()),
            Modifier::Press(Press::field(name)),
        ])
    }

    /// `AskLine`: a question for Ai, in the field called `name`.
    pub(super) fn ask(&self, name: &str) -> Node {
        let ai = crate::pages::duel::ai_name(self.app);
        let blank = neue_core::kotlin::is_blank(self.page.drafts.get(name).map_or("", String::as_str));
        let press = Press::new(format!("{}{name}", super::ASK)).unless(blank, Some("Type a question first"));
        let row = vec![
            self.mark(16.0),
            self.field(name, None, &format!("Ask {ai} to try something here")).weighted(1.0, true),
            self.act("Ask", ActionStyle { disabled: blank, ..ActionStyle::default() }, press),
        ];
        Node::row(self.px(10.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }

    /// The way a tablet or a desk draws a row that is pressed: a line high at the least, a finger's 48.
    pub(super) fn row_height(&self) -> Modifier {
        Modifier::HeightIn(self.px(if self.finger() { 48.0 } else { 24.0 }), INFINITY)
    }
}
