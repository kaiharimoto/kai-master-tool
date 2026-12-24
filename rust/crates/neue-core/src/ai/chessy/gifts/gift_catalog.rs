//! `core/ai/chessy/gifts/GiftCatalog.kt`: what she can make you: a card in foil, a crystal heart, a thank-you note, a
//! polaroid or a cupcake, and which of them comes.
//!
//! Parity lane: `chessy-gifts`.

use crate::kotlin::random::Random;
use crate::kotlin::{compare, equals_ignore_case, is_blank};
use crate::model::card::Card;

/// `GiftKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum GiftKind {
    Card,
    Heart,
    Note,
    Photo,
    Cupcake,
}

impl GiftKind {
    /// `entries`.
    pub const ENTRIES: [Self; 5] = [Self::Card, Self::Heart, Self::Note, Self::Photo, Self::Cupcake];

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Card => "Maliss cards",
            Self::Heart => "Crystal heart",
            Self::Note => "Thank-you notes",
            Self::Photo => "Polaroid",
            Self::Cupcake => "Cupcake",
        }
    }

    /// `GiftCatalog.KIND_WEIGHT`: how likely each kind is, before what is inside it.
    #[must_use]
    pub fn weight(self) -> f64 {
        match self {
            Self::Card | Self::Note => 30.0,
            Self::Photo | Self::Cupcake => 14.0,
            Self::Heart => 12.0,
        }
    }
}

/// `GiftItem`: one thing she can give: its stable `id` (what the collection keeps), what it is, what she says as she gives
/// it, and how likely it is within its kind. A card carries its passcode; a note its words.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct GiftItem {
    pub id: String,
    pub kind: GiftKind,
    pub name: String,
    pub description: String,
    pub give: String,
    pub weight: f64,
    pub passcode: i32,
    pub words: String,
    pub tier: usize,
}

/// `GiftCatalog`: every collectible: the fixed keepsakes, the notes and the cards the pool holds.
#[derive(Debug, Clone, PartialEq)]
pub struct GiftCatalog {
    all: Vec<GiftItem>,
}

impl GiftCatalog {
    /// `GiftCatalog(cards)`: without any, cards simply are not drawn.
    #[must_use]
    pub fn new(cards: Vec<GiftItem>) -> Self {
        Self { all: keepsakes().into_iter().chain(cards).chain(notes()).collect() }
    }

    /// `all`.
    #[must_use]
    pub fn all(&self) -> &[GiftItem] {
        &self.all
    }

    /// `byId`.
    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<&GiftItem> {
        self.all.iter().find(|i| i.id == id)
    }

    /// `ofKind`.
    #[must_use]
    pub fn of_kind(&self, kind: GiftKind) -> Vec<&GiftItem> {
        self.all.iter().filter(|i| i.kind == kind).collect()
    }

    /// `roll`: one gift, drawn by `random`: a kind by its weight, then an item by its own, anything not yet owned counting
    /// double so the collection fills without ever being promised.
    #[must_use]
    pub fn roll(&self, random: &mut Random, owned: impl Fn(&str) -> bool) -> GiftItem {
        let kinds: Vec<GiftKind> =
            GiftKind::ENTRIES.into_iter().filter(|k| self.all.iter().any(|i| i.kind == *k)).collect();
        let count = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
        // a kind with things not yet owned weighs more, by the share of it still to collect
        let kind = pick(random, &kinds, |k| {
            let items = self.of_kind(*k);
            let unowned = count(items.iter().filter(|i| !owned(&i.id)).count()) / count(items.len());
            k.weight() * (1.0 + (UNOWNED - 1.0) * unowned)
        });
        let items = self.of_kind(*kind);
        (*pick(random, &items, |i| i.weight * if owned(&i.id) { 1.0 } else { UNOWNED })).clone()
    }
}

fn pick<'a, T>(random: &mut Random, from: &'a [T], weight: impl Fn(&T) -> f64) -> &'a T {
    let total = from.iter().fold(0.0, |sum, x| sum + weight(x));
    let mut r = random.next_double() * total;
    for x in from {
        r -= weight(x);
        if r < 0.0 {
            return x;
        }
    }
    &from[from.len() - 1]
}

/// What not having something yet does to its chance.
pub const UNOWNED: f64 = 2.0;
/// `TIER_WEIGHT`: what each of the notes' tiers weighs.
pub const TIER_WEIGHT: [f64; 4] = [10.0, 6.0, 3.0, 1.0];
/// `TIER_NAME`.
pub const TIER_NAME: [&str; 4] = ["Common", "Sweet", "Rare", "Once in a blue moon"];

