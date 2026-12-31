//! Every topic's settings (`SettingsPage.kt`'s `SettingRow`s): which there are on this device, how each is drawn, and what
//! choosing it does.
//!
//! A setting stands in the page's order with Kotlin's own words. One whose part has not been brought over keeps its place
//! and its words, and says in its control's place that it is not here, with nothing to press.
//!
//! - [`assistant`]: Ai's own.

pub(super) mod assistant;

use neue_core::data::pool_sync::PoolCheck;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::touch_metrics::SETTING_ROW;
use neue_core::layout::form_factor::{FormFactor, ScreenOrientation};
use neue_core::offline::{pool_line, readiness};
use neue_core::settings::settings_catalog::{self as catalog, SettingsTopic};
use neue_core::stored::generated::{NeuePreferences, NeueTheme};
use neue_core::stored::in_force::{SCALES, TEXT_SCALES};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::forms::Forms;
use super::{ROW, lab, lounge, operator, remote, running, seminar, site, swarm, sync, weak};
use crate::desk::Outcome;
use crate::phone_preview::Viewport;
use crate::shell::{App, Drawn, Menu, Row, keys};
use crate::{art_library, backups, diagnostics, offline, start, updates};

/// Said in the place of a control whose part is not here yet.
const ABSENT: &str = "Not in this version yet. The app you have now has it.";

/// The choices of a setting, each called by this and its place, and the settings with one thing to press.
const LOOK: &str = "settings:look:";
const SCREEN: &str = "settings:screen:";
const CONTRAST: &str = "settings:contrast:";
const TEXT: &str = "settings:text:";
const FOIL: &str = "settings:foil:";
const NAME: &str = "settings:names:";
const INDEX: &str = "settings:pinned:";
const SHOT: &str = "settings:shot:";
const SCALE: &str = "settings:scale";
const COLUMNS: &str = "settings:columns";
const CHECK_POOL: &str = "settings:pool:check";
const UPDATE_POOL: &str = "settings:pool:update";
const ALL_ART: &str = "settings:art:all";
const ART_FOLDER: &str = "settings:art:folder";
const BACK_UP: &str = "settings:backup";
const EXPORT: &str = "settings:backup:export";
const BEFORE: &str = "settings:backup:before";
const NOT_BEFORE: &str = "settings:backup:not-before";
const RESTORE: &str = "settings:backup:restore";
const CHECK_UPDATES: &str = "settings:updates:check";
const SETUP: &str = "settings:setup";
const REPORT: &str = "settings:report";
const PRIVACY: &str = "settings:privacy";
const DIAGNOSTICS: &str = "settings:diagnostics";
const DATA: &str = "settings:data";
const NOTICES: &str = "settings:notices";
const PHONE: &str = "settings:phone";
const PHONE_TURNED: &str = "settings:phone-turned";

/// How wide a page is that has room for a setting's control beside its words, in dp.
const BESIDE: f32 = 600.0;

/// The pool's columns to choose from; none for as wide as the deck's cards.
const POOL_COLUMNS: [i32; 6] = [0, 3, 4, 5, 6, 8];

/// The looks, by their stored words, and what each is called.
const LOOKS: [(&str, &str); 3] = [("light", "Light"), ("dark", "Dark"), ("material", "Material")];
const CONTRASTS: [(&str, &str); 2] = [("standard", "Standard"), ("high", "High")];
/// How a card's name is drawn (`NameStyles`), as it is kept and as it is called.
const NAMES: [(&str, &str); 3] = [("foil", "Foil"), ("outline", "Foil, outlined"), ("printed", "Printed")];
const FOILS: [(&str, &str); 3] = [("holo", "Holographic"), ("classic", "Classic"), ("off", "Off")];
const SHOTS: [(&str, &str); 2] = [("picture", "Picture"), ("list", "List")];

/// A setting that is on or off: what it is called, and how it is read and written.
pub(super) struct Switch {
    /// What its two words are called, each with `on` or `off` after it, and its whole row alone.
    pub(super) name: &'static str,
    pub(super) read: fn(&App) -> bool,
    pub(super) write: fn(&mut App, bool),
}

const TILT: Switch = Switch {
    name: "settings:tilt:",
    read: |app| app.settings().foil_tilt,
    write: |app, on| app.update_settings(|s| s.foil_tilt = on),
};
const MARKS: Switch = Switch {
    name: "settings:marks:",
    read: |app| app.settings().limit_marks,
    write: |app, on| app.update_settings(|s| s.limit_marks = on),
};
const EFFECTS: Switch = Switch {
    name: "settings:effects:",
    read: |app| app.builder.prefs.search_effects,
    // The classic row's, which the app keeps beside its own settings (`onSearchEffectsChange`).
    write: |app, on| app.builder.prefs.search_effects = on,
};
const ZEN: Switch = Switch {
    name: "settings:zen:",
    read: |app| app.settings().auto_zen,
    write: |app, on| app.update_settings(|s| s.auto_zen = on),
};
const MOTION: Switch = Switch {
    name: "settings:motion:",
    read: |app| app.settings().material_motion,
    write: |app, on| app.update_settings(|s| s.material_motion = on),
};
const ART: Switch = Switch {
    name: "settings:art:on:",
    read: |app| app.settings().hd_art,
    write: |app, on| app.update_settings(|s| s.hd_art = on),
};

