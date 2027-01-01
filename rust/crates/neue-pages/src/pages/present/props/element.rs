//! The Item tab: what is selected, or what there is to select.

use std::rc::Rc;

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::present::edit::{align, present_edits};
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::{
    Chart, DeckFocus, Element, Fill, Para, RunStyle, Shadow, Stat, Stroke, shape_name, type_name,
};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::Box;
use neue_core::present::themes::slide_fonts;
use neue_core::present::{picture_detail, placeholders};

use super::super::form::{Form, Hold, Voice};
use super::super::menus;
use super::{Of, choices, on_elements, percent, quiet, sentence, words};
use crate::present::actions;
use crate::present::actions::Mark;
use crate::present::holder::Presentations;
use crate::present::paint::words::role_look;
use crate::shell::App;

/// How boxes are lined up.
type Lines = Rc<dyn Fn(&[Box]) -> Vec<Box>>;

impl Of<'_> {
    pub(super) fn element(&self, form: &mut Form) {
        let selected = actions::selected(self.present);
        let Some(e) = selected.first().copied() else {
            return if self.present.camera_picked { self.camera_picked(form) } else { self.nothing(form) };
        };
        let show = self.present.stands.show(self.present.open().expect("one open"));
        let stage = show.stage(i32::try_from(self.present.slide_index()).unwrap_or(0));
        let one = selected.len() == 1;
        let title = if one { type_name(&e.kind).to_string() } else { format!("{} selected", selected.len()) };
        let mut head = vec![Hold::Say(title, Voice::Title)];
        if selected.iter().any(|e| placeholders::untouched(e)) {
            head.push(quiet("This still shows a placeholder: fill it in before the slide goes out."));
        }
        form.alone(head);
        let paired = || {
            let pair = picture_detail::pair(self.slide, e);
            let is = |id: &str| selected.iter().any(|e| e.id == id);
            pair.is_some_and(|pair| selected.len() == 2 && is(&pair.first.id) && is(&pair.last.id))
        };
        if e.kind == Element::IMAGE && e.media.is_some() && (one || paired()) {
            let (id, locked) = (e.id.clone(), selected.iter().any(|e| e.locked));
            let frame = form.word("Frame picture", move |app| super::super::picture::open(app, &id)).opens();
            let frame = frame.unless(locked.then_some("Unlock this picture first."));
            let frame = frame.caption("Crop the picture or reveal a detail on click");
            form.alone(vec![Hold::Flow(vec![frame])]);
        }
        if one {
            let place = {
                let stage = stage.clone();
                move |app: &mut App, b: Box| {
                    on_elements(app, "Move", None, |e| geometry::place(&e, &b, &stage));
                }
            };
            let mut holds = Self::boxed(form, &geometry::of(e, &stage), 12.0, place);
            let turn = form.number("\u{b0}", e.rotation, f32::MIN, |app, v| {
                on_elements(app, "Turn", None, |e| Element { rotation: v.rem_euclid(360.0), ..e });
            });
            if let Some(Hold::Beside(last)) = holds.last_mut() {
                last.push(turn);
            }
            form.part("Position and size", Some("of 1920 \u{d7} 1080; Enter sets it"), holds);
        }
        Self::arrange(form, &selected, &stage);
        let through = 1.0 - e.opacity;
        let see = form.step("See-through", (through, (0.0, 0.95), 0.05), percent(through), |app, v| {
            on_elements(app, "Opacity", Some("opacity"), |e| Element { opacity: 1.0 - v, ..e });
        });
        form.alone(vec![see]);
        self.kind(form, e);
        if one {
            let mut targets = vec![None];
            targets.extend(self.p.slides.iter().map(|slide| Some(slide.id.clone())));
            let name = |id: &Option<String>| match id.as_ref().and_then(|id| self.p.index_of(id)) {
                Some(at) => format!("Go to slide {}", at + 1),
                None => "Nothing".to_string(),
            };
            let link = choices(targets, &e.link, name, |app, link| {
                on_elements(app, "Link", None, |e| Element { link: link.clone(), ..e });
            });
            let menu = form.menu("Link", link);
            form.part("When clicked while presenting", None, vec![menu]);
        }
    }

    /// Nothing selected: what is on the slide, each a press away.
    pub(super) fn nothing(&self, form: &mut Form) {
        let how = if self.touch() {
            "tap it, or turn on Select several for more"
        } else {
            "click it, Shift-click for more, or drag a box round several"
        };
        form.alone(vec![quiet(&format!("Select something to change it: {how}. Or pick it here."))]);
        let mut lines = Vec::new();
        let many = self.slide.elements.len();
        for (at, e) in self.slide.elements.iter().rev().enumerate() {
            let own = e.plain_text();
            let shown = if kotlin::is_blank(&own) {
                let card = || e.cards.iter().find_map(|id| self.card(*id)).map(|card| card.name.clone());
                e.stat.as_ref().map(|stat| stat.value.clone()).or_else(card).unwrap_or_default()
            } else {
                own
            };
            let shown: String = shown.chars().take(40).map(|c| if c == '\n' { ' ' } else { c }).collect();
            let id = e.id.clone();
            let before = Some((type_name(&e.kind).to_string(), 64.0));
            let mut line = form.line(before, (shown, false), move |app| {
                app.with(|present: &mut Presentations, _| {
                    present.selection = present.group_of(&id);
                    present.camera_picked = false;
                });
            });
            if let Hold::Line { place, tail, .. } = &mut line {
                *place = Some((at, many));
                *tail = placeholders::untouched(e).then_some("Fill in");
            }
            lines.push(line);
        }
        let bare = lines.is_empty();
        if !bare {
            form.alone(lines);
        }
        if self.p.webcam.enabled && slide_camera::zone(self.p, self.slide).is_some() {
            let camera = form.word("The camera", |app| menus::with(app, actions::pick_camera));
            form.alone(vec![Hold::Flow(vec![camera])]);
        }
        if bare {
            let words =
                "This slide has nothing on it yet: Text, Shape, Picture, Card and Insert in the bar add something.";
            form.alone(vec![quiet(words)]);
        }
    }

    pub(super) fn arrange(form: &mut Form, selected: &[&Element], stage: &Box) {
        let boxes: Rc<Vec<(String, Box)>> =
            Rc::new(selected.iter().map(|e| (e.id.clone(), geometry::of(e, stage))).collect());
        let place = |form: &mut Form, words: &str, label: &'static str, to: Lines| {
            let (boxes, stage) = (Rc::clone(&boxes), stage.clone());
            form.word(words, move |app| {
                let own: Vec<Box> = boxes.iter().map(|(_, b)| b.clone()).collect();
                let next = to(&own);
                on_elements(app, label, None, |e| match boxes.iter().position(|(id, _)| *id == e.id) {
                    Some(at) => geometry::place(&e, &next[at], &stage),
                    None => e,
                });
            })
        };
        let edges = [
            (align::LEFT, "Left"),
            (align::CENTER, "Centre"),
            (align::RIGHT, "Right"),
            (align::TOP, "Top"),
            (align::MIDDLE, "Middle"),
            (align::BOTTOM, "Bottom"),
        ];
        let alone = selected.len() == 1;
        let mut lines = Vec::new();
        for (edge, words) in edges {
            // One thing alone is lined up with the slide.
            let to = move |boxes: &[Box]| align::align(boxes, edge, alone.then(Box::canvas).as_ref());
            lines.push(place(form, words, "Align", Rc::new(to)));
        }
        if selected.len() >= 3 {
            for (words, across) in [("Space across", true), ("Space down", false)] {
                lines.push(place(form, words, "Distribute", Rc::new(move |boxes| align::distribute(boxes, across))));
            }
        }
        let grouped = selected.iter().any(|e| e.group.is_some());
        let locked = selected.first().is_some_and(|e| e.locked);
        let mut does = |words: &str, change: fn(&mut Presentations)| {
            form.word(words, move |app| app.with(|present: &mut Presentations, _| change(present)))
        };
        let order = vec![
            does("Front", |p| actions::reorder(p, present_edits::FRONT)),
            does("Back", |p| actions::reorder(p, present_edits::BACK)),
            if grouped {
                does("Ungroup", |p| actions::group(p, false))
            } else {
                does("Group", |p| actions::group(p, true))
            }
            .unless((alone && !grouped).then_some("Select two or more")),
            if locked { does("Unlock", |p| actions::lock(p, false)) } else { does("Lock", |p| actions::lock(p, true)) },
            form.word("Delete", |app| menus::with(app, actions::delete)),
        ];
        form.part("Arrange", None, vec![Hold::Flow(lines), Hold::Flow(order)]);
    }

    /// What is asked of each kind.
    pub(super) fn kind(&self, form: &mut Form, e: &Element) {
        match e.kind.as_str() {
            Element::TEXT => self.text(form, e),
            Element::SHAPE => {
                Self::shape(form, e);
                let line = [Element::SHAPE_LINE, Element::SHAPE_ARROW_LINE].contains(&e.shape.as_str());
                if !e.paras.is_empty() {
                    self.text(form, e);
                } else if !line {
                    let id = e.id.clone();
                    let add = form.word("Add words", move |app| {
                        on_elements(app, "Words", None, |e| Element {
                            paras: vec![Para::of("Text", RunStyle::new(), Para::ALIGN_CENTER)],
                            v_align: Element::V_MIDDLE.into(),
                            ..e
                        });
                        app.with(|present: &mut Presentations, _| present.writing = Some(id.clone()));
                    });
                    form.alone(vec![Hold::Flow(vec![add])]);
                }
            }
            Element::IMAGE => Self::picture(form, e),
            Element::CARD | Element::CARDS => self.cards(form, e),
            Element::STAT => Self::stat(form, &e.stat.clone().unwrap_or_else(Stat::new)),
            Element::TABLE => Self::table(form, &e.table),
            Element::CHART => Self::chart(form, &e.chart.clone().unwrap_or_else(Chart::new)),
            Element::QR => {
                let field =
                    form.field(Some("What the code holds"), e.qr.as_deref().unwrap_or_default(), "", |app, v| {
                        on_elements(app, "Code", Some("qr"), |e| Element { qr: Some(v.into()), ..e });
                    });
                form.alone(vec![field]);
            }
            Element::DECK => {
                let focus = e.focus.clone().unwrap_or_else(|| DeckFocus { all: true, ..DeckFocus::new() });
                let now = focus.sections.first().cloned().unwrap_or_else(|| "ALL".into());
                let name = |part: &str| match part {
                    "M" => "Main".to_string(),
                    "E" => "Extra".to_string(),
                    "S" => "Side".to_string(),
                    _ => "All".to_string(),
                };
                let parts = words(&["ALL", "M", "E", "S"], &now, name, move |app, part| {
                    let sections = if part == "ALL" { Vec::new() } else { vec![part.to_string()] };
                    let focus = DeckFocus { all: true, sections, ..focus.clone() };
                    on_elements(app, "Deck", None, |e| Element { focus: Some(focus.clone()), ..e });
                });
                let one = form.one(parts);
                form.part("Shows", None, vec![one]);
            }
            _ => {}
        }
    }

    pub(super) fn shape(form: &mut Form, e: &Element) {
        let shapes = words(
            &Element::SHAPES,
            &e.shape,
            |s| shape_name(s).into(),
            |app, shape| {
                on_elements(app, "Shape", None, |e| Element { shape: shape.into(), ..e });
            },
        );
        let menu = form.menu("Shape", shapes);
        form.part("Shape", None, vec![menu]);
        let line = [Element::SHAPE_LINE, Element::SHAPE_ARROW_LINE].contains(&e.shape.as_str());
        if !line {
            fn put(app: &mut App, key: Option<&str>, fill: Option<&Fill>) {
                on_elements(app, "Fill", key, |e| Element { fill: fill.cloned(), ..e });
            }
            let now = e.fill.clone();
            let kind = now.as_ref().map_or("NONE", |fill| fill.kind.as_str());
            let name = |kind: &str| match kind {
                "NONE" => "None".to_string(),
                Fill::SOLID => "Colour".to_string(),
                Fill::LINEAR => "Gradient".to_string(),
                _ => "Radial".to_string(),
            };
            let own = now.as_ref().map_or("@accent".to_string(), |fill| fill.color.clone());
            let kinds = words(&["NONE", Fill::SOLID, Fill::LINEAR, Fill::RADIAL], kind, name, move |app, kind| {
                let stops = if kind == Fill::SOLID { vec![] } else { vec!["@accent".into(), "@accent2".into()] };
                let fill = Fill { kind: kind.into(), color: own.clone(), stops, ..Fill::new() };
                put(app, None, (kind != "NONE").then_some(&fill));
            });
            let mut holds = vec![form.one(kinds)];
            if let Some(fill) = &now {
                let put = |app: &mut App, key: Option<&str>, fill: Fill| put(app, key, Some(&fill));
                Self::filled(form, fill, (["@accent", "@accent2"], &mut holds), put);
            }
            form.part("Fill", None, holds);
            if [Element::SHAPE_ROUNDED, Element::SHAPE_CALLOUT].contains(&e.shape.as_str()) {
                let said = super::super::form::shown(e.corner);
                let round = form.step("Rounding", (e.corner, (0.0, 200.0), 4.0), said, |app, corner| {
                    on_elements(app, "Rounding", Some("corner"), |e| Element { corner, ..e });
                });
                form.alone(vec![round]);
            }
        }
        Self::border(form, e, line);
    }

    pub(super) fn border(form: &mut Form, e: &Element, line: bool) {
        fn put(app: &mut App, key: Option<&str>, stroke: Option<&Stroke>) {
            on_elements(app, "Border", key, |e| Element { stroke: stroke.cloned(), ..e });
        }
        let of = |width: f32| Stroke { color: "@line".into(), width, ..Stroke::new() };
        let mut holds = Vec::new();
        if !line {
            let own = of(4.0);
            holds.push(form.toggle("Border", e.stroke.is_some(), move |app, on| {
                put(app, None, on.then_some(&own));
            }));
        }
        if let Some(stroke) = e.stroke.clone().or_else(|| line.then(|| of(6.0))) {
            let s = stroke.clone();
            holds.push(form.colour(Some(&stroke.color), false, move |app, colour| {
                put(app, None, Some(&Stroke { color: colour.unwrap_or("@line").into(), ..s.clone() }));
            }));
            let s = stroke.clone();
            let said = super::super::form::shown(stroke.width);
            holds.push(form.step("Width", (stroke.width, (1.0, 40.0), 1.0), said, move |app, width| {
                put(app, Some("stroke"), Some(&Stroke { width, ..s.clone() }));
            }));
            let s = stroke.clone();
            let dashes = [Stroke::DASH_SOLID, Stroke::DASH_DASHED, Stroke::DASH_DOTTED];
            let dashes = words(&dashes, &stroke.dash, sentence, move |app, dash| {
                put(app, None, Some(&Stroke { dash: dash.into(), ..s.clone() }));
            });
            holds.push(form.one(dashes));
        }
        form.part(if line { "Line" } else { "Border" }, None, holds);
        if line {
            return;
        }
        let mut holds = vec![form.switch("Shadow", None, e.shadow.is_some(), |app, on| {
            on_elements(app, "Shadow", None, |e| Element { shadow: on.then(Shadow::new), ..e });
        })];
        if let Some(shadow) = &e.shadow {
            let mut one =
                |name: &str, key: &'static str, (value, range): (f32, (f32, f32)), set: fn(&mut Shadow, f32)| {
                    let own = shadow.clone();
                    form.step(name, (value, range, 2.0), super::super::form::shown(value), move |app, v| {
                        let mut next = own.clone();
                        set(&mut next, v);
                        on_elements(app, "Shadow", Some(key), |e| Element { shadow: Some(next.clone()), ..e });
                    })
                };
            holds.push(one("Softness", "blur", (shadow.blur, (0.0, 80.0)), |s, v| s.blur = v));
            holds.push(one("Drop", "dy", (shadow.dy, (-40.0, 60.0)), |s, v| s.dy = v));
        }
        form.alone(holds);
    }

    pub(super) fn text(&self, form: &mut Form, e: &Element) {
        fn runs(app: &mut App, (label, key): (&str, Option<&str>), change: impl Fn(&mut RunStyle)) {
            on_elements(app, label, key, |mut e| {
                e.paras.iter_mut().flat_map(|p| &mut p.runs).for_each(|run| change(&mut run.style));
                e
            });
        }
        let none = RunStyle::new();
        let first = e.paras.first().and_then(|p| p.runs.first()).map_or(&none, |run| &run.style);
        let look = role_look(&e.role, &self.theme);
        let role_name = |role: &str| match role {
            Element::ROLE_TITLE => "Title".to_string(),
            Element::ROLE_SUBTITLE => "Sub".to_string(),
            Element::ROLE_CAPTION => "Caption".to_string(),
            _ => "Body".to_string(),
        };
        let roles = [Element::ROLE_TITLE, Element::ROLE_SUBTITLE, Element::ROLE_BODY, Element::ROLE_CAPTION];
        let roles = words(&roles, &e.role, role_name, |app, role| {
            on_elements(app, "Text style", None, |e| Element { role: role.into(), ..e });
        });
        let mut holds = vec![form.one(roles)];
        let faces = std::iter::once(None).chain(slide_fonts::ALL.iter().map(|face| Some(face.to_string())));
        let face_name = |face: &Option<String>| face.as_ref().map_or("The theme's", |f| slide_fonts::name(f)).into();
        let faces =
            choices(faces, &first.font, face_name, |app, face| runs(app, ("Text", None), |r| r.font.clone_from(face)));
        holds.push(form.menu("Face", faces));
        let size = first.size.unwrap_or(look.size);
        holds.push(form.step("Size", (size, (14.0, 240.0), 2.0), super::super::form::shown(size), |app, size| {
            runs(app, ("Size", Some("size")), |r| r.size = Some(size));
        }));
        let mut mark = |words: &str, on: bool, mark: Mark| {
            form.word(words, move |app| {
                app.with(|present: &mut Presentations, _| actions::mark(present, mark, (0, 0)));
            })
            .bar(on)
        };
        let mut marks = vec![
            mark("Bold", first.weight.unwrap_or(look.weight) >= 700, Mark::Bold),
            mark("Italic", first.italic, Mark::Italic),
            mark("Underline", first.underline, Mark::Underline),
        ];
        let caps = first.caps;
        marks.push(form.word("Capitals", move |app| runs(app, ("Text", None), |r| r.caps = !caps)).bar(caps));
        holds.push(Hold::Flow(marks));
        let colour = first.color.as_deref().unwrap_or(look.color);
        holds.push(
            form.colour(Some(colour), false, |app, v| {
                runs(app, ("Text", None), |r| r.color = v.map(str::to_string));
            })
            .told("Colour of the words"),
        );
        holds.push(
            form.colour(first.highlight.as_deref(), true, |app, v| {
                runs(app, ("Text", None), |r| r.highlight = v.map(str::to_string));
            })
            .told("Colour behind the words"),
        );
        form.part("Words", None, holds);
        Self::lines(form, e);
    }

    /// How the lines of its words stand, and its box.
    fn lines(form: &mut Form, e: &Element) {
        fn paras(app: &mut App, (label, key): (&str, Option<&str>), change: impl Fn(&mut Para)) {
            on_elements(app, label, key, |mut e| {
                e.paras.iter_mut().for_each(&change);
                e
            });
        }
        let bare = Para::new();
        let para = e.paras.first().unwrap_or(&bare);
        let name = |align: &str| match align {
            Para::ALIGN_CENTER => "Centre".to_string(),
            Para::ALIGN_RIGHT => "Right".to_string(),
            _ => "Left".to_string(),
        };
        let aligns = words(&[Para::ALIGN_LEFT, Para::ALIGN_CENTER, Para::ALIGN_RIGHT], &para.align, name, |app, v| {
            paras(app, ("Align text", None), |p| p.align = v.into());
        });
        let downs = [Element::V_TOP, Element::V_MIDDLE, Element::V_BOTTOM];
        let downs = words(&downs, &e.v_align, sentence, |app, v| {
            on_elements(app, "Align text", None, |e| Element { v_align: v.into(), ..e });
        });
        let name = |list: &str| match list {
            Para::LIST_BULLET => "\u{2022} List".to_string(),
            Para::LIST_NUMBER => "1. List".to_string(),
            _ => "No list".to_string(),
        };
        let lists = words(&[Para::LIST_NONE, Para::LIST_BULLET, Para::LIST_NUMBER], &para.list, name, |app, v| {
            paras(app, ("List", None), |p| p.list = v.into());
        });
        let line = para.line_height;
        let said = crate::library::fixed(f64::from(line), 2);
        let holds = vec![
            form.one(aligns),
            form.one(downs),
            form.one(lists),
            form.step("Line height", (line, (0.8, 2.2), 0.05), said, |app, v| {
                paras(app, ("Line height", Some("lh")), |p| p.line_height = v);
            }),
        ];
        form.part("Lines", None, holds);
        let fits = form.switch("Shrink to fit the box", None, e.fit == Element::FIT_SHRINK, |app, on| {
            let fit = if on { Element::FIT_SHRINK } else { Element::FIT_NONE };
            on_elements(app, "Fit", None, |e| Element { fit: fit.into(), ..e });
        });
        form.alone(vec![fits]);
        if e.kind == Element::TEXT {
            let fill = e.fill.as_ref().map(|fill| fill.color.clone());
            let holds = vec![
                form.colour(fill.as_deref(), true, |app, v| {
                    on_elements(app, "Box", None, |e| Element { fill: v.map(Fill::solid), ..e });
                }),
                form.step(
                    "Padding",
                    (e.padding, (0.0, 80.0), 2.0),
                    super::super::form::shown(e.padding),
                    |app, padding| {
                        on_elements(app, "Padding", Some("pad"), |e| Element { padding, ..e });
                    },
                ),
            ];
            form.part("Box", None, holds);
        }
        let keys = [DeskAction::TextBold, DeskAction::TextUnderline, DeskAction::TextItalic];
        let [bold, under, italic] = keys.map(|action| menus::key_of(action).unwrap_or_default());
        let line = format!(
            "Double-click the words to edit them where they stand; select some and press {bold}, {under} or {italic}."
        );
        form.alone(vec![quiet(&line)]);
    }
}
