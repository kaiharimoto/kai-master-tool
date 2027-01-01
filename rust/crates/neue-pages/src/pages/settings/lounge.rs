//! Lounge hosting (`LoungeSettings.kt`): friends duel at this computer's tables from a browser. Opening it, the passcode they
//! type, the address they open, Cloudflare's tunnel that carries that address here, the local network, and what Ai may spend a
//! day at the rooms' tables.

use neue_core::duel::lounge::hosts_name;
use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_probe::{self, Verdict};
use neue_core::kotlin;
use neue_core::update::release_track::DesktopOs;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::forms::{Forms, LINE, Line};
use super::rows::Sheet;
use crate::desk::Input;
use crate::library::{ago, now};
use crate::lounge::center::Center;
use crate::lounge::host::guests::Guest;
use crate::menus::Ask;
use crate::parts::{self, Writing, Wrote, is_figure, written};
use crate::shell::{App, Field, Held};
use crate::updates;

const ALL: &str = "settings:lounge:";
const OPEN: &str = "settings:lounge:open:";
const PASSCODE: &str = "settings:lounge:passcode";
const SAVE: &str = "settings:lounge:passcode:save";
const ADDRESS: &str = "settings:lounge:address";
const COPY: &str = "settings:lounge:address:copy";
const TEST: &str = "settings:lounge:test";
const INSTALL: &str = "settings:lounge:install";
const TUNNEL: &str = "settings:lounge:tunnel:";
const TOKEN: &str = "settings:lounge:token";
const KEEP: &str = "settings:lounge:token:save";
const REMOVE: &str = "settings:lounge:token:remove";
const AGAIN: &str = "settings:lounge:again";
const LAN: &str = "settings:lounge:lan:";
const AI: &str = "settings:lounge:ai:";
const PORT: &str = "settings:lounge:port";
const NICK: &str = "settings:lounge:nick";
const STEPS: &str = "settings:lounge:steps";
/// A guest let go of, by their place in the list: asked, said yes to, and not after all; and the rest of the list shown.
const LETS: &str = "settings:lounge:guest:";
const LETS_YES: &str = "settings:lounge:guests:yes";
const LETS_NO: &str = "settings:lounge:guests:no";
const EVERYBODY: &str = "settings:lounge:guests:all";
/// How many guests are listed before the rest are asked for.
const FIRST: usize = 8;

/// `AI_BUDGETS`: the days' tokens offered; none keeps Ai out.
const BUDGETS: [i64; 5] = [0, 500_000, 2_000_000, 5_000_000, 20_000_000];

/// Those offered, and the one kept when it is another.
fn budgets(kept: i64) -> Vec<i64> {
    let mut all = BUDGETS.to_vec();
    if !all.contains(&kept) {
        all.push(kept);
        all.sort_unstable();
    }
    all
}

/// `tokensLabel(n)`: a day's tokens: Off, 500k, 2M.
fn tokens(n: i64) -> String {
    match n {
        ..=0 => "Off".into(),
        1_000_000.. if n % 1_000_000 == 0 => format!("{}M", n / 1_000_000),
        1_000_000.. => format!("{}.{}M", n / 1_000_000, n % 1_000_000 / 100_000),
        _ => format!("{}k", n / 1000),
    }
}

/// The fields as they are written: a passcode and a token are kept nowhere but here until they are saved.
#[derive(Default)]
pub(super) struct Fields {
    writing: Option<Writing>,
    passcode: String,
    token: String,
    address: String,
    port: String,
    nick: String,
    /// What saving the passcode, and the token, came to.
    said: Option<String>,
    token_said: Option<String>,
    /// Who has been at the Lounge, or why that is not known; the one asked about, by their number; and whether all are shown.
    guests: Vec<Guest>,
    unknown: Option<String>,
    letting: Option<String>,
    everybody: bool,
}

impl Held for Fields {
    fn make(app: &App) -> Self {
        let mut fields = Fields::default();
        fields.read(app);
        fields
    }
}

impl Fields {
    /// What is kept, as the fields say it.
    fn read(&mut self, app: &App) {
        let prefs = &app.settings().lounge;
        self.address.clone_from(&prefs.address);
        self.nick.clone_from(&prefs.nick);
        self.port = prefs.port.to_string();
    }

    /// The guests as they are now.
    fn look(&mut self, app: &App) {
        let known = app.held::<Center>().map_or_else(|| Ok(Vec::new()), |center| center.known(app));
        self.unknown = known.as_ref().err().cloned();
        self.guests = known.unwrap_or_default();
    }