const SWITCHES: [Switch; 18] = [
    ART,
    TILT,
    MARKS,
    EFFECTS,
    ZEN,
    MOTION,
    sync::AUTO,
    operator::ON,
    operator::KEPT,
    operator::DOOR,
    operator::ONLY,
    remote::THROUGH,
    swarm::HEAVY,
    swarm::AWAKE,
    swarm::LOGIN,
    lab::ALLOW,
    seminar::SOUND,
    weak::ON,
];

/// Whether this device has `topic` at all (`SettingsNavigator`'s `available`).
pub(super) fn has(app: &App, topic: SettingsTopic) -> bool {
    match topic {
        SettingsTopic::Permissions | SettingsTopic::Teaching | SettingsTopic::Memory => ai_on(app),
        // With Ai off, only for a setting that stays without it.
        SettingsTopic::Runs => ai_on(app) || catalog::rows(topic).any(|row| shows(app, topic, row)),
        // A picture is written out by a desk; a phone's and a tablet's is shared from the deck.
        SettingsTopic::Pictures | SettingsTopic::Lounge | SettingsTopic::Operator => desk(app),
        _ => true,
    }
}

/// When a setting is on a device's page (`settingsRowAvailable`), as far as what is here can say: its topic, its names in the
/// index, and what it takes. No names are the rest of a topic's; one that is not here at all always is.
type When = (SettingsTopic, &'static [&'static str], fn(&App) -> bool);

const WHEN: &[When] = &[
    (SettingsTopic::Display, &["Motion"], |app| app.look_word() == "material"),
    (SettingsTopic::Display, &["Screen"], touch),
    (SettingsTopic::CardTreatment, &["Foil follows the tilt"], touch),
    (SettingsTopic::Navigation, &["Index"], |app| !touch(app)),
    (SettingsTopic::Connections, &["Assistant"], |_| true),
    (SettingsTopic::Connections, &["Thinking"], assistant::thinks),
    (SettingsTopic::Connections, &["Advisor on connection"], assistant::advises),
    (SettingsTopic::Connections, &[], ai_on),
    (SettingsTopic::Permissions, &["Limit on connection"], connected),
    (SettingsTopic::Teaching, &["Cat mode", "Petting sounds"], |app| app.settings().ai.persona == "chessy"),
    (
        SettingsTopic::Teaching,
        &["Seminars", "Seminar speech model", "Seminar language", "Keep a seminar's sound"],
        desk,
    ),
    (SettingsTopic::Memory, &["Studies as swarms", "Heavy Swarm"], desk),
    (
        SettingsTopic::Memory,
        &["Study a line", "Campaigns", "Keep the computer awake", "Start when you log in", "The advisor's journal"],
        |app| desk(app) && app.settings().ai.heavy_swarm,
    ),
    // A desk's door, and a phone's own keys to one, stay while Ai is off.
    (SettingsTopic::Runs, &["Remote"], |_| true),
    (SettingsTopic::Runs, &["The harness lab", "Allow trials", "Its budget"], desk),
    (SettingsTopic::Runs, &["Agents' models", "Schedules", "Python in Ai World"], |app| ai_on(app) && desk(app)),
    (SettingsTopic::Runs, &["Python to run"], |app| ai_on(app) && desk(app) && app.settings().world.python),
    (SettingsTopic::Runs, &["Sleep"], connected),
    (SettingsTopic::Runs, &["Its list"], |app| ai_on(app) && crate::ai::weak::on(app)),
    (SettingsTopic::Runs, &[], ai_on),
    (SettingsTopic::Sync, &["Folder"], |app| app.settings().sync.service == "folder"),
    (SettingsTopic::Sync, &["WebDAV"], |app| app.settings().sync.service == "webdav"),
    (SettingsTopic::Sync, &["This device", "Status"], |app| app.settings().sync.service != "off"),
    (SettingsTopic::Diagnostics, &["Phone preview"], |app| desk(app) && !app.previewing()),
    // Kotlin's own machinery: what draws its window, and the memory of the Java it runs on. Nothing here to choose.
    (SettingsTopic::Diagnostics, &["Drawing", "Memory at rest"], |_| false),
    (SettingsTopic::Operator, &["Keep Neue running"], |app| {
        crate::operator::desk(app).is_some_and(|d| d.keeps_running())
    }),
    (
        SettingsTopic::Operator,
        &["Through your door", "Hostname", "Only Claude's servers", "Can Claude reach it?", "On claude.ai"],
        |app| crate::operator::desk(app).is_none_or(|desk| desk.tunnels()),
    ),
];

fn desk(app: &App) -> bool {
    !app.android
}

