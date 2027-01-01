//! Practice (`PracticeTab`): a test game logged in two presses, against a deck of the field or anyone; which games count and
//! of which version of the deck; what they come to against the field, by matchup and by turn; what decided them; and the
//! last of them, each to be taken back.

use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::prep::event_odds::Reading;
use neue_core::prep::pct;
use neue_core::prep::policy::ROUND_MINUTES;
use neue_core::prep::prep_model::{
    DRAW, FIRST, LOSS, REASON_BRICK, REASON_INTERRUPTED, REASON_OTHER, REASON_OUTPLAYED, REASON_TIME, SECOND,
    SOURCE_PERSON, WIN,
};
use neue_core::prep::test_stats::{self, Prior, Rate, Row};
use neue_core::stored::generated::TestGame;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::{Foe, PLAIN, PRIMARY, Sheet, foes, game, ledger, plan, played, stands, typed_as};
use crate::inspector::percent;
use crate::parts::figures;
use crate::prep::{ALL_VERSIONS, Prep as Kept};
use crate::shell::{App, Note};
use crate::webs::{self, Webs};

const TYPED: &str = "prep:in:against";
const MINUTES: &str = "prep:in:minutes";
/// A deck to log against, by its place; a turn, a game, a reason and a result, by theirs; and a card that decided it.
const FOE: &str = "prep:foe:";
const TURN: &str = "prep:turn:";
const GAME: &str = "prep:game:";
const REASON: &str = "prep:why:";
const PICKING: &str = "prep:cards";
const CARD: &str = "prep:card:";
const RESULT: &str = "prep:result:";
/// Takes a game back, by its id.
const UNLOG: &str = "prep:unlog:";
const LOGGING: &str = "prep:logging";

const REASONS: [(&str, &str); 5] = [
    (REASON_BRICK, "Bricked"),
    (REASON_INTERRUPTED, "Interrupted"),
    (REASON_OUTPLAYED, "Outplayed"),
    (REASON_TIME, "Time"),
    (REASON_OTHER, "Other"),
];
const RESULTS: [(&str, &str); 3] = [(WIN, "Won"), (LOSS, "Lost"), (DRAW, "Draw")];
/// How many of the last games are listed, and of the matchups their rates by turn.
const RECENT: usize = 12;
const DOTS: usize = 12;
/// Fewer games than this, and a rate is quiet: it says little yet.
pub(super) const FEW: i32 = 5;
/// Under this many dp the matchup table says only the turns and the minutes.
const NARROW: f32 = 600.0;

fn reason_name(reason: &str) -> &'static str {
    REASONS.iter().find(|(r, _)| *r == reason).map_or("Other", |(_, name)| name)
}

/// The game being logged, and which version's games are read.
pub(super) struct Log {
    foe: Option<Foe>,
    typed: String,
    second: bool,
    game: i32,
    reason: Option<&'static str>,
    minutes: String,
    /// The cards that decided it, and whether they are being picked.
    keys: Vec<i32>,
    picking: bool,
    /// [`ALL_VERSIONS`], a version's print, or "" for the games of none known.
    version: String,
    /// On a phone the form waits behind "Log a game".
    logging: bool,
}

impl Default for Log {
    fn default() -> Self {
        Log {
            foe: None,
            typed: String::new(),
            second: false,
            game: 1,
            reason: None,
            minutes: String::new(),
            keys: Vec::new(),
            picking: false,
            version: ALL_VERSIONS.to_string(),
            logging: false,
        }
    }
}

impl Log {
    /// Another event was turned to, or another deck.
    pub fn moved(&mut self, event: bool, deck: bool) {
        if event {
            (self.foe, self.logging) = (None, false);
        }
        if deck {
            self.version = ALL_VERSIONS.to_string();
        }
    }

    pub fn kept(&self, name: &str) -> Option<String> {
        match name {
            TYPED => Some(self.typed.clone()),
            MINUTES => Some(self.minutes.clone()),
            _ => None,
        }
    }

    pub fn wrote(&mut self, name: &str, said: &str) -> bool {
        match name {
            TYPED => {
                self.typed = said.to_string();
                if !kotlin::is_blank(said) {
                    self.foe = None;
                }
            }
            MINUTES => self.minutes = figures(said, 3),
            _ => return false,
        }
        true
    }

