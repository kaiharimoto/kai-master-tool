//! `core/ai/course/DbReplay.kt`: a `DuelingBook` replay a course links to, read from the document its page received into
//! games, turns and actions, in words. The document is unpublished, so it is read forgivingly.
//!
//! Parity lane: `course-replays`.

use std::sync::LazyLock;

use super::{after, after_or_empty, before, browse_guard, no_www, plural, starts_ignoring_case};
use crate::json::{self, Element, Object};
use crate::kotlin::{
    self,
    regex::{Found, Regex},
};

/// `DbReplay`.
#[derive(Debug, Clone, PartialEq)]
pub struct DbReplay {
    /// Its players.
    pub players: Vec<String>,
    /// Its format.
    pub format: String,
    /// Its games.
    pub games: Vec<Game>,
}

/// `DbReplay.Game`.
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    /// Its number, from 1.
    pub n: i32,
    /// Its turns.
    pub turns: Vec<Turn>,
    /// Who went first.
    pub first: Option<String>,
    /// Who lost.
    pub loser: Option<String>,
}

/// `DbReplay.Turn`: a turn of `player`'s; turn 0 holds what came before the first.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    /// Its number.
    pub n: i32,
    /// Whose it is.
    pub player: String,
    /// What was done.
    pub actions: Vec<Action>,
}

/// `DbReplay.Action`.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    /// `DuelingBook`'s name for the play.
    pub play: String,
    /// Who made it.
    pub player: String,
    /// Its words, the private ones first.
    pub words: String,
    /// The cards it names.
    pub cards: Vec<String>,
    /// When, in seconds; -1 when not said.
    pub seconds: f64,
    /// Something a player said, not something they did.
    pub chat: bool,
    /// The phase it enters.
    pub phase: String,
    /// What the other player saw of it.
    pub public: String,
    /// Its place in the document's `plays`, or -1 when it was read from the duel's `logs`.
    pub at: i32,
}

impl Game {
    /// `actions`.
    #[must_use]
    pub fn actions(&self) -> usize {
        self.turns.iter().map(|t| t.actions.len()).sum()
    }

    /// Every action, in order.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Action> {
        self.turns.iter().flat_map(|t| &t.actions)
    }
}

impl DbReplay {
    /// `actions`.
    #[must_use]
    pub fn actions(&self) -> usize {
        self.games.iter().map(Game::actions).sum()
    }

    /// `talk`: the lines said.
    #[must_use]
    pub fn talk(&self) -> usize {
        self.games.iter().flat_map(Game::all).filter(|a| a.chat).count()
    }

    /// `opponentOf(player)`: the other of the two players.
    #[must_use]
    pub fn opponent_of(&self, player: &str) -> Option<&str> {
        self.players.iter().map(String::as_str).find(|p| *p != player)
    }
}

/// `DbReplays.HOST`.
pub const HOST: &str = "duelingbook.com";
/// `DbReplays.DATA`: the part of the address the page asks its replay from.
pub const DATA: &str = "view-replay";

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?&]id=([0-9]+(?:-[0-9]+)?)", false));
static GAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?&]game=([0-9]+)", false));
static MATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?&]match=([0-9]+)", false));
static IN_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://(?:www\.)?duelingbook\.com/replay\?[^\s)"'<>\]]+"#, true));

/// `DbReplays.isReplay(url)`: whether it is a replay page.
#[must_use]
pub fn is_replay(url: &str) -> bool {
    let u = kotlin::trim(url);
    if !starts_ignoring_case(u, "https://") && !starts_ignoring_case(u, "http://") {
        return false;
    }
    let host = browse_guard::host(u);
    let path = before(before(after_or_empty(after(u, "://"), "/"), "?"), "#").trim_end_matches('/');
    no_www(&host) == HOST && kotlin::equals_ignore_case(path, "replay") && ID.contains_match_in(u)
}

/// `DbReplays.id(url)`: the replay's id, "123-4567" or "4567".
#[must_use]
pub fn id(url: &str) -> Option<String> {
    if is_replay(url) { ID.find(url).map(|m| m.group(1).to_string()) } else { None }
}

