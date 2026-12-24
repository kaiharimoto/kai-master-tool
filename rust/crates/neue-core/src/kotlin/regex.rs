//! Kotlin's `Regex` on the JVM, for the patterns the port reads: `java.util.regex` with Kotlin's options, matched by
//! backtracking over code points as Java matches them.
//!
//! What it follows of Java, each checked against JDK 21 on the patterns' own cases:
//! - `\d`, `\s` and `\w` are ASCII (`[0-9]`, `[ \t\n\x0B\f\r]`, `[a-zA-Z_0-9]`), and so is `\b`'s idea of a word.
//! - `\p{L}` and `\p{N}` are the JDK's letters and numbers, past U+FFFF too.
//! - `.` takes anything but a line terminator (`\n`, `\r`, U+0085, U+2028, U+2029).
//! - `$` is the end, or before one line terminator that ends the text; `(?m)` makes `^` and `$` each line's.
//! - `IGNORE_CASE` is Kotlin's, which adds `UNICODE_CASE`: two characters are one when their simple upper case's lower
//!   case is the same (`ſ` is `s`, `K` (Kelvin) is `k`, `ı` and `İ` are `i`).
//! - `(?i)` at a pattern's start is Java's own: the ASCII letters alone, `K` (Kelvin) no `k`.
//! - Greedy and lazy `?`, `*`, `+` and `{m,n}`; groups, `(?:…)`, `|`, `(?=…)`, `(?!…)`, `(?<=…)`, `(?<!…)` of bounded
//!   length, `\Q…\E`, and classes with ranges, negation and the escapes above.
//!
//! A pattern it does not read is a programming error, found by the lanes the first time they run.

use super::{lowercase_code_point, uppercase_code_point};

#[derive(Debug, Clone)]
enum Item {
    Ch(char),
    Range(char, char),
    Digit(bool),
    Space(bool),
    Word(bool),
    Letter(bool),
    Number(bool),
}

#[derive(Debug, Clone)]
enum Node {
    Ch(char),
    Any,
    Class(bool, Vec<Item>),
    Start,
    End,
    Boundary(bool),
    Group(Box<Node>, Option<usize>),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat(Box<Node>, usize, Option<usize>, bool),
    Look(Box<Node>, bool, bool),
}

/// A step of a compiled pattern. Its places to try again and what it has noted are kept in lists ([`Attempt`]), never in
/// calls inside calls: a row of a thousand columns took the whole stack and stopped the app, which Rust cannot catch.
#[derive(Debug, Clone)]
enum Op {
    /// One character that a [`Node`] of one takes.
    One(Node),
    /// As many of such a character as there are, between a least and a most, given back one at a time (or taken so).
    Span(Node, usize, usize, bool),
    Start,
    End,
    Boundary(bool),
    /// Goes on here, and there when that fails.
    Split(usize),
    Jump(usize),
    /// Notes where it stands in a slot.
    Note(usize),
    /// Closes a group, whose start is in the slot.
    Close(usize, usize),
    /// Begins a loop: its count is nought.
    Enter(usize),
    /// A loop's head.
    Loop(Turns),
    /// The end of a loop's body, back to its head. A turn that took nothing ends the loop, as Java's does, and
    /// what comes after it goes on.
    Again {
        count: usize,
        from: usize,
        head: usize,
    },
    /// A look, ahead or behind, wanted or refused.
    Look {
        ops: Vec<Op>,
        one: Option<Node>,
        width: Option<(usize, usize)>,
        ahead: bool,
        negate: bool,
    },
}

/// A loop's head: its count's slot, how often it goes round, and the step after it.
#[derive(Debug, Clone, Copy)]
struct Turns {
    count: usize,
    min: usize,
    max: usize,
    greedy: bool,
    exit: usize,
}

/// A compiled pattern.
#[derive(Debug, Clone)]
pub(crate) struct Regex {
    ops: Vec<Op>,
    slots: usize,
    groups: usize,
    icase: bool,
    ascii: bool,
    multiline: bool,
}

/// One match: where it stands, in code points, and each group's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    /// The first code point of the match.
    pub start: usize,
    /// The code point after the match.
    pub end: usize,
    /// The whole match, then each group's text (empty for a group that took no part, as `groupValues` has it).
    pub groups: Vec<String>,
}

