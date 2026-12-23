//! `core/duel/effects/FxAsks.kt`: the cards a person asked an effect for, what writing them costs, and the offer Ai makes.
//! An effect is written only for a card the person asked for: [`FxAsked::go`] takes nobody else's word, and
//! [`FxAsked::gate`] turns away Ai's write to a card nobody asked for.
//!
//! Parity lane: `fx-library`.

use crate::ai::chat::Usage;
use crate::ai::providers::prices::{self, Price};
use crate::kotlin;
use crate::kotlinx;
use crate::kotlinx_class;

use super::fx_library::{FxStatus, JSON, PERSON};

/// `WorldEvent.AI`: who Ai is to the library's gate.
const AI: &str = "ai";

/// `FxFrom.VIEWER`.
pub const VIEWER: &str = "viewer";
/// `FxFrom.INSPECTOR`.
pub const INSPECTOR: &str = "inspector";
/// `FxFrom.DUEL`.
pub const DUEL: &str = "duel";
/// `FxFrom.PANE`.
pub const PANE: &str = "pane";
/// `FxFrom.COMBO`.
pub const COMBO: &str = "combo";
/// `FxFrom.CHAT`.
pub const CHAT: &str = "chat";
/// `FxFrom.STRESS`.
pub const STRESS: &str = "stress";

/// `FxFrom.words(from)`.
#[must_use]
pub fn from_words(from: &str) -> &str {
    match from {
        VIEWER => "the card viewer",
        INSPECTOR => "the inspector",
        DUEL => "the Duel page",
        PANE => "the Effects app",
        COMBO => "a combo",
        CHAT => "a request in the chat",
        STRESS => "the stress suite",
        _ => from,
    }
}

/// `FxAsks.ASKED`.
pub const ASKED: &str = "asked";
/// `FxAsks.STARTED`.
pub const STARTED: &str = "started";
/// `FxAsks.WRITTEN`.
pub const WRITTEN: &str = "written";
/// `FxAsks.NOT_STARTED`.
pub const NOT_STARTED: &str = "not-started";
/// `FxAsks.MOST_REQUESTS`.
pub const MOST_REQUESTS: usize = 200;
/// `FxAsks.REFUSED`.
pub const REFUSED: &str = "not asked for; offer it with fx_request";
/// `FxAsks.PROFILE`.
pub const PROFILE: &str = "profile:";
/// `FxAsks.WRITING_STARTS`.
pub const WRITING_STARTS: &str = "The writing starts when the person opens Effects and writes them: it is spent \
                                  there, not from the swarm's budget.";

kotlinx_class! {
    /// `FxAsk`: a card asked for.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxAsk {
        /// The card.
        "card" => pub card: i32,
        /// When.
        "at" => pub at: i64 = 0,
        /// Where the click was.
        "from" => pub from: String = String::new(),
        /// The request it came in.
        "request" => pub request: String = String::new(),
        /// What for.
        "what" => pub what: String = String::new(),
        /// The deck.
        "deck" => pub deck: Option<String> = None,
        /// How far along.
        "state" => pub state: String = ASKED.to_string(),
        /// What writing it took.
        "tokens" => pub tokens: i64 = 0,
        /// In dollars, where it can be told.
        "usd" => pub usd: Option<f64> = None,
        /// The model that wrote it.
        "model" => pub model: Option<String> = None,
        /// The crew that asked under the person's profile.
        "asker" => pub asker: String = String::new(),
    }
}

kotlinx_class! {
    /// `FxRequest`: one click, and the cards it asked for.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxRequest {
        /// Its id.
        "id" => pub id: String,
        /// When.
        "at" => pub at: i64 = 0,
        /// Where.
        "from" => pub from: String = String::new(),
        /// What for.
        "what" => pub what: String = String::new(),
        /// The deck.
        "deck" => pub deck: Option<String> = None,
        /// The cards.
        "cards" => pub cards: Vec<i32> = Vec::new(),
        /// What it was said to take.
        "estimateTokens" => pub estimate_tokens: i64 = 0,
        /// In dollars.
        "estimateUsd" => pub estimate_usd: Option<f64> = None,
    }
}

kotlinx_class! {
    /// `FxAsked`: `asked.json`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxAsked {
        /// The format's.
        "version" => pub version: i32 = FxAsked::VERSION,
        /// Each card asked for, once.
        "asks" => pub asks: Vec<FxAsk> = Vec::new(),
        /// The latest requests.
        "requests" => pub requests: Vec<FxRequest> = Vec::new(),
    }
}