/// `DbReplays.normal(url)`: the one address a replay is opened at.
#[must_use]
pub fn normal(url: &str) -> Option<String> {
    let id = id(url)?;
    let keep = |re: &Regex, key: &str| re.find(url).map_or(String::new(), |m| format!("&{key}={}", m.group(1)));
    Some(format!("https://www.duelingbook.com/replay?id={id}{}{}", keep(&GAME, "game"), keep(&MATCH, "match")))
}

/// `DbReplays.found(links, text)`: every replay the links (words and address) and the text point to, each once.
#[must_use]
pub fn found(links: &[(String, String)], text: &str) -> Vec<String> {
    let written = IN_TEXT.find_all(text);
    let mut out: Vec<String> = Vec::new();
    for url in links.iter().map(|(_, href)| href.as_str()).chain(written.iter().map(Found::value)) {
        if let Some(url) = normal(url)
            && !out.contains(&url)
        {
            out.push(url);
        }
    }
    out
}

const CHAT: [&str; 3] = ["duel message", "message", "watcher message"];
const NOISE: [&str; 15] = [
    "add watcher",
    "remove watcher",
    "countdown",
    "swap cards",
    "thinking",
    "permission event",
    "good",
    "stop good",
    "rps",
    "call admin",
    "cancel call",
    "left duel",
    "rejoin duel",
    "resume game",
    "show deck",
];
const NEW_GAME: [&str; 2] = ["begin next duel", "back to rps"];
const LOSS: [&str; 5] = ["game loss", "match loss", "loss", "admit defeat", "quit duel"];

/// A name in quotes, which may hold a quoted letter of its own, closing before a space, a stop or the end.
static QUOTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("\"((?:[^\"\\n]|\"[A-Za-z0-9]{1,3}\"){2,80}?)\"(?=[\\s.,;:!?)\\]'\u{2019}-]|$)", false)
});
static DRAW_PHASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:enter(?:ed)?\s+(?:the\s+)?(?:dp|draw\s+phase))\b", true));
static ENTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^enter\s+(\w+)", true));
static END_TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bended (?:their|his|her|the) turn\b", true));
static CONCEDED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:admitted defeat|surrendered|conceded)\b", true));

/// `(o[key] as? JsonPrimitive)?.contentOrNull`: none for null.
pub(crate) fn content<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    match o.get(key) {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// `str(key)`.
pub(crate) fn string<'a>(o: &'a Object, key: &str) -> &'a str {
    content(o, key).unwrap_or("")
}

/// `a.ifBlank { b }`.
pub(crate) fn or<'a>(a: &'a str, b: &'a str) -> &'a str {
    if kotlin::is_blank(a) { b } else { a }
}

/// The objects of a list; none for anything else.
pub(crate) fn objects(e: Option<&Element>) -> Vec<&Object> {
    match e {
        Some(Element::Array(items)) => items.iter().filter_map(Element::as_object).collect(),
        _ => Vec::new(),
    }
}

/// The document's object, read leniently; none when it is not one.
pub(crate) fn root(raw: &str) -> Option<Object> {
    match json::parse(raw) {
        Ok(Element::Object(o)) => Some(o),
        _ => None,
    }
}

/// Whether the document is `DuelingBook`'s own error.
pub(crate) fn is_error(root: &Object) -> bool {
    kotlin::equals_ignore_case(string(root, "action"), "Error")
}

/// `DbReplays.error(raw)`: what `DuelingBook` said instead of a replay, or none when it is not its error.
#[must_use]
pub fn error(raw: &str) -> Option<String> {
    let root = root(raw)?;
    is_error(&root).then(|| or(string(&root, "message"), "DuelingBook said no.").to_string())
}

/// `DbReplays.parse(raw)`: the replay `raw` holds, or none when it is not one.
#[must_use]
pub fn parse(raw: &str) -> Option<DbReplay> {
    let root = root(raw)?;
    if is_error(&root) {
        return None;
    }
    let players: Vec<String> = ["player1", "player2", "player3", "player4"]
        .iter()
        .filter_map(|k| root.get(k).and_then(Element::as_object))
        .map(|p| string(p, "username").to_string())
        .filter(|name| !kotlin::is_blank(name))
        .collect();
    let mut actions: Vec<Action> =
        (0..).zip(objects(root.get("plays"))).filter_map(|(at, p)| action(p).map(|a| Action { at, ..a })).collect();
    // Plays that carry no words of their own: the duel's log is read instead.
    if !actions.iter().any(|a| !kotlin::is_blank(&a.words) && !a.chat) {
        let mut entries = Vec::new();
        log_entries(root.get("logs"), &mut entries);
        let mut logged: Vec<Action> = entries.into_iter().filter_map(action).collect();
        if !logged.is_empty() {
            if !logged.iter().any(|a| a.chat) {
                logged.extend(actions.into_iter().filter(|a| a.chat));
            }
            actions = logged;
        }
    }
    if actions.is_empty() {
        return None;
    }
    let games = games(actions, &players);
    Some(DbReplay { players, format: string(&root, "format").to_string(), games })
}