    fn kept(&mut self, name: &str) -> Option<(&mut String, usize)> {
        Some(match name {
            PASSCODE => (&mut self.passcode, 128),
            TOKEN => (&mut self.token, 4000),
            ADDRESS => (&mut self.address, 200),
            PORT => (&mut self.port, 5),
            NICK => (&mut self.nick, 20),
            _ => return None,
        })
    }
}

/// The page opened, or left: nothing typed and not saved is there any more.
pub(super) fn opened(app: &mut App) {
    app.with(|fields: &mut Fields, app| {
        *fields = Fields::default();
        fields.read(app);
        fields.look(app);
    });
}

/// Whether a field has the keys, and what it says.
pub(super) fn field(app: &App) -> Option<&str> {
    app.held::<Fields>()?.writing.as_ref().map(|w| w.field.text())
}

/// What the field that has the keys is pressed by.
pub(super) fn written_in(app: &App) -> Option<&str> {
    app.held::<Fields>()?.writing.as_ref().map(|writing| writing.name.as_str())
}

/// The field with the keys handed to `change`: its caret, what is chosen in it, and the clipboard. Whether one has them.
pub(super) fn edits(app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
    field(app).is_some() && app.with(|fields: &mut Fields, _| parts::edits(&mut fields.writing, change))
}

/// The field with the keys lets go of them, and what is kept as it is typed is kept (`onFocusChange`).
pub(super) fn lets_go(app: &mut App) -> bool {
    let writes = app.held::<Fields>().and_then(|f| f.writing.as_ref()).map(|w| w.name.clone());
    let Some(name) = writes else { return false };
    app.with(|fields: &mut Fields, app| {
        fields.writing = None;
        keep(app, fields, &name);
    });
    true
}

/// The address, the port or the name kept as it was typed; a port that is none goes back to the one there was, and a name is kept as the
/// Lounge can say it.
fn keep(app: &mut App, fields: &mut Fields, name: &str) {
    match name {
        ADDRESS => {
            let address = kotlin::trim(&fields.address).to_string();
            app.update_settings(|s| s.lounge.address = address);
        }
        PORT => {
            let port = kotlin::to_int_or_null(&fields.port).filter(|n| (1024..=65_535).contains(n));
            if let Some(port) = port {
                app.update_settings(|s| s.lounge.port = port);
            }
        }
        NICK => {
            let nick = hosts_name::fitting(&fields.nick);
            app.update_settings(|s| s.lounge.nick = nick);
        }
        _ => return,
    }
    fields.read(app);
}

/// An input, while one of the fields has the keys. Whether it was the field's.
pub(super) fn takes(app: &mut App, input: &Input<'_>) -> bool {
    app.with(|fields: &mut Fields, app| {
        let Some(mut writing) = fields.writing.take() else { return false };
        let wrote = writing.takes(input);
        let name = writing.name.clone();
        match wrote {
            Wrote::Nothing => {
                fields.writing = Some(writing);
                return false;
            }
            Wrote::Moved => fields.writing = Some(writing),
            Wrote::Changed => {
                let typed = writing.field.text().to_string();
                if name == PASSCODE {
                    fields.said = None;
                }
                if let Some((kept, most)) = fields.kept(&name) {
                    *kept = typed.chars().filter(|c| name != PORT || is_figure(*c)).take(most).collect();
                    writing.kept(kept.clone());
                }
                fields.writing = Some(writing);
            }
            Wrote::Done => match name.as_str() {
                PASSCODE => save(app, fields),
                TOKEN => keep_token(app, fields),
                name => keep(app, fields, name),
            },
        }
        true
    })
}

fn save(app: &mut App, fields: &mut Fields) {
    let typed = fields.passcode.clone();
    let kept = app.with(|center: &mut Center, app| center.set_passcode(app, &typed));
    fields.said = Some(match kept {
        Ok(()) => {
            fields.passcode = String::new();
            "Saved. It works the next time someone comes in.".into()
        }
        Err(why) => why,
    });
}

fn keep_token(app: &mut App, fields: &mut Fields) {
    fields.token_said = app.with(|center: &mut Center, _| center.set_token(&fields.token)).err();
    if fields.token_said.is_none() {
        fields.token = String::new();
    }
}