fn touch(app: &App) -> bool {
    app.builder.form.touch()
}

fn ai_on(app: &App) -> bool {
    app.settings().ai.enabled
}

/// Whether Ai is on and has a connection to answer through.
fn connected(app: &App) -> bool {
    ai_on(app) && app.settings().ai.connection().is_some()
}

/// Whether the setting of `topic` the index calls `row` is on this device's page.
pub(super) fn shows(app: &App, topic: SettingsTopic, row: &str) -> bool {
    let when = WHEN.iter().find(|(of, rows, _)| *of == topic && (rows.is_empty() || rows.contains(&row)));
    when.is_none_or(|(_, _, takes)| takes(app))
}

/// A topic's settings, and whether one asked for is not among them.
pub(super) struct Listed {
    /// The settings, down the page.
    pub rows: Vec<Node>,
    /// Whether the one asked for is missing (`requestedRow`).
    pub missing: bool,
}

/// One topic being drawn.
pub(super) struct Sheet<'a> {
    pub(super) kit: &'a Kit,
    pub(super) app: &'a App,
    /// What is written on it.
    pub(super) forms: &'a Forms,
    /// How wide the settings are, in pixels.
    width: i32,
    /// Whether they stand in the setup, one under another whatever the room (`start/StartScreen.kt`'s own row).
    setup: bool,
    pub(super) rows: Vec<Node>,
    /// What each is called, for the one asked for.
    labels: Vec<String>,
}

/// `topic`'s settings in `width` pixels, and whether `asked`, the one a search opened, is not here.
pub(super) fn listed(
    kit: &Kit,
    app: &App,
    forms: &Forms,
    topic: SettingsTopic,
    width: i32,
    asked: Option<&str>,
) -> Listed {
    let mut sheet = Sheet { kit, app, forms, width, setup: false, rows: Vec::new(), labels: Vec::new() };
    match topic {
        SettingsTopic::Display => sheet.display(),
        SettingsTopic::CardTreatment => sheet.cards(),
        SettingsTopic::Navigation => sheet.navigation(),
        SettingsTopic::Pool => sheet.pool(),
        SettingsTopic::Pictures => sheet.pictures(),
        SettingsTopic::Connections => sheet.connections(),
        SettingsTopic::Permissions => sheet.permissions(),
        SettingsTopic::Teaching => sheet.teaching(),
        SettingsTopic::Memory => sheet.memory(),
        SettingsTopic::Runs => sheet.runs(),
        SettingsTopic::Backups => sheet.backups(),
        SettingsTopic::Sync => sheet.sync(),
        SettingsTopic::Site => sheet.site(),
        SettingsTopic::Offline => sheet.offline(),
        SettingsTopic::Lounge => sheet.lounge(),
        SettingsTopic::Updates => sheet.updates(),
        SettingsTopic::Diagnostics => sheet.diagnostics(),
        SettingsTopic::Licences => sheet.licences(),
        SettingsTopic::Operator => sheet.operator(),
    }
    let missing = asked.is_some_and(|asked| !sheet.labels.iter().any(|shown| catalog::matches_row(asked, shown)));
    Listed { rows: sheet.rows, missing }
}

/// Device sync's settings in the setup, `width` pixels wide.
pub(super) fn sync_step(kit: &Kit, app: &App, forms: &Forms, width: i32) -> Node {
    let mut sheet = Sheet { kit, app, forms, width, setup: true, rows: Vec::new(), labels: Vec::new() };
    sheet.sync();
    Node::column(kit.px(12.0), Bias::START, sheet.rows).with(Modifier::FillMaxWidth)
}

/// A key's own words, for a sentence that names it.
pub(super) fn chord(action: DeskAction) -> String {
    keys(action).unwrap_or_default()
}

/// A share of one as it is read: `115%`.
fn percent(scale: f32) -> String {
    format!("{}%", (scale * 100.0).round_ties_even() as i32)
}