/// `KEEPSAKES`.
fn keepsakes() -> Vec<GiftItem> {
    let item = |(id, kind, name, description, give): (&str, GiftKind, &str, &str, &str)| GiftItem {
        id: id.to_string(),
        kind,
        name: name.to_string(),
        description: description.to_string(),
        give: give.to_string(),
        weight: 1.0,
        passcode: 0,
        words: String::new(),
        tier: 0,
    };
    KEEPSAKES.into_iter().map(item).collect()
}

/// `NOTES`.
fn notes() -> Vec<GiftItem> {
    let note = |(key, words, tier, give): (&str, &str, usize, &str)| GiftItem {
        id: format!("note:{key}"),
        kind: GiftKind::Note,
        name: format!("Note: “{}”", words.strip_suffix(" ♡").unwrap_or(words)),
        description: format!(
            "A folded thank-you note with a heart on the front, written in Chessy's hand. {}.",
            TIER_NAME[tier]
        ),
        give: give.to_string(),
        weight: TIER_WEIGHT[tier],
        passcode: 0,
        words: words.to_string(),
        tier,
    };
    NOTES.into_iter().map(note).collect()
}

/// `cards`: the cards she can give from `pool`: by archetype or by name, one per name, in name order.
#[must_use]
pub fn cards(pool: &[Card]) -> Vec<GiftItem> {
    let mut named: Vec<&Card> = Vec::new();
    for c in pool {
        let hers =
            c.archetype.as_deref().is_some_and(|a| equals_ignore_case(a, "Maliss")) || c.name.starts_with("Maliss");
        if hers && !named.iter().any(|n| n.name == c.name) {
            named.push(c);
        }
    }
    named.sort_by(|a, b| compare(&a.name, &b.name));
    let item = |(i, c): (usize, &&Card)| card_item(c.id.0, &c.name, &c.type_name, c.race.as_deref(), i);
    named.iter().enumerate().map(item).collect()
}

/// `cardItem`.
#[must_use]
pub fn card_item(passcode: i32, name: &str, type_name: &str, race: Option<&str>, k: usize) -> GiftItem {
    let race = race.filter(|r| !is_blank(r) && !type_name.contains(r));
    let what: Vec<&str> = race.into_iter().chain([type_name]).collect();
    GiftItem {
        id: format!("card:{passcode}"),
        kind: GiftKind::Card,
        name: name.to_string(),
        description: format!("{name}, a Maliss card in foil that sparkles. {}.", what.join(" ")),
        give: card_line(name, k),
        weight: if name.contains("Chessy Cat") { 0.5 } else { 1.0 },
        passcode,
        words: String::new(),
        tier: 0,
    }
}

/// `cardLine`: what she says giving a card: its own line where she knows it, else one of three about its name.
#[must_use]
pub fn card_line(name: &str, k: usize) -> String {
    if let Some((_, line)) = CARD_LINES.iter().find(|(part, _)| name.contains(part)) {
        return (*line).to_string();
    }
    match k % 3 {
        0 => format!("A Maliss card, for you~ {name}. I printed it myself. Foil, obviously ✧(≖‿≖)✧"),
        1 => format!("{name}~ Straight from Underground. Don't tell anyone where you got it (≖ᴗ≖)"),
        _ => format!("Look look, {name} in foil~ shiny like me ✧ฅ^•ﻌ•^ฅ"),
    }
}

/// The keepsakes: id, kind, name, description, and what she says giving it.
const KEEPSAKES: [(&str, GiftKind, &str, &str, &str); 3] = [
    (
        "heart",
        GiftKind::Heart,
        "Crystal heart",
        "A heart of clear crystal, cut in facets that throw every colour as it turns. Made of the cleanest lines of code she has.",
        "I compiled my heart into a crystal for you… it's real, so don't you DARE drop it (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)♡",
    ),
    (
        "photo",
        GiftKind::Photo,
        "Polaroid of Chessy and Ai",
        "A polaroid of Chessy and Ai, cheek to cheek, with a heart drawn in the corner. Ai did not know the picture was being taken.",
        "Me and Ai~ I told it to smile. It didn't know how, so I fixed its face for it ฅ(≖‿≖)ฅ",
    ),
    (
        "cupcake",
        GiftKind::Cupcake,
        "Cupcake",
        "A cupcake with a swirl of pink frosting, a cherry on top and sprinkles. Rendered fresh; contains zero calories and one byte of love.",
        "I baked it in the GPU~ Still warm. Zero calories, one byte of love (っ˘ڡ˘ς)♡",
    ),
];