fn action(p: &Object) -> Option<Action> {
    let play = kotlin::trim(or(string(p, "play"), string(p, "type")));
    let key = kotlin::lowercase(play);
    if NOISE.contains(&key.as_str()) {
        return None;
    }
    let player = or(or(string(p, "username"), string(p, "player")), string(p, "user"));
    let chat = CHAT.contains(&key.as_str());
    let log = p.get("log");
    let written = content(p, "log").unwrap_or("");
    let words = if chat {
        or(or(string(p, "message"), string(p, "text")), string(p, "msg"))
    } else {
        let in_log = match log {
            Some(Element::Object(l)) => or(string(l, "private_log"), string(l, "public_log")),
            _ => written,
        };
        or(in_log, or(string(p, "private_log"), string(p, "public_log")))
    };
    let words = kotlin::trim(words);
    let public = if chat {
        words
    } else {
        let in_log = match log {
            Some(Element::Object(l)) => string(l, "public_log"),
            _ => written,
        };
        kotlin::trim(or(in_log, string(p, "public_log")))
    };
    // The record's own card names when it has them, which are exact; the quoted names in the words else.
    let mut cards: Vec<String> = Vec::new();
    let own = p.get("card").and_then(Element::as_object).into_iter().chain(objects(p.get("cards")));
    let mut named: Vec<String> = own.map(|c| string(c, "name").to_string()).filter(|n| !kotlin::is_blank(n)).collect();
    if !chat {
        let quoted: Vec<String> = QUOTED
            .find_all(words)
            .iter()
            .map(|m| m.group(1).to_string())
            .filter(|q| !named.iter().any(|n| kotlin::equals_ignore_case(n, q)))
            .collect();
        named.extend(quoted);
    }
    for name in named {
        if !cards.contains(&name) {
            cards.push(name);
        }
    }
    if kotlin::is_blank(words) && (chat || kotlin::is_blank(play)) {
        return None;
    }
    Some(Action {
        play: play.to_string(),
        player: player.to_string(),
        words: words.to_string(),
        cards,
        seconds: content(p, "seconds").and_then(kotlin::to_double_or_null).unwrap_or(-1.0),
        chat,
        phase: ENTER.find(play).map_or(String::new(), |m| kotlin::uppercase(m.group(1))),
        public: public.to_string(),
        at: -1,
    })
}

/// The duel log's entries, however deep the document keeps them: objects that carry a log's words.
fn log_entries<'a>(e: Option<&'a Element>, out: &mut Vec<&'a Object>) {
    match e {
        Some(Element::Array(items)) => items.iter().for_each(|i| log_entries(Some(i), out)),
        Some(Element::Object(o)) => {
            if ["public_log", "private_log", "log", "message"].iter().any(|k| o.get(k).is_some()) {
                out.push(o);
            } else {
                o.entries().for_each(|(_, v)| log_entries(Some(v), out));
            }
        }
        _ => {}
    }
}

/// The game being cut, a turn at a time.
#[derive(Default)]
struct Cutting {
    games: Vec<Game>,
    turns: Vec<Turn>,
    current: Vec<Action>,
    player: String,
    first: Option<String>,
    loser: Option<String>,
    turn: i32,
    ended: bool,
    drew: bool,
}

impl Cutting {
    fn close_turn(&mut self) {
        if !self.current.is_empty() {
            let actions = std::mem::take(&mut self.current);
            self.turns.push(Turn { n: self.turn, player: self.player.clone(), actions });
        }
    }

    fn open(&mut self, who: &str) {
        self.close_turn();
        self.turn += 1;
        self.player = who.to_string();
        if self.turn == 1 {
            self.first = Some(who.to_string());
        }
        self.ended = false;
        self.drew = false;
    }