impl Found {
    /// `groupValues[i]`.
    pub(crate) fn group(&self, i: usize) -> &str {
        self.groups.get(i).map_or("", String::as_str)
    }

    /// `value`: the whole match.
    pub(crate) fn value(&self) -> &str {
        self.group(0)
    }

    /// `range` in UTF-16 units of `text`, the text it was found in.
    pub(crate) fn units(&self, text: &str) -> (usize, usize) {
        let mut at = 0;
        let mut start = 0;
        for (i, c) in text.chars().enumerate() {
            if i == self.start {
                start = at;
            }
            if i == self.end {
                return (start, at);
            }
            at += c.len_utf16();
        }
        if self.start >= text.chars().count() {
            start = at;
        }
        (start, at)
    }
}

struct Parser<'a> {
    chars: Vec<char>,
    at: usize,
    groups: usize,
    multiline: &'a mut bool,
}

fn is_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r')
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn next(&mut self) -> char {
        let c = self.chars[self.at];
        self.at += 1;
        c
    }

    fn alt(&mut self) -> Node {
        let mut alts = vec![self.concat()];
        while self.eat('|') {
            alts.push(self.concat());
        }
        if alts.len() == 1 { alts.pop().unwrap_or(Node::Concat(Vec::new())) } else { Node::Alt(alts) }
    }

    fn concat(&mut self) -> Node {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            if c == '\\' && self.chars.get(self.at + 1) == Some(&'Q') {
                self.at += 2;
                while self.at < self.chars.len() {
                    if self.chars[self.at] == '\\' && self.chars.get(self.at + 1) == Some(&'E') {
                        self.at += 2;
                        break;
                    }
                    items.push(Node::Ch(self.next()));
                }
                continue;
            }
            let atom = self.atom();
            let atom = self.quantified(atom);
            items.push(atom);
        }
        Node::Concat(items)
    }

    fn number(&mut self) -> usize {
        let mut n = 0usize;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            self.at += 1;
            n = n * 10 + usize::try_from(d).unwrap_or(0);
        }
        n
    }

    fn quantified(&mut self, atom: Node) -> Node {
        let (min, max) = match self.peek() {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.at += 1;
                let min = self.number();
                let max = if self.eat(',') {
                    if self.peek() == Some('}') { None } else { Some(self.number()) }
                } else {
                    Some(min)
                };
                assert!(self.eat('}'), "a quantifier's brace");
                self.at -= 1;
                (min, max)
            }
            _ => return atom,
        };
        self.at += 1;
        let greedy = !self.eat('?');
        assert!(!self.eat('+'), "possessive quantifiers are not read");
        Node::Repeat(Box::new(atom), min, max, greedy)
    }

    fn escape_item(&mut self) -> Item {
        match self.next() {
            'd' => Item::Digit(true),
            'D' => Item::Digit(false),
            's' => Item::Space(true),
            'S' => Item::Space(false),
            'w' => Item::Word(true),
            'W' => Item::Word(false),
            p @ ('p' | 'P') => {
                assert!(self.eat('{'), "\\p takes a brace");
                let mut name = String::new();
                while let Some(c) = self.peek() {
                    self.at += 1;
                    if c == '}' {
                        break;
                    }
                    name.push(c);
                }
                let yes = p == 'p';
                match name.as_str() {
                    "L" => Item::Letter(yes),
                    "N" => Item::Number(yes),
                    other => panic!("\\p{{{other}}} is not read"),
                }
            }
            't' => Item::Ch('\t'),
            'n' => Item::Ch('\n'),
            'r' => Item::Ch('\r'),
            'f' => Item::Ch('\u{C}'),
            c if c.is_ascii_alphanumeric() => panic!("\\{c} is not read"),
            c => Item::Ch(c),
        }
    }

    fn atom(&mut self) -> Node {
        match self.next() {
            '(' => {
                if self.eat('?') {
                    match self.next() {
                        ':' => {
                            let inner = self.alt();
                            assert!(self.eat(')'), "a group's close");
                            Node::Group(Box::new(inner), None)
                        }
                        '=' | '!' => {
                            let negate = self.chars[self.at - 1] == '!';
                            let inner = self.alt();
                            assert!(self.eat(')'), "a look's close");
                            Node::Look(Box::new(inner), true, negate)
                        }
                        '<' => {
                            let negate = self.next() == '!';
                            let inner = self.alt();
                            assert!(self.eat(')'), "a look's close");
                            Node::Look(Box::new(inner), false, negate)
                        }
                        'm' => {
                            assert!(self.eat(')'), "an inline flag's close");
                            *self.multiline = true;
                            Node::Concat(Vec::new())
                        }
                        other => panic!("(?{other} is not read"),
                    }
                } else {
                    self.groups += 1;
                    let index = self.groups;
                    let inner = self.alt();
                    assert!(self.eat(')'), "a group's close");
                    Node::Group(Box::new(inner), Some(index))
                }
            }
            '[' => self.class(),
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '\\' => match self.peek() {
                Some('b') => {
                    self.at += 1;
                    Node::Boundary(true)
                }
                Some('B') => {
                    self.at += 1;
                    Node::Boundary(false)
                }
                _ => match self.escape_item() {
                    Item::Ch(c) => Node::Ch(c),
                    item => Node::Class(false, vec![item]),
                },
            },
            c => Node::Ch(c),
        }
    }

    fn class(&mut self) -> Node {
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let c = self.next();
            if c == ']' && !first {
                break;
            }
            first = false;
            let item = if c == '\\' { self.escape_item() } else { Item::Ch(c) };
            if let Item::Ch(lo) = item
                && self.peek() == Some('-')
                && self.chars.get(self.at + 1).is_some_and(|n| *n != ']')
            {
                self.at += 1;
                let hi = match self.next() {
                    '\\' => match self.escape_item() {
                        Item::Ch(h) => h,
                        other => panic!("a range ending in {other:?} is not read"),
                    },
                    h => h,
                };
                items.push(Item::Range(lo, hi));
            } else {
                items.push(item);
            }
        }
        Node::Class(negated, items)
    }
}

