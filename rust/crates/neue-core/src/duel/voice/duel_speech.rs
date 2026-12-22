//! `core/duel/voice/DuelSpeech.kt`: what was said at the table, understood: a transcriber's words turned into the line's
//! own language ([`normalize`]) and sorted into what to do with them ([`classify`]).
//!
//! Every move heard is a [`Spoken::Command`] the line previews and the person confirms; only a question, a cue to Ai,
//! undo and words to Ai need no confirming.
//!
//! Parity lane: `duel-speech`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::ai::voice::hints;
use crate::duel::Thrown;
use crate::duel::ai::cue::AiCue;
use crate::duel::state::DuelState;
use crate::duel::text::command::{Parsed, Query, UiKind, parse};
use crate::duel::text::{Eyes, before, distinct, lookup::listed, spaced};
use crate::duel::verbs::name_of;
use crate::duel::view::DuelSight;
use crate::kotlin::{self, regex::Found, regex::Regex};

/// `DuelSpeech.Spoken`: what was meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spoken {
    /// A move (or the chrome's words) in the line's language: preview it, then commit on a confirm.
    Command(String),
    /// Yes, to what is shown.
    Confirm,
    /// No, to what is shown.
    Cancel,
    /// Undo.
    Undo,
    /// A cue to Ai.
    Cue(AiCue),
    /// A question: answered, nothing to confirm.
    Query(Query),
    /// Words for Ai.
    ToAi(String),
    /// Nothing the table knows.
    Unknown(String),
}

const UNITS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const ORDINALS: [&str; 10] =
    ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];

/// The coordinate pattern, as the line reads it.
const COORD: &str = r"(?:o?(?:h\d+|m[1-5]|s[1-5]|fz|gy\d*|ban\d*|ex\d*|dk\d*)|e[12])";
/// A coordinate that is one card, not a whole pile.
const CARD: &str = r"(?:o?(?:h\d+|m[1-5]|s[1-5]|fz|gy\d+|ban\d+|ex\d+|dk\d+)|e[12])";
const ZONE_NOUN: &str = "(?:spell and trap|spell trap|back row|backrow|monster|spell|trap)";

static ONE_CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("^{CARD}$"), false));
static AT_COORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^{COORD}\b"), false));
static TO_AI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(hey |ok |okay )?(ai|hey ai)\b,?\s*(.*)$", false));

/// What confirms the move shown.
const CONFIRM: [&str; 21] = [
    "yes",
    "yeah",
    "yep",
    "yup",
    "yes please",
    "sure",
    "do it",
    "confirm",
    "confirmed",
    "correct",
    "that's right",
    "thats right",
    "ok",
    "okay",
    "go for it",
    "commit",
    "affirmative",
    "right",
    "yes do it",
    "that's it",
    "exactly",
];

/// What takes it away.
const CANCEL: [&str; 11] = [
    "no",
    "nope",
    "cancel",
    "scratch that",
    "never mind",
    "nevermind",
    "forget it",
    "wrong",
    "not that",
    "stop",
    "no no",
];

/// What takes back the last move.
const UNDO: [&str; 7] = ["undo", "undo that", "take that back", "take it back", "go back", "undo it", "take back"];

/// What lets it resolve.
const NO_RESPONSE: [&str; 8] =
    ["pass", "i pass", "no response", "no responses", "let it resolve", "nothing", "no chain", "go on then"];

/// `COMMANDS`: words that begin a move or a question: a line starting with one is the line's, even when it has a problem.
pub const COMMANDS: [&str; 64] = [
    "summon", "set", "activate", "chain", "attack", "at", "target", "send", "destroy", "tribute", "banish", "add",
    "search", "draw", "mill", "flip", "pos", "move", "place", "attach", "detach", "reveal", "counter", "token", "lp",
    "resolve", "bp", "m1", "m2", "ep", "end", "next", "ss", "special", "read", "open", "look", "discard", "return",
    "bounce", "spin", "excavate", "shuffle", "coin", "dice", "concede", "swap", "redo", "random", "roll", "throw",
    "first", "second", "accept", "decline", "lock", "unlock", "say", "note", "?", "use", "play", "stow", "shortcut",
];

