//! `core/world/CardText.kt`: what a card's text reaches for, read off Konami's phrasing. A phrase is read only when
//! every word of it is understood: precision over recall.
//!
//! Parity lanes: `world-text`, `world-decks`.

use std::sync::LazyLock;

use crate::kotlin;
use crate::kotlin::regex::{Found, Regex};
use crate::model::card::{Attribute, Card, CardCategory};

/// `CardText.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A monster.
    Monster,
    /// A Spell.
    Spell,
    /// A Trap.
    Trap,
    /// Either.
    SpellTrap,
    /// Any card.
    Card,
}

/// A least and a most, both included.
pub type Range = (i32, i32);

/// `CardText.Filter`: what a phrase asks of a card. Every set field must hold; within `names`, any one of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filter {
    /// Quoted: a card's own name, or an archetype.
    pub names: Vec<String>,
    /// The card's own text quotes one of these.
    pub mentions: Vec<String>,
    /// Never these.
    pub except: Vec<String>,
    /// Which kind of card.
    pub kind: Option<Kind>,
    /// Normal, Tuner, Quick-Play …
    pub subtypes: Vec<&'static str>,
    /// No Tuner.
    pub non_tuner: bool,
    /// Its Level.
    pub level: Option<Range>,
    /// Its Rank.
    pub rank: Option<Range>,
    /// Its Attribute.
    pub attributes: Vec<Attribute>,
    /// Its Type.
    pub races: Vec<&'static str>,
    /// Its ATK.
    pub atk: Option<Range>,
    /// Its DEF.
    pub def: Option<Range>,
}

fn within(n: Option<i32>, r: Range) -> bool {
    n.is_some_and(|n| r.0 <= n && n <= r.1)
}

/// `n.equals(other, ignoreCase = true)`, `other` perhaps none.
fn is(n: Option<&str>, other: &str) -> bool {
    n.is_some_and(|n| kotlin::equals_ignore_case(n, other))
}

impl Filter {
    /// `specific`: narrow enough to be a link, beyond "a monster" or "an Effect Monster".
    #[must_use]
    pub fn specific(&self) -> bool {
        !self.names.is_empty()
            || !self.mentions.is_empty()
            || self.level.is_some()
            || self.rank.is_some()
            || !self.attributes.is_empty()
            || !self.races.is_empty()
            || self.atk.is_some()
            || self.def.is_some()
            || self.non_tuner
            || self.subtypes.iter().any(|s| *s != "Effect")
    }

    /// `matches(c)`.
    #[must_use]
    pub fn matches(&self, c: &Card) -> bool {
        let has = |text: &str, word: &str| kotlin::contains_ignore_case(text, word);
        let monster = c.category() == CardCategory::Monster;
        let race = c.race.as_deref();
        let kind = match self.kind {
            Some(Kind::Monster) => monster,
            Some(Kind::Spell) => c.category() == CardCategory::Spell,
            Some(Kind::Trap) => c.category() == CardCategory::Trap,
            Some(Kind::SpellTrap) => matches!(c.category(), CardCategory::Spell | CardCategory::Trap),
            Some(Kind::Card) | None => true,
        };
        let subtype = |s: &&str| match *s {
            // A Normal Spell or Trap is its race; a Normal Monster its type.
            "Normal" | "Ritual" if !monster => is(race, s),
            "Quick-Play" | "Continuous" | "Field" | "Equip" | "Counter" => !monster && is(race, s),
            _ => monster && has(&c.type_name, s),
        };
        let xyz = has(&c.frame_type, "xyz");
        let link = has(&c.frame_type, "link");
        !self.except.iter().any(|e| kotlin::equals_ignore_case(e, &c.name))
            && (self.names.is_empty() || self.names.iter().any(|n| name_holds(c, n)))
            && (self.mentions.is_empty() || self.mentions.iter().any(|m| has(&c.description, &format!("\"{m}\""))))
            && kind
            && self.subtypes.iter().all(subtype)
            && !(self.non_tuner && (!monster || has(&c.type_name, "Tuner")))
            && self.level.is_none_or(|r| monster && !xyz && !link && within(c.level, r))
            && self.rank.is_none_or(|r| xyz && within(c.level, r))
            && (self.attributes.is_empty() || (monster && self.attributes.contains(&c.attribute)))
            && (self.races.is_empty() || (monster && self.races.iter().any(|r| is(race, r))))
            && self.atk.is_none_or(|r| within(c.atk, r))
            && self.def.is_none_or(|r| within(c.def, r))
    }