/// A code point as Java's character classes read one, a lone surrogate among them: what a look behind sees in the
/// middle of a pair.
fn ascii(cp: u32, f: fn(char) -> bool) -> bool {
    char::from_u32(cp).is_some_and(f)
}

fn fold(cp: u32) -> u32 {
    lowercase_code_point(uppercase_code_point(cp))
}

impl Item {
    fn has(&self, c: u32) -> bool {
        match *self {
            Item::Ch(x) => u32::from(x) == c,
            Item::Range(lo, hi) => u32::from(lo) <= c && c <= u32::from(hi),
            Item::Digit(yes) => ascii(c, |c| c.is_ascii_digit()) == yes,
            Item::Space(yes) => ascii(c, is_space) == yes,
            Item::Word(yes) => ascii(c, is_word) == yes,
            Item::Letter(yes) => super::is_letter_code_point(c) == yes,
            Item::Number(yes) => super::is_number_code_point(c) == yes,
        }
    }

    /// With case folded: a literal or a range holds `c` when it holds `c`, its upper case or its lower case.
    fn has_folded(&self, c: u32) -> bool {
        match *self {
            Item::Ch(x) => fold(u32::from(x)) == fold(c),
            Item::Range(..) => self.has(c) || self.has(uppercase_code_point(c)) || self.has(lowercase_code_point(c)),
            _ => self.has(c),
        }
    }
}

/// `Character.codePointBefore` as a one-character look behind sees it: the character before, or the low half of a
/// pair, which Java's look behind steps back into.
fn unit_before(c: char) -> u32 {
    let cp = u32::from(c);
    if cp > 0xFFFF { 0xDC00 + ((cp - 0x1_0000) & 0x3FF) } else { cp }
}

/// The one character `n` is, through a sequence of one and a group that captures nothing.
fn single(n: &Node) -> Option<&Node> {
    match n {
        Node::Ch(_) | Node::Any | Node::Class(..) => Some(n),
        Node::Concat(list) if list.len() == 1 => single(&list[0]),
        Node::Group(inner, None) => single(inner),
        _ => None,
    }
}