/// `WORDS`: the table's words and the command words, for the transcriber's prompt.
pub const WORDS: [&str; 24] = [
    "yes",
    "undo",
    "summon",
    "set",
    "activate",
    "attack",
    "directly",
    "target",
    "banish",
    "graveyard",
    "extra deck",
    "monster zone",
    "spell zone",
    "battle phase",
    "main phase two",
    "end turn",
    "next phase",
    "resolve",
    "chain",
    "no response",
    "your move",
    "life points",
    "their field",
    "my hand",
];

/// One rewriting of what was heard.
struct Rule {
    pattern: Regex,
    with: With,
}

enum With {
    Text(&'static str),
    By(fn(&Found) -> String),
}

fn rule(pattern: &str, with: With) -> Rule {
    let pattern = pattern.replace("$ZONE_NOUN", ZONE_NOUN).replace("$COORD", COORD);
    Rule { pattern: Regex::new(&pattern, false), with }
}

fn to(pattern: &str, with: &'static str) -> Rule {
    rule(pattern, With::Text(with))
}

fn by(pattern: &str, with: fn(&Found) -> String) -> Rule {
    rule(pattern, With::By(with))
}

impl Rule {
    fn apply(&self, text: &str) -> String {
        match self.with {
            With::Text(with) => self.pattern.replace(text, with),
            With::By(with) => {
                let chars: Vec<char> = text.chars().collect();
                let (mut out, mut last) = (String::new(), 0);
                for f in self.pattern.find_all(text) {
                    out.extend(&chars[last..f.start]);
                    out.push_str(&with(&f));
                    last = f.end;
                }
                out.extend(&chars[last..]);
                out
            }
        }
    }
}

/// "their" as a coordinate's prefix is `o`, "my" nothing.
fn o(whose: &str) -> &'static str {
    if kotlin::trim(whose) == "their" { "o" } else { "" }
}

fn zone_letter(noun: &str) -> &'static str {
    if noun == "monster" { "m" } else { "s" }
}