    pub fn chose(&mut self, app: &mut App, name: &str) -> bool {
        let of = |prefix: &str| name.strip_prefix(prefix);
        let at = |prefix: &str| of(prefix).and_then(|at| at.parse::<usize>().ok());
        if let Some(at) = at(FOE) {
            let Some(foe) = opponents(app).into_iter().nth(at) else { return true };
            self.foe = if self.foe.as_ref() == Some(&foe) { None } else { Some(foe) };
        } else if let Some(at) = at(TURN) {
            self.second = at == 1;
        } else if let Some(at) = at(GAME) {
            self.game = i32::try_from(at + 1).unwrap_or(1);
        } else if let Some((reason, _)) = at(REASON).and_then(|at| REASONS.get(at)) {
            self.reason = if self.reason == Some(*reason) { None } else { Some(*reason) };
        } else if let Some(card) = of(CARD).and_then(|id| id.parse::<i32>().ok()) {
            if self.keys.contains(&card) {
                self.keys.retain(|id| *id != card);
            } else {
                self.keys.push(card);
            }
        } else if let Some((result, words)) = at(RESULT).and_then(|at| RESULTS.get(at)) {
            self.record(app, result, words);
        } else if let Some(id) = of(UNLOG) {
            take_out(app, id);
        } else if name == PICKING {
            self.picking = !self.picking;
        } else if name == LOGGING {
            self.logging = true;
        } else {
            return ledger::chose(app, &mut self.version, name);
        }
        true
    }

    /// Who the game is against: the deck picked, else the name typed.
    fn against(&self) -> Option<Foe> {
        let typed = kotlin::trim(&self.typed);
        let named = || Foe { key: typed.to_string(), name: typed.to_string(), share: None };
        self.foe.clone().or_else(|| (!typed.is_empty()).then(named))
    }

    fn turn(&self) -> (&'static str, &'static str) {
        if self.second { (SECOND, "going second") } else { (FIRST, "going first") }
    }

    /// The game logged as it stands, and a note that takes it back.
    fn record(&mut self, app: &mut App, result: &str, words: &str) {
        let Some(foe) = self.against() else { return };
        // A name typed that a deck of the field has is that deck.
        let typed = if self.foe.is_none() { typed_as(opponents(app), &foe.name) } else { None };
        let foe = typed.unwrap_or(foe);
        let (turn, going) = self.turn();
        let id = app.with(|prep: &mut Kept, app| {
            let webs = app.held::<Webs>();
            let mine = webs.and_then(|webs| stands(prep, webs)?.2);
            let most = prep.doc().most_games(mine.map(|d| d.entry.id.as_str()), &foe.key);
            let game = TestGame {
                id: prep.new_id("g"),
                at: (prep.clock)(),
                deck_id: mine.map(|d| d.entry.id.clone()),
                opponent: foe.key.clone(),
                opponent_name: foe.name.clone(),
                turn: turn.to_string(),
                game: self.game.min(most),
                result: result.to_string(),
                reason: self.reason.map(String::from),
                key_cards: self.keys.clone(),
                minutes: kotlin::to_int_or_null(&self.minutes),
                deck_print: played(app, mine),
                source: Some(SOURCE_PERSON.to_string()),
                ..game()
            };
            let id = game.id.clone();
            prep.log(app, game);
            id
        });
        (self.reason, self.picking) = (None, false);
        (self.minutes, self.keys) = (String::new(), Vec::new());
        let note = format!("Logged: {} against {}, {going}", words.to_ascii_lowercase(), foe.name);
        app.notes.say(Note::new(note).with("Undo", move |app| {
            app.with(|prep: &mut Kept, app| prep.remove_game(app, &id));
        }));
    }
}

/// A game or a round taken out of the log, and a note that puts it back: the way to it stands where a thumb goes by.
fn take_out(app: &mut App, id: &str) {
    let Some(game) = app.held::<Kept>().and_then(|prep| prep.doc().games.iter().find(|g| g.id == id)).cloned() else {
        return;
    };
    app.with(|prep: &mut Kept, app| prep.remove_game(app, id));
    let what = game.round.map_or_else(|| "The game".to_string(), |round| format!("Round {round}"));
    let note = Note::new(format!("{what} against {} is taken out", game.opponent_name));
    app.notes.say(note.with("Undo", move |app| {
        app.with(|prep: &mut Kept, app| prep.put_back(app, game.clone()));
    }));
}