/// Java's word boundary's word: an ASCII word character, or a non-spacing mark on one, as `Bound.check` reads it.
fn word_at(text: &[char], i: usize) -> bool {
    let c = text[i];
    if is_word(c) {
        return true;
    }
    if !super::is_non_spacing_mark(u32::from(c)) {
        return false;
    }
    // `hasBaseCharacter`: back over the marks to a letter or digit.
    for x in (0..=i).rev() {
        let cp = u32::from(text[x]);
        if super::is_letter_code_point(cp) || u16::try_from(cp).is_ok_and(super::is_digit) {
            return true;
        }
        if !super::is_non_spacing_mark(cp) {
            return false;
        }
    }
    false
}

/// A slot nothing is noted in.
const NOWHERE: usize = usize::MAX;

/// Writes a pattern's steps.
struct Compiler {
    slots: usize,
}

impl Compiler {
    fn slot(&mut self) -> usize {
        self.slots += 1;
        self.slots - 1
    }

    fn write(&mut self, n: Node, ops: &mut Vec<Op>) {
        match n {
            Node::Ch(_) | Node::Any | Node::Class(..) => ops.push(Op::One(n)),
            Node::Start => ops.push(Op::Start),
            Node::End => ops.push(Op::End),
            Node::Boundary(yes) => ops.push(Op::Boundary(yes)),
            Node::Concat(list) => list.into_iter().for_each(|n| self.write(n, ops)),
            Node::Alt(alts) => {
                let last = alts.len() - 1;
                let mut ends = Vec::new();
                for (i, a) in alts.into_iter().enumerate() {
                    let split = ops.len();
                    if i < last {
                        ops.push(Op::Split(0));
                    }
                    self.write(a, ops);
                    if i < last {
                        ends.push(ops.len());
                        ops.push(Op::Jump(0));
                        ops[split] = Op::Split(ops.len());
                    }
                }
                for end in ends {
                    ops[end] = Op::Jump(ops.len());
                }
            }
            Node::Group(inner, None) => self.write(*inner, ops),
            Node::Group(inner, Some(index)) => {
                let from = self.slot();
                ops.push(Op::Note(from));
                self.write(*inner, ops);
                ops.push(Op::Close(index, from));
            }
            Node::Repeat(inner, min, max, greedy) => {
                let max = max.unwrap_or(usize::MAX);
                if let Some(one) = single(&inner) {
                    ops.push(Op::Span(one.clone(), min, max, greedy));
                    return;
                }
                let (count, from) = (self.slot(), self.slot());
                ops.push(Op::Enter(count));
                let head = ops.len();
                let turns = Turns { count, min, max, greedy, exit: 0 };
                ops.push(Op::Loop(turns));
                ops.push(Op::Note(from));
                self.write(*inner, ops);
                ops.push(Op::Again { count, from, head });
                ops[head] = Op::Loop(Turns { exit: ops.len(), ..turns });
            }
            Node::Look(inner, ahead, negate) => {
                let one = if ahead { None } else { single(&inner).cloned() };
                let width = width(&inner);
                let mut within = Vec::new();
                self.write(*inner, &mut within);
                ops.push(Op::Look { ops: within, one, width, ahead, negate });
            }
        }
    }
}

/// Where a match may still be tried another way.
enum Way {
    /// On from a step, at a place.
    Step(usize, usize),
    /// Fewer characters of a greedy [`Op::Span`] at a step, from where it began, and then on.
    Less { at: usize, from: usize, taken: usize },
    /// One more character than those taken by one that takes as few as it may.
    More { at: usize, from: usize, taken: usize },
}

/// One attempt at a match: what its slots hold (each group's two ends first), and what they held before, to put back.
struct Attempt {
    slots: Vec<usize>,
    before: Vec<(usize, usize)>,
    /// A list of places to try again, empty and kept for the next match, so that a search asks for no memory at each place.
    spare: Vec<(Way, usize)>,
}

impl Attempt {
    fn note(&mut self, slot: usize, value: usize) {
        self.before.push((slot, self.slots[slot]));
        self.slots[slot] = value;
    }

    fn put_back(&mut self, to: usize) {
        while self.before.len() > to {
            if let Some((slot, value)) = self.before.pop() {
                self.slots[slot] = value;
            }
        }
    }
}

