//! Whose a control is that is called like its neighbours. A list of things with a Keep and an Undo each says `Keep` as often as it has things:
//! seen, each stands by its own; to somebody who goes from control to control by the keys they are one. So each is told with the words it
//! stands by.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::layout::{Placed, Property, Seen};
use crate::reader::{Does, Said, plain};

/// How many letters of what it stands by a control is told with: a title is that, and of a sentence its beginning.
const MOST: usize = 60;
/// How many where two begin alike for that long.
const LONGER: usize = 140;

/// What is met on the page in the order it is read: words, or a control with what it shows.
enum Met<'a> {
    Words(&'a str),
    Press(Option<&'a str>),
}

/// The page as it is gone through: what is met, and for each control the boxes it stands in, each by what is met from its beginning to its
/// end, the nearest last.
#[derive(Default)]
struct Walk<'a> {
    met: Vec<Met<'a>>,
    boxes: Vec<Range<usize>>,
    stands: BTreeMap<&'a str, (usize, Vec<usize>)>,
}

fn presses(placed: &Placed) -> bool {
    placed.press.as_ref().is_some_and(|press| !press.holds() && !press.hands) || placed.children.iter().any(presses)
}

/// The first words a control shows, or that are written in it.
fn shows(placed: &Placed) -> Option<&str> {
    if !matches!(placed.seen(), Seen::Drawn(_)) {
        return None;
    }
    let read = placed.reads.iter().map(|(_, words)| words.as_str()).find(|words| is_words(words));
    if read.is_some() || placed.silent {
        return read;
    }
    let own = placed.text.as_deref().filter(|words| is_words(words));
    own.or_else(|| placed.children.iter().find_map(shows))
}

/// Whether it is more than a sign or a number.
fn is_words(words: &str) -> bool {
    words.chars().filter(|c| c.is_alphabetic()).count() > 1
}

impl<'a> Walk<'a> {
    fn goes(&mut self, placed: &'a Placed, round: &mut Vec<usize>) {
        if !matches!(placed.seen(), Seen::Drawn(_)) {
            return;
        }
        if let Some(press) = placed.press.as_ref().filter(|press| !press.holds() && !press.hands && !press.dragged) {
            self.stands.insert(&press.name, (self.met.len(), round.clone()));
            // Its words are its name, but for a row's, which are also what the controls in it stand by.
            if !placed.children.iter().any(presses) {
                self.met.push(Met::Press(shows(placed)));
                return;
            }
            self.met.push(Met::Press(None));
        }
        let own = self.boxes.len();
        self.boxes.push(self.met.len()..self.met.len());
        round.push(own);
        // What is said of a picture, or of a box, where its words are drawn.
        self.met.extend(placed.is.as_ref().and_then(|is| is.name.as_deref()).map(Met::Words));
        let read = placed.reads.iter().filter(|(property, _)| *property != Property::EditableText);
        self.met.extend(read.map(|(_, words)| Met::Words(words)));
        if !placed.silent {
            self.met.extend(placed.text.as_deref().map(Met::Words));
            placed.children.iter().for_each(|child| self.goes(child, round));
        }
        round.pop();
        self.boxes[own].end = self.met.len();
    }

    /// The words met in `of`.
    fn words(&self, of: Range<usize>) -> Vec<&'a str> {
        let words = self.met[of].iter().filter_map(|met| if let Met::Words(words) = met { Some(*words) } else { None });
        words.filter(|words| is_words(words)).collect()
    }

    /// Where the controls `alike` stand, in order.
    fn places(&self, alike: &[&str]) -> Vec<usize> {
        let mut all: Vec<usize> = alike.iter().filter_map(|name| Some(self.stands.get(name)?.0)).collect();
        all.sort_unstable();
        all
    }

    /// The widest box round a control that holds no other of those at `all`.
    fn alone(&self, round: &[usize], all: &[usize]) -> Option<Range<usize>> {
        let holds =
            |own: &Range<usize>| all.partition_point(|at| *at < own.end) - all.partition_point(|at| *at < own.start);
        round.iter().map(|at| &self.boxes[*at]).find(|own| holds(own) <= 1).cloned()
    }

    /// What each of the controls `alike` stands by, the nearest to its beginning first: the words of the widest box that holds it and none of
    /// the others, or where they all stand in one, those that stand before it as far back as the others' do.
    fn by(&self, alike: &[&str]) -> Vec<Vec<&'a str>> {
        let all = self.places(alike);
        let between = || all.windows(2).map(|pair| self.words(pair[0]..pair[1]).len()).min().unwrap_or_default();
        let back = std::cell::OnceCell::new();
        let of = |own: &&str| {
            let Some((at, round)) = self.stands.get(own) else { return Vec::new() };
            let words = self.alone(round, &all).map(|own| self.words(own)).unwrap_or_default();
            let back = if words.is_empty() { *back.get_or_init(between) } else { 0 };
            if back == 0 {
                return words;
            }
            let from = all[..all.partition_point(|before| before < at)].last().copied().unwrap_or_default();
            let before = self.words(from..*at);
            before[before.len().saturating_sub(back)..].to_vec()
        };
        alike.iter().map(of).collect()
    }

    /// What the first control beside each of `alike` shows, where no two of those show the same: a row that is a switch by its own name and what
    /// is done to it.
    fn beside(&self, alike: &[&str], called: &str) -> Option<Vec<String>> {
        let all = self.places(alike);
        let each = alike.iter().map(|own| {
            let (_, round) = self.stands.get(own)?;
            let shown = self.met[self.alone(round, &all)?].iter();
            let mut shown = shown.filter_map(|met| if let Met::Press(shown) = met { *shown } else { None });
            shown.find(|words| *words != called).map(|words| short(words, MOST))
        });
        let each: Vec<String> = each.collect::<Option<_>>()?;
        (kinds(&each) == each.len()).then_some(each)
    }

    /// What each of `alike` is told with, where anything tells them apart.
    fn apart(&self, alike: &[&str], called: &str) -> Option<Vec<String>> {
        apart(&self.by(alike)).or_else(|| self.beside(alike, called))
    }
}