/// What pressing `name` does; whether it was one of these.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    if !name.starts_with(ALL) {
        return false;
    }
    let on = |prefix: &str| name.strip_prefix(prefix).map(|way| way == "0");
    let prefs = app.settings().lounge.clone();
    if [PASSCODE, TOKEN, ADDRESS, PORT, NICK].contains(&name) {
        app.with(|fields: &mut Fields, _| {
            let said = fields.kept(name).map(|(kept, _)| kept.clone()).unwrap_or_default();
            let mut writing = Writing::new(name, &said, false);
            if [PASSCODE, TOKEN].contains(&name) {
                // Drawn as dots, and never copied out.
                writing.field = writing.field.hidden();
            }
            fields.writing = Some(writing);
        });
    } else if let Some(on) = on(OPEN) {
        app.with(|center: &mut Center, app| if on { center.open(app) } else { center.close(app) });
    } else if let Some(on) = on(TUNNEL) {
        app.update_settings(|s| s.lounge.tunnel = on);
    } else if let Some(on) = on(LAN) {
        app.update_settings(|s| s.lounge.lan = on);
    } else if let Some(at) = name.strip_prefix(LETS).and_then(|at| at.parse::<usize>().ok()) {
        app.with(|fields: &mut Fields, _| fields.letting = fields.guests.get(at).map(|g| g.id.clone()));
    } else if let Some(at) = name.strip_prefix(AI).and_then(|at| at.parse::<usize>().ok()) {
        if let Some(most) = budgets(prefs.ai_daily_tokens).get(at).copied() {
            app.update_settings(|s| s.lounge.ai_daily_tokens = most);
        }
    } else {
        match name {
            LETS_NO => app.with(|fields: &mut Fields, _| fields.letting = None),
            EVERYBODY => app.with(|fields: &mut Fields, _| fields.everybody = true),
            LETS_YES => app.with(|fields: &mut Fields, app| {
                let Some(id) = fields.letting.take() else { return };
                let went = app.with(|center: &mut Center, app| center.lets_go(app, &id));
                fields.look(app);
                fields.unknown = went.err().or(fields.unknown.take());
            }),
            SAVE => app.with(|fields: &mut Fields, app| save(app, fields)),
            KEEP => app.with(|fields: &mut Fields, app| keep_token(app, fields)),
            REMOVE => app.with(|fields: &mut Fields, app| {
                fields.token_said = app.with(|center: &mut Center, _| center.forget_token()).err();
            }),
            STEPS => updates::lounge_steps(app),
            COPY => app.asked.push(Ask::Copy { text: prefs.address, said: "The address is copied".into() }),
            INSTALL => {
                if let Some(line) = install_line(app) {
                    app.asked.push(Ask::Copy { text: line.into(), said: "The line is copied".into() });
                }
            }
            TEST => app.with(|center: &mut Center, app| center.test_address(app)),
            AGAIN => app.with(|center: &mut Center, app| center.start_tunnel(app)),
            _ => return false,
        }
    }
    true
}

fn install_line(app: &App) -> Option<&'static str> {
    let os = if app.android { DesktopOs::Android } else { DesktopOs::of(std::env::consts::OS) };
    lounge_probe::install_line(os)
}

/// The passcode's field in the setup's step.
static STEP: Line = Line { name: "start:lounge:passcode", secret: true, most: 128, ..LINE };

/// The person's name, kept as it is left: what friends see them called, and whose Lounge the page says it is.
static CALLED: Line = Line {
    name: "start:lounge:nick",
    most: 20,
    kept: |app| &app.settings().lounge.nick,
    done: keep_name,
    left: keep_name,
    ..LINE
};

fn keep_name(app: &mut App, forms: &mut Forms) {
    let nick = hosts_name::fitting(forms.says(app, &CALLED));
    if nick != app.settings().lounge.nick {
        app.update_settings(|s| s.lounge.nick = nick);
    }
}

/// The passcode friends come in by, as the setup asks for it (`StartStep.LOUNGE`), with what is written in it: kept nowhere
/// but here until it is saved.
#[derive(Default)]
pub(crate) struct LoungeStep {
    forms: Forms,
    /// Why what was typed is no passcode.
    said: Option<String>,
}

impl LoungeStep {
    /// Whether anything is typed.
    pub fn typed(&self, app: &App) -> bool {
        !self.forms.says(app, &STEP).is_empty()
    }

