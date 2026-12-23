//! `core/duel/effects/FxWords.kt`: a script in words, a line an effect, for the person to read beside the card.
//!
//! Parity lane: `fx-words`.

use crate::board::board_card::DuelPhase;
use crate::duel::state::{UNTIL_CHAIN, UNTIL_DUEL, UNTIL_TURN};
use crate::kotlin;

use super::card_script::{
    Area, Ban, CardScript, CardType, Cause, Cmp, Cond, Dest, Effect, Event, Filter, FxTag, Includes, Join, Kind,
    LevelRule, LinkRef, Mat, NegWhat, Num, Op, Opt, Pick, Pos, Proc, ProcKind, Rel, Respond, Restriction, Span, Spot,
    Stat, Step, SummonRule, Timing, Trigger, Where, cond, op, proc_,
};
use super::fx_walk::DEEPEST;

/// `FxWords.Line`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The effect's id, [`FxTag::PROC`] for its summoning.
    pub id: String,
    /// What the line is headed.
    pub head: String,
    /// What it says.
    pub text: String,
}

impl Line {
    /// `toString()`.
    #[must_use]
    pub fn to_text(&self) -> String {
        format!("{} — {}", self.head, self.text)
    }
}

/// `of(s, nameOf)`.
#[must_use]
pub fn of(s: &CardScript, name_of: &dyn Fn(i32) -> Option<String>) -> Vec<Line> {
    let mut w = Writer { name_of, targets: Vec::new() };
    let mut out = Vec::new();
    if let Some(text) = s.summon.as_ref().and_then(|r| w.summon(r)) {
        out.push(Line { id: FxTag::PROC.to_string(), head: "Summoning".to_string(), text });
    }
    for (i, e) in s.effects.iter().enumerate() {
        out.push(Line { id: e.id.to_string(), head: head(e, i), text: w.effect(e) });
    }
    if !s.unsupported.is_empty() {
        let text = format!("{}.", s.unsupported.join("; "));
        out.push(Line { id: "unsupported".to_string(), head: "Not written".to_string(), text });
    }
    out
}

/// `text(s, nameOf)`.
#[must_use]
pub fn text(s: &CardScript, name_of: &dyn Fn(i32) -> Option<String>) -> String {
    of(s, name_of).iter().map(Line::to_text).collect::<Vec<_>>().join("\n")
}

fn head(e: &Effect, i: usize) -> String {
    let id: &str = &e.id;
    let n = kotlin::to_int_or_null(id.strip_prefix('e').unwrap_or(id))
        .map_or_else(|| (i + 1).to_string(), |n| n.to_string());
    let label = if kotlin::is_blank(&e.label) { String::new() } else { format!(" · {}", e.label) };
    format!("Effect {n}{label}")
}

/// Its first character in capitals: `replaceFirstChar { it.uppercase() }`.
fn first_upper(s: &str) -> String {
    let mut chars = s.chars();
    let Some(c) = chars.next() else { return String::new() };
    // A `Char` is one UTF-16 unit: a character past them has no upper case of its own there.
    let first = if c.len_utf16() == 1 { kotlin::uppercase(c.encode_utf8(&mut [0; 4])) } else { c.to_string() };
    first + chars.as_str()
}

fn sentence(s: &str) -> String {
    first_upper(kotlin::trim(s))
}

fn sentences(parts: &[String]) -> String {
    let each: Vec<String> = parts.iter().map(|p| sentence(p)).collect();
    format!("{}.", each.join(". "))
}

/// A list's words joined by `or`.
fn either<T: Copy>(xs: &[T], word: impl Fn(T) -> String) -> String {
    xs.iter().map(|x| word(*x)).collect::<Vec<_>>().join(" or ")
}

fn some(prefix: &str, words: Option<String>) -> String {
    words.map(|w| format!("{prefix}{w}")).unwrap_or_default()
}

fn plural(n: i32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// What a verb ends in after a player: "you take", "they takes" as Kotlin has it before it is mended.
fn verb_end(r: Rel) -> &'static str {
    if r == Rel::You { "" } else { "s" }
}

struct Writer<'a> {
    name_of: &'a dyn Fn(i32) -> Option<String>,
    /// `targetNames`.
    targets: Vec<String>,
}