/// `RULES`, in the order they are made.
static RULES: LazyLock<[Rule; 82]> = LazyLock::new(|| {
    [
        // Filler and politeness.
        to(r"\b(uh+|um+|umm+|uhm|erm|er|hmm+|ah)\b", ""),
        to(r"\bplease\b", ""),
        to(r"^((okay|ok|alright|all right|so|right|now|well|and)\s+)+(?=\S)", ""),
        to(
            r"^(i'll|i will|i'm going to|im going to|i am going to|i want to|i'd like to|i would like to|let's|lets|let me|we'll|i'm gonna|im gonna|i'm|i)\s+(?=\S)",
            "",
        ),
        to(r"^go ahead and\s+", ""),
        // One move, then another.
        // The opening roll (1.0.87): "roll the dice", "I'll go first", "we'll go second".
        to(r"^(let me |i'?ll |i will )?(roll|throw)( the)? dice$", "roll"),
        // The die and the coin put back (1.1.9): "put the dice away", "stow my coin", "put the die and coin back".
        by(
            r"^(put|stow|pack|tidy)( away| back| up)? (the |my )?(dice and (the )?coin|die and (the )?coin|coin and (the )?(dice|die)|dice|die|coin)( away| back| home| up)?$",
            |m| {
                match m.group(4) {
                    what if what.contains(" and ") => "stow",
                    "coin" => "stow coin",
                    _ => "stow die",
                }
                .to_string()
            },
        ),
        // Ordinals are digits by now ("first" → 1).
        to(r"^(i'?ll |i will |we'?ll |let me )?go (first|1st|1)$", "first"),
        to(r"^(i'?ll |i will |we'?ll |let me )?go (second|2nd|2)$", "second"),
        to(r"\s+(and then|then|after that|and after that)\s+", " ; "),
        // Whose.
        to(
            r"\b(the opponent's|my opponent's|opponent's|opponents|opponent|theirs|their|his|her|the other player's|other player's)\b",
            "their",
        ),
        to(r"\bminus (\d+)", "-$1"),
        to(r"\bplus (\d+)", "+$1"),
        // Life points.
        to(
            r"^(deal|inflict|do) (\d+)( points of| points)?( damage)?( to their( lp| life points)?| to them)?$",
            "lp o -$2",
        ),
        to(r"^(take|lose) (\d+)( damage| life points| lp)?$", "lp -$2"),
        to(r"^(gain) (\d+)( life points| lp)?$", "lp +$2"),
        to(r"^their (lp|life points) (-|\+)(\d+)$", "lp o $2$3"),
        to(r"^(my )?(lp|life points) (-|\+)(\d+)$", "lp $3$4"),
        to(r"^(halve|half) their (lp|life points)$", "lp o /2"),
        to(r"^(halve|half) (my )?(lp|life points)$", "lp /2"),
        to(r"^set their (lp|life points) to (\d+)$", "lp o =$2"),
        to(
            r"^(how many |what are |what's |whats |what is )?(my |our |the |their )?(life points|lifepoints|life point|lps|lp)( do i have| left| does their have| are)?$",
            "lp",
        ),
        // Phases and the turn.
        to(r"\b(go to |enter |move to |going to |into |to )?(the )?battle phase\b", "bp"),
        to(r"\bgo to battle\b", "bp"),
        to(r"^battle$", "bp"),
        to(r"\b(go to |enter |move to )?(the )?(main phase 2|main 2|2 main phase|second main phase)\b", "m2"),
        to(r"\b(go to |enter |move to )?(the )?(main phase 1|main 1|1 main phase)\b", "m1"),
        to(r"\b(go to |enter |move to )?(the )?end phase\b", "ep"),
        to(r"\b(go to |enter |move to )?(the )?standby phase\b", "sp"),
        to(r"\b(go to |enter |move to )?(the )?draw phase\b", "dp"),
        to(r"\b(end|finish) (my |the |our )?turn\b", "end"),
        to(r"\bpass (the |my )?turn\b", "end"),
        to(r"^(turn end|that's my turn|thats my turn|that's turn|done with my turn)$", "end"),
        to(r"\b(go to |move to )?(the )?next phase\b", "next"),
        to(r"^(whose turn is it|what turn is it|what phase is it|what phase are we in)$", "turn"),
        // "to"/"too", "for", "won" heard for a zone's number.
        to(r"\b($ZONE_NOUN|zone|hand)( zone)? (to|too)(?=$| with| attacks| ;)", "$1$2 2"),
        to(r"\b($ZONE_NOUN|zone|hand)( zone)? for(?=$| with| attacks| ;)", "$1$2 4"),
        to(r"\b($ZONE_NOUN|zone|hand)( zone)? won(?=$| with| attacks| ;)", "$1$2 1"),
        // The Extra Monster Zones and the Field Zone.
        to(r"\b(the )?left extra monster zone\b", "e1"),
        to(r"\b(the )?right extra monster zone\b", "e2"),
        to(r"\b(the )?extra monster zone ([12])\b", "e$2"),
        to(r"\b(the )?([12]) extra monster zone\b", "e$2"),
        to(r"\bemz ([12])\b", "e$1"),
        by(r"\b(my |their )?(the )?field( spell)? zone\b", |m| format!("{}fz", o(m.group(1)))),
        // Hand cards.
        by(r"\b(the )?(\d+) card (in|of|from) (my |their )?hand\b", |m| format!("{}h{}", o(m.group(4)), m.group(2))),
        by(r"\bcard (\d+) (in|of|from) (my |their )?hand\b", |m| format!("{}h{}", o(m.group(3)), m.group(1))),
        by(r"\b(my |their )?hand (card )?(number )?(\d+)\b", |m| format!("{}h{}", o(m.group(1)), m.group(4))),
        // Monster and Spell & Trap Zones: "my third monster", "monster zone three", "back row two".
        by(r"\b(my |their )?(the )?([1-5]) ($ZONE_NOUN)( card)?( zone| slot)?\b", |m| {
            format!("{}{}{}", o(m.group(1)), zone_letter(m.group(4)), m.group(3))
        }),
        by(r"\b(my |their )?(the )?($ZONE_NOUN)( card)?( zone| slot| number| row)? ([1-5])\b", |m| {
            format!("{}{}{}", o(m.group(1)), zone_letter(m.group(3)), m.group(6))
        }),
        by(r"\b(my |their )?(the )?(m|s|h) ([1-9])\b", |m| format!("{}{}{}", o(m.group(1)), m.group(3), m.group(4))),
        // Piles.
        by(r"\b(my |their )?(the )?(graveyard|grave yard|cemetery)\b", |m| format!("{}gy", o(m.group(1)))),
        by(r"\b(my|their) grave\b", |m| format!("{}gy", o(m.group(1)))),
        by(
            r"\b(my |their )?(the )?(banished zone|banished pile|banished cards|banishment|banished|removed from play)\b",
            |m| format!("{}ban", o(m.group(1))),
        ),
        by(r"\b(my |their )?(the )?extra deck\b", |m| format!("{}ex", o(m.group(1)))),
        by(r"\b(my|their) deck\b", |m| format!("{}dk", o(m.group(1)))),
        to(r"\b(o?(gy|ban|ex|dk)) (\d{1,2})\b", "$1$3"),
        // Coordinates with an owner word left over.
        to(r"\bmy (?=$COORD\b)", ""),
        to(r"\btheir (h\d+|m[1-5]|s[1-5]|fz|gy\d*|ban\d*|ex\d*|dk)\b", "o$1"),
        to(r"\b(to|from) my (hand|field)\b", "$1 $2"),
        // Verbs.
        to(r"\b(normal|flip|tribute) summon\b", "summon"),
        to(r"\bspecial summon\b", "ss"),
        to(r"\bin (face up )?attack position\b", ""),
        to(r"\bin (face up )?defen[cs]e( position)?\b", "def"),
        to(r"\bdefence\b", "defense"),
        to(r"^banish (.+) face down$", "bfd $1"),
        to(r"^set (.+) face down$", "set $1"),
        to(r"\bdirectly\b", "direct"),
        to(r"^with (\S+) attack (.+)$", "attack $2 with $1"),
        to(r"^attack (.+?) using (\S+)$", "attack $1 with $2"),
        to(r"^($COORD) attack (.+)$", "$1 attacks $2"),
        to(r"^respond with (.+)$", "chain $1"),
        to(r"\bin response\b", ""),
        to(r"^resolve (it|the chain|chain|that|the effect|effect)$", "resolve"),
        to(r"^draw (a|1|one) cards?$", "draw"),
        to(r"^draw (\d+) cards?$", "draw $1"),
        to(r"^draw for (my )?turn$", "draw"),
        to(r"^(change|switch) (the )?(battle )?position of (.+)$", "pos $4"),
        to(r"^(change|switch) (.+) to (attack|defense)( position)?$", "pos $2"),
        to(r"^(check|look at|inspect) (.+)$", "read $2"),
        // Questions.
        by(
            r"^(what's|whats|what is|what are|what s|tell me|show me|read me|read out|what do i have|what have i got|how many cards are|how many cards) (on |in |at )?(the )?(.+)$",
            |m| {
                let rest = kotlin::trim(m.group(4));
                if ONE_CARD.matches(rest) { format!("?{rest}") } else { rest.to_string() }
            },
        ),
        to(r"^(read )?(the )?chain$", "chain"),
        // "the" says nothing a name or a place needs.
        to(r"\bthe\b", ""),
    ]
});