impl Sheet<'_> {
    pub(super) fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn touch(&self) -> bool {
        touch(self.app)
    }

    /// One setting (`SettingRow`): its words and its help in three modules, the control beside them, or under them where
    /// there is no room.
    pub(super) fn row(&mut self, label: &str, help: &str, whole: Option<&Switch>, control: Node) {
        self.noted(label, (help, None), whole, control);
    }

    /// Whether a setting's control stands under its words.
    fn stacked(&self) -> bool {
        crate::parts::under(self.kit, self.width, BESIDE)
    }

    /// One setting, with a line of its own under its help (`detail`).
    fn noted(&mut self, label: &str, (help, note): (&str, Option<&str>), whole: Option<&Switch>, control: Node) {
        let (kit, grid) = (self.kit, tokens().grid);
        if self.setup {
            let label = kit.nu_text(label, Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left);
            let row = Node::column(self.px(6.0), Bias::START, vec![label, kit.words(help, false, true), control]);
            let pad = self.px(8.0);
            self.rows.push(row.with(Modifier::Padding(0, pad, 0, pad)).outside(vec![Modifier::FillMaxWidth]));
            return;
        }
        let mut said = vec![kit.words(label, false, false), kit.words(help, false, true)];
        if let Some(note) = note {
            let note = kit.nu_text(note, Role::Label, kit.colors.ink, None, TextAlign::Left);
            said.push(note.with(Modifier::Padding(0, self.px(8.0), 0, 0)));
        }
        let said = Node::column(0, Bias::START, said);
        // Its words are of this setting: a reader hears which before what each says.
        let control = control.is(Is::a(What::List).called(label));
        let pad = self.px((grid.unit * 2) as f32);
        let padded = Modifier::Padding(0, pad, 0, pad);
        let row = if self.stacked() {
            Node::column(self.px(8.0), Bias::START, vec![said, control]).with(padded)
        } else {
            let three = self.px((3 * grid.module + 2 * grid.gutter) as f32);
            let said = said.outside(vec![Modifier::Width(three)]);
            // The control has the room that is left and is as wide as it is in it.
            let room = Node::stack((Bias::START, Bias::START), vec![control]).weighted(1.0, true);
            let row = vec![said, room];
            Node::row(self.px(grid.gutter as f32), Bias::START, row).with(padded)
        };
        let mut outside = vec![Modifier::FillMaxWidth];
        // A finger's switch is its whole row.
        if let Some(switch) = whole.filter(|_| self.touch()) {
            outside.push(Modifier::HeightIn(self.px(SETTING_ROW as f32), INFINITY));
            outside.push(Modifier::Press(Press::new(switch.name)));
            outside.push(Modifier::Is(Box::new(Is::a(What::Switch).called(label).on((switch.read)(self.app)))));
        }
        self.labels.push(label.to_string());
        self.rows.push(row.outside(outside).named(format!("{ROW}{label}")));
    }

    /// One whose part is not here yet: the line that says so stands as tall as its control would.
    pub(super) fn not_here(&mut self, label: &str, help: &str) {
        let words = self.kit.words(ABSENT, false, true).with(Modifier::HeightIn(self.kit.line(), INFINITY));
        self.row(label, help, None, words);
    }

    /// One of several words, each called `prefix` and its place (`Choice.row`); `never`, those that cannot be chosen here.
    pub(super) fn choice(&self, prefix: &str, words: &[&str], chosen: Option<usize>) -> Node {
        let one = |(at, word): (usize, &&str)| {
            let on = chosen == Some(at);
            let press = Press::new(format!("{prefix}{at}"));
            self.kit.chosen_word(word, on, on).pressing(press)
        };
        self.kit.across(0, words.iter().enumerate().map(one).collect())
    }

    /// A value with its choices a press away (`Choice.menu`): `name` is what a press is called, `what` what is chosen.
    pub(super) fn menu(&self, name: &str, value: &str, what: &str) -> Node {
        let press = Press::new(name).caption(format!("Choose the {what}"));
        self.kit.choice_menu(value).outside(vec![Modifier::Describes(what.to_string()), Modifier::Press(press)])
    }

    /// `On` and `Off`, each a press of its own (`Toggle`).
    pub(super) fn toggle(&self, switch: &Switch) -> Node {
        let on = (switch.read)(self.app);
        let ways =
            [(true, "On", "on", "Turn on"), (false, "Off", "off", "Turn off")].map(|(state, word, way, does)| {
                let chosen = state == on;
                let press = Press::new(format!("{}{way}", switch.name));
                self.kit.chosen_word(word, chosen, chosen).pressing(if chosen { press } else { press.caption(does) })
            });
        Node::row(0, Bias::CENTER, ways.into()).with(Modifier::HeightIn(self.kit.line(), INFINITY))
    }

    /// An action called `name`, which cannot be pressed while `off`, for that reason.
    pub(super) fn action(&self, name: &str, words: &str, style: ActionStyle, off: Option<&str>) -> Node {
        let style = ActionStyle { disabled: off.is_some(), ..style };
        self.kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
    }

    fn display(&mut self) {
        let (settings, touch, phone) = (self.app.settings(), self.touch(), self.app.builder.form.phone());
        let look = self.app.look_word();
        let at = |list: &[(&str, &str)], word: &str| list.iter().position(|(stored, _)| *stored == word);
        let looks = self.choice(LOOK, &LOOKS.map(|(_, said)| said), at(&LOOKS, look));
        self.row(
            "Look",
            "Light is the default. Dark is its exact inversion. Material is a coloured ground of slowly moving pixels \
             between the two.",
            None,
            looks,
        );
        if look == "material" {
            // Named to a reader by the way it stands, as Kotlin names this one.
            let way = if settings.material_motion { "On" } else { "Off" };
            let moves = self.toggle(&MOTION).outside(vec![Modifier::Describes(way.to_string())]);
            self.row(
                "Motion",
                "Material's ground drifts and answers the pointer. Off, it holds one still picture. This device only.",
                Some(&MOTION),
                moves,
            );
        }
        if touch {
            let now = orientation(self.app);
            let ways: Vec<&str> = ScreenOrientation::ENTRIES.iter().map(|way| way.label()).collect();
            let chosen = ScreenOrientation::ENTRIES.iter().position(|way| *way == now);
            let ways = self.choice(SCREEN, &ways, chosen);
            self.row(
                "Screen",
                "Portrait stands the phone up, Landscape lays it down, Auto follows how it is held. The rotation lock is \
                 respected.",
                None,
                ways,
            );
        }
        let contrasts = self.choice(CONTRAST, &CONTRASTS.map(|(_, said)| said), at(&CONTRASTS, &settings.contrast));
        self.row("Contrast", "High increases the contrast of quiet text against the ground.", None, contrasts);
        let help = if touch {
            "Everything, text and cards alike. For larger text alone, use Text size.".to_string()
        } else {
            let (larger, smaller) = (chord(DeskAction::ZoomIn), chord(DeskAction::ZoomOut));
            format!("Everything, text and cards alike. {larger} and {smaller} step through it from anywhere.")
        };
        let scale = self.menu(SCALE, &percent(settings.scale), "interface scale");
        self.row("Interface scale", &help, None, scale);
        let now = settings.text_scale_on(touch, phone);
        let sizes = TEXT_SCALES.map(percent);
        let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
        let sizes = self.choice(TEXT, &sizes, TEXT_SCALES.iter().position(|size| same(*size, now)));
        self.row("Text size", "The type alone; the panes and the cards keep their size.", None, sizes);
    }

    fn cards(&mut self) {
        let touch = self.touch();
        let foil = &self.app.settings().foil;
        let foils = self.choice(FOIL, &FOILS.map(|(_, said)| said), FOILS.iter().position(|(id, _)| id == foil));
        let help = if touch {
            "The light on a card's face."
        } else {
            "The light on a card's face. It follows the pointer across the card."
        };
        self.row("Foil", help, None, foils);
        if touch {
            let tilt = self.toggle(&TILT);
            self.row(
                "Foil follows the tilt",
                "Turn the phone and the light on every card moves with it, as a real foil catches a lamp. Held still, it \
                 settles in the middle.",
                Some(&TILT),
                tilt,
            );
        }
        let names = &self.app.settings().foil_names;
        let names = self.choice(NAME, &NAMES.map(|(_, said)| said), NAMES.iter().position(|(id, _)| id == names));
        self.row(
            "Card names",
            "The name printed across the top of a card, stamped in the same foil as its border. Holographic foil only.",
            None,
            names,
        );
        let marks = self.toggle(&MARKS);
        self.row(
            "Limit marks",
            "A 1 or 2 in the corner of Limited and Semi-Limited cards. A Forbidden card's 0 always shows.",
            Some(&MARKS),
            marks,
        );
    }

    fn navigation(&mut self) {
        let zen = format!(
            "In immersive mode, idle ten seconds and the deck floats on its own. Off, zen comes only when asked for with {}.",
            chord(DeskAction::Zen)
        );
        let itself = self.toggle(&ZEN);
        self.row("Zen by itself", &zen, Some(&ZEN), itself);
        if !self.touch() {
            let pinned = usize::from(self.app.settings().rail_pinned);
            let ways = self.choice(INDEX, &["Auto-hide", "Pinned"], Some(pinned));
            let help = format!(
                "Folded away until the pointer reaches the window's left edge, or always out. {} to {}, and {} \
                 for the Mapper, reach the pages either way.",
                chord(DeskAction::GoBuilder),
                chord(DeskAction::GoShootout),
                chord(DeskAction::GoMapper)
            );
            self.row("Index", &help, None, ways);
        }
    }

    fn pool(&mut self) {
        let columns = self.menu(COLUMNS, &columns_said(self.app.settings().pool_columns), "pool columns");
        self.row("Pool columns", "Auto draws the pool's cards the size of the main deck's.", None, columns);
        let effects = self.toggle(&EFFECTS);
        self.row(
            "Search card text",
            "Match the words printed on a card as well as its name. name: and text: in a search choose one.",
            Some(&EFFECTS),
            effects,
        );
    }

    fn pictures(&mut self) {
        let style = &self.app.settings().shot_style;
        let shots = self.choice(SHOT, &SHOTS.map(|(_, said)| said), SHOTS.iter().position(|(id, _)| id == style));
        self.row(
            "Screenshot",
            "Picture is the deck as the builder draws it, groups and all. List is a decklist, each card once with its count \
             and name, made to be read on a phone.",
            None,
            shots,
        );
    }

    fn backups(&mut self) {
        let working = backups::working(self.app);
        let off = working.map(|_| "Working");
        let asks = ActionStyle::default();
        let does = vec![
            self.action(BACK_UP, working.unwrap_or("Back up now"), asks, off),
            self.action(EXPORT, "Export", asks, off),
            self.action(RESTORE, "Restore", asks, off),
        ];
        let does = Node::row(self.px(8.0), Bias::CENTER, does);
        self.row("Backups", &backups::help(self.app), None, does);
        if let Some((words, asked)) = backups::before_words(self.app) {
            let does = if asked {
                self.action(NOT_BEFORE, "Leave it", asks, None)
            } else {
                self.action(BEFORE, "Put back", asks, None)
            };
            self.row("Before this Neue", &words, None, does);
        }
    }

    fn offline(&mut self) {
        let (kit, app) = (self.kit, self.app);
        let check = app.pool.check.as_ref();
        let updating = offline::updating(app);
        let clock = check.map(|check| app.clock(check.checked_at()));
        let cards = i32::try_from(app.builder.cards.size()).unwrap_or(i32::MAX);
        let line = pool_line(check, cards, clock.as_deref(), updating.as_ref());
        let does = if let Some(step) = &updating {
            let at = format!("{}%", (step.fraction() * 100.0) as i32);
            vec![kit.working("Downloading", Some(&at))]
        } else {
            let asking = app.pool.checking;
            let words = if asking { "Checking" } else { "Check for updates" };
            let behind = matches!(check, Some(PoolCheck::Behind { .. }));
            vec![
                self.action(CHECK_POOL, words, ActionStyle::default(), asking.then_some("Asking YGOPRODeck")),
                // Behind, it is the one to press.
                self.action(UPDATE_POOL, "Update now", ActionStyle { primary: behind, ..ActionStyle::default() }, None),
            ]
        };
        let does = Node::flow(self.px(12.0), Along::Start, self.px(8.0), does);
        self.row("Card pool", &line, None, does);
        let on = app.settings().hd_art;
        let art = art_library::told(app).cloned().unwrap_or_default();
        let (count, whole) = (art.count, art.count.complete());
        let mut does = vec![self.toggle(&ART)];
        if count.total > 0 && !whole {
            let words = if art.running { "Downloading" } else { "Downloaded" };
            does.push(kit.working(words, Some(&format!("{}%", count.percent()))));
        }
        let goes = on && art.running && art.problem.is_none();
        if !whole && !goes {
            does.push(self.action(ALL_ART, "Download all", ActionStyle::default(), None));
        }
        // A folder is a desk's to open: Android has nothing to hand one to.
        if desk(app) {
            does.push(self.action(ART_FOLDER, "Open folder", ActionStyle::default(), None));
        }
        let does = Node::flow(self.px(12.0), Along::Start, self.px(8.0), does);
        let help = format!(
            "{}. Every card's full-size picture, about 2 GB, downloaded while you work, the deck and the card you are reading \
             first.",
            art_library::described(app)
        );
        self.row("High-resolution art", &help, Some(&ART), does);
        let ready = readiness(check, cards, &count, on);
        let words = if ready.ready {
            let here = if app.android { "device" } else { "computer" };
            format!(
                "The card pool is current and every card's picture is on this {here}: nothing here needs the network."
            )
        } else {
            format!("{}.", ready.words)
        };
        // The state in a word's weight: Ready in medium, Not yet quiet.
        let said = if ready.ready { kit.words("Ready", true, false) } else { kit.words("Not yet", false, true) };
        let said = Node::row(self.px(8.0), Bias::CENTER, vec![said]);
        self.row("Ready for offline", &words, None, said);
    }

    fn updates(&mut self) {
        let (kit, app) = (self.kit, self.app);
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        // What stands here is what `tools/release/network-watch.py` holds the app to: a request more there is a word more here.
        let privacy = self.action(PRIVACY, "Privacy", goes, None);
        self.row(
            "What Neue asks for by itself",
            "The card list and the pictures of cards you look at, from YGOPRODeck. Card dates and banlists, from Yugipedia. \
             Whether there is a newer version, from GitHub, each time it opens. These requests don't include your name or \
             your deck lists, but YGOPRODeck can tell which cards you looked at.",
            None,
            privacy,
        );
        let checking = updates::checking(app);
        let mut said = vec![kit.words(&app.version, false, false)];
        if checking {
            said.push(kit.working("Checking", None));
        }
        said.push(self.action(CHECK_UPDATES, "Check now", ActionStyle::default(), checking.then_some("Checking")));
        let said = Node::row(self.px(12.0), Bias::CENTER, said);
        self.row("Version", &updates::status(app), None, said);
        let again = self.action(SETUP, "Show again", goes, None);
        self.row(
            "Setup",
            "The steps offered when the app opens: your look, your decks, sync, the assistant and offline art. Those the \
             app can see are done are left out.",
            None,
            again,
        );
        let report = self.action(REPORT, "Report", goes, None);
        self.row(
            "Report an issue",
            "Opens a new issue on GitHub with the version and the system filled in.",
            None,
            report,
        );
    }

    fn diagnostics(&mut self) {
        let working = diagnostics::working(self.app);
        let off = working.map(|_| "Working");
        let save = self.action(DIAGNOSTICS, working.unwrap_or("Save the file"), ActionStyle::default(), off);
        self.row(
            "Diagnostics",
            "One file to send when something goes wrong: the app's log, a crash it caught, and two weeks of Ai's runs \u{2014} \
             rounds, tools, time and cost, never a word of a conversation. No decks, notes or keys.",
            None,
            save,
        );
        if desk(self.app) && !self.app.previewing() {
            let open = self.app.preview.is_some();
            let words = if open { "Close phone" } else { "Open phone" };
            let mut does = Vec::new();
            if open {
                does.push(self.action(PHONE_TURNED, "Rotate", ActionStyle::default(), None));
            }
            does.push(self.action(PHONE, words, ActionStyle::default(), None));
            self.row(
                "Phone preview",
                "Open the touch layout beside this window. Both windows edit the same deck and guides.",
                None,
                Node::row(0, Bias::START, does),
            );
        }
        // On a tablet or phone the folder is lent to the Files app, read only, without its keys.
        let folder = if desk(self.app) {
            self.app.folder.as_ref().map_or_else(String::new, DataRoot::describe)
        } else {
            "In the Files app as Neue Master Tool, read only. Your keys are never in it.".to_string()
        };
        let open = self.action(DATA, "Open", ActionStyle::default(), None);
        self.row("Data folder", &folder, None, open);
    }

    fn licences(&mut self) {
        let words = "Instrument Sans, Inter and JetBrains Mono, SIL Open Font License 1.1. Card images and data from \
                     YGOPRODeck. Rulings from YGOrganization and Yugipedia. Banlists and guides to archetypes from Yugipedia, CC BY-SA 4.0. Neue Master Tool is not affiliated with Konami.";
        self.labels.push("Licences".to_string());
        self.rows.push(self.kit.words(words, false, true).named(format!("{ROW}Licences")));
        let open = self.action(NOTICES, "Open", ActionStyle::default(), None);
        self.row("All licences", "Who wrote everything Neue is built with, and each licence in full.", None, open);
    }
}