/// The fewest and the most code points `n` takes; none when it has no most.
fn width(n: &Node) -> Option<(usize, usize)> {
    match n {
        Node::Ch(_) | Node::Any | Node::Class(..) => Some((1, 1)),
        Node::Start | Node::End | Node::Boundary(_) | Node::Look(..) => Some((0, 0)),
        Node::Group(inner, _) => width(inner),
        Node::Concat(list) => list.iter().try_fold((0, 0), |(a, b), n| width(n).map(|(x, y)| (a + x, b + y))),
        Node::Alt(alts) => {
            alts.iter().try_fold((usize::MAX, 0), |(a, b), n| width(n).map(|(x, y)| (a.min(x), b.max(y))))
        }
        Node::Repeat(inner, min, max, _) => {
            let (x, y) = width(inner)?;
            Some((x * min, y * (*max)?))
        }
    }
}

struct Run<'a> {
    text: &'a [char],
    icase: bool,
    ascii: bool,
    multiline: bool,
}

impl Run<'_> {
    fn one(&self, n: &Node, c: u32) -> bool {
        match n {
            Node::Ch(x) => {
                if self.icase {
                    fold(u32::from(*x)) == fold(c)
                } else if self.ascii {
                    char::from_u32(c).is_some_and(|c| c.eq_ignore_ascii_case(x))
                } else {
                    u32::from(*x) == c
                }
            }
            Node::Any => !ascii(c, is_terminator),
            Node::Class(negated, items) => {
                let either = |i: &Item| {
                    let both = char::from_u32(c).filter(|_| self.ascii);
                    i.has(c)
                        || both.is_some_and(|c| {
                            i.has(c.to_ascii_lowercase().into()) || i.has(c.to_ascii_uppercase().into())
                        })
                };
                let inside = items.iter().any(|i| if self.icase { i.has_folded(c) } else { either(i) });
                inside != *negated
            }
            _ => false,
        }
    }

    fn end_at(&self, pos: usize) -> bool {
        let t = self.text;
        if pos == t.len() {
            return true;
        }
        let c = t[pos];
        if !is_terminator(c) || (c == '\n' && pos > 0 && t[pos - 1] == '\r') {
            return false;
        }
        if self.multiline {
            return true;
        }
        let rest = t.len() - pos;
        rest == 1 || (rest == 2 && c == '\r' && t[pos + 1] == '\n')
    }

    fn start_at(&self, pos: usize) -> bool {
        if pos == 0 {
            return true;
        }
        if !self.multiline || pos == self.text.len() {
            return false;
        }
        let prev = self.text[pos - 1];
        is_terminator(prev) && !(prev == '\r' && self.text[pos] == '\n')
    }

    /// Whether a look is met at `pos`. A group closed inside one that looks ahead and is met stays closed.
    fn look(&self, op: &Op, pos: usize, now: &mut Attempt) -> bool {
        let Op::Look { ops, one, width, ahead, negate } = op else { return false };
        let held = now.before.len();
        let found = if *ahead {
            self.go(ops, pos, None, now).is_some()
        } else if let Some(one) = one {
            // One character back in UTF-16 units, as Java steps: into the low half of a pair before it.
            pos > 0 && self.one(one, unit_before(self.text[pos - 1]))
        } else {
            let (least, most) = width.unwrap_or((0, pos));
            (pos.saturating_sub(most)..=pos.saturating_sub(least)).rev().any(|from| {
                let met = self.go(ops, from, Some(pos), now).is_some();
                now.put_back(held);
                met
            })
        };
        if *negate || !found {
            now.put_back(held);
        }
        found != *negate
    }

    /// Where a match of `ops` from `pos` ends, at `until` when it must end there; what it noted stays in `now`.
    fn go(&self, ops: &[Op], pos: usize, until: Option<usize>, now: &mut Attempt) -> Option<usize> {
        let mut ways = std::mem::take(&mut now.spare);
        let end = self.steps(ops, pos, until, now, &mut ways);
        ways.clear();
        now.spare = ways;
        end
    }

    /// The step and the place of the last way that goes on, and what was noted since put back; none when all are tried.
    fn back(&self, ops: &[Op], now: &mut Attempt, ways: &mut Vec<(Way, usize)>) -> Option<(usize, usize)> {
        loop {
            let (way, held) = ways.pop()?;
            now.put_back(held);
            match way {
                Way::Step(step, place) => return Some((step, place)),
                Way::Less { at, from, taken } => {
                    if matches!(ops.get(at), Some(Op::Span(_, min, ..)) if taken > *min) {
                        ways.push((Way::Less { at, from, taken: taken - 1 }, held));
                    }
                    return Some((at + 1, from + taken));
                }
                Way::More { at, from, taken } => {
                    let Some(Op::Span(n, _, max, _)) = ops.get(at) else { continue };
                    if self.text.get(from + taken).is_some_and(|c| self.one(n, u32::from(*c))) {
                        if taken + 1 < *max {
                            ways.push((Way::More { at, from, taken: taken + 1 }, held));
                        }
                        return Some((at + 1, from + taken + 1));
                    }
                }
            }
        }
    }

    /// [`Self::go`], with `ways` for the places still to try.
    fn steps(
        &self,
        ops: &[Op],
        pos: usize,
        until: Option<usize>,
        now: &mut Attempt,
        ways: &mut Vec<(Way, usize)>,
    ) -> Option<usize> {
        let (mut at, mut pos) = (0, pos);
        loop {
            let on = match ops.get(at) {
                None if until.is_none_or(|end| end == pos) => return Some(pos),
                None => false,
                Some(Op::One(n)) => {
                    let taken = pos < self.text.len() && self.one(n, u32::from(self.text[pos]));
                    pos += usize::from(taken);
                    taken
                }
                Some(Op::Span(n, min, max, greedy)) => {
                    // As few as may be asks for no more than the least; one more is tried when what follows fails.
                    let most = if *greedy { *max } else { *min };
                    let taken = self.text[pos..].iter().take(most).take_while(|c| self.one(n, u32::from(**c))).count();
                    if taken < *min {
                        false
                    } else {
                        if *greedy && taken > *min {
                            ways.push((Way::Less { at, from: pos, taken: taken - 1 }, now.before.len()));
                        } else if !*greedy && taken < *max {
                            ways.push((Way::More { at, from: pos, taken }, now.before.len()));
                        }
                        pos += taken;
                        true
                    }
                }
                Some(Op::Start) => self.start_at(pos),
                Some(Op::End) => self.end_at(pos),
                Some(Op::Boundary(yes)) => {
                    let before = pos > 0 && word_at(self.text, pos - 1);
                    let after = pos < self.text.len() && word_at(self.text, pos);
                    (before != after) == *yes
                }
                Some(Op::Split(other)) => {
                    ways.push((Way::Step(*other, pos), now.before.len()));
                    true
                }
                Some(Op::Jump(to)) => {
                    at = *to;
                    continue;
                }
                Some(Op::Note(slot)) => {
                    now.note(*slot, pos);
                    true
                }
                Some(Op::Close(group, from)) => {
                    now.note(2 * group, now.slots[*from]);
                    now.note(2 * group + 1, pos);
                    true
                }
                Some(Op::Enter(count)) => {
                    now.note(*count, 0);
                    true
                }
                Some(Op::Loop(turns)) => {
                    let done = now.slots[turns.count];
                    if done < turns.min {
                        at += 1;
                        continue;
                    }
                    let (first, then) = if turns.greedy { (at + 1, turns.exit) } else { (turns.exit, at + 1) };
                    if done < turns.max {
                        ways.push((Way::Step(then, pos), now.before.len()));
                        at = first;
                    } else {
                        at = turns.exit;
                    }
                    continue;
                }
                Some(Op::Again { count, from, head }) => {
                    if now.slots[*from] == pos {
                        let Some(Op::Loop(turns)) = ops.get(*head) else { return None };
                        at = turns.exit;
                    } else {
                        now.note(*count, now.slots[*count] + 1);
                        at = *head;
                    }
                    continue;
                }
                Some(look @ Op::Look { .. }) => self.look(look, pos, now),
            };
            if on {
                at += 1;
                continue;
            }
            (at, pos) = self.back(ops, now, ways)?;
        }
    }
}