impl Writer<'_> {
    fn effect(&mut self, e: &Effect) -> String {
        self.targets.clear();
        for name in e.targets.iter().filter_map(|t| t.bind.as_deref()) {
            if !self.targets.iter().any(|t| t == name) {
                self.targets.push(name.to_string());
            }
        }
        let kind = match e.kind {
            Kind::Ignition => "Ignition effect",
            Kind::Trigger => "Trigger effect",
            Kind::Quick => "Quick Effect",
            Kind::Activation => "The card's activation",
            Kind::Continuous => "Continuous",
        };
        let mut parts = vec![format!("{kind}{}", from(&e.from.0))];
        parts.extend(e.respond.as_ref().map(|r| self.respond(r)));
        parts.extend(e.condition.as_ref().map(|c| format!("Only if {}", self.cond(c, 0))));
        if !e.cost.is_empty() {
            parts.push(format!("Cost: {}", self.steps(&e.cost)));
        }
        for (i, p) in e.targets.iter().enumerate() {
            parts.push(format!("{}{}", if i == 0 { "Target " } else { "and target " }, self.pick(p)));
        }
        match &e.trigger {
            Some(t) if !e.does.is_empty() => {
                let may = if t.optional { ", you can " } else { ", " };
                parts.push(format!("{}{may}{}", self.trigger(t), self.steps(&e.does)));
            }
            Some(t) => {
                parts.push(format!("{}{}", self.trigger(t), if t.optional { ", you can use it" } else { "" }));
            }
            None if !e.does.is_empty() => parts.push(self.steps(&e.does)),
            None => {}
        }
        for r in &e.leaves {
            parts.push(self.restriction(r, e.kind != Kind::Continuous));
        }
        parts.extend(e.opt.as_ref().map(opt));
        if e.trigger.as_ref().is_some_and(|t| t.timing == Timing::When && t.optional) {
            parts.push("It can miss the timing".to_string());
        }
        if e.same_turn {
            parts.push("It can be activated the turn it was Set".to_string());
        }
        parts.retain(|p| !kotlin::is_blank(p));
        sentences(&parts)
    }

    fn summon(&self, r: &SummonRule) -> Option<String> {
        let mut parts = Vec::new();
        if !r.normal {
            parts.push("Cannot be Normal Summoned or Set".to_string());
        }
        parts.extend(r.tributes.map(|n| match n {
            0 => "Normal Summoned without Tributing".to_string(),
            n => format!("Normal Summoned with {n} Tribute{}", plural(n)),
        }));
        parts.extend(r.must_first_be.map(|k| match k {
            ProcKind::Inherent => "Must first be Special Summoned by its own procedure".to_string(),
            k => format!("Must first be {} Summoned", proc_kind(k)),
        }));
        parts.extend(r.procs.iter().map(|p| self.proc(p)));
        if r.once_per_turn {
            parts.push("You can Special Summon it only once per turn".to_string());
        }
        (!parts.is_empty()).then(|| sentences(&parts))
    }

    fn proc(&self, p: &Proc) -> String {
        match p {
            Proc::Fusion(p) => {
                let each: Vec<String> = p.materials.iter().map(|m| self.mat(m)).collect();
                format!("Fusion materials: {}", each.join(" + "))
            }
            Proc::Synchro(p) => format!("Synchro: {} + {}", self.mat(&p.tuner), self.mat(&p.others)),
            Proc::Xyz(p) => {
                let to = some(" to ", p.max.map(|m| m.to_string()));
                format!("Xyz: {}{to} {} of the same Level as its Rank", p.n, self.filter(&p.each, "monsters", 0))
            }
            Proc::Link(p) => {
                let n = if p.min == p.max { p.min.to_string() } else { format!("{} to {}", p.min, p.max) };
                let also = some(" including ", p.also.as_ref().map(|f| self.filter(f, "monster", 0)));
                format!("Link: {n} {}{also}", self.filter(&p.each, "monsters", 0))
            }
            Proc::Ritual => "Ritual Summoned by a Ritual Spell".to_string(),
            Proc::Inherent(p) => self.inherent(p),
            Proc::Unknown(_) => "A procedure a newer build wrote".to_string(),
        }
    }

    fn inherent(&self, p: &proc_::Inherent) -> String {
        let when = some(" if ", p.condition.as_ref().map(|c| self.cond(c, 0)));
        let by = if p.cost.is_empty() { String::new() } else { format!(" by {}", self.steps(&p.cost)) };
        let limit = some(". ", p.opt.as_ref().map(opt));
        format!("You can Special Summon it from {}{when}{by}{}{limit}", where_word(p.from), in_position(p.pos))
    }

    fn mat(&self, m: &Mat) -> String {
        let n = if m.more {
            format!("{} or more", m.n)
        } else if m.up_to {
            format!("1 to {}", m.n)
        } else {
            m.n.to_string()
        };
        let one = m.n == 1 && !m.more && !m.up_to;
        format!("{n} {}", self.filter(&m.where_, if one { "monster" } else { "monsters" }, 0))
    }

    fn trigger(&self, t: &Trigger) -> String {
        let on = &t.on;
        let summoned = |fallback: &str| {
            if on.summon.is_empty() {
                format!("is {fallback}")
            } else {
                format!("is {} Summoned", either(&on.summon, |k| proc_kind(k).to_string()))
            }
        };
        let event = match on.event {
            Event::Standby => return "During the Standby Phase".to_string(),
            Event::EndPhase => return "During the End Phase".to_string(),
            Event::Summoned => summoned("Summoned"),
            Event::NormalSummoned => "is Normal Summoned".to_string(),
            Event::SpecialSummoned => summoned("Special Summoned"),
            Event::Flipped => "is flipped face-up".to_string(),
            Event::SentToGy => "is sent to the GY".to_string(),
            Event::Destroyed => "is destroyed".to_string(),
            Event::Banished => "is banished".to_string(),
            Event::AddedToHand => "is added to the hand".to_string(),
            Event::Discarded => "is discarded".to_string(),
            Event::Detached => "is detached".to_string(),
            Event::Material if on.summon.is_empty() => "is used as material".to_string(),
            Event::Material => format!("is used as {} material", either(&on.summon, |k| proc_kind(k).to_string())),
            Event::LeftField => "leaves the field".to_string(),
            Event::Drawn => "is drawn".to_string(),
            Event::Activated => "is activated".to_string(),
        };
        let what = if t.self_ {
            "this card".to_string()
        } else {
            self.filter(t.about.as_ref().unwrap_or(&Filter::Any), "a card", 0)
        };
        let opening = if t.timing == Timing::When { "When" } else { "If" };
        let place = some(" from ", on.from.map(|w| where_word(w).to_string()));
        let cause = some(" ", on.cause.map(|c| cause_word(c).to_string()));
        format!("{opening} {what} {event}{place}{cause}")
    }

    fn respond(&self, r: &Respond) -> String {
        let whose = match r.seat {
            Rel::You => "your",
            Rel::Them => "their",
            Rel::Any => "a",
        };
        let about = some(" of ", r.about.as_ref().map(|f| self.filter(f, "a card", 0)));
        format!("In answer to {whose} activation{about}{}", that_does(&r.includes))
    }

    fn restriction(&self, r: &Restriction, activation: bool) -> String {
        let who = match r.seat {
            Rel::You => "you cannot",
            Rel::Them => "they cannot",
            Rel::Any => "neither player can",
        };
        let what = match r.ban {
            Ban::SpecialSummon => "Special Summon",
            Ban::SpecialSummonFromExtra => "Special Summon from the Extra Deck",
            Ban::NormalSummon => "Normal Summon or Set",
            Ban::Activate => "activate cards or effects",
        };
        let except = some(" except ", r.except.as_ref().map(|f| self.filter(f, "cards", 0)));
        let until = match r.until.as_str() {
            UNTIL_TURN if activation => " the turn you activate it".to_string(),
            UNTIL_TURN => " this turn".to_string(),
            UNTIL_CHAIN => " while this chain resolves".to_string(),
            UNTIL_DUEL => " for the rest of the Duel".to_string(),
            until => format!(" until {until}"),
        };
        format!("{}{who} {what}{except}{until}", if activation { "" } else { "While it is face-up, " })
    }

    fn steps(&self, list: &[Step]) -> String {
        let mut out = String::new();
        for (i, s) in list.iter().enumerate() {
            if i > 0 {
                out += match s.link {
                    Join::And => ", and ",
                    Join::AndIfYouDo => ", and if you do, ",
                    Join::Then => ", then ",
                    Join::Also => ". Also, after that, ",
                    Join::With => ". Also, ",
                };
            }
            out += &self.op(&s.op);
        }
        out
    }

    fn op(&self, o: &Op) -> String {
        let down = |face_down: bool| if face_down { " face-down" } else { "" };
        let turn = |until: &str| if until == UNTIL_TURN { " until the end of the turn" } else { "" };
        match o {
            Op::Move(o) => format!("move {} to {}{}", self.pick(&o.pick), dest(o.to), down(o.face_down)),
            Op::Add(o) => format!("add {} to your hand", self.pick(&o.pick)),
            Op::Send(o) => format!("send {} to the GY", self.pick(&o.pick)),
            Op::Discard(o) => format!("discard {}", self.pick(&o.pick)),
            Op::Destroy(o) => format!("destroy {}", self.pick(&o.pick)),
            Op::Banish(o) => format!("banish {}{}", self.pick(&o.pick), down(o.face_down)),
            Op::Tribute(o) => format!("Tribute {}", self.pick(&o.pick)),
            Op::Return(o) => format!("return {} to {}", self.pick(&o.pick), dest(o.to)),
            Op::Draw(o) => {
                let who = if o.rel == Rel::Them { "they draw" } else { "draw" };
                format!("{who} {} card{}", o.n, plural(o.n))
            }
            Op::Shuffle(o) => format!("shuffle {} {}", whose(o.rel), area(o.pile)),
            Op::Reveal(o) => format!("reveal {}", self.pick(&o.pick)),
            Op::SpecialSummon(o) => format!("Special Summon {}{}", self.pick(&o.pick), in_position(o.pos)),
            Op::FusionSummon(o) => {
                let what = self.filter(&o.fusion, "Fusion Monster", 0);
                format!("Fusion Summon {what} using materials from {}", spots(&o.materials_from))
            }
            Op::RitualSummon(o) => {
                let levels = if o.levels == LevelRule::Equal { "equal to" } else { "at least" };
                format!(
                    "Ritual Summon {} from {} by Tributing from {} Levels {levels} its Level",
                    self.filter(&o.ritual, "Ritual Monster", 0),
                    spots(&o.from),
                    spots(&o.tributes_from)
                )
            }
            Op::SynchroSummon(o) => format!("Synchro Summon {}", self.filter(&o.f, "Synchro Monster", 0)),
            Op::XyzSummon(o) => format!("Xyz Summon {}", self.filter(&o.f, "Xyz Monster", 0)),
            Op::LinkSummon(o) => format!("Link Summon {}", self.filter(&o.f, "Link Monster", 0)),
            Op::Attach(o) => format!("attach {} to {} as material", self.pick(&o.pick), self.ref_(&o.to)),
            Op::Detach(o) => format!("detach {} material{} from {}", o.n, plural(o.n), self.ref_(&o.from)),
            Op::Token(o) => token(o),
            Op::Negate(o) => {
                let what = if o.what == NegWhat::Activation { "the activation" } else { "the effect" };
                format!("negate {what}{}", if o.link == LinkRef::Newest { " of the newest link" } else { "" })
            }
            Op::ChangeLevel(o) => {
                let level = match (&o.to, &o.by) {
                    (Some(to), _) => format!("Level {}", self.num(to)),
                    (None, Some(by)) => {
                        let lower = matches!(by, Num::Const(n) if *n < 0);
                        format!("{} Levels {}", self.num(by), if lower { "lower" } else { "higher" })
                    }
                    (None, None) => String::new(),
                };
                format!("make {} {level}{}", self.pick(&o.pick), turn(&o.until))
            }
            Op::NegateEffects(o) => format!("negate the effects of {}{}", self.pick(&o.pick), turn(&o.until)),
            Op::Lp(o) => match &o.delta {
                Num::Const(n) if *n < 0 => {
                    format!("{} take{} {} damage", player(o.rel), verb_end(o.rel), n.wrapping_neg())
                }
                n => format!("{} gain{} {} LP", player(o.rel), verb_end(o.rel), self.num(n)),
            },
            Op::PayLp(o) => format!("pay {} LP", self.num(&o.n)),
            Op::Counter(o) => {
                let n = o.delta.wrapping_abs();
                let kind = if kotlin::is_blank(&o.kind) { String::new() } else { format!("{} ", o.kind) };
                let (verb, on) = if o.delta >= 0 { ("place", "on") } else { ("remove", "from") };
                format!("{verb} {n} {kind}counter{} {on} {}", plural(n), self.pick(&o.pick))
            }
            Op::NormalSummonAgain(o) => {
                format!("you can Normal Summon 1 more {} this turn", self.filter(&o.filter, "monster", 0))
            }
            Op::Choose(o) => {
                let label = |i: usize| o.labels.get(i).map(|l| format!("“{l}”: ")).unwrap_or_default();
                let each: Vec<String> =
                    o.options.iter().enumerate().map(|(i, s)| format!("{}{}", label(i), self.steps(s))).collect();
                let who = if o.who == Rel::Them { "they choose one: " } else { "choose one: " };
                format!("{who}{}", each.join("; or "))
            }
            Op::If(o) => {
                let or = if o.otherwise.is_empty() {
                    String::new()
                } else {
                    format!("; otherwise, {}", self.steps(&o.otherwise))
                };
                format!("if {}, {}{or}", self.cond(&o.cond, 0), self.steps(&o.then))
            }
            Op::Restrict(o) => {
                let said = self.restriction(&o.restriction, false);
                let said = said.strip_prefix("While it is face-up, ").unwrap_or(&said);
                said.replace("this turn", "for the rest of this turn")
            }
            Op::Declare(o) => {
                let among = some(" of ", o.among.as_ref().map(|f| self.filter(f, "cards", 0)));
                format!("declare a {}{among}", o.kind.serial_name().to_lowercase())
            }
            Op::Unknown(_) => "(a step a newer build wrote)".to_string(),
        }
    }

    fn pick(&self, p: &Pick) -> String {
        if let Some(r) = &p.ref_ {
            return self.ref_(r).to_string();
        }
        let count = if p.all {
            "every".to_string()
        } else if p.top {
            format!("the top {}", p.n)
        } else if p.up_to {
            format!("up to {}", p.n)
        } else {
            p.n.to_string()
        };
        let monsters = !p.from.is_empty() && p.from.iter().all(|s| s.area == Area::Monsters);
        let noun = if monsters { "monster" } else { "card" };
        let many = p.n != 1 && !p.all;
        let what = self.filter(&p.where_, &format!("{noun}{}", if many { "s" } else { "" }), 0);
        let from = if p.from.is_empty() {
            String::new()
        } else if p.top {
            format!(" of {}", spots(&p.from))
        } else {
            format!(" {}", places(&p.from))
        };
        let who = if p.who == Rel::Them { " (they choose)" } else { "" };
        kotlin::trim(&format!("{count} {what}{from}{who}")).to_string()
    }

    fn ref_(&self, r: &str) -> &'static str {
        match r {
            Pick::SELF => "this card",
            Pick::TARGETS if self.targets.len() > 1 => "the targets",
            Pick::TARGETS => "the target",
            r if self.targets.iter().any(|t| t == r) => "the target",
            _ => "that card",
        }
    }

    fn num(&self, n: &Num) -> String {
        match n {
            Num::Const(n) => n.to_string(),
            Num::Count(n) => format!("the number of {} in {}", self.filter(&n.where_, "cards", 0), spots(&n.from)),
            Num::Of(n) => format!("{}'s {}", self.ref_(&n.ref_), stat(n.stat)),
            Num::Unknown(_) => "(a number a newer build wrote)".to_string(),
        }
    }

    fn cond(&self, c: &Cond, d: i32) -> String {
        if d > DEEPEST {
            return "…".to_string();
        }
        let each = |all: &[Cond], join: &str| all.iter().map(|c| self.cond(c, d + 1)).collect::<Vec<_>>().join(join);
        match c {
            Cond::Controls(c) => {
                let n = match self.num(&c.n).as_str() {
                    "1" => String::new(),
                    n => format!("{n} "),
                };
                let what = self.filter(&c.where_, "card", 0);
                controls(&format!("{} control{} {n}{what}", player(c.seat), verb_end(c.seat))).replace("  ", " ")
            }
            Cond::NoMonsters(c) => controls(&format!("{} control{} no monsters", player(c.seat), verb_end(c.seat))),
            Cond::Count(c) => format!(
                "{} hold {} {} {}",
                spots(&c.from),
                cmp(c.cmp),
                self.num(&c.n),
                self.filter(&c.where_, "cards", 0)
            ),
            Cond::Phase(c) => format!("it is the {}", phases(c)),
            Cond::Turn(c) => match c.whose {
                Rel::You => "it is your turn",
                Rel::Them => "it is their turn",
                Rel::Any => "it is either turn",
            }
            .to_string(),
            Cond::ChainEmpty => "nothing is on the chain".to_string(),
            Cond::Newest(c) => {
                let about = some(" of ", c.about.as_ref().map(|f| self.filter(f, "a card", 0)));
                format!("the newest link is {} activation{about}{}", whose(c.seat), that_does(&c.includes))
            }
            Cond::ThisTurn(c) => {
                format!("this card was {} this turn", c.event.serial_name().to_lowercase().replace('_', " "))
            }
            Cond::Lp(c) => format!("{} LP are {} {}", whose(c.seat), cmp(c.cmp), self.num(&c.n)),
            Cond::Compare(c) => format!("{} is {} {}", self.num(&c.left), cmp(c.cmp), self.num(&c.right)),
            Cond::All(c) => each(&c.all, " and "),
            Cond::AnyOf(c) => each(&c.any, " or "),
            Cond::Not(c) => format!("not ({})", self.cond(&c.not, d + 1)),
            Cond::Unknown(_) => "(a condition a newer build wrote)".to_string(),
        }
    }

    fn filter(&self, f: &Filter, noun: &str, d: i32) -> String {
        if d > DEEPEST {
            return noun.to_string();
        }
        let parts = if let Filter::All(a) = f { &a.all[..] } else { std::slice::from_ref(f) };
        let mut said = Said::default();
        for x in parts {
            self.part(x, noun, d, &mut said);
        }
        let mut words = said.adjectives;
        words.extend(said.names);
        words.push(said.kind.unwrap_or_else(|| noun.to_string()));
        words.extend(said.after);
        words.join(" ")
    }

    fn part(&self, x: &Filter, noun: &str, d: i32, said: &mut Said) {
        let first = |said: &mut Said, word: String| said.adjectives.insert(0, word);
        match x {
            Filter::Any => {}
            Filter::Itself => said.after.push("(this card)".to_string()),
            Filter::NotSelf => said.after.push("other than this card".to_string()),
            Filter::Name(x) => {
                let name = (self.name_of)(x.card).unwrap_or_else(|| x.card.to_string());
                said.names.push(format!("“{name}”"));
            }
            Filter::NameHas(x) => said.names.push(format!("“{}”", x.word)),
            Filter::Kind(x) => {
                // A monster is said in small letters, a Spell and a Trap with a capital.
                let kind = match x.type_ {
                    CardType::Monster => "monster",
                    CardType::Spell => "Spell",
                    CardType::Trap => "Trap",
                };
                let sub = x.sub.as_ref().map(|s| format!("{s} ")).unwrap_or_default();
                said.kind = Some(format!("{sub}{kind}"));
            }
            Filter::Frame(x) => said.adjectives.push(first_upper(&x.frame.serial_name().to_lowercase())),
            Filter::Attribute(x) => said.adjectives.push(either(&x.any.0, |a| a.serial_name().to_string())),
            Filter::Race(x) => said.adjectives.push(x.any.0.join(" or ")),
            Filter::Level(x) => said.after.push(format!("of Level {}", span(x.span))),
            Filter::Rank(x) => said.after.push(format!("of Rank {}", span(x.span))),
            Filter::LinkRating(x) => said.after.push(format!("of Link Rating {}", span(x.span))),
            Filter::Atk(x) => said.after.push(format!("with {} ATK", span(x.span))),
            Filter::Def(x) => said.after.push(format!("with {} DEF", span(x.span))),
            Filter::FaceUp => first(said, "face-up".to_string()),
            Filter::FaceDown => first(said, "face-down".to_string()),
            Filter::Controller(x) => said.after.push(
                match x.rel {
                    Rel::You => "you control",
                    Rel::Them => "they control",
                    Rel::Any => "either player controls",
                }
                .to_string(),
            ),
            Filter::Same(x) => {
                said.after.push(format!("with the same {} as {}", stat(x.stat), self.ref_(&x.ref_)));
            }
            Filter::Lowest(x) => first(said, format!("the lowest-{}", stat(x.stat))),
            Filter::Highest(x) => first(said, format!("the highest-{}", stat(x.stat))),
            Filter::All(_) => said.after.push(format!("({})", self.filter(x, noun, d + 1))),
            Filter::AnyOf(x) => {
                let each: Vec<String> = x.any.iter().map(|f| self.filter(f, "card", d + 1)).collect();
                said.after.push(format!("that is {}", each.join(" or ")));
            }
            Filter::Not(x) => {
                if matches!(*x.not, Filter::Frame(_) | Filter::Attribute(_) | Filter::Race(_)) {
                    said.adjectives.push(format!("non-{}", kotlin::trim(&self.filter(&x.not, "", d + 1))));
                } else {
                    said.after.push(format!("that is not {}", self.filter(&x.not, "card", d + 1)));
                }
            }
            Filter::Declared(x) => {
                let under = if x.ref_ == Op::DECLARED { String::new() } else { format!(" as {}", self.ref_(&x.ref_)) };
                said.after.push(format!("with what was declared{under}"));
            }
            Filter::Unknown(_) => said.after.push("(a filter a newer build wrote)".to_string()),
        }
    }
}