/// How the pool's columns are said.
fn columns_said(n: i32) -> String {
    if n == 0 { "Auto".to_string() } else { n.to_string() }
}

/// How the screen may turn (`NeueState.orientation`): what was chosen, else the form's own way.
fn orientation(app: &App) -> ScreenOrientation {
    let form = if app.builder.form.phone() { FormFactor::Phone } else { FormFactor::Tablet };
    ScreenOrientation::resolve(app.settings().orientation.as_deref(), form, false)
}

/// The place of the choice `name` is, among those called `prefix` and their place.
pub(super) fn at(name: &str, prefix: &str) -> Option<usize> {
    name.strip_prefix(prefix).and_then(|at| at.parse().ok())
}

/// The settings with a look of `word` (`SettingsPage.kt`'s `Look`): Material's words are drawn on ink's.
fn wear(settings: &mut NeuePreferences, word: &str) {
    let (look, theme) = match word {
        "material" => (Some("material".to_string()), NeueTheme::Ink),
        "dark" => (None, NeueTheme::Ink),
        _ => (None, NeueTheme::Paper),
    };
    (settings.look, settings.theme) = (look, theme);
}

/// The settings changed, if that changes them: a press on the choice in force does nothing.
pub(super) fn set(app: &mut App, change: impl FnOnce(&mut NeuePreferences)) {
    let mut next = app.settings().clone();
    change(&mut next);
    if next != *app.settings() {
        app.update_settings(|s| *s = next);
    }
}