/// The web's decks, then the matchups of the deck's own siding that none of them is.
fn opponents(app: &App) -> Vec<Foe> {
    let (Some(prep), Some(webs)) = (app.held::<Kept>(), app.held::<Webs>()) else { return Vec::new() };
    let Some((_, web, mine)) = stands(prep, webs) else { return Vec::new() };
    let mut foes = foes(webs, web, mine.map(|d| d.entry.id.as_str()));
    let loose = mine.map(|d| webs::in_use_at_event(app, d).matchups).unwrap_or_default();
    let loose: Vec<Foe> = loose
        .into_iter()
        .filter(|m| !foes.iter().any(|f| Some(&f.key) == m.deck_id.as_ref()))
        .map(|m| Foe { key: m.name.clone(), name: m.name, share: None })
        .collect();
    foes.extend(loose);
    foes
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

pub(super) fn tab(sheet: &Sheet<'_>, width: i32) -> Node {
    let log = &sheet.page.log;
    let mine = sheet.mine.map(|d| d.entry.id.as_str());
    let practice = |g: &&TestGame| g.round.is_none();
    let games: Vec<TestGame> = sheet.prep.doc().games.iter().filter(practice).cloned().collect();
    let games: Vec<TestGame> = games.into_iter().filter(|g| mine.is_none() || g.deck_id.as_deref() == mine).collect();
    let read = sheet.prep.ledger(sheet.app, mine, sheet.web);
    let counted: Vec<TestGame> = read.of_version(&log.version).iter().filter(practice).cloned().collect();
    let odds = sheet.prep.odds(sheet.app, sheet.mine, sheet.web, sheet.event, &log.version);
    let space = || Node::space().with(Modifier::Height(sheet.px(tokens().grid.line as f32 / 2.0)));
    let mut said = vec![ledger::strip(sheet, &read, &log.version), summary(sheet, &counted, &odds, width)];
    said.extend(ledger::decided(sheet, &read, &counted, &log.version));
    let mut lines = Vec::new();
    if sheet.phone {
        // The form first, and what it adds to under it: over it, each game logged moved the buttons under the thumb.
        if log.logging {
            lines.extend(form(sheet));
        } else {
            lines.push(sheet.act("Log a game", PRIMARY, LOGGING).outside(vec![sheet.kit.flush_start()]));
        }
        lines.push(space());
        lines.extend(said);
    } else {
        lines.extend(form(sheet));
        lines.push(space());
        lines.extend(said);
    }
    lines.push(space());
    lines.push(recent(sheet, &games));
    sheet.column(12.0, lines)
}

fn form(sheet: &Sheet<'_>) -> Vec<Node> {
    let (kit, log) = (sheet.kit, &sheet.page.log);
    let foes = opponents(sheet.app);
    let picks = foes.iter().enumerate().map(|(i, f)| {
        let share = f.share.map(|s| format!("{s}%"));
        let press = Press::new(format!("{FOE}{i}")).caption("Against");
        sheet.pick((&f.name, share.as_deref()), log.foe.as_ref() == Some(f), press)
    });
    let who = if foes.is_empty() { "Who against: a deck's name" } else { "Or another deck, by name" };
    let mut lines =
        vec![kit.section("Log a game"), sheet.flow((0.0, 0.0), picks.collect()), sheet.named_deck(TYPED, who)];
    // Past the third only where a drawn one came before.
    let mine = sheet.mine.map(|d| d.entry.id.as_str());
    let most = log.against().map_or(3, |foe| sheet.prep.doc().most_games(mine, &foe.key));
    let games: Vec<String> = (1..=most).map(|n| format!("Game {n}")).collect();
    let games: Vec<&str> = games.iter().map(String::as_str).collect();
    let game = usize::try_from(log.game.min(most) - 1).ok();
    lines.push(sheet.flow(
        (12.0, 8.0),
        vec![
            sheet.choice(Some(usize::from(log.second)), &["Going first", "Going second"], TURN),
            sheet.choice(game, &games, GAME),
            sheet.dense(MINUTES, "Minutes", "Minutes"),
        ],
    ));
    let mut why: Vec<Node> = REASONS
        .iter()
        .enumerate()
        .map(|(i, (reason, words))| {
            let press = Press::new(format!("{REASON}{i}")).caption("Why");
            sheet.pick((words, None), log.reason == Some(*reason), press)
        })
        .collect();
    let picked = Some(log.keys.len()).filter(|n| *n > 0).map(|n| n.to_string());
    let on = log.picking || !log.keys.is_empty();
    why.push(sheet.pick(("Key cards", picked.as_deref()), on, Press::new(PICKING).caption("What decided it")));
    lines.push(sheet.flow((0.0, 0.0), why));
    if log.picking {
        lines.extend(cards(sheet));
    }
    let off = log.against().is_none();
    let results = RESULTS.iter().enumerate().map(|(i, (_, words))| {
        let press = Press::new(format!("{RESULT}{i}")).unless(off, Some("Choose who it was against"));
        kit.action(words, ActionStyle { disabled: off, ..PLAIN }).pressing(press)
    });
    let row = Node::row(sheet.px(8.0), Bias::START, results.collect());
    lines.push(row.outside(vec![kit.flush_start()]));
    lines
}

/// The cards of both decks, by name, to say which decided the game.
fn cards(sheet: &Sheet<'_>) -> Vec<Node> {
    let (kit, app, log) = (sheet.kit, sheet.app, &sheet.page.log);
    let find = |id| app.builder.cards.by_id(id);
    let of = |deck: &Deck| -> Vec<(i32, &str)> {
        let all: Vec<CardId> = deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect();
        card_identity::distinct(&all, find).into_iter().filter_map(|id| Some((id.0, find(id)?.name.as_str()))).collect()
    };
    let theirs = log.foe.as_ref().and_then(|f| sheet.webs.deck(&f.key));
    let sides =
        [("Yours", sheet.mine.map(|d| of(webs::deck_of(app, d)))), ("Theirs", theirs.map(|d| of(&d.entry.deck)))];
    let mut lines = Vec::new();
    for (whose, cards) in sides {
        let Some(cards) = cards.filter(|cards| !cards.is_empty()) else { continue };
        lines.push(kit.label(whose, true));
        let picks = cards.into_iter().map(|(id, name)| {
            let press = Press::new(format!("{CARD}{id}")).caption("Decided it");
            sheet.pick((name, None), log.keys.contains(&id), press)
        });
        lines.push(sheet.flow((0.0, 0.0), picks.collect()));
    }
    if lines.is_empty() {
        lines.push(sheet.quiet("Choose your deck for the event, and its cards are listed here to pick from."));
    }
    lines
}

fn summary(sheet: &Sheet<'_>, games: &[TestGame], odds: &Reading, width: i32) -> Node {
    let kit = sheet.kit;
    let mine = sheet.mine.map(|d| &d.entry);
    // The mirror's games under the deck's own id, whether logged by it or typed by name.
    let names: Vec<&str> = mine.map(|d| d.name.as_str()).into_iter().collect();
    let rows = test_stats::matrix(&test_stats::mirrored(games, mine.map(|d| d.id.as_str()), &names), None);
    let field = foes(sheet.webs, sheet.web, mine.map(|d| d.id.as_str()));
    let mut shares: Vec<(String, i32)> = field.into_iter().filter_map(|f| Some((f.key, f.share?))).collect();
    // The person's own deck stays in the field at its share, as the mirror.
    let own = mine.and_then(|d| Some((d.id.clone(), sheet.web?.entry(&d.id)?.share?))).filter(|(_, s)| *s > 0);
    shares.extend(own);
    let risk = test_stats::time_risk(&rows, ROUND_MINUTES);
    let expected = match odds.interval {
        Some(i) => format!("{} ({}\u{2013}{})", percent(i.point), percent(i.low), percent(i.high)),
        None if shares.is_empty() => "--".to_string(),
        None => percent(test_stats::expected(&rows, &shares, Prior::default(), None, false)),
    };
    let ended = |how: &str| games.iter().filter(|g| g.result == how).count();
    let figures = vec![
        kit.figure("Expected match win", &expected),
        kit.figure("Games", &games.len().to_string()),
        kit.figure("Record", &format!("{}-{}-{}", ended(WIN), ended(LOSS), ended(DRAW))),
    ];
    let how = if shares.is_empty() {
        "Give each deck of the field its share on Plan and the match win to expect against it follows."
    } else {
        "Best of three against the field by its shares: game 1's turn a coin flip at the Game 1 rates, then the loser of \
         each duel going first at the sided ones. Your own deck's share is the mirror, at its games or else even. Few \
         games are pulled toward even."
    };
    let mut lines = vec![Node::row(sheet.px(32.0), Bias::START, figures), sheet.quiet(how)];
    if rows.is_empty() {
        lines.push(sheet.quiet("No games logged yet."));
        return sheet.column(14.0, lines);
    }
    lines.extend(plan::practise(odds, sheet.webs).iter().map(|words| sheet.words(words)));
    lines.push(matrix(sheet, &rows, &shares, &risk, width));
    if !risk.is_empty() {
        let who: Vec<&str> =
            rows.iter().filter(|r| risk.contains(&r.opponent.as_str())).map(|r| r.name.as_str()).collect();
        let words = format!(
            "At risk of time: {}. Three games of these run past 50 minutes, and an unfinished match is a loss for both.",
            who.join(" \u{b7} ")
        );
        lines.push(kit.words(&words, true, false));
    }
    let played: Vec<&Row> = rows.iter().filter(|r| r.all.games > 0).take(DOTS).collect();
    lines.push(by_turn(sheet, &played, odds, width));
    sheet.column(14.0, lines)
}

/// A rate and its games: "62% (13)".
fn rate(r: Rate) -> String {
    if r.games == 0 { "--".to_string() } else { format!("{} ({})", percent(r.pct()), r.games) }
}

/// What a column of the matchup table says of a row.
type Says = fn(&Row, &[(String, i32)]) -> String;

fn minutes(r: &Row, _: &[(String, i32)]) -> String {
    r.avg_minutes.map_or_else(|| "--".to_string(), |m| (m as i32).to_string())
}

/// The matchup table (`Matrix`): on a narrow screen only the turns and the minutes.
fn matrix(sheet: &Sheet<'_>, rows: &[Row], shares: &[(String, i32)], risk: &[&str], width: i32) -> Node {
    let kit = sheet.kit;
    let first: (&str, f32, Says) = ("First", 1.2, |r, _| rate(r.first));
    let second: (&str, f32, Says) = ("Second", 1.2, |r, _| rate(r.second));
    let narrow = width as f32 / kit.density < NARROW;
    let columns: Vec<(&str, f32, Says)> = if narrow {
        vec![first, second, ("Min", 0.6, minutes)]
    } else {
        let share: Says = |r, shares| {
            let share = shares.iter().rev().find(|(id, _)| *id == r.opponent);
            share.map_or_else(|| "--".to_string(), |(_, s)| format!("{s}%"))
        };
        vec![
            ("Share", 0.8, share),
            first,
            second,
            ("Game 1", 1.2, |r, _| rate(r.pre_side)),
            ("Games 2\u{2013}3", 1.2, |r, _| rate(r.post_side)),
            ("Minutes", 0.9, minutes),
        ]
    };
    let name = if narrow { 1.4 } else { 2.2 };
    let down = sheet.unit(1);
    let mut heads = vec![kit.label("Against", false).weighted(name, true)];
    heads.extend(columns.iter().map(|(words, share, _)| kit.label(words, false).weighted(*share, true)));
    let heads = Node::row(0, Bias::START, heads);
    let mut lines = vec![heads.with(Modifier::FillMaxWidth).with(Modifier::Padding(0, down, 0, down))];
    lines.extend(rows.iter().map(|r| {
        let late = if risk.contains(&r.opponent.as_str()) { " \u{b7} time" } else { "" };
        let who = format!("{}{late}", r.name);
        let mut cells =
            vec![kit.nu_text(&who, Role::Text, kit.colors.ink, Some(2), TextAlign::Left).weighted(name, true)];
        cells.extend(
            columns.iter().map(|(_, share, says)| {
                kit.words_line(&says(r, shares), false, TextAlign::Left).weighted(*share, true)
            }),
        );
        Node::row(0, Bias::CENTER, cells).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(sheet.px(tokens().grid.line as f32), neue_kit::layout::INFINITY),
            Modifier::Padding(0, down, 0, down),
        ])
    }));
    sheet.column(0.0, lines)
}