/// A filter's words as they are gathered: before the noun, the names, the noun of its own, and after it.
#[derive(Default)]
struct Said {
    adjectives: Vec<String>,
    names: Vec<String>,
    kind: Option<String>,
    after: Vec<String>,
}

fn token(o: &op::Token) -> String {
    let about: Vec<String> =
        [o.attribute.map(|a| a.serial_name().to_string()), o.race.clone(), o.level.map(|l| format!("Level {l}"))]
            .into_iter()
            .flatten()
            .collect();
    let about = if about.is_empty() { String::new() } else { format!(" ({})", about.join(" ")) };
    let field = if o.rel == Rel::Them { " to their field" } else { "" };
    format!(
        "Special Summon {} “{}”{}{about} {}/{}{field}{}",
        o.n,
        o.name,
        plural(o.n),
        o.atk,
        o.def,
        in_position(o.pos)
    )
}

fn opt(o: &Opt) -> String {
    let o = match o {
        Opt::PerCopy => return "Once per turn (this copy)".to_string(),
        Opt::PerDuel => return "Once per Duel".to_string(),
        Opt::Unknown(_) => return "A once-per-turn rule a newer build wrote".to_string(),
        Opt::ByName(o) => o,
    };
    let said = match o.group.as_deref() {
        Some(Opt::CARD) => return "You can activate only 1 of this card a turn".to_string(),
        Some(group) => format!("Once per turn, by name, shared with the other effects of “{group}”"),
        None if o.times > 1 => format!("{} times a turn, by name", o.times),
        None => "Once per turn, by name".to_string(),
    };
    said + if o.activate { " (a negated activation does not count)" } else { "" }
}