/// What pressing `name` does.
pub(super) fn chose(app: &mut App, forms: &mut Forms, drawn: &Drawn<'_>, name: &str) -> Outcome {
    if lounge::chose(app, name) {
        return Outcome::done();
    }
    if let Some(took) = sync::chose(app, forms, name).or_else(|| site::chose(app, forms, name)) {
        return took;
    }
    for switch in SWITCHES.iter().chain(&assistant::SWITCHES) {
        let on = match name.strip_prefix(switch.name) {
            None => continue,
            Some("on") => true,
            Some("off") => false,
            // The whole row, under a finger.
            Some(_) => !(switch.read)(app),
        };
        if (switch.read)(app) != on {
            (switch.write)(app, on);
        }
        return Outcome::done();
    }
    if running::chose(app, drawn, name)
        || assistant::chose(app, forms, drawn, name)
        || operator::chose(app, drawn, name)
        || remote::chose(app, drawn, name)
    {
        return Outcome::done();
    }
    if let Some((word, _)) = at(name, LOOK).and_then(|at| LOOKS.get(at)) {
        if app.look_word() != *word {
            app.update_settings(|s| wear(s, word));
        }
    } else if let Some(way) = at(name, SCREEN).and_then(|at| ScreenOrientation::ENTRIES.get(at)) {
        if orientation(app) != *way {
            app.update_settings(|s| s.orientation = Some(way.key().to_string()));
        }
    } else if let Some(size) = at(name, TEXT).and_then(|at| TEXT_SCALES.get(at)) {
        let form = app.builder.form;
        if !same(app.settings().text_scale_on(form.touch(), form.phone()), *size) {
            app.update_settings(|s| s.text_scale = Some(*size));
        }
    } else if let Some((word, _)) = at(name, CONTRAST).and_then(|at| CONTRASTS.get(at)) {
        set(app, |s| s.contrast = (*word).to_string());
    } else if let Some((id, _)) = at(name, FOIL).and_then(|at| FOILS.get(at)) {
        set(app, |s| s.foil = (*id).to_string());
    } else if let Some((id, _)) = at(name, NAME).and_then(|at| NAMES.get(at)) {
        set(app, |s| s.foil_names = (*id).to_string());
    } else if let Some(at) = at(name, INDEX) {
        set(app, |s| s.rail_pinned = at == 1);
    } else if let Some((id, _)) = at(name, SHOT).and_then(|at| SHOTS.get(at)) {
        set(app, |s| s.shot_style = (*id).to_string());
    } else {
        match name {
            SCALE => app.menu = Some(scale_menu(app, drawn.under_choice(SCALE))),
            COLUMNS => app.menu = Some(columns_menu(app, drawn.under_choice(COLUMNS))),
            CHECK_POOL => offline::check(app),
            UPDATE_POOL => offline::update(app),
            ALL_ART => art_library::download_all(app),
            ART_FOLDER => art_library::shows_folder(app),
            BACK_UP => backups::back_up(app),
            EXPORT => backups::export(app),
            BEFORE => backups::ask_before(app, drawn.under_choice(BEFORE)),
            NOT_BEFORE => backups::not_before(app),
            DIAGNOSTICS => diagnostics::save(app),
            RESTORE => backups::ask(app),
            CHECK_UPDATES => updates::check(app, true),
            SETUP => start::offer(app, true),
            REPORT => updates::report(app),
            PRIVACY => updates::privacy(app),
            PHONE => app.preview = app.preview.is_none().then(Viewport::default),
            PHONE_TURNED => app.preview = app.preview.map(Viewport::rotated),
            DATA => app.asked.push(crate::menus::Ask::DataFolder),
            NOTICES => app.asked.push(crate::menus::Ask::Notices),
            name => {
                let chosen = swarm::chose(app, name).or_else(|| lab::chose(app, name));
                let chosen = chosen.or_else(|| seminar::chose(app, name));
                return chosen.or_else(|| weak::chose(app, name)).unwrap_or_default();
            }
        }
    }
    Outcome::done()
}