    /// `describe()`: in words, for a link's note.
    #[must_use]
    pub fn describe(&self) -> String {
        let range = |(least, most): Range| {
            if least == most {
                least.to_string()
            } else if least <= 0 {
                format!("{most} or lower")
            } else if most >= 99_999 {
                format!("{least} or higher")
            } else {
                format!("{least}\u{2013}{most}")
            }
        };
        let mut out: Vec<String> = Vec::new();
        out.extend(self.level.map(|r| format!("Level {}", range(r))));
        out.extend(self.rank.map(|r| format!("Rank {}", range(r))));
        if !self.attributes.is_empty() {
            out.push(self.attributes.iter().map(|a| a.name()).collect::<Vec<_>>().join("/"));
        }
        if !self.races.is_empty() {
            out.push(self.races.join("/"));
        }
        if self.non_tuner {
            out.push("non-Tuner".to_string());
        }
        out.extend(self.subtypes.iter().map(|s| (*s).to_string()));
        if !self.names.is_empty() {
            out.push(self.names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" or "));
        }
        let kind = match self.kind {
            Some(Kind::Monster) => "monster",
            Some(Kind::Spell) => "spell",
            Some(Kind::Trap) => "trap",
            Some(Kind::SpellTrap) => "Spell/Trap",
            Some(Kind::Card) | None => "card",
        };
        out.push(kind.to_string());
        out.extend(self.mentions.iter().map(|m| format!("that mentions \"{m}\"")));
        out.extend(self.atk.map(|r| format!("with ATK {}", range(r))));
        out.extend(self.def.map(|r| format!("with DEF {}", range(r))));
        out.join(" ")
    }
}

/// `CardText.Link`: one action clause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Searches, recovers, summons, sends, sets or banishes.
    pub verb: &'static str,
    /// Which cards.
    pub filter: Filter,
    /// From the Deck.
    pub from_deck: bool,
}

/// `CardText.RACES`.
pub const RACES: &[&str] = &[
    "Aqua",
    "Beast-Warrior",
    "Beast",
    "Creator God",
    "Cyberse",
    "Dinosaur",
    "Divine-Beast",
    "Dragon",
    "Fairy",
    "Fiend",
    "Fish",
    "Illusion",
    "Insect",
    "Machine",
    "Plant",
    "Psychic",
    "Pyro",
    "Reptile",
    "Rock",
    "Sea Serpent",
    "Spellcaster",
    "Thunder",
    "Warrior",
    "Winged Beast",
    "Wyrm",
    "Zombie",
];

const SUBTYPES: [&str; 15] = [
    "Normal",
    "Tuner",
    "Effect",
    "Ritual",
    "Pendulum",
    "Gemini",
    "Spirit",
    "Union",
    "Flip",
    "Toon",
    "Quick-Play",
    "Continuous",
    "Field",
    "Equip",
    "Counter",
];

const ATTRIBUTES: [(&str, Attribute); 7] = [
    ("DARK", Attribute::Dark),
    ("LIGHT", Attribute::Light),
    ("EARTH", Attribute::Earth),
    ("WATER", Attribute::Water),
    ("FIRE", Attribute::Fire),
    ("WIND", Attribute::Wind),
    ("DIVINE", Attribute::Divine),
];

/// Words a phrase may hold besides what it is read for; any other word and the phrase is not read at all.
const GLUE: &[&str] = &[
    "or",
    "and",
    "a",
    "an",
    "with",
    "lower",
    "higher",
    "less",
    "more",
    "monster",
    "monsters",
    "card",
    "cards",
    "spell",
    "spells",
    "trap",
    "traps",
    "type",
    "attribute",
    "level",
    "rank",
    "atk",
    "def",
    "",
];

