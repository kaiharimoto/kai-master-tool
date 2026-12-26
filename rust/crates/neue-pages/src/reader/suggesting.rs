//! Editor Suggestions drawn (`BookSuggestionsUi.kt`): the strip under the bar, the outline in the contents' place, what stands
//! under a block or beside it, and a suggestion with its thread. Every control is a word in the guide's own type.

use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::book_suggestions::{
    CHANGE, CLEARED, Comment, DECLINED, DELETE, DONE as MADE, MOVE, OPEN, REOPENED, RETITLE, Suggestion, Target,
    WITHDRAWN, WITHDREW,
};
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::kotlin;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::suggestions::{
    ASK, Asking, BACK, CANCEL, CHOOSE, CLOSE, DONE, DRAFT, FIELD, KEEP, MOVES, NEW, OPENED, OVER, RECORD, SAVE, SAVED,
    Suggestions, WITHDRAW, block, named, words_of,
};
use crate::parts;

/// The suggestions of a guide as they are drawn.
pub struct Marks<'a> {
    /// They.
    pub own: &'a Suggestions,
    /// The guide.
    pub book: &'a GuideBook,
    /// The kit.
    pub kit: &'a Kit,
}

/// `Word`: a control in the guide's own words, with no box; quiet when it cannot be used.
fn word(kit: &Kit, words: &str, enabled: bool, name: impl Into<String>) -> Node {
    let word = Node::stack((Bias::START, Bias::CENTER), vec![kit.label(words, !enabled)]);
    let tall = Modifier::Height(kit.px(book_grid::LINE));
    let press = Modifier::Press(Press::new(name).caption(words));
    word.outside(if enabled { vec![press, tall] } else { vec![tall] })
}