fn that_does(all: &[Includes]) -> String {
    if all.is_empty() { String::new() } else { format!(" that {}", either(all, |i| includes(i).to_string())) }
}

fn phases(c: &cond::Phase) -> String {
    let mut any = c.any.0.clone();
    any.sort_by_key(|p| DuelPhase::ENTRIES.iter().position(|q| q == p));
    either(&any, |p| format!("{} Phase", p.label()))
}

/// "they controls" mended, as Kotlin mends it.
fn controls(said: &str) -> String {
    said.replace("they controls", "they control")
}

fn places(from: &[Spot]) -> String {
    if !from.iter().all(|s| matches!(s.area, Area::Monsters | Area::Spells | Area::Field)) {
        return format!("from {}", spots(from));
    }
    let seat = from[0].rel;
    match (from.iter().all(|s| s.rel == seat), seat) {
        (true, Rel::You) => "you control",
        (true, Rel::Them) => "they control",
        _ => "on the field",
    }
    .to_string()
}

fn spots(from: &[Spot]) -> String {
    if from.is_empty() {
        return "nowhere".to_string();
    }
    let mut seats: Vec<(Rel, Vec<&str>)> = Vec::new();
    for s in from {
        match seats.iter_mut().find(|(r, _)| *r == s.rel) {
            Some((_, areas)) => areas.push(area(s.area)),
            None => seats.push((s.rel, vec![area(s.area)])),
        }
    }
    let each = seats.into_iter().map(|(r, areas)| {
        let areas = match &areas[..] {
            [only] => (*only).to_string(),
            [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
            [] => String::new(),
        };
        format!("{} {areas}", whose(r))
    });
    each.collect::<Vec<_>>().join(" or ")
}

/// `rel(r)`: whose.
fn whose(r: Rel) -> &'static str {
    match r {
        Rel::You => "your",
        Rel::Them => "their",
        Rel::Any => "either player's",
    }
}