/// A pattern read once, `(?i)` where Kotlin gives `IGNORE_CASE`.
macro_rules! pattern {
    ($name:ident, $text:expr, $ignore_case:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text, $ignore_case));
    };
}

pattern!(
    ACTION,
    r"\b(add|special summon|send|set|banish)\s+(?:up to\s+)?(\d+|one|two|three|a|an)\s+(.+?)\s+(?:directly\s+)?from\s+(?:your\s+)?(hand|deck|main deck|extra deck|gy|graveyard|banishment)\b((?:\s*(?:,|or|and)\s*(?:your\s+)?(?:hand|deck|gy|graveyard))*)",
    true
);
pattern!(EXCEPT, r#"except\s+"([^"]+)""#, true);
pattern!(EXCEPTED, r#",?\s*except\s+"([^"]+)""#, true);
pattern!(MENTIONS, r#"\b(?:that|which)\s+(?:mentions|lists)\s+"([^"]+)""#, true);
pattern!(QUOTED, r#""([^"]+)""#, false);
pattern!(LEVEL, r"\b(Level|Rank)\s+(\d+)(?:\s+or\s+(lower|higher|less|more))?", true);
pattern!(STAT, r"\bwith\s+(\d+)(?:\s+or\s+(less|more|lower|higher))?\s+(ATK|DEF)\b", true);
pattern!(ATTRIBUTE, r"\b(DARK|LIGHT|EARTH|WATER|FIRE|WIND|DIVINE)\b", false);
pattern!(NON_TUNER, r"\bnon-Tuners?\b", true);
pattern!(SPELL_TRAP, r"\bSpells?/Traps?\b|\bSpell\s+or\s+Trap\b", true);
pattern!(MONSTERS, r"\bmonsters?\b", true);
pattern!(SPELLS, r"\bSpells?\b(?:\s+Cards?)?", false);
pattern!(TRAPS, r"\bTraps?\b(?:\s+Cards?)?", false);
pattern!(CARDS, r"\bcards?\b", true);
pattern!(GAPS, r"[\s,]+", false);
pattern!(INCLUDING, r",?\s*including\s+(.+)$", true);
pattern!(COUNTED, r"^(\d+)\+?\s*", false);
pattern!(DRAWS, r"\bdraw\s+(\d+|a|one|two)\s+cards?\b", false);
pattern!(REMOVAL, r"\b(destroy|banish|return)\b[^.]*\b(your opponent controls|on the field|opponent's field)", false);

/// The Types, the longest first, and the subtypes, each with its pattern.
type Words = Vec<(&'static str, Regex)>;
static RACE_WORDS: LazyLock<Words> = LazyLock::new(|| {
    let mut all = RACES.to_vec();
    all.sort_by_key(|r| std::cmp::Reverse(r.len()));
    all.into_iter().map(|r| (r, Regex::new(&format!(r"\b\Q{r}\E(?:-Type)?\b"), false))).collect()
});
static SUBTYPE_WORDS: LazyLock<Words> =
    LazyLock::new(|| SUBTYPES.iter().map(|s| (*s, Regex::new(&format!(r"\b\Q{s}\Es?\b"), false))).collect());

/// `links(c)`: what its text reaches for, clause by clause; never itself.
#[must_use]
pub fn links(c: &Card) -> Vec<Link> {
    segments(&c.description)
        .iter()
        .flat_map(|s| ACTION.find_all(s).into_iter().filter_map(|m| link(c, s, &m)))
        .collect()
}

fn link(c: &Card, segment: &str, m: &Found) -> Option<Link> {
    let text: Vec<char> = segment.chars().collect();
    let before = kotlin::lowercase(&text[..m.start].iter().collect::<String>());
    if before.contains("cannot") || before.contains("can't") {
        return None;
    }
    let sources = kotlin::lowercase(&format!("{} {}", m.group(4), m.group(5)));
    let deck = sources.contains("deck") && !sources.contains("extra deck");
    let from = |words: &[&str]| words.iter().any(|w| sources.contains(w));
    let verb = match kotlin::lowercase(m.group(1)).as_str() {
        "add" if deck => "searches",
        "add" if from(&["gy", "graveyard", "banish"]) => "recovers",
        "special summon" => "summons",
        "send" if deck => "sends",
        "set" if deck => "sets",
        "banish" if deck => "banishes",
        _ => return None,
    };
    let tail: String = text[m.end..].iter().collect();
    let mut filter = filter(m.group(3))?;
    let head = tail.split_once(';').map_or(tail.as_str(), |(head, _)| head);
    filter.except.extend(EXCEPT.find(head).map(|e| e.group(1).to_string()));
    filter.except.push(c.name.clone());
    filter.specific().then_some(Link { verb, filter, from_deck: deck })
}

/// `materials(c)`: an Extra Deck monster's materials, one filter a part, only those specific enough to be a link.
#[must_use]
pub fn materials(c: &Card) -> Vec<Filter> {
    if !c.is_extra_deck() {
        return Vec::new();
    }
    let first = kotlin::lines(&c.description).first().map(|l| kotlin::trim(l).to_string()).unwrap_or_default();
    let units: Vec<u16> = first.encode_utf16().collect();
    let Some(lead) = units.first() else { return Vec::new() };
    let plus = first.contains('+');
    let refused = first.contains(':') || units.len() > 200 || (first.ends_with('.') && !plus);
    if refused || !(plus || kotlin::is_digit(*lead) || first.starts_with('"')) {
        return Vec::new();
    }
    let mut parts: Vec<String> = Vec::new();
    for p in split_outside_quotes(&first, " + ") {
        match INCLUDING.find(&p) {
            Some(inc) => {
                parts.push(p.chars().take(inc.start).collect());
                parts.push(inc.group(1).to_string());
            }
            None => parts.push(p),
        }
    }
    let read = |p: &String| {
        let q = COUNTED.replace(kotlin::trim(p), "");
        // A material named alone in quotes: that card, or archetype, with no kind word after it.
        let alone = q.starts_with('"') && q.ends_with('"') && q.matches('"').count() == 2;
        let f = if alone {
            Some(Filter { names: vec![q.trim_matches('"').to_string()], ..Filter::default() })
        } else {
            filter(&q)
        };
        f.filter(Filter::specific)
    };
    parts.iter().filter_map(read).collect()
}

/// `how` as Kotlin's `bound` reads it.
fn bound(n: i32, how: &str) -> Range {
    match kotlin::lowercase(how).as_str() {
        "lower" | "less" => (0, n),
        "higher" | "more" => (n, 99_999),
        _ => (n, n),
    }
}

/// Every match of `r` in `p`, each taken out of it.
fn taken(p: &mut String, r: &Regex) -> Vec<Found> {
    let found = r.find_all(p);
    if !found.is_empty() {
        *p = r.replace(p, " ");
    }
    found
}

/// `filter(phrase)`: a noun phrase, or none when any part of it is not understood. A number past an `Int`, where Kotlin
/// throws, is not understood here.
#[must_use]
pub fn filter(phrase: &str) -> Option<Filter> {
    let bare = kotlin::trim(phrase);
    let mut p = format!(" {} ", bare.strip_suffix(',').unwrap_or(bare));
    let first = |found: Vec<Found>| -> Vec<String> { found.iter().map(|m| m.group(1).to_string()).collect() };
    let mut out = Filter { except: first(taken(&mut p, &EXCEPTED)), ..Filter::default() };
    out.mentions = first(taken(&mut p, &MENTIONS));
    out.names = first(taken(&mut p, &QUOTED));
    for m in taken(&mut p, &LEVEL) {
        let r = bound(kotlin::to_int_or_null(m.group(2))?, m.group(3));
        if kotlin::equals_ignore_case(m.group(1), "rank") {
            out.rank = Some(r);
        } else {
            out.level = Some(r);
        }
    }
    for m in taken(&mut p, &STAT) {
        let r = bound(kotlin::to_int_or_null(m.group(1))?, m.group(2));
        if kotlin::equals_ignore_case(m.group(3), "atk") {
            out.atk = Some(r);
        } else {
            out.def = Some(r);
        }
    }
    // Attributes are written in capitals: "FIRE", never "fire" in a name's sense.
    for m in taken(&mut p, &ATTRIBUTE) {
        let of = ATTRIBUTES.iter().find(|(n, _)| *n == m.group(1)).map(|(_, a)| *a);
        out.attributes.extend(of.filter(|a| !out.attributes.contains(a)));
    }
    out.non_tuner = !taken(&mut p, &NON_TUNER).is_empty();
    for (r, word) in RACE_WORDS.iter() {
        if !taken(&mut p, word).is_empty() {
            out.races.push(r);
        }
    }
    let mut kind = if taken(&mut p, &SPELL_TRAP).is_empty() { None } else { Some(Kind::SpellTrap) };
    for (s, word) in SUBTYPE_WORDS.iter() {
        if !taken(&mut p, word).is_empty() {
            out.subtypes.push(s);
        }
    }
    if !taken(&mut p, &MONSTERS).is_empty() {
        kind = kind.or(Some(Kind::Monster));
    }
    for _ in taken(&mut p, &SPELLS) {
        kind = Some(if kind == Some(Kind::Trap) { Kind::SpellTrap } else { Kind::Spell });
    }
    for _ in taken(&mut p, &TRAPS) {
        kind = Some(if kind == Some(Kind::Spell) { Kind::SpellTrap } else { Kind::Trap });
    }
    if !taken(&mut p, &CARDS).is_empty() {
        kind = kind.or(Some(Kind::Card));
    }
    // A "Tuner" on its own is a monster; a Normal or an Effect with no kind word too.
    let monstrous = out.subtypes.iter().any(|s| ["Tuner", "Normal", "Effect", "Ritual", "Pendulum"].contains(s));
    let measured = out.level.is_some() || out.rank.is_some();
    if kind.is_none() && (monstrous || measured || !out.attributes.is_empty() || !out.races.is_empty() || out.non_tuner)
    {
        kind = Some(Kind::Monster);
    }
    out.kind = kind;
    let left = kotlin::lowercase(&p);
    let understood = GAPS.split(&left).iter().all(|w| GLUE.contains(&w.as_str()));
    let nothing = kind.is_none() && out.names.is_empty() && out.mentions.is_empty();
    (understood && !nothing).then_some(out)
}

fn name_holds(c: &Card, n: &str) -> bool {
    kotlin::equals_ignore_case(&c.name, n) || is(c.archetype.as_deref(), n) || kotlin::contains_ignore_case(&c.name, n)
}

/// `segments(text)`: cut into clauses at `.`, `;`, `:`, `●` and line breaks, never inside quotes.
#[must_use]
pub fn segments(text: &str) -> Vec<String> {
    let mut quoted = false;
    let cut = |c: char| {
        quoted ^= c == '"';
        !quoted && matches!(c, '.' | ';' | ':' | '\n' | '\u{25cf}')
    };
    text.split(cut).map(|s| kotlin::trim(s).to_string()).filter(|s| !s.is_empty()).collect()
}

/// `text` split at `sep` where no quote is open.
fn split_outside_quotes(text: &str, sep: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        quoted ^= c == '"';
        if !quoted && rest.starts_with(sep) {
            out.push(String::new());
            rest = &rest[sep.len()..];
            continue;
        }
        out.last_mut().expect("a part").push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// `roles(c)`: the roles a player counts by, read off its text: approximate, and said to be.
#[must_use]
pub fn roles(c: &Card) -> Vec<&'static str> {
    let low = kotlin::lowercase(&c.description);
    let has = |word: &str| low.contains(word);
    let ls = links(c);
    let hand_trap = c.category() == CardCategory::Monster
        && (has("discard this card")
            || has("send this card from your hand to the gy")
            || (has("(quick effect)") && has("this card in your hand"))
            || (has("special summon this card from your hand") && has("opponent") && has("main phase")));
    let all = [
        ("searches", ls.iter().any(|l| l.verb == "searches")),
        ("summons from Deck", ls.iter().any(|l| l.verb == "summons" && l.from_deck)),
        ("draws", DRAWS.contains_match_in(&low)),
        ("negates", has("negate")),
        ("hand trap", hand_trap),
        ("removal", REMOVAL.contains_match_in(&low)),
    ];
    all.into_iter().filter(|(_, held)| *held).map(|(role, _)| role).collect()
}