/// Whether two sizes are one, as Kotlin's `Choice` asks: a boxed `Float` equals another of the same bits.
fn same(a: f32, b: f32) -> bool {
    a.total_cmp(&b).is_eq()
}

fn scale_menu(app: &App, at: (f32, f32)) -> Menu {
    let now = app.settings().scale;
    let row = |scale: f32| {
        let words = percent(scale);
        Row::new(words.trim_end_matches('%'), words.as_str(), move |app: &mut App| {
            app.update_settings(|s| s.scale = scale);
        })
        .chosen(same(scale, now))
    };
    Menu::new("scale", at, SCALES.into_iter().map(row).collect())
}

fn columns_menu(app: &App, at: (f32, f32)) -> Menu {
    let now = app.settings().pool_columns;
    let row = |n: i32| {
        Row::new(n.to_string(), columns_said(n), move |app: &mut App| app.update_settings(|s| s.pool_columns = n))
            .chosen(n == now)
    };
    Menu::new("columns", at, POOL_COLUMNS.into_iter().map(row).collect())
}

/// The page opened: what it shows of files is read again.
pub(super) fn opened(app: &mut App) {
    backups::reread(app);
    lounge::opened(app);
    crate::ai::swarm::campaigns::reread(app);
    lab::opened(app);
    crate::ai::weak::opened(app);
    crate::site::refresh(app);
    lounge::opened(app);
    turned(app);
}

/// Another topic turned to: what was said and shown on the last is put down, and what the remote says of itself read again.
pub(super) fn turned(app: &mut App) {
    crate::ai::usage::forget(app);
    running::opened(app);
    crate::remote::left(app);
    crate::remote::reread(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_named_here_is_one_of_the_index_s() {
        let mut told: Vec<(SettingsTopic, &str)> = Vec::new();
        for (topic, rows, _) in WHEN {
            for row in *rows {
                assert!(catalog::rows(*topic).any(|label| label == *row), "{} has no {row:?}", topic.title());
                assert!(!told.contains(&(*topic, *row)), "{row:?} is told of twice");
                told.push((*topic, *row));
            }
            // What is said of the rest of a topic comes after what is said of any by name.
            let rest = rows.is_empty();
            let later = WHEN.iter().skip_while(|(of, names, _)| (of, names.len()) != (topic, rows.len())).skip(1);
            assert!(
                !rest || later.clone().all(|(of, _, _)| of != topic),
                "{} is told of after its rest",
                topic.title()
            );
        }
    }
}