impl Default for FxAsked {
    fn default() -> Self {
        Self { version: Self::VERSION, asks: Vec::new(), requests: Vec::new() }
    }
}

/// `profileAsker(crew)`.
#[must_use]
pub fn profile_asker(crew: &str) -> String {
    format!("{PROFILE}{crew}")
}

/// `byProfile(ask)`.
#[must_use]
pub fn by_profile(ask: Option<&FxAsk>) -> bool {
    ask.is_some_and(|a| a.asker.starts_with(PROFILE))
}

/// `stateWords(state)`.
#[must_use]
pub fn state_words(state: &str) -> &str {
    match state {
        ASKED => "asked",
        STARTED => "being written",
        WRITTEN => "written",
        NOT_STARTED => "asked, not started",
        _ => state,
    }
}

fn distinct(cards: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    for c in cards {
        if !out.contains(c) {
            out.push(*c);
        }
    }
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn count(n: usize) -> i64 {
    i64::try_from(n).expect("a count")
}

impl FxAsked {
    /// `FxAsks.VERSION`.
    pub const VERSION: i32 = 1;

    /// `of(card)`.
    #[must_use]
    pub fn of(&self, card: i32) -> Option<&FxAsk> {
        self.asks.iter().find(|a| a.card == card)
    }

    /// `FxAsks.encode(doc)`.
    ///
    /// # Panics
    ///
    /// A cost that is not finite, which kotlinx refuses too.
    #[must_use]
    pub fn encode(&self) -> String {
        kotlinx::encode(self, &JSON).expect("the asks write")
    }

    /// `FxAsks.decode(text)`: nothing asked for a text that does not read.
    #[must_use]
    pub fn decode(text: Option<&str>) -> Self {
        text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
    }

    /// `FxAsks.gate(doc, card, by)`: why Ai may not write `card` (a helper for none), or none when it may.
    #[must_use]
    pub fn gate(&self, card: Option<i32>, by: &str) -> Option<String> {
        if by != AI {
            return None;
        }
        let Some(card) = card else {
            return self
                .asks
                .is_empty()
                .then(|| format!("No card has been asked for yet: a helper serves asked cards. {REFUSED}."));
        };
        if self.of(card).is_some() {
            return None;
        }
        Some(format!(
            "{card} is {REFUSED}. The person asks with a click (Write its effect, Write these, or Write on your request \
             card); wait for it."
        ))
    }

    /// `FxAsks.go(doc, request, by)`: the person's click. None for anyone else's, and for no card.
    #[must_use]
    pub fn go(&self, request: &FxRequest, by: &str) -> Option<Self> {
        let cards = distinct(&request.cards);
        if by != PERSON || cards.is_empty() {
            return None;
        }
        let mut asks = self.asks.clone();
        for card in &cards {
            let fresh = FxAsk {
                card: *card,
                at: request.at,
                from: request.from.clone(),
                request: request.id.clone(),
                what: request.what.clone(),
                deck: request.deck.clone(),
                state: ASKED.to_string(),
                tokens: 0,
                usd: None,
                model: None,
                asker: String::new(),
            };
            let Some(old) = asks.iter_mut().find(|a| a.card == *card) else {
                asks.push(fresh);
                continue;
            };
            let state = if old.state == WRITTEN { WRITTEN } else { ASKED }.to_string();
            *old = FxAsk { state, tokens: old.tokens, usd: old.usd, model: old.model.take(), ..fresh };
        }
        let mut requests: Vec<FxRequest> = self.requests.iter().filter(|r| r.id != request.id).cloned().collect();
        requests.push(FxRequest { cards, ..request.clone() });
        let late = requests.len().saturating_sub(MOST_REQUESTS);
        requests.drain(..late);
        Some(Self { version: self.version.max(Self::VERSION), asks, requests })
    }

    /// `FxAsks.spentBy(doc, crew)`.
    #[must_use]
    pub fn spent_by(&self, crew: &str) -> usize {
        let asker = profile_asker(crew);
        self.asks.iter().filter(|a| a.asker == asker).count()
    }

    /// `FxAsks.goProfile(doc, request, crew, budget)`: a crew's ask, inside the budget the person gave it, and what is said
    /// of it.
    #[must_use]
    pub fn go_profile(&self, request: &FxRequest, crew: &str, budget: i32) -> (Option<Self>, String) {
        let mut cards = distinct(&request.cards);
        cards.retain(|c| !self.of(*c).is_some_and(|a| a.state == WRITTEN || !by_profile(Some(a))));
        if cards.is_empty() {
            return (None, "Every card here is already asked for or written.".to_string());
        }
        let left = i64::from(budget) - count(self.spent_by(crew));
        if count(cards.len()) > left {
            let words = format!(
                "The swarm's profile allows {} more card{}' effects; this asks for {}. Ask the person.",
                left.max(0),
                if left == 1 { "" } else { "s" },
                cards.len()
            );
            return (None, words);
        }
        let asked = FxRequest { cards: cards.clone(), ..request.clone() };
        let Some(mut made) = self.go(&asked, PERSON) else { return (None, "It names no card.".to_string()) };
        for a in made.asks.iter_mut().filter(|a| cards.contains(&a.card)) {
            a.asker = profile_asker(crew);
        }
        let words = format!(
            "Asked by the swarm's profile: {} card{}, {} left of its {budget}. {WRITING_STARTS}",
            cards.len(),
            plural(cards.len()),
            left - count(cards.len())
        );
        (Some(made), words)
    }

    /// `FxAsks.started(doc, card)`.
    #[must_use]
    pub fn started(&self, card: i32) -> Self {
        self.edit(card, |a| {
            if a.state != WRITTEN {
                a.state = STARTED.to_string();
            }
        })
    }

    /// `FxAsks.spent(doc, card, usage, price, model)`: a card written: what it took, added to what it took before. A sum
    /// with a part nobody could price is not told.
    #[must_use]
    pub fn spent(&self, card: i32, usage: &Usage, price: Option<&Price>, model: Option<&str>) -> Self {
        self.edit(card, |a| {
            let read = usage.cache_read.wrapping_add(usage.cache_write);
            let tokens = usage.input.wrapping_add(usage.output).wrapping_add(read);
            let untold = a.tokens > 0 && a.usd.is_none();
            a.usd = actual(usage, price).filter(|_| !untold).map(|usd| a.usd.unwrap_or(0.0) + usd);
            a.state = WRITTEN.to_string();
            a.tokens = a.tokens.wrapping_add(tokens);
            if let Some(m) = model {
                a.model = Some(m.to_string());
            }
        })
    }

    /// `FxAsks.stopped(doc, request)`: what a stopped session never began.
    #[must_use]
    pub fn stopped(&self, request: &str) -> Self {
        let mut out = self.clone();
        for a in out.asks.iter_mut().filter(|a| a.request == request && a.state == ASKED) {
            a.state = NOT_STARTED.to_string();
        }
        out
    }

    fn edit(&self, card: i32, change: impl Fn(&mut FxAsk)) -> Self {
        let mut out = self.clone();
        out.asks.iter_mut().filter(|a| a.card == card).for_each(change);
        out
    }
}

/// `FxCost.ASSUMED`: a card's tokens before any was written on the connection.
pub const ASSUMED: i64 = 30_000;

/// `FxCost.PerCard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerCard {
    /// The tokens.
    pub tokens: i64,
    /// Measured, or assumed.
    pub measured: bool,
    /// Over how many cards.
    pub from: usize,
}

