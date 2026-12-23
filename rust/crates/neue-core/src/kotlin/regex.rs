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

/// A compiled pattern.
#[derive(Debug, Clone)]
pub(crate) struct Regex {
    node: Node,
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

type Caps = Vec<Option<(usize, usize)>>;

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

    fn go(&self, n: &Node, pos: usize, caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        match n {
            Node::Ch(_) | Node::Any | Node::Class(..) => {
                pos < self.text.len() && self.one(n, u32::from(self.text[pos])) && k(pos + 1, caps)
            }
            Node::Start => self.start_at(pos) && k(pos, caps),
            Node::End => self.end_at(pos) && k(pos, caps),
            Node::Boundary(yes) => {
                let before = pos > 0 && word_at(self.text, pos - 1);
                let after = pos < self.text.len() && word_at(self.text, pos);
                ((before != after) == *yes) && k(pos, caps)
            }
            Node::Concat(list) => self.seq(list, pos, caps, k),
            Node::Alt(alts) => {
                for a in alts {
                    let saved = caps.clone();
                    if self.go(a, pos, caps, k) {
                        return true;
                    }
                    *caps = saved;
                }
                false
            }
            Node::Group(inner, index) => match index {
                None => self.go(inner, pos, caps, k),
                Some(i) => {
                    let i = *i;
                    self.go(inner, pos, caps, &mut |p, c: &mut Caps| {
                        let old = c[i];
                        c[i] = Some((pos, p));
                        if k(p, c) {
                            true
                        } else {
                            c[i] = old;
                            false
                        }
                    })
                }
            },
            Node::Repeat(inner, min, max, greedy) => self.repeat(inner, *min, *max, *greedy, 0, pos, caps, k),
            Node::Look(inner, ahead, negate) => {
                let mut trial = caps.clone();
                let found = if *ahead {
                    self.go(inner, pos, &mut trial, &mut |_, _| true)
                } else if let Some(one) = single(inner) {
                    // One character back in UTF-16 units, as Java steps: into the low half of a pair before it.
                    pos > 0 && self.one(one, unit_before(self.text[pos - 1]))
                } else {
                    let (least, most) = width(inner).unwrap_or((0, pos));
                    let lowest = pos.saturating_sub(most);
                    (lowest..=pos.saturating_sub(least)).rev().any(|from| {
                        let mut t = caps.clone();
                        self.go(inner, from, &mut t, &mut |p, _| p == pos)
                    })
                };
                if found == *negate {
                    return false;
                }
                if !*negate && *ahead {
                    *caps = trial;
                }
                k(pos, caps)
            }
        }
    }

    fn seq(&self, list: &[Node], pos: usize, caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        match list.split_first() {
            None => k(pos, caps),
            Some((head, rest)) => self.go(head, pos, caps, &mut |p, c| self.seq(rest, p, c, k)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeat(
        &self,
        inner: &Node,
        min: usize,
        max: Option<usize>,
        greedy: bool,
        count: usize,
        pos: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        if matches!(inner, Node::Ch(_) | Node::Any | Node::Class(..)) {
            // One character a time: counted, then given back one by one, with no recursion for each.
            let most = max.unwrap_or(usize::MAX);
            let mut n = 0;
            while n < most && pos + n < self.text.len() && self.one(inner, u32::from(self.text[pos + n])) {
                n += 1;
            }
            if n < min {
                return false;
            }
            let saved = caps.clone();
            let mut tries: Box<dyn Iterator<Item = usize>> =
                if greedy { Box::new((min..=n).rev()) } else { Box::new(min..=n) };
            return tries.any(|j| {
                caps.clone_from(&saved);
                k(pos + j, caps)
            });
        }
        let more = max.is_none_or(|m| count < m);
        let again = |c: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool| {
            more && self.go(inner, pos, c, &mut |p, c2| {
                // An iteration that took nothing ends the loop, as Java's does.
                p != pos && self.repeat(inner, min, max, greedy, count + 1, p, c2, k)
            })
        };
        if count < min {
            return more
                && self.go(inner, pos, caps, &mut |p, c2| self.repeat(inner, min, max, greedy, count + 1, p, c2, k));
        }
        if greedy {
            let saved = caps.clone();
            if again(caps, k) {
                return true;
            }
            *caps = saved;
            k(pos, caps)
        } else {
            let saved = caps.clone();
            if k(pos, caps) {
                return true;
            }
            *caps = saved;
            again(caps, k)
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
        Self { node, groups, icase: ignore_case, ascii, multiline }
    }

    fn at(&self, text: &[char], start: usize) -> Option<Found> {
        let run = Run { text, icase: self.icase, ascii: self.ascii, multiline: self.multiline };
        let mut caps: Caps = vec![None; self.groups + 1];
        let mut end = None;
        let mut taken: Caps = Vec::new();
        if run.go(&self.node, start, &mut caps, &mut |p, c| {
            end = Some(p);
            taken.clone_from(c);
            true
        }) {
            let end = end?;
            taken[0] = Some((start, end));
            let groups =
                taken.iter().map(|g| g.map_or_else(String::new, |(a, b)| text[a..b].iter().collect())).collect();
            Some(Found { start, end, groups })
        } else {
            None
        }
    }

    /// `find(text, from)`: the first match at or after code point `from`.
    pub(crate) fn find_in(&self, text: &[char], from: usize) -> Option<Found> {
        (from..=text.len()).find_map(|s| self.at(text, s))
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
        let chars: Vec<char> = text.chars().collect();
        let run = Run { text: &chars, icase: self.icase, ascii: self.ascii, multiline: self.multiline };
        let mut caps: Caps = vec![None; self.groups + 1];
        run.go(&self.node, 0, &mut caps, &mut |p, _| p == chars.len())
    }

    /// `matchEntire(text)`: the whole text as one match, with its groups.
    pub(crate) fn match_entire(&self, text: &str) -> Option<Found> {
        let chars: Vec<char> = text.chars().collect();
        let run = Run { text: &chars, icase: self.icase, ascii: self.ascii, multiline: self.multiline };
        let mut caps: Caps = vec![None; self.groups + 1];
        let mut taken: Caps = Vec::new();
        if !run.go(&self.node, 0, &mut caps, &mut |p, c| {
            taken.clone_from(c);
            p == chars.len()
        }) {
            return None;
        }
        *taken.first_mut()? = Some((0, chars.len()));
        let groups = taken.iter().map(|g| g.map_or_else(String::new, |(a, b)| chars[a..b].iter().collect())).collect();
        Some(Found { start: 0, end: chars.len(), groups })
    }

    /// `matchAt(text, at) != null`: whether a match starts at code point `at`.
    pub(crate) fn matches_at(&self, text: &[char], at: usize) -> bool {
        self.at(text, at).is_some()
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