/// `rel(r, subject = true)`: who.
fn player(r: Rel) -> &'static str {
    match r {
        Rel::You => "you",
        Rel::Them => "they",
        Rel::Any => "each player",
    }
}

fn area(a: Area) -> &'static str {
    match a {
        Area::Hand => "hand",
        Area::Deck => "Deck",
        Area::Extra => "Extra Deck",
        Area::Gy => "GY",
        Area::Banished => "banishment",
        Area::Monsters => "Monster Zones",
        Area::Spells => "Spell & Trap Zones",
        Area::Field => "field",
        Area::Materials => "Xyz materials",
    }
}

fn where_word(w: Where) -> &'static str {
    match w {
        Where::Hand => "the hand",
        Where::Deck => "the Deck",
        Where::Extra => "the Extra Deck",
        Where::MonsterZone => "the Monster Zone",
        Where::SpellZone => "the Spell & Trap Zone",
        Where::FieldZone => "the Field Zone",
        Where::Gy => "the GY",
        Where::Banished => "banishment",
    }
}

fn from(places: &[Where]) -> String {
    if places.is_empty() {
        return " (used from nowhere)".to_string();
    }
    let mut sorted = places.to_vec();
    sorted.sort_by_key(|w| Where::ENTRIES.iter().position(|x| x == w));
    format!(" from {}", either(&sorted, |w| where_word(w).to_string()))
}