fn place(words: &[&str], w: &str) -> Option<i32> {
    words.iter().position(|x| *x == w).and_then(|i| i32::try_from(i).ok())
}

static ORDINAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)(st|nd|rd|th)$", false));

/// Number words to digits: "one thousand eight hundred" is 1800, "twenty one" 21; ordinals ("third", "3rd") too.
fn numbers(words: &[String]) -> Vec<String> {
    let units = |w: &str| place(&UNITS, w);
    let tens = |w: &str| place(&TENS, w).map(|i| (i + 2) * 10);
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(w) = words.get(i) {
        let scale = words.get(i + 1).is_some_and(|w| matches!(w.as_str(), "hundred" | "thousand"));
        let ordinal = place(&ORDINALS, w).map(|n| (n + 1).to_string());
        if let Some(n) = ordinal.or_else(|| ORDINAL.find(w).map(|f| f.group(1).to_string())) {
            out.push(n);
            i += 1;
            continue;
        }
        let counts = units(w).is_some() || tens(w).is_some() || (scale && kotlin::to_int_or_null(w).is_some());
        if !counts {
            out.push(w.clone());
            i += 1;
            continue;
        }
        let (mut total, mut current, mut any) = (0_i32, 0_i32, false);
        let times = |n: i32, by: i32| if n == 0 { by } else { n.wrapping_mul(by) };
        while let Some(x) = words.get(i) {
            if let Some(u) = units(x) {
                if any && (current % 10 != 0 || (u >= 10 && current % 100 != 0)) {
                    break;
                }
                current = current.wrapping_add(u);
            } else if let Some(t) = tens(x) {
                if any && current % 100 != 0 {
                    break;
                }
                current = current.wrapping_add(t);
            } else if let Some(d) = kotlin::to_int_or_null(x).filter(|_| !any) {
                current = current.wrapping_add(d);
            } else if x == "hundred" && any {
                current = times(current, 100);
            } else if x == "thousand" && any {
                total = total.wrapping_add(times(current, 1000));
                current = 0;
            } else {
                break;
            }
            any = true;
            i += 1;
        }
        out.push(total.wrapping_add(current).to_string());
    }
    out
}