impl Regex {
    /// `Regex(pattern)`, and with `IGNORE_CASE` (Kotlin's, so Unicode case too).
    pub(crate) fn new(pattern: &str, ignore_case: bool) -> Self {
        let mut multiline = false;
        let (pattern, ascii) = pattern.strip_prefix("(?i)").map_or((pattern, false), |rest| (rest, true));
        let mut parser = Parser { chars: pattern.chars().collect(), at: 0, groups: 0, multiline: &mut multiline };
        let node = parser.alt();
        assert!(parser.at == parser.chars.len(), "the pattern {pattern:?} was not read to its end");
        let groups = parser.groups;
        // Each group's two ends come first, then what the steps note.
        let mut compiler = Compiler { slots: 2 * (groups + 1) };
        let mut ops = Vec::new();
        compiler.write(node, &mut ops);
        Self { ops, slots: compiler.slots, groups, icase: ignore_case, ascii, multiline }
    }

    fn attempt(&self) -> Attempt {
        Attempt { slots: vec![NOWHERE; self.slots], before: Vec::new(), spare: Vec::new() }
    }

    /// The match that starts at code point `start`, ending the text when it must be `whole`. `now` is as it was made, and
    /// is so again when there is no match.
    fn at(&self, text: &[char], start: usize, whole: bool, now: &mut Attempt) -> Option<Found> {
        let run = Run { text, icase: self.icase, ascii: self.ascii, multiline: self.multiline };
        let Some(end) = run.go(&self.ops, start, whole.then_some(text.len()), now) else {
            now.put_back(0);
            return None;
        };
        (now.slots[0], now.slots[1]) = (start, end);
        let group = |i: usize| {
            let (a, b) = (now.slots[2 * i], now.slots[2 * i + 1]);
            if b == NOWHERE { String::new() } else { text[a..b].iter().collect() }
        };
        Some(Found { start, end, groups: (0..=self.groups).map(group).collect() })
    }