/// `FxCost.perCard(doc, model)`: what a card written by `model` took on average.
#[must_use]
pub fn per_card(doc: &FxAsked, model: Option<&str>) -> PerCard {
    let mine = |a: &&FxAsk| model.is_some() && a.model.as_deref() == model && a.tokens > 0 && a.state == WRITTEN;
    let done: Vec<i64> = doc.asks.iter().filter(mine).map(|a| a.tokens).collect();
    if done.is_empty() {
        return PerCard { tokens: ASSUMED, measured: false, from: 0 };
    }
    let sum = done.iter().fold(0_i64, |sum, t| sum.wrapping_add(*t));
    PerCard { tokens: (sum / count(done.len())).max(1), measured: true, from: done.len() }
}

/// `FxCost.Estimate`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// The cards.
    pub cards: usize,
    /// What each takes.
    pub per: PerCard,
    /// In dollars, where it can be told.
    pub usd: Option<f64>,
}

impl Estimate {
    /// `tokens`.
    #[must_use]
    pub fn tokens(&self) -> i64 {
        count(self.cards).wrapping_mul(self.per.tokens)
    }
}

/// `FxCost.estimate(cards, per, price)`.
#[must_use]
pub fn estimate(cards: usize, per: PerCard, price: Option<&Price>) -> Estimate {
    let tokens = count(cards).wrapping_mul(per.tokens);
    let usd = if cards == 0 { Some(0.0) } else { price.map(|p| prices::estimate(p, tokens)) };
    Estimate { cards, per, usd }
}