    /// The fields under their labels, and what is wrong with the passcode.
    pub fn draw(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let field = |label: &str, line: &Line, empty: &str| {
            let field = self.forms.draw(kit, app, line, empty, false);
            let field = field.outside(vec![Modifier::WidthIn(0, kit.px(280.0))]);
            Node::column(kit.px(6.0), Bias::START, vec![kit.label(label, false), field])
        };
        let mut parts = vec![
            field("Your name", &CALLED, "What friends call you"),
            field("Passcode", &STEP, "At least eight characters"),
        ];
        parts.extend(self.said.as_ref().map(|why| kit.words(why, true, false)));
        parts
    }

    /// What pressing `name` does: the keys put in the field, or taken from it. Whether it was the field.
    pub fn chose(&mut self, app: &mut App, name: &str) -> bool {
        if let Some(line) = [&CALLED, &STEP].into_iter().find(|line| line.name == name) {
            self.forms.write(app, line);
            return true;
        }
        self.forms.let_go(app);
        false
    }

    /// What is typed kept as the Lounge's passcode. Whether it was, and why not is said.
    pub fn keeps(&mut self, app: &mut App) -> bool {
        let typed = self.forms.says(app, &STEP).to_string();
        self.said = app.with(|center: &mut Center, app| center.set_passcode(app, &typed)).err();
        self.said.is_none()
    }

    /// The keys, while the field has them. Whether it took them.
    pub fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        let was = self.forms.says(app, &STEP).to_string();
        let took = self.forms.takes(app, input, &[&CALLED, &STEP]).handled;
        if self.forms.says(app, &STEP) != was {
            self.said = None;
        }
        took
    }

    /// The field with the keys handed to `change`. Whether it has them.
    pub fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        self.forms.edits(change)
    }

    /// What the field says, while it has the keys.
    pub fn field(&self) -> Option<&str> {
        self.forms.field()
    }
}

/// Every secret's letter is said so.
fn hidden(text: &str) -> String {
    "\u{2022}".repeat(text.chars().count())
}