    /// `find(text, from)`: the first match at or after code point `from`.
    pub(crate) fn find_in(&self, text: &[char], from: usize) -> Option<Found> {
        let mut now = self.attempt();
        (from..=text.len()).find_map(|s| self.at(text, s, false, &mut now))
    }

    /// `find(text)`.
    pub(crate) fn find(&self, text: &str) -> Option<Found> {
        let chars: Vec<char> = text.chars().collect();
        self.find_in(&chars, 0)
    }

    /// `findAll(text)`: every match, each search from the last one's end, a step on after an empty one.
    pub(crate) fn find_all(&self, text: &str) -> Vec<Found> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let mut from = 0;
        while from <= chars.len() {
            let Some(f) = self.find_in(&chars, from) else { break };
            from = if f.end == f.start { f.end + 1 } else { f.end };
            out.push(f);
        }
        out
    }

    /// `containsMatchIn(text)`.
    pub(crate) fn contains_match_in(&self, text: &str) -> bool {
        self.find(text).is_some()
    }

    /// `matches(text)`: the whole text one match.
    pub(crate) fn matches(&self, text: &str) -> bool {
        self.match_entire(text).is_some()
    }

    /// `matchEntire(text)`: the whole text as one match, with its groups.
    pub(crate) fn match_entire(&self, text: &str) -> Option<Found> {
        let chars: Vec<char> = text.chars().collect();
        self.at(&chars, 0, true, &mut self.attempt())
    }

    /// `matchAt(text, at) != null`: whether a match starts at code point `at`.
    pub(crate) fn matches_at(&self, text: &[char], at: usize) -> bool {
        self.at(text, at, false, &mut self.attempt()).is_some()
    }

    /// `replace(text, replacement)`: every match replaced, `$n` in `replacement` its group's text.
    pub(crate) fn replace(&self, text: &str, replacement: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut last = 0;
        for f in self.find_all(text) {
            out.extend(&chars[last..f.start]);
            let mut r = replacement.chars().peekable();
            while let Some(c) = r.next() {
                if c == '$' {
                    let mut n = String::new();
                    while let Some(d) = r.peek().filter(|d| d.is_ascii_digit()) {
                        n.push(*d);
                        r.next();
                    }
                    out.push_str(f.group(n.parse().unwrap_or(0)));
                } else if c == '\\' {
                    if let Some(next) = r.next() {
                        out.push(next);
                    }
                } else {
                    out.push(c);
                }
            }
            last = f.end;
        }
        out.extend(&chars[last..]);
        out
    }

    /// `replace(text) { … }`: every match replaced by what `with` makes of it.
    pub(crate) fn replace_with(&self, text: &str, with: impl Fn(&Found) -> String) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut last = 0;
        for f in self.find_all(text) {
            out.extend(&chars[last..f.start]);
            out.push_str(&with(&f));
            last = f.end;
        }
        out.extend(&chars[last..]);
        out
    }

    /// `split(text)`: Kotlin's own, which keeps the empty pieces at either end.
    pub(crate) fn split(&self, text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let mut last = 0;
        for f in self.find_all(text) {
            out.push(chars[last..f.start].iter().collect());
            last = f.end;
        }
        out.push(chars[last..].iter().collect());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model that is stuck writes `---|` until it is stopped, and each column was a call inside the last one's: at a few
    /// hundred the stack ran out, which no caller can catch.
    #[test]
    fn a_long_row_of_columns_takes_no_stack() {
        let small = std::thread::Builder::new().stack_size(512 * 1024).spawn(|| {
            let rule = Regex::new(r"^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$", false);
            let row = format!("|{}", "---|".repeat(100_000));
            assert!(rule.matches(&row));
            assert!(!rule.matches(&format!("{row}x")));
            let number = Regex::new(r"\d+(?:[.,]\d+)*", false);
            let many = "1,".repeat(100_000);
            assert_eq!(number.find(&many).map(|f| f.end), Some(199_999));
        });
        small.expect("a thread").join().expect("read to its end");
    }

    /// A page of many short references was counted to its end at each one.
    #[test]
    fn what_takes_as_few_as_it_may_looks_no_further() {
        let reference = Regex::new(r"<ref\b[^>]*>[\s\S]*?</ref\s*>", true);
        let page = "a<ref name=\"q\">s</ref>\n".repeat(20_000);
        let from = std::time::Instant::now();
        assert_eq!(reference.find_all(&page).len(), 20_000);
        assert!(from.elapsed().as_secs() < 20, "{:?}", from.elapsed());
        let groups = |pattern: &str, text: &str| Regex::new(pattern, false).find(text).map(|f| f.groups.join("|"));
        assert_eq!(groups("(a+?)(a{2,3}?)b", "aaaaaab").as_deref(), Some("aaaaaab|aaa|aaa"));
        assert_eq!(groups("x(.??)(.{1,2}?)$", "xab").as_deref(), Some("xab||ab"));
        assert_eq!(groups("x(.{2,3}?)y", "xay"), None);
    }

    #[test]
    fn a_loop_gives_back_what_it_took_and_keeps_its_last_turn() {
        let groups = |pattern: &str, text: &str| Regex::new(pattern, false).find(text).map(|f| f.groups);
        let said = |list: &[&str]| Some(list.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(groups("(a|ab)(c|bcd)*(d*)", "abcd"), said(&["abcd", "a", "bcd", ""]));
        assert_eq!(groups("(?:(a)|b)*", "ab"), said(&["ab", "a"]));
        assert_eq!(groups("(ab??){2,3}?c", "aababc"), said(&["aababc", "ab"]));
        assert_eq!(groups("(?=(a+))a*b\\w", "aabx"), said(&["aabx", "aa"]));
        assert_eq!(groups("(?<!a)(b)(?!c)", "abbcb"), said(&["b", "b"]));
    }

    /// A turn that takes nothing is the loop's last, however many it asked for: as JDK 21 answers each of these.
    #[test]
    fn a_turn_that_takes_nothing_ends_its_loop_and_what_follows_goes_on() {
        for (pattern, text, groups) in [
            (r"(c{0,3})*", "cc", &["cc", ""][..]),
            (r"(?:a??)*", "a", &[""][..]),
            (r"(a?)*b", "aab", &["aab", ""][..]),
            (r"(a?){2,4}", "a", &["a", ""][..]),
            (r"(a??){2,3}b", "aab", &["aab", ""][..]),
            (r"(|a)*", "aa", &["", ""][..]),
            (r"(|a)+", "aa", &["", ""][..]),
            (r"(a|b?)*c", "abc", &["abc", ""][..]),
            (r"(?:(a)|(b?))*", "ab", &["ab", "a", ""][..]),
            (r"(a*)+", "aa", &["aa", ""][..]),
            (r"(a*)*?b", "aab", &["aab", "aa"][..]),
            (r"(?:a|()){3}", "aa", &["aa", ""][..]),
            (r"(a?){3}b", "aab", &["aab", ""][..]),
        ] {
            let found = Regex::new(pattern, false).find(text).expect(pattern);
            assert_eq!(found.groups, groups, "{pattern} on {text}");
        }
    }
}
