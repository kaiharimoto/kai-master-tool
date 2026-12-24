//! A board drawn (`MapperPage.kt`): its field as card art, one card of it, and the board in full in the order a player reads
//! it: how much of what was asked, how often, how to make it, what it trades against the first, its zones, everything it
//! measures, and the starters that reach it.

use neue_core::duel::effects::goldfish::words::{count, interval};
use neue_core::duel::mapper::board_library::BoardEntry;
use neue_core::duel::mapper::board_read::BoardCards;
use neue_core::duel::mapper::mapper_view::{self, Lead};
use neue_core::duel::mapper::mapper_words;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_kit::grounds::Ground;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::{AT_LEAST, CARD, CLOSE, PLAY, Sheet, TEACH};
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::pages::sheet::{GOES, PLAIN, whole};

/// Starters a board's column names before it counts the rest.
const STARTERS_SHOWN: usize = 8;

/// One card of a board: which, whether it is Set, and a token's name.
#[derive(Debug, Clone)]
pub(super) struct Zoned {
    pub id: i32,
    pub set: bool,
    pub token: Option<String>,
}

impl Zoned {
    pub fn up(id: i32) -> Self {
        Zoned { id, set: false, token: None }
    }

    fn set(id: i32) -> Self {
        Zoned { id, set: true, token: None }
    }
}

/// The face-up monsters, a token by its name, then those that are Set.
fn monsters(cards: &BoardCards) -> Vec<Zoned> {
    let mut tokens = cards.tokens.iter();
    let up = cards.monsters.iter().map(|id| Zoned {
        token: (*id == 0).then(|| tokens.next().map_or_else(|| "Token".to_string(), String::clone)),
        ..Zoned::up(*id)
    });
    let mut out: Vec<Zoned> = up.collect();
    out.extend(cards.set_monsters.iter().map(|id| Zoned::set(*id)));
    out
}

fn backrow(cards: &BoardCards) -> Vec<Zoned> {
    cards.spells.iter().map(|id| Zoned::up(*id)).chain(cards.set.iter().map(|id| Zoned::set(*id))).collect()
}

