//! The Slide tab: its title, ground, arrival, camera and section.

use super::super::form::Voice;
use neue_core::present::stage::webcam_layout::Box;
use std::rc::Rc;

use neue_core::kotlin;
use neue_core::present::edit::present_edits;
use neue_core::present::modules;
use neue_core::present::modules::Refreshed;
use neue_core::present::present_model::{Fill, Slide, Transition, transition_name};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::{WebcamZone, preset_name};

use super::super::form::{Form, Hold, Wide};
use super::super::menus;
use super::{Of, camera_note, on_all, on_slide, percent, quiet, sentence, stops, words};
use crate::menus::Ask;
use crate::present::holder::Presentations;
use crate::present::{actions, module_data};
use crate::shell::App;

/// What the colours are called that a background goes through, to whoever hears them.
const STOPS: [&str; 3] = ["Colour it begins with", "Colour it goes to", "Colour after that"];

impl Of<'_> {
    pub(super) fn slide(&self, form: &mut Form) {
        let slide = self.slide;
        if let Some(module) = &slide.module {
            let made = kotlin::lowercase(modules::name(&module.kind));
            let label = format!("Refresh {made}");
            let refresh = form.word("Refresh", move |app| refresh(app, &label));
            let line = Hold::Line {
                before: None,
                words: format!("Made by {made}"),
                medium: false,
                act: None,
                place: None,
                after: vec![refresh],
                tail: None,
            };
            form.alone(vec![line, quiet(module_data::refresh_help(module))]);
        }
        let key = format!("title-{}", slide.id);
        let title = form.field(None, &slide.title, "Untitled", move |app, words| {
            on_slide(app, "Title", Some(&key), |s| Slide { title: words.to_string(), ..s });
        });
        form.part("Title", Some("for the list and the notes"), vec![title.told("Title")]);
        self.background(form);
        self.transition(form);
        self.camera(form);
        let section = match &slide.section {
            None => {
                let start = form.word("Start a section here", |app| {
                    on_slide(app, "Section", None, |s| Slide { section: Some("New section".into()), ..s });
                    app.with(|p: &mut Presentations, _| p.naming_section = p.slide().map(|slide| slide.id.clone()));
                });
                vec![Hold::Flow(vec![start])]
            }
            Some(name) => {
                let key = format!("section-{}", slide.id);
                let named = form.field(None, name, "Section name", move |app, words| {
                    on_slide(app, "Name the section", Some(&key), |s| Slide { section: Some(words.into()), ..s });
                });
                let end = form.glyph("\u{d7}", "End the section", |app| {
                    on_slide(app, "Section", None, |s| Slide { section: None, ..s });
                });
                vec![Hold::Along(vec![(named, Wide::Rest), (Hold::Flow(vec![end]), Wide::Own)])]
            }
        };
        form.part("Section", Some("a heading in the list"), section);
        let skip = form.switch("Skip when presenting", None, slide.hidden, |app, on| {
            on_slide(app, "Hide slide", None, |s| Slide { hidden: on, ..s });
        });
        form.alone(vec![skip]);
        if let Some(ms) = slide.duration_ms {
            let clear = form.word("Clear", |app| on_slide(app, "Timing", None, |s| Slide { duration_ms: None, ..s }));
            let words = format!("Rehearsed: {}:{:02}", ms / 60_000, ms / 1_000 % 60);
            let line = Hold::Line {
                before: None,
                words,
                medium: false,
                act: None,
                place: None,
                after: vec![clear],
                tail: None,
            };
            form.alone(vec![line]);
        }
    }

    pub(super) fn background(&self, form: &mut Form) {
        const KINDS: [&str; 5] = ["THEME", Fill::SOLID, Fill::LINEAR, Fill::RADIAL, "PICTURE"];
        fn put(app: &mut App, key: Option<&str>, fill: Option<&Fill>) {
            on_slide(app, "Background", key, |s| Slide { background: fill.cloned(), ..s });
        }
        let now = self.slide.background.as_ref();
        let kind = now.map_or("THEME", |fill| if fill.media.is_some() { "PICTURE" } else { fill.kind.as_str() });
        let name = |kind: &str| {
            match kind {
                "THEME" => "The theme's",
                Fill::SOLID => "Colour",
                Fill::LINEAR => "Gradient",
                Fill::RADIAL => "Radial gradient",
                _ => "Picture",
            }
            .to_string()
        };
        let kinds = words(&KINDS, kind, name, |app, kind| match kind {
            "THEME" => put(app, None, None),
            "PICTURE" => super::super::ask_picture(app, super::super::Picks::Background, Ask::ChoosePicture),
            kind => {
                let stops = if kind == Fill::SOLID { vec![] } else { vec!["@bg".into(), "@accent".into()] };
                put(app, None, Some(&Fill { kind: kind.into(), color: "@bg".into(), stops, ..Fill::new() }));
            }
        });
        let mut holds = vec![form.menu("Background", kinds)];
        if let Some(fill) = now.filter(|fill| fill.media.is_none()) {
            Self::filled(form, fill, (["@bg", "@accent"], &mut holds), |app, key, fill| put(app, key, Some(&fill)));
        }
        if let Some(fill) = now.filter(|fill| fill.media.is_some()).cloned() {
            let said = percent(fill.scrim);
            holds.push(form.step("Darken it", (fill.scrim, (0.0, 0.9), 0.05), said, move |app, scrim| {
                put(app, Some("scrim"), Some(&Fill { scrim, ..fill.clone() }));
            }));
        }
        form.part("Background", None, holds);
    }

    /// A fill's colour, or its stops and its angle.
    pub(super) fn filled(
        form: &mut Form,
        fill: &Fill,
        (own, holds): ([&'static str; 2], &mut Vec<Hold>),
        put: impl Fn(&mut App, Option<&str>, Fill) + 'static,
    ) {
        let put = Rc::new(put);
        if fill.kind == Fill::SOLID {
            let fill = fill.clone();
            holds.push(form.colour(Some(&fill.color.clone()), false, move |app, value| {
                put(app, None, Fill { color: value.unwrap_or(own[0]).into(), ..fill.clone() });
            }));
            return;
        }
        let stops = stops(fill, own);
        for (i, stop) in stops.iter().enumerate() {
            let (put, fill, stops) = (Rc::clone(&put), fill.clone(), stops.clone());
            holds.push(
                form.colour(Some(stop), false, move |app, value| {
                    let mut stops = stops.clone();
                    stops[i] = value.unwrap_or(own[0]).to_string();
                    put(app, None, Fill { stops, ..fill.clone() });
                })
                .told(STOPS[i.min(STOPS.len() - 1)]),
            );
        }
        if fill.kind == Fill::LINEAR {
            let said = format!("{}\u{b0}", super::super::form::shown(fill.angle));
            let fill = fill.clone();
            holds.push(form.step("Angle", (fill.angle, (0.0, 360.0), 15.0), said, move |app, angle| {
                put(app, Some("angle"), Fill { angle, ..fill.clone() });
            }));
        }
    }

    pub(super) fn transition(&self, form: &mut Form) {
        fn put(app: &mut App, key: Option<&str>, change: impl Fn(&mut Transition)) {
            on_slide(app, "Transition", key, |mut s| {
                change(&mut s.transition);
                s
            });
        }
        let now = &self.slide.transition;
        let arrives = if Transition::OFFERED.contains(&now.kind.as_str()) { &now.kind } else { Transition::FADE };
        let kinds = words(
            &Transition::OFFERED,
            arrives,
            |k| transition_name(k).into(),
            |app, kind| {
                put(app, None, |t| t.kind = kind.into());
            },
        );
        let mut holds = vec![form.menu("Transition", kinds)];
        let before = self.p.index_of(&self.slide.id).and_then(|at| self.p.slides.get(at.checked_sub(1)?));
        if self.slide.deck.is_some() && before.is_some_and(|slide| slide.deck.is_some()) {
            holds.push(quiet("Between two deck slides the deck itself glides, whatever the transition."));
        }
        if [Transition::PUSH, Transition::COVER].contains(&now.kind.as_str()) {
            let ways = [Transition::LEFT, Transition::RIGHT, Transition::UP, Transition::DOWN];
            let ways = words(&ways, &now.direction, sentence, |app, way| put(app, None, |t| t.direction = way.into()));
            holds.push(form.one(ways));
        }
        let long = (now.duration_ms as f32, (150.0, 1_500.0), 50.0);
        holds.push(form.step("Length", long, format!("{} ms", now.duration_ms), |app, ms| {
            put(app, Some("dur"), |t| t.duration_ms = ms.round() as i32);
        }));
        let own = now.clone();
        let every = form.word("Use on every slide", move |app| {
            on_all(app, "Transition everywhere", None, |mut p| {
                p.slides.iter_mut().for_each(|slide| slide.transition = own.clone());
                p
            });
        });
        holds.push(Hold::Flow(vec![every]));
        form.part("Transition", Some("how this slide arrives"), holds);
    }

    /// Where the camera stands on this slide.
    pub(super) fn camera(&self, form: &mut Form) {
        const NAME: &str = "Camera on this slide";
        if !self.p.webcam.enabled {
            let on = form.word("Turn the webcam on", |app| menus::with(app, actions::pick_camera));
            let holds = vec![quiet("The webcam is off for this presentation."), Hold::Flow(vec![on])];
            return form.part(NAME, None, holds);
        }
        let presets = WebcamZone::PRESETS.into_iter().filter(|preset| *preset != WebcamZone::CUSTOM);
        let mut places = vec![Slide::CAMERA_DEFAULT, Slide::CAMERA_HIDDEN];
        places.extend(presets.chain([Slide::CAMERA_CUSTOM]));
        let name = |place: &str| {
            match place {
                Slide::CAMERA_DEFAULT => "Where it always is",
                Slide::CAMERA_HIDDEN => "Hidden",
                Slide::CAMERA_CUSTOM => "A box of its own",
                preset => preset_name(preset),
            }
            .to_string()
        };
        // Its own box begins where the camera stands now, to be dragged from there.
        let from = slide_camera::zone(self.p, self.slide).unwrap_or_else(slide_camera::big);
        let options = words(&places, &self.slide.camera, name, move |app, place| {
            if place == Slide::CAMERA_CUSTOM {
                on_slide(app, "Camera", None, |s| slide_camera::moved(s, &from));
                app.with(|present: &mut Presentations, _| present.camera_picked = true);
            } else {
                on_slide(app, "Camera", None, |s| actions::camera_at(s, place));
            }
        });
        let press = if self.touch() { "Tap" } else { "Click" };
        let line = format!(
            "{press} the camera on the slide to drag it where it should stand here; the rest of the slide makes room. \
             {}",
            camera_note(self.app)
        );
        let menu = form.menu(NAME, options);
        form.part(NAME, None, vec![menu, quiet(&line)]);
    }

    /// A box by its numbers, two and two.
    pub(super) fn boxed(form: &mut Form, b: &Box, least: f32, put: impl Fn(&mut App, Box) + 'static) -> Vec<Hold> {
        let put = Rc::new(put);
        let mut one = |label: &'static str, value: f32, least: f32, set: fn(&mut Box, f32)| {
            let (put, b) = (Rc::clone(&put), b.clone());
            form.number(label, value, least, move |app, v| {
                let mut b = b.clone();
                set(&mut b, v);
                put(app, b);
            })
        };
        vec![
            Hold::Beside(vec![one("X", b.x, f32::MIN, |b, v| b.x = v), one("Y", b.y, f32::MIN, |b, v| b.y = v)]),
            Hold::Beside(vec![one("W", b.w, least, |b, v| b.w = v), one("H", b.h, least, |b, v| b.h = v)]),
        ]
    }

    /// The camera picked on the slide.
    pub(super) fn camera_picked(&self, form: &mut Form) {
        form.alone(vec![Hold::Say("Camera".into(), Voice::Title)]);
        if let Some(zone) = slide_camera::zone(self.p, self.slide) {
            let holds = Self::boxed(form, &zone, slide_camera::MIN, |app, b| {
                on_slide(app, "Move the camera", None, |s| slide_camera::moved(s, &b));
            });
            form.part("Where it stands", Some("Enter sets it"), holds);
        }
        self.camera(form);
        let line = "Moving it here moves it on this slide only; the Theme tab sets where it stands on every slide, its \
                    shape and its border.";
        form.alone(vec![quiet(line)]);
    }
}

/// A slide of a module made again from what the app knows now.
fn refresh(app: &mut App, label: &str) {
    let of = app.with(|present: &mut Presentations, app| {
        let (p, slide) = (present.open()?.clone(), present.slide()?.clone());
        Some((slide.id.clone(), module_data::refreshed(app, &p, &slide, present.random())))
    });
    match of {
        Some((id, Refreshed::Made(made))) => app.with(|present: &mut Presentations, _| {
            present.edit(label, None, |p, _| present_edits::update_slide(p, &id, |_| (*made).clone()));
        }),
        Some((_, Refreshed::Gone(why))) => app.note(why),
        None => {}
    }
}