/// `FxCost.words(e)`.
#[must_use]
pub fn cost_words(e: &Estimate) -> String {
    if e.cards == 0 {
        return "Nothing to write: every card asked for is already done.".to_string();
    }
    let measured = if e.per.measured {
        format!("(measured on this connection over {} card{})", e.per.from, plural(e.per.from))
    } else {
        "(assumed: none written on this connection yet)".to_string()
    };
    let each = if e.cards == 1 { "" } else { "each " };
    let n =
        format!("{} card{} to write, about {} tokens {each}{measured}", e.cards, plural(e.cards), tokens(e.per.tokens));
    match e.usd {
        None => format!("{n}, {} tokens in all — {}", tokens(e.tokens()), prices::UNKNOWN),
        Some(usd) => format!("{n}, {}", prices::words(Some(usd))),
    }
}

/// `FxCost.actual(usage, price)`: the provider's own word first.
#[must_use]
pub fn actual(usage: &Usage, price: Option<&Price>) -> Option<f64> {
    usage.cost_usd.or_else(|| price.map(|p| prices::cost(p, usage)))
}

/// `FxCost.spentWords(ask)`.
#[must_use]
pub fn spent_words(ask: &FxAsk) -> Option<String> {
    if ask.tokens <= 0 {
        return None;
    }
    let money = ask.usd.map_or_else(|| prices::UNKNOWN.to_string(), |usd| format!("≈ {}", prices::dollars(usd)));
    Some(format!("written for {} tokens, {money}", tokens(ask.tokens)))
}

/// `FxCost.askedWords(ask)`.
#[must_use]
pub fn asked_words(ask: &FxAsk) -> String {
    let then = spent_words(ask).unwrap_or_else(|| state_words(&ask.state).to_string());
    format!("Asked from {} · {then}", from_words(&ask.from))
}

/// `FxCost.tokens(n)`: a comma every three characters from the end, a minus sign one of them as Kotlin has it.
#[must_use]
pub fn tokens(n: i64) -> String {
    let text = n.to_string();
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i > 0 && (text.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `FxMeter`: what a session spent since it was last read.
#[derive(Debug, Clone, PartialEq)]
pub struct FxMeter {
    mark: Usage,
}

impl FxMeter {
    /// `FxMeter(mark)`.
    #[must_use]
    pub fn new(mark: Usage) -> Self {
        Self { mark }
    }

    /// `since(now)`.
    pub fn since(&mut self, now: &Usage) -> Usage {
        let less = |now: i64, before: i64| now.wrapping_sub(before).max(0);
        let m = &self.mark;
        let spent = now.cost_usd.map(|usd| usd - m.cost_usd.unwrap_or(0.0));
        let d = Usage {
            input: less(now.input, m.input),
            output: less(now.output, m.output),
            cache_read: less(now.cache_read, m.cache_read),
            cache_write: less(now.cache_write, m.cache_write),
            cost_usd: spent.map(|usd| if usd < 0.0 { 0.0 } else { usd }),
            ..Usage::default()
        };
        self.mark = now.clone();
        d
    }
}

kotlinx_class! {
    /// `FxOffer`: the cards Ai offers to write, for the person's click.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxOffer {
        /// Its id.
        "id" => pub id: String,
        /// What for.
        "what" => pub what: String = String::new(),
        /// The deck.
        "deck" => pub deck: Option<String> = None,
        /// To write.
        "write" => pub write: Vec<i32> = Vec::new(),
        /// To repair.
        "repair" => pub repair: Vec<i32> = Vec::new(),
        /// Done already.
        "reused" => pub reused: Vec<i32> = Vec::new(),
        /// Nothing to write.
        "nothing" => pub nothing: Vec<i32> = Vec::new(),
        /// What each is said to take.
        "perCard" => pub per_card: i64 = ASSUMED,
        /// Measured, or assumed.
        "measured" => pub measured: bool = false,
        /// Over how many cards.
        "measuredFrom" => pub measured_from: i32 = 0,
        /// In dollars.
        "usd" => pub usd: Option<f64> = None,
    }
}

/// `FxOffers.MARK`.
pub const MARK: &str = "Request card: ";
/// `FxOffers.MOST`.
pub const MOST: usize = 80;

/// What an offer is made for.
#[derive(Debug, Clone, Copy)]
pub struct Offered<'a> {
    /// Its id.
    pub id: &'a str,
    /// What for.
    pub what: &'a str,
    /// The deck.
    pub deck: Option<&'a str>,
}