impl Sheet<'_> {
    /// `FieldStrip`: a board's field, left to right, at most `most` cards and the rest counted. An empty one is said, or
    /// drawn as an empty card where words do not fit.
    pub fn field_strip(&self, cards: &BoardCards, width: f32, most: usize, words: bool) -> Node {
        let mut shown = monsters(cards);
        shown.extend(backrow(cards));
        let mut row = Vec::new();
        if shown.is_empty() {
            row.push(if words {
                self.quiet("Nothing on the field")
            } else {
                self.sized(width, Node::stack((Bias::CENTER, Bias::CENTER), vec![self.faint("—")]))
            });
        }
        row.extend(shown.iter().take(most).map(|s| self.board_card(s, width, false)));
        if shown.len() > most {
            row.push(self.faint(&format!("+{}", shown.len() - most)));
        }
        self.row(4.0, row)
    }

    /// A card's box, `width` dp wide.
    fn sized(&self, width: f32, node: Node) -> Node {
        node.outside(vec![Modifier::Width(self.px(width)), Modifier::Height(self.px(width / CARD_RATIO))])
    }

    /// `BoardCard`: its art, a Set one dimmed and marked, a token as its name; with `rules`, a menu of its own.
    pub(super) fn board_card(&self, s: &Zoned, width: f32, rules: bool) -> Node {
        let kit = self.kit;
        let card = if s.id == 0 { None } else { self.app.builder.cards.by_id(CardId(s.id)) };
        let (w, h) = (kit.px(width), kit.px(width / CARD_RATIO));
        let face = if let Some(card) = card.filter(|_| s.token.is_none()) {
            let shown = Shown { dimmed: s.set, ..Shown::default() };
            faces::face(kit, &self.app.faces, Slot::Zone(s.id, width as i32), card, w, h, shown)
        } else {
            let words = s.token.clone().unwrap_or_else(|| format!("#{}", s.id));
            let said = kit.nu_text(&words, Role::Label, kit.colors.ink, Some(3), TextAlign::Left);
            let inside = Node::stack((Bias::CENTER, Bias::CENTER), vec![said]);
            let pad = kit.px(2.0);
            self.sized(width, inside.with(Modifier::Padding(pad, pad, pad, pad)))
        };
        let mut on = vec![face];
        if s.set && width >= 36.0 {
            let across = kit.px(3.0);
            let over = [Modifier::Ground(Ground::Over(kit.colors.paper)), Modifier::Padding(across, 0, across, 0)];
            on.push(self.label("Set").outside(over.into()));
        }
        let drawn = if on.len() == 1 { on.remove(0) } else { Node::stack((Bias::START, Bias::START), on) };
        if !rules || card.is_none() {
            return drawn;
        }
        let press = Press::new(format!("{CARD}{}", s.id)).caption("Right-click: with or without").with_menu();
        drawn.pressing(Press { emphasis: true, ..press })
    }

    /// `Unbeaten`: the Pareto front, in a word a player reads.
    pub fn unbeaten(&self) -> Node {
        let says = Press::hold().caption("No board beats it on everything you asked for at once");
        self.label("Unbeaten").pressing(says)
    }

    /// `Leads`: the numbers a board leads with, what was asked in ink and the rest quiet.
    pub fn leads(&self, leads: &[Lead], big: bool) -> Node {
        let one = |l: &Lead| {
            let value = l.value.to_string();
            let figure = if big { self.kit.title(&value, !l.asked) } else { self.lines(&value, !l.asked, 1) };
            let foot = self.px(if big { 4.0 } else { 2.0 });
            let word = self.kit.label(&mapper_view::label(&l.head, l.value, None), !l.asked);
            Node::row(self.px(5.0), Bias::END, vec![figure, word.outside(vec![Modifier::Padding(0, 0, 0, foot)])])
        };
        self.flow_top((if big { 14.0 } else { 10.0 }, 4.0), leads.iter().map(one).collect())
    }

    /// `BoardInspector`: the board in full.
    pub fn board_inspector(&self, e: &BoardEntry) -> Node {
        let m = self.m;
        let order = m.ordered();
        let at = order.iter().position(|r| r.entry.key == e.key);
        let title = at.map_or("The board".to_string(), |at| format!("Board {:02}", at + 1));
        let mut head = vec![self.kit.title(&title, false).weighted(1.0, true)];
        if at.is_some_and(|at| order[at].front) {
            head.push(self.unbeaten());
        }
        if e.stale {
            head.push(self.label("Stale"));
        }
        if !self.phone {
            head.push(self.act("Close", PLAIN, CLOSE));
        }
        let mut page = vec![self.line(8.0, head)];
        if e.stale {
            page.push(self.medium(
                "The deck or its effects changed since a run reached this board. Map again, or play every line again, to \
                 know whether it still lands.",
                None,
            ));
        }
        let weights = &m.query().weights.0;
        page.push(self.leads(&mapper_view::leads(&e.traits, weights, 4), true));
        page.push(self.share_in_full(e));
        page.push(self.lines_of(e));
        if let (Some(top), Some(at)) = (order.first(), at)
            && at > 0
        {
            let trade = mapper_view::versus(&e.traits, &top.entry.traits, weights);
            let said = if trade.is_empty() {
                "It measures the same: only its cards differ.".to_string()
            } else {
                format!("{}.", trade.join(", "))
            };
            page.push(self.column(4.0, vec![self.label("Against board 01"), self.words(&said)]));
        }
        page.push(self.zones(&e.cards));
        page.push(self.measures(e));
        if !e.starters.is_empty() {
            let mut said = vec![self.label("Starters that reach it")];
            said.extend(e.starters.iter().take(STARTERS_SHOWN).map(|s| self.lines(&self.names(s), false, 2)));
            if e.starters.len() > STARTERS_SHOWN {
                said.push(self.quiet(&format!("and {} more", e.starters.len() - STARTERS_SHOWN)));
            }
            page.push(self.column(4.0, said));
        }
        self.column(18.0, page).with(Modifier::FillMaxWidth)
    }

    /// Everything it measures, what it has none of in one line.
    fn measures(&self, e: &BoardEntry) -> Node {
        let heads = e.traits.heads();
        let has = |h: &String| e.traits.get(h).unwrap_or(0.0) != 0.0;
        let (some, none): (Vec<&String>, Vec<&String>) = heads.iter().partition(|h| has(h));
        let unit = |h: &&String| {
            let n = whole(e.traits.get(h).unwrap_or(0.0));
            self.words(&mapper_view::unit(h, n, None))
        };
        let mut said =
            vec![self.label("Everything it measures"), self.flow_top((14.0, 4.0), some.iter().map(unit).collect())];
        if !none.is_empty() {
            let heads: Vec<String> = none.iter().map(|h| kotlin::lowercase(&mapper_words::head(h, None))).collect();
            said.push(self.quiet(&format!("None: {}", heads.join(", "))));
        }
        self.column(4.0, said)
    }

    /// `InspectorShare`: the share, large, with its range; or why there is none yet.
    fn share_in_full(&self, e: &BoardEntry) -> Node {
        let Some(run) = self.m.counted() else {
            return self.quiet("Map dealt hands to count how many make at least this much.");
        };
        let share = run.at_least(&e.traits);
        let figure = Node::row(
            self.px(8.0),
            Bias::END,
            vec![
                self.kit.title(&mapper_view::pct(share.share()), false),
                self.words("of hands make at least this").outside(vec![Modifier::Padding(0, 0, 0, self.px(3.0))]),
            ],
        );
        let detail = format!(
            "{} of {} hands · 95 %: {} · press: only boards with at least this much",
            count(share.hits),
            count(share.of),
            interval(share.hits, share.of)
        );
        self.column(6.0, vec![figure, self.quiet(&detail)]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{AT_LEAST}{}", e.key)).caption("Boards with at least this much")),
        ])
    }

    /// The lines that make it, the shortest first, each to be played on the duel's page.
    fn lines_of(&self, e: &BoardEntry) -> Node {
        let m = self.m;
        let head = if e.lines.len() == 1 {
            "How to make it".to_string()
        } else {
            format!("How to make it · {} lines, shortest first", e.lines.len())
        };
        let mut said = vec![self.label(&head)];
        if e.lines.is_empty() {
            let why = "No line found on the deck as it is: it was found on another version of the deck.";
            said.push(self.words(why));
        }
        let waiting = m.opening().map(|_| "A line is being opened");
        let ai = &self.app.settings().ai;
        for (i, l) in e.lines.iter().enumerate() {
            let n = mapper_view::moves(l);
            let mut row = vec![
                self.lines(&format!("From {}", self.names(&l.starter())), false, 2).weighted(1.0, true),
                self.faint(&if n == 1 { "1 move".to_string() } else { format!("{n} moves") }),
            ];
            if ai.enabled && !e.stale && m.deck_id().is_some() {
                let tip = format!(
                    "Teach {} this line: it joins the deck's playbook, with the engine's proof",
                    self.app.assistant()
                );
                let press = Press::new(format!("{TEACH}{i}")).tip(&tip, None).unless(waiting.is_some(), waiting);
                let style = neue_kit::kit::ActionStyle { disabled: waiting.is_some(), ..PLAIN };
                row.push(self.kit.action(&format!("Teach {}", self.app.assistant()), style).pressing(press));
            }
            let opening = m.opening() == Some(l);
            let style = neue_kit::kit::ActionStyle { primary: i == 0, ..if opening { PLAIN } else { GOES } };
            row.push(self.unless(if opening { "Opening" } else { "Play" }, style, &format!("{PLAY}{i}"), waiting));
            if i == 0 {
                row.extend(self.cap(&[neue_core::input::desk_shortcuts::DeskAction::MapperReplay]));
            }
            let words = mapper_words::line(l, &|id| self.name(id));
            let moves = words.split_once(": ").map_or(words.as_str(), |(_, moves)| moves);
            said.push(self.column(4.0, vec![self.line(8.0, row), self.quiet(moves)]));
        }
        self.column(8.0, said).with(Modifier::FillMaxWidth)
    }

    /// `Zones`: each zone a row of art with its name, what is under a card, and the life points left.
    fn zones(&self, cards: &BoardCards) -> Node {
        let up = |ids: &[i32]| ids.iter().map(|id| Zoned::up(*id)).collect::<Vec<_>>();
        let zones = [
            ("Monsters", monsters(cards)),
            ("Spells and Traps", backrow(cards)),
            ("Hand", up(&cards.hand)),
            ("GY", up(&cards.gy)),
            ("Banished", up(&cards.banished)),
        ];
        let mut said = Vec::new();
        for (words, shown) in zones.iter().filter(|(_, shown)| !shown.is_empty()) {
            let art = shown.iter().map(|s| self.board_card(s, 52.0, true)).collect();
            let label = self.label(&format!("{words} · {}", shown.len()));
            said.push(self.column(4.0, vec![label, self.flow_top((4.0, 4.0), art)]));
        }
        for under in &cards.under {
            let (host, below) = under.split_once(':').unwrap_or((under, ""));
            let Some(host) = kotlin::to_int_or_null(host) else { continue };
            let below: Vec<String> =
                below.split('+').filter_map(kotlin::to_int_or_null).map(|id| self.name(id)).collect();
            if !below.is_empty() {
                said.push(self.words(&format!("Under {}: {}", self.name(host), below.join(", "))));
            }
        }
        if cards.lp > 0 {
            said.push(self.words(&format!("{} LP left", cards.lp)));
        }
        self.column(10.0, said)
    }
}