/// What a transcriber writes that the line does not read, each with what stands for it.
static MARKS: LazyLock<[(Regex, &str); 4]> = LazyLock::new(|| {
    [
        (r"\ba\.\s?i\.?(?=\s|,|$)", "ai"),
        (r"&", " and "),
        (r"(?<=[a-z])[-/](?=[a-z])", " "),
        (r"[^a-z0-9'+\-=/?# ]", " "),
    ]
    .map(|(pattern, with)| (Regex::new(pattern, false), with))
});
static QUOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<![a-z])'|'(?![a-z])", false));

fn unasked(text: &str) -> &str {
    kotlin::trim(text.strip_suffix('?').unwrap_or(text))
}

/// `normalize(heard)`: the words heard in the line's language: lower case, no punctuation, numbers as digits, places as
/// coordinates ("monster zone three" is `m3`, "their graveyard" `ogy`), phases as their words, filler gone. Card names
/// pass through for the line's forgiving lookup.
#[must_use]
pub fn normalize(heard: &str) -> String {
    let mut t = kotlin::lowercase(heard).replace(['\u{2019}', '\u{2018}'], "'");
    for (pattern, with) in MARKS.iter() {
        t = pattern.replace(&t, with);
    }
    t = QUOTES.replace(&t, " ");
    let mut heard = kotlin::trim(&t);
    // A question mark at the end is the transcriber's; one at the start is the line's "?m3".
    while heard.len() > 1 && heard.ends_with('?') {
        heard = unasked(heard);
    }
    t = numbers(&spaced(heard)).join(" ");
    for rule in RULES.iter() {
        t = spaced(&rule.apply(&t)).join(" ");
    }
    let steps: Vec<&str> = t.split(';').map(kotlin::trim).collect();
    let t = steps.join("; ");
    let t = kotlin::trim(kotlin::trim(&t).trim_matches(';'));
    if t.len() > 1 && !t.starts_with('?') { unasked(t).to_string() } else { t.to_string() }
}