    fn close_game(&mut self) {
        self.close_turn();
        let mut games = std::mem::take(&mut self.games);
        if !self.turns.is_empty() {
            games.push(Game {
                n: i32::try_from(games.len()).unwrap_or(i32::MAX).saturating_add(1),
                turns: std::mem::take(&mut self.turns),
                first: self.first.take(),
                loser: self.loser.take(),
            });
        }
        *self = Self { games, ..Self::default() };
    }
}

/// The actions cut into games and turns.
fn games(actions: Vec<Action>, players: &[String]) -> Vec<Game> {
    let mut cut = Cutting::default();
    for a in actions {
        let key = kotlin::lowercase(&a.play);
        if NEW_GAME.contains(&key.as_str()) {
            cut.close_game();
            continue;
        }
        let acts = !a.chat && !kotlin::is_blank(&a.player);
        let draw = acts
            && (a.phase == "DP" || DRAW_PHASE.contains_match_in(&a.play) || DRAW_PHASE.contains_match_in(&a.words));
        // A turn begins at the first thing done after a turn ended, at a player's Draw Phase, or, since turn 1 has no
        // draw, at the first phase entered.
        let opens = acts
            && (cut.ended
                || (draw && (cut.turn == 0 || cut.drew || a.player != cut.player))
                || (cut.turn == 0 && !a.phase.is_empty()));
        if opens {
            cut.open(&a.player);
        }
        if draw {
            cut.drew = true;
        }
        if acts && (key == "end turn" || END_TURN.contains_match_in(&a.words)) {
            cut.ended = true;
        }
        if LOSS.contains(&key.as_str()) && !kotlin::is_blank(&a.player) {
            cut.loser = Some(a.player.clone());
        }
        cut.current.push(a);
    }
    cut.close_game();
    // A loser named by the log's own words, where no play said so.
    for g in &mut cut.games {
        if g.loser.is_none() {
            let conceded = g.all().filter(|a| !a.chat && CONCEDED.contains_match_in(&a.words)).last();
            g.loser = conceded.map(|a| a.player.clone()).filter(|p| players.contains(p));
        }
    }
    cut.games
}

/// `DbReplays.render(r, heading)`: the replay as the study reads it.
#[must_use]
pub fn render(r: &DbReplay, heading: &str) -> String {
    let names = r.players.join(" vs ");
    let format = if kotlin::is_blank(&r.format) { String::new() } else { format!(" · format {}", r.format) };
    let mut out = vec![
        format!("# {heading}"),
        String::new(),
        format!("Players: {}{format}", or(&names, "unknown")),
        format!(
            "{} game{}, {} actions, {} lines of talk.",
            r.games.len(),
            plural(r.games.len()),
            r.actions(),
            r.talk()
        ),
    ];
    for g in &r.games {
        out.push(String::new());
        let first = g.first.as_ref().map_or(String::new(), |f| format!(" — {f} went first"));
        out.push(format!("## Game {}{first}", g.n));
        for t in &g.turns {
            out.push(String::new());
            out.push(if t.n == 0 {
                "### Before the first turn".to_string()
            } else {
                format!("### Turn {} — {}", t.n, or(&t.player, "?"))
            });
            out.extend(t.actions.iter().map(line));
        }
        if let Some(l) = &g.loser {
            out.push(String::new());
            let won = r.opponent_of(l).map_or(String::new(), |w| format!("; {w} won"));
            out.push(format!("Result: {l} lost{won}."));
        }
    }
    format!("{}\n", kotlin::trim_end(&out.join("\n")))
}

fn line(a: &Action) -> String {
    let who = or(&a.player, "?");
    let words = a.words.replace('\n', " ");
    if a.chat {
        format!("- {who} says: “{words}”")
    } else if !kotlin::is_blank(&a.words) {
        let lead = if a.words.starts_with(who) { String::new() } else { format!("{who}: ") };
        format!("- {lead}{words}")
    } else if !a.phase.is_empty() {
        format!("- {who}: enters {}", a.phase)
    } else {
        let quoted: Vec<String> = a.cards.iter().map(|c| format!("\"{c}\"")).collect();
        let cards = if quoted.is_empty() { String::new() } else { format!(" {}", quoted.join(", ")) };
        format!("- {who}: {}{cards}", a.play)
    }
}