/// How many of `of` say another thing.
fn kinds(of: &[String]) -> usize {
    of.iter().collect::<BTreeSet<_>>().len()
}

/// Of what each of several stands by, one each: the first place at which most of them say another thing, whole words of it, and after it a second
/// where some are still alike and that tells them apart. None where nothing does.
fn apart(by: &[Vec<&str>]) -> Option<Vec<String>> {
    let places = by.iter().map(Vec::len).max().unwrap_or_default();
    let all: Vec<Vec<String>> = (0..places)
        .flat_map(|at| [(at, MOST), (at, LONGER)])
        .map(|(at, most)| by.iter().map(|words| words.get(at).map_or_else(String::new, |w| short(w, most))).collect())
        .collect();
    let mut told = vec![String::new(); by.len()];
    for _ in 0..2 {
        let joined = |next: &Vec<String>| -> Vec<String> {
            let both = told.iter().zip(next).map(|(had, more)| [had, more].map(String::as_str));
            both.map(|both| both.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ")).collect()
        };
        // The first of those that tell the most apart.
        let best = all.iter().map(joined).fold(
            told.clone(),
            |best, next| {
                if kinds(&next) > kinds(&best) { next } else { best }
            },
        );
        told = best;
    }
    (kinds(&told) > 1).then_some(told)
}

/// The beginning of `words`, whole words of it.
fn short(words: &str, most: usize) -> String {
    let words = plain(words.lines().next().unwrap_or_default());
    let Some((cut, _)) = words.char_indices().nth(most) else {
        return words.trim_end_matches([':', '.', ',']).to_string();
    };
    let whole = words[..cut].rfind(' ').unwrap_or(cut);
    words[..whole].trim_end_matches([':', '.', ',', ';']).to_string()
}

/// The same with every control in `said` told as `told` has it, by the name of its press.
fn named(said: &mut Said, told: &BTreeMap<String, String>) {
    if let Does::Press(name) = &said.does
        && let Some(by) = told.get(name)
    {
        said.name = format!("{}, {by}", said.name);
    }
    said.inside.iter_mut().for_each(|inner| named(inner, told));
}

/// The controls of `page` that are called the same, by that name: the ones of one list, whose presses begin alike. Two of other places that
/// say one word are other things (the bar's Undo, and a note's).
fn alike(page: &Said) -> Vec<(&str, Vec<&str>)> {
    let mut alike = BTreeMap::<(String, &str, &str), Vec<&str>>::new();
    for said in page.all() {
        if let Does::Press(name) = &said.does {
            let of = name.split(':').next().unwrap_or_default();
            alike.entry((format!("{:?}", said.what), &said.name, of)).or_default().push(name);
        }
    }
    // One press in two places is one thing.
    alike.retain(|_, of| of.iter().collect::<BTreeSet<_>>().len() > 1);
    alike.into_iter().map(|((_, called, _), of)| (called, of)).collect()
}

/// `page`, of which `placed` is what is drawn, with each control that is called like another told with what it stands by. One whose name was
/// given to it for the ear alone ([`crate::press::Press::called`]) keeps that.
pub(crate) fn tells(page: &mut Said, placed: &Placed) {
    let alike = alike(page);
    if alike.is_empty() {
        return;
    }
    let mut walk = Walk::default();
    walk.goes(placed, &mut Vec::new());
    let presses = placed.presses();
    let given: BTreeSet<&str> =
        presses.iter().filter(|(press, _)| press.called.is_some()).map(|(press, _)| press.name.as_str()).collect();
    let mut told = BTreeMap::new();
    for (called, names) in alike {
        let Some(by) = walk.apart(&names, called) else { continue };
        for (own, by) in names.into_iter().zip(by) {
            if by != called && !by.is_empty() && !given.contains(own) {
                told.insert(own.to_string(), by);
            }
        }
    }
    named(page, &told);
}

/// The controls that are still called the same though what they stand by differs, or that stand by nothing: each name, and the presses. One that
/// says which of how many it is is told apart by that. Where two rows say the very same, as two decks of one name do, nothing could tell them apart for the eye either.
pub(crate) fn unsaid(page: &Said, placed: &Placed) -> Vec<(String, Vec<String>)> {
    let alike = alike(page);
    if alike.is_empty() {
        return Vec::new();
    }
    let mut walk = Walk::default();
    walk.goes(placed, &mut Vec::new());
    let listed: BTreeMap<&str, (usize, usize)> = page
        .all()
        .into_iter()
        .filter_map(|said| {
            let Does::Press(name) = &said.does else { return None };
            Some((name.as_str(), said.place?))
        })
        .collect();
    let placed =
        |names: &[&str]| names.iter().filter_map(|name| listed.get(name)).collect::<BTreeSet<_>>().len() == names.len();
    let nothing = |(_, names): &(&str, Vec<&str>)| {
        let by: BTreeSet<Vec<&str>> = walk.by(names).into_iter().collect();
        by.len() > 1 || by.iter().any(Vec::is_empty)
    };
    let left = alike.into_iter().filter(|(_, names)| !placed(names)).filter(nothing);
    left.map(|(called, names)| (called.to_string(), names.into_iter().map(str::to_string).collect())).collect()
}