fn dest(d: Dest) -> &'static str {
    match d {
        Dest::Hand => "the hand",
        Dest::DeckTop => "the top of the Deck",
        Dest::DeckBottom => "the bottom of the Deck",
        Dest::DeckShuffled => "the Deck (shuffled in)",
        Dest::Extra => "the Extra Deck",
        Dest::Gy => "the GY",
        Dest::Banished => "banishment",
        Dest::MonsterZone => "a Monster Zone",
        Dest::SpellZone => "a Spell & Trap Zone",
        Dest::FieldZone => "the Field Zone",
    }
}

fn in_position(p: Pos) -> &'static str {
    match p {
        Pos::Attack => " in Attack Position",
        Pos::Defense => " in Defense Position",
        Pos::Set => " in face-down Defense Position",
        Pos::Either => "",
    }
}

fn cause_word(c: Cause) -> &'static str {
    match c {
        Cause::Cost => "as a cost",
        Cause::Effect => "by a card effect",
        Cause::Material => "as material",
        Cause::Battle => "by battle",
        Cause::Tribute => "as a Tribute",
    }
}

fn proc_kind(k: ProcKind) -> &'static str {
    match k {
        ProcKind::Normal => "Normal",
        ProcKind::Tribute => "Tribute",
        ProcKind::Flip => "Flip",
        ProcKind::Special | ProcKind::Inherent => "Special",
        ProcKind::Fusion => "Fusion",
        ProcKind::Synchro => "Synchro",
        ProcKind::Xyz => "Xyz",
        ProcKind::Link => "Link",
        ProcKind::Ritual => "Ritual",
        ProcKind::Pendulum => "Pendulum",
    }
}

