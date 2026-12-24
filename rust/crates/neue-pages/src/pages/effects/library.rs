//! Every card the library holds (`EffectsApp.kt`'s `LibrarySection`): its status, its script in words, what asking for it took,
//! and what was found against it, which only the person accepts, with why.

use neue_core::duel::effects::fx_asks;
use neue_core::duel::effects::fx_check::FxFinding;
use neue_core::duel::effects::fx_library::{FxEntry, FxStatus};
use neue_core::kotlin;
use neue_kit::layout::{Bias, Modifier, Node};

use super::{ABOUT, ACCEPT, ACCEPTED, CANCEL, CARD, REPAIR, Sheet, WHY, WITHDRAW};
use crate::effects::coverage::card_art;
use crate::effects::order;
use crate::pages::rows::{List, hash};
use crate::pages::sheet::{OPENS, PLAIN, PRIMARY};

/// What a finding is said with: its kind, its effect and its words.
fn finding(kind: &str, found: &FxFinding) -> String {
    let effect = found.effect.as_ref().map(|effect| format!(" \u{b7} {effect}")).unwrap_or_default();
    format!("{kind}{effect}: {}", found.message)
}

impl Sheet<'_> {
    /// `LibrarySection`.
    pub fn library_section(&self, width: i32) -> Node {
        let e = self.m;
        let rows = e.sorted(self.app);
        let mut parts = vec![self.label("The library")];
        // Why it is not shown is said over it.
        let shut = rows.is_empty() && e.problem.is_some();
        parts.extend((!shut).then(|| {
            self.words(&if rows.is_empty() {
                "No card's effect is written yet. Ask for one above, from a card's Write its effect, or in the chat."
                    .into()
            } else {
                let by = FxStatus::ENTRIES.iter().filter_map(|status| {
                    let n = rows.iter().filter(|row| row.0 == *status).count();
                    (n > 0).then(|| format!("{n} {}", status.words()))
                });
                let n = rows.len();
                format!("{n} card{}: {}", if n == 1 { "" } else { "s" }, by.collect::<Vec<_>>().join(" \u{b7} "))
            })
        }));
        parts.push(self.quiet(
            "One script a card, read by every deck that plays it, in any printing. Everything here is unverified until it \
             is tested against your duels.",
        ));
        let over = e.shelf().over.len();
        if over > 0 {
            parts.push(self.words(&format!("{over} more are past the most the library holds, and are not read.")));
        }
        for name in &e.shelf().unread {
            parts.push(
                self.words(&format!("{name} could not be read. It is left as it is, and nothing is written over it.")),
            );
        }
        let entry = |i: usize| &e.shelf().entries()[rows[i].2];
        let of = hash((self.kit.density.to_bits(), self.kit.text_scale.to_bits(), self.phone, self.app.assistant()));
        let of = hash((of, self.app.settings().ai.enabled));
        let list = List { name: "effects:rows", of, width, gap: self.px(12.0) };
        // One whose reason is being typed is measured each time.
        let id = |i: usize| {
            let card = entry(i).0;
            let typed = e.pane.whys.iter().any(|((c, _), _)| *c == card);
            (!typed).then(|| hash(e.told(self.app, card)))
        };
        parts.extend(e.rows.list(&list, rows.len(), id, |i| self.library_row(rows[i].0, &rows[i].1, &entry(i).1)));
        self.column(12.0, parts).with(Modifier::FillMaxWidth)
    }

    /// `LibraryRow`.
    fn library_row(&self, status: FxStatus, name: &str, entry: &FxEntry) -> Node {
        let (app, e, card) = (self.app, self.m, entry.card);
        let wide = if self.phone { 44.0 } else { 56.0 };
        let stands = format!("Effect \u{b7} {}", status.words());
        let mut said = vec![self.medium(name, Some(1))];
        // What needs the person in Medium, the rest quiet.
        said.push(if order(status) < 3 { self.medium(&stands, None) } else { self.quiet(&stands) });
        said.extend(e.shelf().asked.of(card).map(|ask| self.quiet(&fx_asks::asked_words(ask))));
        let art = card_art(self.kit, app, card, wide, false, ("Open", &format!("{CARD}{card}")));
        let head = Node::row(self.px(12.0), Bias::START, vec![art, self.column(4.0, said).weighted(1.0, true)]);
        let mut parts = vec![head];
        parts.extend(entry.compile_error.as_ref().map(|why| self.medium(&format!("Did not compile: {why}"), None)));
        parts.extend(
            e.shelf()
                .words(&app.builder.cards, card)
                .iter()
                .map(|line| self.words(&format!("{} \u{2014} {}", line.head, line.text))),
        );
        let errors = entry.report.iter().flat_map(|report| report.errors());
        parts.extend(errors.map(|found| self.medium(&finding("Error", found), None)));
        parts.extend(entry.open().iter().map(|found| self.warning_row(card, found)));
        for accepted in entry.review.iter().flat_map(|review| &review.accepted) {
            let words = self.quiet(&format!("Accepted {}: {}", accepted.key, accepted.why)).weighted(1.0, true);
            let back = self.act("Withdraw", PLAIN, format!("{WITHDRAW}{card}:{}", accepted.key));
            parts.push(self.line(8.0, vec![words, back]));
        }
        let ai = &app.settings().ai;
        if ai.enabled {
            let mut row =
                vec![self.act(&format!("Ask {} about it", self.app.assistant()), PLAIN, format!("{ABOUT}{card}"))];
            if matches!(status, FxStatus::Broken | FxStatus::Warned) {
                row.push(self.act("Repair it", PLAIN, format!("{REPAIR}{card}")));
            }
            parts.push(self.flush(self.row(0.0, row)));
        }
        self.padded(self.column(8.0, parts), 0.0, 10.0)
    }

    /// `WarningRow`: a warning, with the person's Accept and why.
    pub(super) fn warning_row(&self, card: i32, found: &FxFinding) -> Node {
        let (key, words) = (&found.key(), &finding("Warning", found));
        let of = format!("{card}:{key}");
        let mut line = vec![self.words(words).weighted(1.0, true)];
        let Some(why) = self.m.why(card, key) else {
            line.push(self.act("Accept", OPENS, format!("{ACCEPT}{of}")));
            return self.line(8.0, line);
        };
        let field = self.dense(&format!("{WHY}{of}"), why, "Why it is right as it is").weighted(1.0, true);
        let first = kotlin::is_blank(why).then_some("Say why first");
        let row = vec![
            field,
            self.act("Cancel", PLAIN, format!("{CANCEL}{of}")),
            self.unless("Accept", PRIMARY, &format!("{ACCEPTED}{of}"), first),
        ];
        self.column(6.0, vec![self.line(8.0, line), self.line(8.0, row)]).with(Modifier::FillMaxWidth)
    }
}