impl Sheet<'_> {
    /// On and Off, each called `name` and its place.
    fn ways(&self, name: &str, called: &str, on: bool) -> Node {
        let one = |(i, word): (usize, &str)| {
            let chosen = (i == 0) == on;
            self.kit.chosen_word(word, chosen, chosen).pressing(Press::new(format!("{name}{i}")))
        };
        let ways = self.kit.across(0, ["On", "Off"].into_iter().enumerate().map(one).collect());
        ways.outside(vec![Modifier::Describes(called.into())])
    }

    /// A field between two widths, in dp; a secret's words are never drawn.
    fn dense(&self, name: &str, kept: &str, empty: &str, (least, most): (f32, f32), secret: bool) -> Node {
        let writing = self.app.held::<Fields>().and_then(|fields| fields.writing.as_ref());
        let (said, caret) = written(writing, name, kept);
        let field = if secret {
            let before = caret.map(|caret| caret.over(|at| hidden(said.get(..at).unwrap_or_default()).len()));
            let field = self.kit.dense_typed(&hidden(said), empty, before);
            field.outside(vec![Modifier::HoldsKey(said.to_string())])
        } else {
            self.kit.dense_typed(said, empty, caret)
        };
        let room = Modifier::WidthIn(self.kit.px(least), self.kit.px(most));
        field.pressing(Press::field(name)).outside(vec![room]).named(name)
    }

    fn does(&self, name: &str, words: &str, off: Option<&str>) -> Node {
        let style = ActionStyle { disabled: off.is_some(), ..ActionStyle::default() };
        self.kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
    }

    /// A row's controls and what is said beside them, on as many lines as they need.
    fn in_lines(&self, parts: Vec<Node>) -> Node {
        Node::flow(self.kit.px(12.0), Along::Start, 0, parts)
    }

    /// `LoungeSection`.
    pub(super) fn lounge(&mut self) {
        let (kit, app) = (self.kit, self.app);
        let prefs = &app.settings().lounge;
        let center = app.held::<Center>();
        let none = Fields::default();
        let fields = app.held::<Fields>().unwrap_or(&none);
        let quiet = |words: &str| kit.words(words, false, true);
        let open = center.is_some_and(Center::is_open);

        let problem = center.and_then(|c| c.problem.as_deref());
        let state = match problem {
            Some(why) => kit.words(why, true, false),
            None if open => quiet(&format!("Open on this computer at http://localhost:{}", prefs.port)),
            None => quiet("Closed"),
        };
        let ways = self.in_lines(vec![self.ways(OPEN, "The Lounge", open), state]);
        self.row(
            "The Lounge",
            "Friends duel at your tables from a browser: rooms to sit or watch in, their decks kept here, the table drawn as \
             Neue draws it. Everything runs on this computer, so it is open only while Neue is.",
            None,
            ways,
        );

        let empty = if center.is_some_and(|c| c.has_passcode) { "Set \u{b7} type to change" } else { "None yet" };
        let mut parts = vec![
            self.dense(PASSCODE, &fields.passcode, empty, (160.0, 240.0), true),
            self.does(SAVE, "Save", fields.passcode.is_empty().then_some("Type a passcode first")),
        ];
        let unkept = center.is_some_and(Center::passcode_unkept);
        parts.extend(fields.said.as_deref().filter(|_| !unkept).map(quiet));
        let parts = self.in_lines(parts);
        let help = format!(
            "What friends type to come in: at least {} characters, shared only with them. Only a hash of it is kept, with the \
             app's secrets. A wrong guess waits longer each time.",
            lounge_auth::MIN_LENGTH
        );
        self.row("Passcode", &help, None, parts);

        let set = !kotlin::is_blank(&prefs.address);
        let mut parts = vec![self.dense(ADDRESS, &fields.address, "https://duel.example.com", (200.0, 320.0), false)];
        parts.extend(set.then(|| self.does(COPY, "Copy", None)));
        parts.push(
            self.kit
                .action("The steps", ActionStyle { goes: true, ..ActionStyle::default() })
                .pressing(Press::new(STEPS)),
        );
        let parts = self.in_lines(parts);
        self.row(
            "Address",
            "What friends open, such as https://duel.example.com: a name on your domain that Cloudflare's tunnel carries to \
             this computer. The steps say how to set it up.",
            None,
            parts,
        );

        let (checking, check) = (center.is_some_and(Center::is_checking), center.and_then(|c| c.check.as_ref()));
        let help = match check {
            _ if checking => format!("Knocking on {} from outside\u{2026}", kotlin::trim(&prefs.address)),
            Some(check) => check.words.clone(),
            None => "Asks the address from this computer, out through the internet and back in through the tunnel, and says \
                     what is wrong if it does not come back here. Open the Lounge first."
                .to_string(),
        };
        let mut parts = vec![if checking {
            kit.working("Testing", None)
        } else {
            self.does(TEST, "Test the address", (!set).then_some("Write the address first"))
        }];
        parts.extend(check.filter(|_| !checking).map(|check| match check.verdict {
            Verdict::Ok => kit.words("Reached", false, false),
            Verdict::Warn => kit.words("Unsure", false, false),
            Verdict::Fail => kit.words("Not reached", true, false),
        }));
        let parts = self.in_lines(parts);
        self.row("Can friends reach it?", &help, None, parts);

        if let Some(line) = install_line(app).filter(|_| center.is_none_or(|c| !c.installed())) {
            let copy = self.does(INSTALL, "Copy", None);
            let help = format!(
                "The tunnel runs Cloudflare's cloudflared, which is not on this computer yet. Paste this in a terminal, then \
                 open the Lounge again: {line}"
            );
            self.row("Install cloudflared", &help, None, copy);
        }

        self.tunnel(fields, center, open);
        self.the_rest(fields, center, open);
    }

    fn tunnel(&mut self, fields: &Fields, center: Option<&Center>, open: bool) {
        let prefs = &self.app.settings().lounge;
        let kept = center.is_some_and(|c| c.has_token);
        let stands = center.and_then(|c| c.tunnel.as_deref());
        let stands = stands.unwrap_or(if kept { "A token is kept." } else { "No token yet." });
        let empty = if kept { "Kept \u{b7} paste to replace" } else { "Tunnel token" };
        let none = kotlin::is_blank(&fields.token).then_some("Paste a token first");
        let mut parts = vec![
            self.ways(TUNNEL, "Cloudflare tunnel", prefs.tunnel),
            self.dense(TOKEN, &fields.token, empty, (160.0, 240.0), true),
            self.does(KEEP, "Save", none),
        ];
        // As Your site's token goes: by a press of its own, and never by a field left empty.
        parts.extend((kept && none.is_some()).then(|| self.does(REMOVE, "Remove", None)));
        parts.extend((open && prefs.tunnel).then(|| self.does(AGAIN, "Start again", None)));
        parts.extend(fields.token_said.as_deref().map(|why| self.kit.words(why, true, false)));
        let parts = self.in_lines(parts);
        let help = format!(
            "Started with the Lounge, so the address reaches this computer without opening your router. In Cloudflare, \
             Networking \u{203a} Tunnels \u{203a} Create a tunnel, then copy the install command it shows and paste it here: \
             only the token is kept. Do not run that command: Neue runs cloudflared itself, and the command would install a \
             Windows service. cloudflared must be installed. {stands}"
        );
        self.row("Cloudflare tunnel", &help, None, parts);
    }

    fn the_rest(&mut self, fields: &Fields, center: Option<&Center>, open: bool) {
        let prefs = &self.app.settings().lounge;
        let at = center.and_then(Center::lan);
        let at = at.map_or("this computer's address".to_string(), |ip| format!("http://{ip}:{}", prefs.port));
        let ways = self.ways(LAN, "Local network", prefs.lan);
        let help = format!(
            "Friends in the same house come in at {at} without the tunnel. Off, the door answers this computer alone and the \
             tunnel. Takes effect when the Lounge next opens."
        );
        self.row("Local network", &help, None, ways);

        let offered = budgets(prefs.ai_daily_tokens);
        let words: Vec<String> = offered.iter().map(|n| tokens(*n)).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let chosen = offered.iter().position(|n| *n == prefs.ai_daily_tokens);
        let most = self.choice(AI, &words, chosen);
        self.row(
            "Ai at the tables",
            "Friends can sit Ai across from them, or at both seats to watch, in rooms where you allow it \u{2014} on your Ai \
             connection (an API one), so on your bill. This is the most it reads and writes in a day, all rooms together; past \
             it Ai stops and says so. Off keeps it out.",
            None,
            most,
        );

        let mut parts = vec![
            parts::called(self.dense(PORT, &fields.port, "47380", (72.0, 96.0), false), "Port"),
            parts::called(
                self.dense(NICK, &fields.nick, "Your name", (120.0, 180.0), false),
                "What friends see you called",
            ),
        ];
        if open {
            let client = self.app.held::<crate::lounge::client::Client>();
            let here = client.map_or(0, |c| c.lounge.members.iter().filter(|m| m.online).count());
            parts.push(self.kit.label(&format!("{here} here"), true));
        }
        let parts = self.in_lines(parts);
        let help = format!(
            "The port the tunnel points at (http://localhost:{}), and what friends see you called. Both take effect when the \
             Lounge next opens.",
            prefs.port
        );
        self.row("Port and name", &help, None, parts);
        self.guests(fields);
    }

    /// Who has been at the Lounge, and each let go of by two presses: their decks at it go with them.
    fn guests(&mut self, fields: &Fields) {
        let kit = self.kit;
        let decks = |n: usize| match n {
            0 => "no decks".to_string(),
            1 => "one deck".to_string(),
            n => format!("{n} decks"),
        };
        let mut lines = Vec::new();
        lines.extend(fields.unknown.as_deref().map(|why| kit.words(why, true, false)));
        if fields.guests.is_empty() && fields.unknown.is_none() {
            lines.push(kit.words("Nobody yet", false, true));
        }
        let shown = if fields.everybody { fields.guests.len() } else { FIRST };
        for (at, guest) in fields.guests.iter().enumerate().take(shown) {
            let last = guest.at.map_or("a while ago".to_string(), |at| ago(at, now(), self.app.zone));
            let about = format!("{last} \u{b7} {}", decks(guest.decks));
            let mut line = vec![kit.words(&guest.nick, true, false), kit.words(&about, false, true)];
            if fields.letting.as_ref() == Some(&guest.id) {
                let theirs = if guest.decks == 0 { String::new() } else { format!(" and {} here", decks(guest.decks)) };
                let asks = format!("Remove {}{theirs}? It cannot be undone.", guest.nick);
                line.extend([kit.words(&asks, true, false), self.does(LETS_YES, "Remove", None)]);
                line.push(self.does(LETS_NO, "Keep", None));
            } else {
                line.push(self.does(&format!("{LETS}{at}"), "Remove\u{2026}", None));
            }
            lines.push(self.in_lines(line));
        }
        if fields.guests.len() > shown {
            lines.push(self.does(EVERYBODY, &format!("Show all {}", fields.guests.len()), None));
        }
        self.row(
            "Guests",
            "Whoever has been at your tables is known again by their browser, with the decks they brought. If you remove \
             one, their decks here are deleted and they come in as somebody new.",
            None,
            Node::column(kit.px(4.0), Bias::START, lines),
        );
    }
}
