//! The Builds tab: what comes in, draws the eye and goes, in its order.

use std::rc::Rc;

use neue_core::kotlin;
use neue_core::present::present_model::{Anim, Element, Slide, effect_name, trigger_name, type_name};
use neue_core::present::slide_layouts::present_ids;

use super::super::Start;
use super::super::form::{Form, Hold};
use super::{Of, quiet, words};
use crate::present::actions;
use crate::present::holder::Presentations;
use crate::shell::App;

impl Of<'_> {
    pub(super) fn builds(&self, form: &mut Form) {
        let all = builds(self.slide);
        let selected = actions::selected(self.present);
        if selected.is_empty() {
            let line = "Select something on the slide to make it come in, draw the eye, or go.";
            form.part("Add to the selection", None, vec![quiet(line)]);
        } else {
            let ways = [(Anim::ENTRANCE, "Come in"), (Anim::EMPHASIS, "Draw the eye"), (Anim::EXIT, "Go")];
            let ways = ways.map(|(kind, words)| form.word(words, move |app| add_build(app, kind)));
            form.part("Add to the selection", None, vec![Hold::Flow(ways.into())]);
        }
        let none = "Nothing on this slide moves yet. Builds run on clicks, with the one before, or after it.";
        let none = if all.is_empty() { vec![quiet(none)] } else { Vec::new() };
        form.part("In order", Some(&all.len().to_string()), none);
        for (i, (e, anim)) in all.iter().enumerate() {
            self.build(form, (i, all.len()), e, anim);
        }
        if !all.is_empty() {
            let at = self.present.slide_index();
            let play =
                form.word("Play this slide", move |app| super::super::present(app, Start { at, ..Start::default() }));
            form.alone(vec![Hold::Flow(vec![play.goes()])]);
        }
    }

    pub(super) fn build(&self, form: &mut Form, (i, count): (usize, usize), e: &Element, anim: &Anim) {
        let put = {
            let (element, id) = (e.id.clone(), anim.id.clone());
            Rc::new(move |app: &mut App, change: &dyn Fn(&mut Anim)| {
                app.with(|present: &mut Presentations, _| {
                    let key = format!("build-{id}");
                    actions::on_elements(present, std::slice::from_ref(&element), "Build", Some(&key), |mut e| {
                        e.animations.iter_mut().filter(|a| a.id == id).for_each(change);
                        e
                    });
                });
            })
        };
        let words_of: String = e.plain_text().chars().take(18).map(|c| if c == '\n' { ' ' } else { c }).collect();
        let named = type_name(&e.kind);
        let named = if kotlin::is_blank(&words_of) { named.to_string() } else { format!("{named} \u{b7} {words_of}") };
        let id = e.id.clone();
        let on = self.present.selection.contains(&e.id);
        let mut line = form.line(Some(((i + 1).to_string(), 20.0)), (named, on), move |app| {
            app.with(|present: &mut Presentations, _| present.selection = vec![id.clone()]);
        });
        let (element, id) = (e.id.clone(), anim.id.clone());
        let after_it = vec![
            form.glyph("\u{2191}", "Earlier", move |app| move_build(app, i, false))
                .unless((i == 0).then_some("First already")),
            form.glyph("\u{2193}", "Later", move |app| move_build(app, i, true))
                .unless((i + 1 == count).then_some("Last already")),
            form.glyph("\u{d7}", "Remove", move |app| {
                app.with(|present: &mut Presentations, _| {
                    actions::on_elements(present, std::slice::from_ref(&element), "Remove build", None, |mut e| {
                        e.animations.retain(|a| a.id != id);
                        e
                    });
                });
            }),
        ];
        if let Hold::Line { after, .. } = &mut line {
            *after = after_it;
        }
        let effects: &[&str] = match anim.kind.as_str() {
            Anim::EMPHASIS => &Anim::EMPHASIS_EFFECTS,
            Anim::EXIT => &Anim::EXIT_EFFECTS,
            _ => &Anim::ENTRANCE_EFFECTS,
        };
        let set = Rc::clone(&put);
        let effects = words(
            effects,
            &anim.effect,
            |v| effect_name(v).into(),
            move |app, v| {
                set(app, &|a: &mut Anim| a.effect = v.into());
            },
        );
        let set = Rc::clone(&put);
        let triggers = [Anim::ON_CLICK, Anim::WITH_PREVIOUS, Anim::AFTER_PREVIOUS];
        let triggers = words(
            &triggers,
            &anim.trigger,
            |v| trigger_name(v).into(),
            move |app, v| {
                set(app, &|a: &mut Anim| a.trigger = v.into());
            },
        );
        let ways = Hold::Beside(vec![form.menu("Effect", effects), form.menu("When", triggers)]);
        let set = Rc::clone(&put);
        let long = (anim.duration_ms as f32, (100.0, 3_000.0), 50.0);
        let length = form.step("Length", long, format!("{} ms", anim.duration_ms), move |app, v| {
            set(app, &|a: &mut Anim| a.duration_ms = v.round() as i32);
        });
        let late = (anim.delay_ms as f32, (0.0, 3_000.0), 50.0);
        let delay = form.step("Delay", late, format!("{} ms", anim.delay_ms), move |app, v| {
            put(app, &|a: &mut Anim| a.delay_ms = v.round() as i32);
        });
        form.alone(vec![line, ways, length, delay]);
    }
}