/// `classify(normalized, s, seat, catalog, aiAtTable, secret)`: what the words ask for. `ai_at_table`: Ai sits there, so
/// what the line cannot read goes to it.
pub fn classify(normalized: &str, s: &Rc<DuelState>, eyes: Eyes<'_>, ai_at_table: bool) -> Result<Spoken, Thrown> {
    let t = kotlin::trim(normalized);
    if t.is_empty() {
        return Ok(Spoken::Unknown(String::new()));
    }
    let fixed = [
        (&CONFIRM[..], Spoken::Confirm),
        (&CANCEL, Spoken::Cancel),
        (&UNDO, Spoken::Undo),
        (&NO_RESPONSE, Spoken::Cue(AiCue::NoResponse)),
    ];
    if let Some((_, meant)) = fixed.into_iter().find(|(words, _)| words.contains(&t)) {
        return Ok(meant);
    }
    if let Some(m) = TO_AI.find(t) {
        let said = kotlin::trim(m.group(3));
        return Ok(if said.is_empty() { Spoken::Cue(AiCue::YourMove) } else { Spoken::ToAi(said.to_string()) });
    }
    let command = || Spoken::Command(t.to_string());
    Ok(match parse(t, s, eyes.seat, eyes.catalog, eyes.secret, false)? {
        Parsed::Ui(ui) => match (ui.kind, ui.cue) {
            (UiKind::Undo, _) => Spoken::Undo,
            (UiKind::Cue, Some(cue)) => Spoken::Cue(cue),
            _ => command(),
        },
        Parsed::Query(q) => Spoken::Query(q),
        Parsed::Problem(_)
            if COMMANDS.contains(&before(t, " ")) || t.starts_with('?') || AT_COORD.contains_match_in(t) =>
        {
            command()
        }
        Parsed::Problem(_) if ai_at_table => Spoken::ToAi(t.to_string()),
        Parsed::Problem(_) => Spoken::Unknown(t.to_string()),
        _ => command(),
    })
}

/// `hints(s, seat, catalog, most)`: the transcriber's hint for this table: the line's words, the names the seat can see,
/// then those of its own Deck and Extra Deck, sorted so the Deck's order is not in it, and the game's words.
pub fn hints(s: &DuelState, eyes: Eyes<'_>, most: usize) -> Result<String, Thrown> {
    let seat = eyes.seat;
    let own = s.seat(seat)?;
    let mut table: Vec<i32> = own.hand.to_vec();
    table.extend(s.on_field());
    table.extend(own.gy.iter().chain(own.banished.iter()));
    if let Ok(theirs) = s.seat(1 - seat) {
        table.extend(theirs.gy.iter().chain(theirs.banished.iter()));
    }
    let name = |uid: &i32| s.card(*uid).map(|c| name_of(eyes.catalog, c));
    let named = |uids: Vec<i32>| distinct(uids.iter().filter_map(name).filter(|n| !n.starts_with('#')));
    table.retain(|u| DuelSight::sees(s, *u, Some(seat)));
    let seen = named(table);
    let mut list: Vec<i32> = own.extra.iter().chain(own.deck.iter()).copied().collect();
    list.retain(|u| listed(s, *u, seat));
    let mut listed = named(list);
    listed.retain(|n| !seen.contains(n));
    listed.sort_by(|a, b| kotlin::compare(a, b));
    let words: Vec<String> = WORDS.iter().map(ToString::to_string).chain(seen).chain(listed).collect();
    Ok(hints::prompt(&words, most))
}