impl FxOffer {
    /// `FxOffers.of(id, what, deck, cards, canonical, status, per, price)`.
    #[must_use]
    pub fn of(
        about: Offered<'_>,
        cards: &[i32],
        canonical: impl Fn(i32) -> i32,
        status: impl Fn(i32) -> FxStatus,
        per: PerCard,
        price: Option<&Price>,
    ) -> Self {
        let mut offered = distinct(&cards.iter().map(|c| canonical(*c)).collect::<Vec<_>>());
        offered.truncate(MOST);
        let (mut write, mut repair, mut reused, mut nothing) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for c in offered {
            match status(c) {
                FxStatus::Missing => write.push(c),
                FxStatus::Failing | FxStatus::Warned | FxStatus::Broken => repair.push(c),
                FxStatus::Verified | FxStatus::Untested | FxStatus::Unsupported => reused.push(c),
                FxStatus::None => nothing.push(c),
            }
        }
        let usd = estimate(write.len() + repair.len(), per, price).usd;
        Self {
            id: about.id.to_string(),
            what: about.what.to_string(),
            deck: about.deck.map(str::to_string),
            write,
            repair,
            reused,
            nothing,
            per_card: per.tokens,
            measured: per.measured,
            measured_from: i32::try_from(per.from).expect("a few cards"),
            usd,
        }
    }

    /// `toWrite`.
    #[must_use]
    pub fn to_write(&self) -> Vec<i32> {
        [&self.write[..], &self.repair].concat()
    }

    /// `estimate`.
    #[must_use]
    pub fn estimate(&self) -> Estimate {
        let from = usize::try_from(self.measured_from).unwrap_or(0);
        let per = PerCard { tokens: self.per_card, measured: self.measured, from };
        Estimate { cards: self.write.len() + self.repair.len(), per, usd: self.usd }
    }

    /// `FxOffers.words(o, nameOf)`: what Ai is told of it.
    #[must_use]
    pub fn words(&self, name_of: impl Fn(i32) -> String) -> String {
        let what = if kotlin::is_blank(&self.what) { "cards to write" } else { &self.what };
        let mut out = format!("Offered to the person: {what}.");
        for (title, cards) in [
            ("To write", &self.write),
            ("To repair", &self.repair),
            ("Already done, reused at no cost", &self.reused),
            ("Nothing to write (Normal Monsters)", &self.nothing),
        ] {
            if !cards.is_empty() {
                let each: Vec<String> = cards.iter().map(|c| format!("{} ({c})", name_of(*c))).collect();
                out += &format!("\n{title} ({}): {}", cards.len(), each.join(", "));
            }
        }
        out += &format!("\nCost: {}.", cost_words(&self.estimate()));
        out += if self.write.is_empty() && self.repair.is_empty() {
            "\nNothing needs writing: tell the person so."
        } else {
            "\nThe person sees a request card with the cards, the cost, Write and Not now. Nothing is on the asked list \
             until they press Write, which starts a session that writes them: do not write any of these cards yourself \
             now, and do not ask again."
        };
        out
    }

    /// `FxOffers.embed(o)`: the line a tool's answer carries it in.
    ///
    /// # Panics
    ///
    /// A cost that is not finite, which kotlinx refuses too.
    #[must_use]
    pub fn embed(&self) -> String {
        format!("{MARK}{}", kotlinx::encode(self, &JSON).expect("an offer writes"))
    }

    /// `FxOffers.read(content)`: the last such line's.
    #[must_use]
    pub fn read(content: &str) -> Option<Self> {
        let line = kotlin::lines(content).into_iter().rev().find_map(|l| l.strip_prefix(MARK))?;
        kotlinx::decode(line, &JSON).ok()
    }

    /// `FxOffers.request(o, at)`: the person's Write on it.
    #[must_use]
    pub fn request(&self, at: i64) -> FxRequest {
        FxRequest {
            id: self.id.clone(),
            at,
            from: CHAT.to_string(),
            what: self.what.clone(),
            deck: self.deck.clone(),
            cards: self.to_write(),
            estimate_tokens: self.estimate().tokens(),
            estimate_usd: self.usd,
        }
    }
}