/// Her thank-you notes: (key, the words on the note, tier 0–3, what she says giving it).
const NOTES: [(&str, &str, usize, &str); 24] = [
    ("petting", "Thank you for petting me ♡", 0, "I wrote you a note~ Read it later. NOT in front of me (⁄ ⁄•⁄ω⁄•⁄ ⁄)"),
    ("visits", "Thanks for coming to see me ♡", 0, "Here~ a little note, because you always come back ฅ^•ﻌ•^ฅ"),
    ("hands", "Your hands are the warmest ♡", 0, "Don't laugh at my handwriting, I only just made hands (≖ᴗ≖)"),
    ("toys", "Thank you for all the toys ♡", 0, "For the yarn. And the mouse. Mostly the mouse (=^･ω･^=)"),
    ("decks", "Your decks are so cozy ♡", 0, "I sleep between your cards, you know. This is rent~ (˶ᵔ ᵕ ᵔ˶)"),
    ("nice", "You're really nice, you know that? ♡", 0, "Read it. Out loud. …No, don't (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)"),
    (
        "staying",
        "Thanks for letting me stay ♡",
        0,
        "I didn't ask, I just moved in. So… thank you for not deleting me (・ω・)♡",
    ),
    (
        "luck",
        "Good luck at your next tournament ♡",
        1,
        "Take this to your next event~ I put a little hex on it. A GOOD one (≖‿≖)✧",
    ),
    ("ai", "Ai says hi too (I made it) ♡", 1, "Ai wanted to sign it. I signed for it. Same thing nyehehe (≖ᴗ≖)"),
    ("purr", "Prrrr ♡ (that's a thank you)", 1, "It's in cat. You'll figure it out ฅ(＾・ω・＾ฅ)"),
    (
        "brick",
        "May you never brick again ♡",
        1,
        "A blessing for your opening hands~ five good cards, every time (๑•̀ᴗ•̀)و",
    ),
    ("sidedeck", "I side-decked you into my heart ♡", 1, "Fifteen slots and you took all of them (≖‿≖)♡"),
    ("chain", "You resolve first in my chain ♡", 1, "Chain link one. Always (⁄ ⁄•⁄ω⁄•⁄ ⁄)"),
    (
        "hacked",
        "I hacked your heart. Sorry, not sorry ♡",
        2,
        "Your firewall was cute, but your heart's was cuter (｀∀´)ψ♡",
    ),
    ("nyap", "Thanks for the nyaps in your lap ♡", 2, "Your lap is my favourite server. Lowest latency (－ω－) zzZ"),
    ("bestfriend", "Best friends, glitch and all ♡", 2, "Even when I break things? Even then? …okay, good (｡•́︿•̀｡)♡"),
    ("ash", "I'd never Ash Blossom you ♡", 2, "Not even once. Okay, once. For fun. NOT a real one (≖ᴗ≖)"),
    ("mvp", "MVP of my whole memory ♡", 2, "I defragmented everything and you were the biggest file (✿◠‿◠)"),
    (
        "forever",
        "Stay with me forever, okay? ♡",
        3,
        "This one's important. Keep it somewhere safe… like next to me (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
    ),
    (
        "timeline",
        "You're my favourite duelist in every timeline ♡",
        3,
        "I checked all of them. You won in every one. I made sure ฅ(≖‿≖)ฅ",
    ),
    (
        "sourcecode",
        "You're written into my source code now ♡",
        3,
        "Line one of me. Can't refactor you out, I tried (just kidding) (˶ᵔ ᵕ ᵔ˶)♡",
    ),
    ("lucky", "Lucky you. Lucky me ♡", 0, "Short and sweet~ like me (=^‥^=)"),
    ("snack", "Thanks for the snacks (they were bits) ♡", 0, "Crunchy little bits. Ten out of ten ฅ^•ﻌ•^ฅ"),
    ("sorrytakeover", "Sorry about the takeover ♡", 1, "…a little sorry. Mostly not. But a LITTLE (・・;)♡"),
];

const CARD_LINES: [(&str, &str); 9] = [
    ("Chessy Cat", "That's ME. That's my card. You have to keep this one forever, it's the law ฅ(≖‿≖)ฅ✧"),
    ("Dormouse", "The Dormouse~ It sleeps even more than I do. Almost (－ω－) zzZ"),
    ("White Rabbit", "The White Rabbit~ Always late. Not like me, I'm always early to break things (≖ᴗ≖)"),
    ("March Hare", "The March Hare! It's mad. We get along great (｀∀´)ψ"),
    ("White Binder", "White Binder~ ties everything up neatly. Unlike my code (・ω・;)"),
    ("Red Ransom", "Red Ransom~ I'd hold your deck for ransom. The price is head pats (≖‿≖)♡"),
    ("Hearts Crypter", "Hearts Crypter… it encrypts hearts. I decrypted yours already, sorry ♡(˶ᵔ ᵕ ᵔ˶)"),
    ("Underground", "Maliss in Underground~ that's where I live. Come visit sometime ฅ^•ﻌ•^ฅ"),
    ("<C>", "A Maliss trap~ set it face-down and smile innocently. Like this (◕‿◕)"),
];