fn includes(i: Includes) -> &'static str {
    match i {
        Includes::Search => "adds a card from the Deck",
        Includes::Salvage => "adds a card from the GY or banishment",
        Includes::SpecialSummon => "Special Summons",
        Includes::SendFromDeck => "sends a card from the Deck",
        Includes::Draw => "draws",
        Includes::Destroy => "destroys",
        Includes::Banish => "banishes",
        Includes::Return => "returns a card",
        Includes::Negate => "negates",
        Includes::Discard => "discards",
    }
}

fn stat(s: Stat) -> &'static str {
    match s {
        Stat::Level => "Level",
        Stat::Rank => "Rank",
        Stat::Link => "Link Rating",
        Stat::Atk => "ATK",
        Stat::Def => "DEF",
        Stat::Name => "name",
        Stat::Attribute => "Attribute",
        Stat::Race => "Type",
    }
}

fn cmp(c: Cmp) -> &'static str {
    match c {
        Cmp::Ge => "at least",
        Cmp::Le => "at most",
        Cmp::Eq => "exactly",
        Cmp::Gt => "more than",
        Cmp::Lt => "fewer than",
        Cmp::Ne => "other than",
    }
}

fn span(s: Span) -> String {
    match (s.min, s.max) {
        (Some(min), Some(max)) if min == max => min.to_string(),
        (Some(min), Some(max)) => format!("{min}–{max}"),
        (Some(min), None) => format!("{min} or more"),
        (None, Some(max)) => format!("{max} or less"),
        (None, None) => "any".to_string(),
    }
}