impl Marks<'_> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn word(&self, words: &str, name: impl Into<String>) -> Node {
        word(self.kit, words, true, name)
    }

    fn words(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    fn row(&self, words: Vec<Node>) -> Node {
        Node::row(self.px(16.0), Bias::START, words)
    }

    fn column(&self, gap: f32, column: Vec<Node>) -> Node {
        Node::column(self.px(gap), Bias::START, column).with(Modifier::FillMaxWidth)
    }

    /// A field of one line for the words of `asking`.
    fn field(&self, asking: &Asking, hint: &str) -> Node {
        let name = format!("{FIELD}{}", asking.key);
        let (said, caret) = parts::written(self.own.writing.as_ref(), &name, &asking.text);
        let field = self.kit.field_typed(said, None, hint, caret, None);
        field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(&name))]).named(name)
    }

    fn keep(&self, asking: &Asking) -> Node {
        word(self.kit, "Keep", Suggestions::may_keep(asking), format!("{KEEP}{}", asking.key))
    }

    fn cancel(&self, asking: &Asking) -> Node {
        self.word("Cancel", format!("{CANCEL}{}", asking.key))
    }

    /// Where the block called `id` is.
    pub fn target(&self, id: &str) -> Option<Target> {
        for chapter in &self.book.chapters {
            for section in &chapter.sections {
                if section.blocks.0.iter().any(|b| b.id() == id) {
                    let (chapter, section) = (chapter.id.clone(), section.id.clone());
                    return Some(Target { chapter, section, block: id.to_string() });
                }
            }
        }
        None
    }

    /// `SuggestionsStrip`: the pass worked in and what of it is open, the others, and that nothing here tells anyone.
    pub fn strip(&self, writer: &str) -> Node {
        let (own, kit) = (self.own, self.kit);
        let pass = own.doc.pass(&own.pass);
        let renaming = own.asked("pass");
        let flow = |row: Vec<Node>| Node::flow_plain(self.px(16.0), self.px(4.0), row).with(Modifier::FillMaxWidth);
        let mut head = vec![kit.label("Editor Suggestions", false)];
        if let Some(pass) = pass.filter(|_| renaming.is_none()) {
            let done = if pass.done { " \u{b7} done" } else { "" };
            head.push(kit.label(&format!("{}{done}", pass.name), false));
            let (open, all) = (own.doc.open(&pass.id).len(), own.doc.in_pass(&pass.id).len());
            head.push(kit.label(&format!("{open} of {all} open"), true));
        }
        if pass.is_some() {
            head.push(self.word("Save", SAVE));
        }
        head.push(self.word("Close", CLOSE));
        let mut column = vec![flow(head)];
        if let Some(asking) = renaming {
            let field = self.field(asking, "The pass's name").weighted(1.0, true);
            let row = Node::row(self.px(16.0), Bias::CENTER, vec![field, self.keep(asking), self.cancel(asking)]);
            column.push(row.with(Modifier::FillMaxWidth));
        }
        let mut passes = Vec::new();
        if let Some(pass) = pass {
            passes.push(self.word("Rename", format!("{ASK}pass")));
            passes.push(self.word(if pass.done { "Not done" } else { "Mark done" }, DONE));
        }
        passes.push(self.word("New pass", NEW));
        let mut others: Vec<_> = own.doc.passes.iter().filter(|p| p.id != own.pass).collect();
        others.sort_by_key(|p| std::cmp::Reverse(p.at));
        passes.extend(others.iter().map(|p| self.word(&format!("Open {}", p.name), format!("{OPENED}{}", p.id))));
        column.push(flow(passes));
        let tells = format!(
            "Nothing here changes the guide or tells anyone: ask {writer}, or Claude, to read the pass when you are ready."
        );
        let line = match pass {
            _ if own.saved > 0 => format!("Saved {}. {tells}", own.clock(own.saved)),
            None => {
                "Rename a title in the outline, comment, move or strike out a part, or suggest a change under a block. \
                     Each is saved as you go, in a pass."
                    .into()
            }
            Some(pass) if own.doc.finished(&pass.id) => {
                format!("Nothing open in {}: every suggestion is cleared or withdrawn. Saved as you go.", pass.name)
            }
            Some(_) => format!("Saved as you go. {tells}"),
        };
        column.push(self.words(&line));
        let (across, down) = (self.px(16.0), self.px(8.0));
        Node::column(self.px(4.0), Bias::START, column)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)])
    }

    /// `SuggestOutline`: each chapter and its sections, in the order this pass would have them.
    pub fn outline(&self, wide: bool) -> Node {
        let (own, kit) = (self.own, self.kit);
        let whole = Target::default();
        let (present, wanted) = own.order(self.book, &whole);
        let title = |id: &str| self.book.chapters.iter().find(|c| c.id == id).map(|c| c.title.as_str());
        let mut column = vec![
            kit.label("The outline", false),
            kit.words(
                "Drag a row by its number, or Alt \u{2191} \u{2193} on it, to suggest a new order. Enter renames; C \
                 comments; Delete strikes it out.",
                false,
                true,
            ),
        ];
        let mut rows = Vec::new();
        for (i, id) in wanted.iter().enumerate() {
            let Some(chapter) = self.book.chapters.iter().find(|c| c.id == *id) else { continue };
            let target = Target { chapter: id.clone(), ..Target::default() };
            let number = format!("{:02}", i + 1);
            let (sections, ordered) = own.order(self.book, &target);
            let titled = |id: &str| chapter.sections.iter().find(|s| s.id == id).map(|s| s.title.as_str());
            let mut under = Vec::new();
            for (k, section) in ordered.iter().enumerate() {
                let at = Target { section: section.clone(), ..target.clone() };
                let moved = sections.iter().position(|s| s == section) != Some(k);
                let number = format!("{number}.{}", k + 1);
                under.push(self.part(&at, (&number, titled(section).unwrap_or_default(), moved), Vec::new()));
            }
            let sections = Node::column(0, Bias::START, under);
            let mut under = vec![sections.outside(vec![Modifier::Padding(self.px(24.0), 0, 0, 0)])];
            under.extend(own.moves(&target).into_iter().map(|m| self.entry(m, true, &order_words(&m.order, titled))));
            let moved = present.iter().position(|one| one == id) != Some(i);
            rows.push(self.part(&target, (&number, &chapter.title, moved), under));
        }
        column.push(Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth));
        if wanted != present {
            column.push(Node::space().with(Modifier::Height(self.px(8.0))));
            column.push(kit.label("The order now", true));
            let now = |(i, id): (usize, &String)| {
                kit.label(&format!("{:02}  {}", i + 1, title(id).unwrap_or_default()), true)
            };
            column.extend(present.iter().enumerate().map(now));
        }
        column.extend(own.moves(&whole).into_iter().map(|m| self.entry(m, true, &order_words(&m.order, title))));
        column.extend(self.record());
        if !wide {
            column.push(Node::space().with(Modifier::Height(self.px(8.0))));
        }
        self.column(8.0, column)
    }

    /// `PassRecord`: what cleared and what was withdrawn, folded.
    fn record(&self) -> Option<Node> {
        let own = self.own;
        let pass = own.doc.pass(&own.pass)?;
        let mut record = own.doc.in_pass(&pass.id);
        record.retain(|s| s.state != OPEN);
        record.sort_by_key(|s| std::cmp::Reverse(s.state_at));
        if record.is_empty() {
            return None;
        }
        let cleared = record.iter().filter(|s| s.state == CLEARED).count();
        let counts = [("Cleared", cleared), ("Withdrawn", record.len() - cleared)];
        let counts = counts.iter().filter(|(_, n)| *n > 0).map(|(what, n)| format!("{what} \u{b7} {n}"));
        let words = counts.collect::<Vec<_>>().join("   ");
        let fold = if own.record { "  (fold)" } else { "" };
        let mut column = vec![self.word(&format!("{words}{fold}"), RECORD)];
        if own.record {
            column.extend(record.into_iter().map(|s| self.entry(s, true, "")));
        } else {
            let words = "Cleared when the writer's change is in the guide. Open it to read one again or reopen it.";
            column.push(self.kit.words(words, false, true));
        }
        Some(self.column(4.0, column).with(Modifier::Padding(0, self.px(8.0), 0, 0)))
    }

    /// `OutlinePart`: a chapter or a section, by its number and title, with what is suggested of it and what can be.
    fn part(&self, target: &Target, (number, title, moved): (&str, &str, bool), under: Vec<Node>) -> Node {
        let (own, kit) = (self.own, self.kit);
        let name = named(target);
        let of = |what: &str| own.asked(&format!("{what}|{name}"));
        let struck = own.doc.items.iter().any(|s| s.kind == DELETE && s.target == *target && s.state == OPEN);
        let retitle = own.retitled(target);
        let renaming = of("rename");
        let over = if target.section.is_empty() { "" } else { &target.chapter };
        let grip = Press::new(format!("{MOVES}{over}|{}", target.id())).caption("Drag to move");
        let number = kit.label(&format!("{number}{}", if moved { " \u{b7}" } else { "" }), false);
        let number = number.outside(vec![
            Modifier::Press(grip),
            Modifier::WordsOver,
            Modifier::Padding(0, self.px(4.0), 0, self.px(8.0)),
        ]);
        let mut row = vec![number];
        if let Some(asking) = renaming {
            row.push(self.field(asking, title).weighted(1.0, true));
        } else {
            let words = if retitle.is_some() || struck { kit.struck(title) } else { self.words(title) };
            row.push(words.weighted(1.0, false));
            row.extend(retitle.map(|s| self.words(&format!("\u{2192} {}", s.title))));
        }
        let pad = self.px(4.0);
        let row = Node::row(self.px(12.0), Bias::START, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(self.px(32.0), INFINITY),
            Modifier::Padding(0, pad, 0, pad),
        ]);
        let mut column = vec![row];
        if let Some(asking) = renaming {
            column.push(self.row(vec![self.keep(asking), self.cancel(asking)]));
        } else {
            let asking = of("comment").or_else(|| of(DELETE));
            column.extend(asking.map(|a| self.ask(a, asks(a))));
            let out = (own.hot.contains(&name) || kit.touch) && asking.is_none();
            let mut words = Vec::new();
            if out {
                words.push(self.word("Rename", format!("{ASK}rename|{name}")));
                words.push(self.word("Comment", format!("{ASK}comment|{name}")));
                if !struck {
                    words.push(self.word("Strike out", format!("{ASK}{DELETE}|{name}")));
                }
            }
            column.push(self.ways(words));
        }
        // A title wanted stands beside the old one; it comes here too once anyone has spoken on it.
        let mine = own.on(target.id()).into_iter().filter(|s| s.kind != RETITLE || !s.thread.is_empty());
        column.extend(mine.map(|s| self.entry(s, false, "")));
        column.extend(under);
        let part = Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth);
        part.outside(vec![Modifier::Named(format!("{OVER}{name}"))])
    }

    /// What can be suggested of a part, on more than one line where large letters do not fit.
    fn ways(&self, words: Vec<Node>) -> Node {
        let high = self.px(24.0);
        if !self.kit.large() {
            return self.row(words).outside(vec![Modifier::Height(high)]);
        }
        self.kit.across(self.px(16.0), words).outside(vec![Modifier::HeightIn(high, neue_kit::layout::INFINITY)])
    }

    /// `Ask`: a field for the person's words, with Keep and Cancel.
    fn ask(&self, asking: &Asking, hint: &str) -> Node {
        let key = &asking.key;
        let now = key.strip_prefix("edit|").and_then(|id| self.own.doc.of(id)).map(|s| s.text.as_str());
        let elsewhere = now.filter(|now| *now != asking.base);
        let mut column = vec![self.field(asking, hint)];
        let mut words = Vec::new();
        if let Some(now) = elsewhere {
            column.push(self.kit.label("Saved elsewhere", false));
            column.push(self.words(now));
            words.push(self.word("Use saved", format!("{SAVED}{key}")));
            words.push(self.word("Keep draft", format!("{DRAFT}{key}")));
        } else {
            words.push(self.keep(asking));
        }
        words.push(self.cancel(asking));
        column.push(self.row(words));
        let pad = self.px(4.0);
        self.column(8.0, column).with(Modifier::Padding(0, pad, 0, pad))
    }

    /// `BlockSuggestions`: a block's own, and as the pointer passes, always for a finger, what else can be suggested of it.
    pub fn of_block(&self, target: &Target, indent: i32) -> Node {
        let name = named(target);
        let of = |what: &str| self.own.asked(&format!("{what}|{name}"));
        let mine = self.own.on(target.id());
        let some = !mine.is_empty();
        let mut column: Vec<Node> = mine.into_iter().map(|s| self.entry(s, false, "")).collect();
        if let Some(asking) = of(CHANGE) {
            column.push(self.change(asking, target));
        } else if let Some(asking) = of("comment").or_else(|| of(DELETE)) {
            column.push(self.ask(asking, asks(asking)));
        } else {
            let mut words = Vec::new();
            if some || self.kit.touch || self.own.hot.contains(&name) {
                words.push(self.word("Suggest a change", format!("{ASK}{CHANGE}|{name}")));
                words.push(self.word("Comment", format!("{ASK}comment|{name}")));
                words.push(self.word("Strike out", format!("{ASK}{DELETE}|{name}")));
            }
            column.push(self.ways(words));
        }
        self.column(4.0, column)
            .outside(vec![Modifier::Named(format!("{OVER}{name}")), Modifier::Padding(indent, 0, 0, 0)])
    }

    /// `Change`: the block's words, of which a run may be chosen, and what should change. The run is underlined.
    fn change(&self, asking: &Asking, target: &Target) -> Node {
        let kit = self.kit;
        let words = block(self.book, target).map(words_of).unwrap_or_default();
        let mut column = Vec::new();
        if !kotlin::is_blank(&words) {
            column.push(kit.label("Choose the words it is about (or none, for the whole block)", true));
            let name = format!("{CHOOSE}{}", named(target));
            let field = Press { text: true, ..Press::new(&name) };
            let run = asking.run(&words);
            let typed = kit.typed(&words, None, run);
            column.push(
                typed
                    .outside(vec![
                        Modifier::FillMaxWidth,
                        Modifier::Press(field),
                        Modifier::Editable(words.clone()),
                        Modifier::Silent,
                    ])
                    .named(name),
            );
            let quote = if run.is_some() { asking.quoted.as_str() } else { "" };
            if !kotlin::is_blank(quote) {
                let short = super::cut(quote, 140);
                let more = if short.len() < quote.len() { "\u{2026}" } else { "" };
                column.push(kit.label(&format!("\u{201c}{short}{more}\u{201d}"), false));
            }
        }
        column.push(self.field(asking, "What should change"));
        column.push(self.row(vec![self.keep(asking), self.cancel(asking)]));
        let pad = self.px(4.0);
        self.column(8.0, column).with(Modifier::Padding(0, pad, 0, pad))
    }

    /// `Entry`: a suggestion as it stands, its thread, and what the person can do with it.
    fn entry(&self, sg: &Suggestion, named_by_pass: bool, detail: &str) -> Node {
        let (own, kit) = (self.own, self.kit);
        let open = sg.state == OPEN;
        let kind = match sg.kind.as_str() {
            DELETE => "Strike out".to_string(),
            CHANGE => "Change".to_string(),
            "comment" => "Comment".to_string(),
            RETITLE => format!("Rename to \u{201c}{}\u{201d}", sg.title),
            _ => "Move".to_string(),
        };
        let state = match sg.state.as_str() {
            CLEARED => "cleared",
            WITHDRAWN => "withdrawn",
            _ if sg.declined() => "declined",
            _ => "open",
        };
        let said = sg.thread.iter().filter(|c| !kotlin::is_blank(&c.text)).count();
        let last = sg.last().map_or("null", |last| match last {
            last if !last.writer() => "you",
            last if kotlin::is_blank(&last.name) => "the writer",
            last => &last.name,
        });
        let talk = match said {
            0 => String::new(),
            1 => format!(" \u{b7} 1 comment, last {last}"),
            n => format!(" \u{b7} {n} comments, last {last}"),
        };
        let pass = own.doc.pass(&sg.pass).filter(|_| named_by_pass || sg.pass != own.pass);
        let pass = pass.map(|p| format!(" \u{b7} {}", p.name)).unwrap_or_default();
        let mut column = vec![kit.label(&format!("{kind}{pass} \u{b7} {state}{talk}"), true)];
        if !kotlin::is_blank(detail) {
            column.push(self.words(detail));
        }
        if sg.kind == CHANGE && !kotlin::is_blank(&sg.was) {
            column.push(self.words(&format!("\u{201c}{}\u{201d}", sg.was)));
        }
        let of = |what: &str| own.asked(&format!("{what}|{}", sg.id));
        if let Some(asking) = of("edit") {
            column.push(self.ask(asking, "Your words"));
        } else if !kotlin::is_blank(&sg.text) {
            column.push(self.words(&sg.text));
        }
        column.extend(sg.thread.iter().map(|c| self.line(c)));
        if let Some(asking) = of("reply") {
            column.push(self.ask(asking, "Your reply"));
        } else if let Some(asking) = of("reopen") {
            column.push(self.ask(asking, "What still needs doing (or nothing)"));
        } else {
            let ask = |words: &str, what: &str| self.word(words, format!("{ASK}{what}|{}", sg.id));
            let mut words = vec![ask("Reply", "reply")];
            if !open || sg.declined() {
                words.push(ask("Reopen", "reopen"));
            }
            if open {
                if sg.kind != MOVE && sg.kind != RETITLE && !sg.declined() {
                    words.push(ask("Edit", "edit"));
                }
                words.push(if sg.thread.iter().any(Comment::writer) {
                    self.word("Withdraw", format!("{WITHDRAW}{}", sg.id))
                } else {
                    self.word("Take back", format!("{BACK}{}", sg.id))
                });
            }
            column.push(self.row(words));
        }
        let pad = self.px(4.0);
        self.column(2.0, column).with(Modifier::Padding(0, pad, 0, pad))
    }

    /// `ThreadLine`: who spoke, when, and what they did.
    fn line(&self, c: &Comment) -> Node {
        let signed = c.signed().map(|s| s.words()).filter(|words| !kotlin::is_blank(words));
        let who = if c.writer() { signed.unwrap_or_else(|| "The writer".into()) } else { "You".into() };
        let what = match c.kind.as_str() {
            MADE if kotlin::is_blank(&c.changed) => "done, the change is in the guide".to_string(),
            MADE => format!("done, the change is in the guide ({})", c.changed),
            DECLINED => "declined".to_string(),
            REOPENED => "reopened it".to_string(),
            WITHDREW => "withdrew it".to_string(),
            _ => String::new(),
        };
        let mut head = vec![who, self.own.clock(c.at)];
        head.extend(Some(what).filter(|w| !w.is_empty()));
        let mut column = vec![self.kit.label(&head.join(" \u{b7} "), true)];
        if !kotlin::is_blank(&c.text) {
            column.push(self.words(&c.text));
        }
        Node::column(0, Bias::START, column).with(Modifier::Padding(0, self.px(4.0), 0, 0))
    }

    /// `OrphanSuggestions`: those on parts a rewrite took out, which wait until answered or withdrawn.
    pub fn orphans(&self) -> Option<Node> {
        let mut lost = self.own.doc.orphans(self.book);
        lost.retain(|s| s.state == OPEN);
        if lost.is_empty() {
            return None;
        }
        let mut column = vec![
            self.kit.nu_text(
                "Suggestions on parts rewritten",
                Role::Label,
                self.kit.colors.ink,
                Some(1),
                TextAlign::Left,
            ),
            self.words(
                "The guide was rewritten and these parts are gone. Your suggestions stay until the writer answers them or \
                 you withdraw them.",
            ),
        ];
        column.extend(lost.into_iter().map(|s| self.entry(s, true, "")));
        Some(self.column(8.0, column))
    }
}

/// What the words of `asking` are asked by.
fn asks(asking: &Asking) -> &'static str {
    if asking.key.starts_with(DELETE) { "Why strike it out" } else { "Your comment" }
}

/// `orderWords`: a move's wanted order, by the parts' titles now.
fn order_words<'t>(order: &[String], title: impl Fn(&str) -> Option<&'t str>) -> String {
    let said = order.iter().enumerate().filter_map(|(i, id)| Some(format!("{:02} {}", i + 1, title(id)?)));
    format!("Order wanted: {}", said.collect::<Vec<_>>().join(", "))
}