/// Every build of a slide with what it moves, in the order they run.
fn builds(slide: &Slide) -> Vec<(&Element, &Anim)> {
    let mut all: Vec<_> = slide.elements.iter().flat_map(|e| e.animations.iter().map(move |a| (e, a))).collect();
    all.sort_by(|(_, a), (_, b)| a.order.cmp(&b.order).then_with(|| kotlin::compare(&a.id, &b.id)));
    all
}

/// A build of `kind` on each thing selected: the first on a click, the rest with it.
fn add_build(app: &mut App, kind: &'static str) {
    app.with(|present: &mut Presentations, _| {
        let Some(slide) = present.slide() else { return };
        let next = builds(slide).iter().map(|(_, a)| a.order).max().unwrap_or(-1) + 1;
        let ids: Vec<String> = actions::selected(present).iter().map(|e| e.id.clone()).collect();
        let slide = slide.id.clone();
        let effect = match kind {
            Anim::EMPHASIS => Anim::PULSE,
            Anim::EXIT => Anim::FADE,
            _ => Anim::RISE,
        };
        present.edit("Add build", None, |mut p, random| {
            let elements = p.slides.iter_mut().filter(|s| s.id == slide).flat_map(|s| &mut s.elements);
            for (order, e) in (next..).zip(elements.filter(|e| ids.contains(&e.id))) {
                let trigger = if order == next { Anim::ON_CLICK } else { Anim::WITH_PREVIOUS };
                let own = Anim::new(present_ids::next("a", random));
                let (kind, effect) = (kind.to_string(), effect.to_string());
                e.animations.push(Anim { kind, effect, trigger: trigger.into(), order, ..own });
            }
            p
        });
    });
}

/// A build a place earlier, or later.
fn move_build(app: &mut App, i: usize, later: bool) {
    app.with(|present: &mut Presentations, _| {
        let Some(slide) = present.slide() else { return };
        let mut order: Vec<String> = builds(slide).iter().map(|(_, a)| a.id.clone()).collect();
        let other = if later { i + 1 } else { i.wrapping_sub(1) };
        if other >= order.len() {
            return;
        }
        order.swap(i, other);
        actions::on_slide(present, "Reorder builds", None, |mut s| {
            for anim in s.elements.iter_mut().flat_map(|e| &mut e.animations) {
                let at = order.iter().position(|id| *id == anim.id).and_then(|at| i32::try_from(at).ok());
                anim.order = at.unwrap_or(anim.order);
            }
            s
        });
    });
}