/// The least the table of rates is wide with its columns whole, in dp at letters of their own size.
const RATES_WIDE: f32 = 720.0;

/// Each matchup's rates by turn with their ranges, and the roll's call (`RateDots`).
fn by_turn(sheet: &Sheet<'_>, rows: &[&Row], odds: &Reading, width: i32) -> Node {
    let kit = sheet.kit;
    // The whole columns leave the names no room in a narrow page (B302): there it stands as on a phone.
    let phone = sheet.phone || width < sheet.px(RATES_WIDE * kit.text_scale);
    let wide = sheet.px(if phone { 96.0 } else { 160.0 });
    let call_wide = sheet.px(200.0);
    let gap = sheet.px(12.0);
    let named = |narrow: &'static str, whole: &'static str| if phone { narrow } else { whole };
    let head = |words: &str, width: i32| kit.label(words, true).with(Modifier::Width(width));
    let mut heads = vec![
        kit.label("Against", true).weighted(1.0, true),
        head(named("First", "Going first"), wide),
        head(named("Second", "Going second"), wide),
    ];
    if !phone {
        heads.push(head("Win the roll", call_wide));
    }
    let won = |r: Rate| {
        let words = if r.games == 0 { "--".to_string() } else { format!("{} \u{b7} {}", pct(r.pct()), r.games) };
        let mut said = vec![kit.words_line(&words, r.games < FEW, TextAlign::Left)];
        if r.games > 0 {
            let (low, high) = r.wilson(1.96);
            said.push(kit.label(&format!("{}\u{2013}{}", pct(low), pct(high)), true));
        }
        Node::column(0, Bias::START, said).with(Modifier::Width(wide))
    };
    let mut lines = vec![Node::row(gap, Bias::CENTER, heads).with(Modifier::FillMaxWidth)];
    for r in rows {
        let call = plan::call_words(odds, &r.opponent);
        let mut cells =
            vec![kit.words_line(&r.name, false, TextAlign::Left).weighted(1.0, true), won(r.first), won(r.second)];
        if !phone {
            let words = call.as_deref().unwrap_or("");
            let said = kit.nu_text(words, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
            cells.push(said.with(Modifier::Width(call_wide)));
        }
        let mut line = vec![Node::row(gap, Bias::CENTER, cells).with(Modifier::FillMaxWidth)];
        if phone {
            line.extend(call.map(|words| sheet.quiet(&format!("Win the roll: {words}"))));
        }
        lines.push(sheet.column(2.0, line));
    }
    let words = format!(
        "Each rate with its games, and its 95% range under it; quiet under {FEW} games. Only Game 1's turn is yours to \
         choose: after it the loser chooses."
    );
    lines.push(sheet.quiet(&words));
    sheet.column(10.0, lines).with(Modifier::Padding(0, gap, 0, gap))
}

fn recent(sheet: &Sheet<'_>, games: &[TestGame]) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.section("Recent games")];
    lines.extend(games.iter().rev().take(RECENT).map(|g| {
        let said = [
            Some(g.opponent_name.clone()),
            Some(if g.turn == FIRST { "first" } else { "second" }.to_string()),
            Some(format!("game {}", g.game)),
            g.reason.as_deref().map(|r| reason_name(r).to_ascii_lowercase()),
            g.minutes.map(|m| format!("{m} min")),
        ];
        let said: Vec<String> = said.into_iter().flatten().collect();
        let said = said.join(" \u{b7} ");
        let cells = vec![result(sheet, &g.result), sheet.words(&said).weighted(1.0, true)];
        let ended = match g.result.as_str() {
            WIN => "won",
            LOSS => "lost",
            _ => "drawn",
        };
        row(sheet, cells, &g.id, &format!("{said} \u{b7} {ended}"))
    }));
    sheet.column(4.0, lines)
}

/// How a game went, in medium, before it.
pub(super) fn result(sheet: &Sheet<'_>, how: &str) -> Node {
    let kit = sheet.kit;
    let word = kit.nu_text(how, Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left);
    word.with(Modifier::Width(sheet.px(if kit.large() { 32.0 } else { 22.0 })))
}

/// A game's line, and the way to take it out of the log; `what` is the game to who hears that and does not see the line.
pub(super) fn row(sheet: &Sheet<'_>, mut cells: Vec<Node>, id: &str, what: &str) -> Node {
    let remove = Press::labelled(format!("{UNLOG}{id}"), "Remove");
    let is = Is::a(What::Button).called(format!("Remove {what}"));
    cells.push(sheet.kit.glyph("\u{d7}", false, false).pressing(remove).is(is));
    Node::row(0, Bias::CENTER, cells).with(Modifier::FillMaxWidth)
}
