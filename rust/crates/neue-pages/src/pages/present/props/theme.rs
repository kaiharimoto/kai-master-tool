//! The Theme tab: the look of every slide, the camera and who presents.

use crate::shell::App;
use neue_core::kotlin;
use neue_core::present::edit::editor_edits;
use neue_core::present::present_model::Presentation;
use neue_core::present::present_model::{Slide, ThemeOverride};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout;
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::present::stage::webcam_layout::preset_name;
use neue_core::present::themes;
use neue_core::present::themes::slide_fonts;

use super::super::devices;
use super::super::form::{Form, Hold};
use super::{Of, camera_note, on_all, percent, quiet, words};
use crate::present::holder::Presentations;
use crate::present::takes::Takes;

impl Of<'_> {
    pub(super) fn theme(&self, form: &mut Form) {
        let swatches = form.themes(&self.p.theme, |app, id| {
            app.with(|present: &mut Presentations, _| present.apply_theme(id));
        });
        let mut holds = vec![swatches];
        let ai = &self.app.settings().ai;
        if ai.enabled {
            let what = format!("Restyling with {}", self.app.assistant());
            let restyle =
                form.word(&format!("Restyle with {}", self.app.assistant()), move |app| app.missing(&what)).opens();
            holds.push(Hold::Flow(vec![restyle]));
        }
        form.part("Theme", Some("Neue uses Instrument Sans"), holds);
        let flat = form.switch("Flat", Some("Square corners, no shadows or glows"), self.theme.flat, |app, on| {
            on_all(app, "Flat", None, |mut p| {
                p.theme_override.get_or_insert_with(ThemeOverride::new).flat = Some(on);
                p
            });
        });
        form.alone(vec![flat]);
        let colours = themes::TOKENS.iter().map(|token| {
            let colour = form.colour(Some(self.theme.color(token)), false, move |app, value| {
                on_all(app, "Theme colour", None, |mut p| {
                    let colors = &mut p.theme_override.get_or_insert_with(ThemeOverride::new).colors.0;
                    colors.retain(|(of, _)| of != token);
                    colors.extend(value.map(|value| (token.to_string(), value.to_string())));
                    p
                });
            });
            Hold::Named(themes::token_name(token).to_string(), 92.0, std::boxed::Box::new(colour))
        });
        let colours: Vec<Hold> = colours.collect();
        form.part("Its colours", Some("change any"), colours);
        let mut face = |words_of: &str, name: &'static str, now: &str, heading: bool| {
            let faces = words(
                &slide_fonts::ALL,
                now,
                |face| slide_fonts::name(face).into(),
                move |app, face| {
                    on_all(app, name, None, |mut p| {
                        let over = p.theme_override.get_or_insert_with(ThemeOverride::new);
                        *(if heading { &mut over.heading_font } else { &mut over.body_font }) = Some(face.into());
                        p
                    });
                },
            );
            Hold::Named(words_of.into(), 72.0, std::boxed::Box::new(form.menu(name, faces)))
        };
        let faces = vec![
            face("Headings", "Heading face", &self.theme.heading_font, true),
            face("Words", "Body face", &self.theme.body_font, false),
        ];
        form.part("Faces", None, faces);
        let dim = self.theme.dim;
        let dim = form.step(
            "Cards not talked about",
            (dim, (0.05, 0.8), 0.05),
            format!("{} bright", percent(dim)),
            |app, dim| {
                on_all(app, "Dimming", Some("dim"), |mut p| {
                    p.theme_override.get_or_insert_with(ThemeOverride::new).dim = Some(dim);
                    p
                });
            },
        );
        form.alone(vec![dim]);
        self.webcam(form);
        let name = form.field(None, &self.p.creator, "Channel or handle", |app, name| {
            on_all(app, "Name", Some("creator"), |p| editor_edits::set_creator(&p, name));
        });
        let creator = if kotlin::is_blank(&self.p.creator) { "your name" } else { &self.p.creator };
        let line = format!(
            "Changing it rewrites \"Deck profile \u{b7} {creator}\" on the title slide, and your old name wherever it \
             stands on the title and end slides."
        );
        form.part("Your name", Some("on the title slide"), vec![name, quiet(&line)]);
    }

    pub(super) fn webcam(&self, form: &mut Form) {
        fn put(app: &mut App, zone: WebcamZone) {
            on_all(app, "Camera", Some("camera"), |p| Presentation { webcam: zone, ..p });
        }
        let zone = &self.p.webcam;
        let of = |change: fn(&mut WebcamZone, &str)| {
            let zone = zone.clone();
            move |app: &mut App, value: &str| {
                let mut next = zone.clone();
                change(&mut next, value);
                put(app, next);
            }
        };
        let own = zone.clone();
        let mut holds = vec![form.toggle("Webcam", zone.enabled, move |app, enabled| {
            put(app, WebcamZone { enabled, ..own.clone() });
        })];
        if !zone.enabled {
            return form.part("Webcam", Some("the slides make room for it"), holds);
        }
        let line =
            format!("{} A slide can move or hide it: its Slide tab, or drag it on the slide.", camera_note(self.app));
        holds.push(quiet(&line));
        let own = zone.clone();
        let presets = words(
            &WebcamZone::PRESETS,
            &zone.preset,
            |v| preset_name(v).into(),
            move |app, preset| {
                // A box of its own begins where it stands.
                let stands =
                    webcam_layout::zone(&own, Slide::CAMERA_DEFAULT, None).filter(|_| preset == WebcamZone::CUSTOM);
                put(
                    app,
                    WebcamZone { preset: preset.into(), custom: stands.or_else(|| own.custom.clone()), ..own.clone() },
                );
            },
        );
        holds.push(form.menu("Where the camera stands", presets));
        let name = |size: &str| match size {
            WebcamZone::SIZE_S => "Small".to_string(),
            WebcamZone::SIZE_L => "Large".to_string(),
            _ => "Medium".to_string(),
        };
        let sizes = [WebcamZone::SIZE_S, WebcamZone::SIZE_M, WebcamZone::SIZE_L];
        holds.push(form.one(words(&sizes, &zone.size, name, of(|z, v| z.size = v.into()))));
        let shapes = words(
            &WebcamZone::SHAPES,
            &zone.shape,
            |v| webcam_layout::shape_name(v).into(),
            of(|z, v| z.shape = v.into()),
        );
        holds.push(form.menu("The camera's shape", shapes));
        if zone.preset == WebcamZone::CUSTOM {
            let corner = WebcamZone { preset: WebcamZone::BOTTOM_RIGHT.into(), ..zone.clone() };
            let stands = || webcam_layout::zone(&corner, Slide::CAMERA_DEFAULT, None);
            if let Some(b) = zone.custom.clone().or_else(stands) {
                let own = zone.clone();
                holds.extend(Self::boxed(form, &b, slide_camera::MIN, move |app, b| {
                    put(app, WebcamZone { custom: Some(b), ..own.clone() });
                }));
            }
        }
        form.part("Webcam", Some("the slides make room for it"), holds);
        let own = zone.clone();
        let border = form.colour(zone.border.as_deref(), true, move |app, value| {
            put(app, WebcamZone { border: value.map(str::to_string), ..own.clone() });
        });
        let own = zone.clone();
        let said = super::super::form::shown(zone.border_width);
        let wide = form.step("Border width", (zone.border_width, (0.0, 24.0), 1.0), said, move |app, border_width| {
            put(app, WebcamZone { border_width, ..own.clone() });
        });
        form.part("Border", None, vec![border, wide]);
        let own = zone.clone();
        let mirror = form.switch("Mirrored, as you see yourself", None, zone.mirror, move |app, mirror| {
            put(app, WebcamZone { mirror, ..own.clone() });
        });
        form.alone(vec![mirror]);
        if self.app.held::<Takes>().is_some_and(Takes::can) {
            let devices = form.word("Camera and microphone", devices::open).opens();
            form.alone(vec![Hold::Flow(vec![devices])]);
        }
        let name = |fill: &str| match fill {
            WebcamZone::FILL_CHROMA => "Green screen".to_string(),
            WebcamZone::FILL_NONE => "Clear".to_string(),
            _ => "Panel".to_string(),
        };
        let fills = [WebcamZone::FILL_THEME, WebcamZone::FILL_CHROMA, WebcamZone::FILL_NONE];
        let fills = form.one(words(&fills, &zone.fill, name, of(|z, v| z.fill = v.into())));
        let line = "Green screen fills the zone with keying green, so a recorder of your own (OBS) can put your camera \
                    there. Panel and Clear are for the editor only: while presenting and in exports the zone stays empty \
                    until the camera is live.";
        let hint = Some("in the editor and for your own recorder");
        form.part("Before the camera is live", hint, vec![fills, quiet(line)]);
    }
}
