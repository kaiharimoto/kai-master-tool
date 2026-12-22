//! R6.3's drawing lanes, in the shapes `ParityGuideInk.kt` wrote Kotlin's answers: `guide-ink`, what a guide's pictures are
//! drawn with, and `guide-drawings`, its charts, formulas and visual. A picture is its record, a line of text an op.

use std::rc::Rc;

use neue_core::ai::report::book::book_charts;
use neue_core::ai::report::book::book_grid::{self, BookGrid, Type};
use neue_core::ai::report::book::book_kinds;
use neue_core::ai::report::book::book_marks::{self, BookMark, BookMarks};
use neue_core::ai::report::book::book_math;
use neue_core::ai::report::book::book_visuals::{self, CannonsVisual};
use neue_core::ai::report::book::engine_layout::EngineLayout;
use neue_core::ai::report::book::glossary_symbols;
use neue_core::ai::report::book::guide_book::{self, Block, guide_name_key};
use neue_core::ai::report::book::ink::{Area, Drawing, Ink, Op, Painter, Seg, Shape, Weight};
use neue_core::ai::report::book::lookups::{Cannons, CardStats};
use neue_core::ai::report::book::pen::{self, BookType, Faces, Pen, Setting};
use neue_core::ai::report::reader_guide::{Edge, Line};
use neue_core::kotlin::float_to_string;
use neue_core::kotlinx;
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::guide::{field, int, list, said, stats_of, text};
use crate::guide_writer::book_of;
use crate::pdf::{app_font, bits};

/// The guide's family as the app ships it.
pub fn faces(input: &Value) -> Faces {
    let font = |name: &str| Rc::new(app_font(input, name));
    let medium = font("guide_instrumentsans_medium");
    Faces::of(&BookType {
        regular: font("guide_instrumentsans_regular"),
        bold: Rc::clone(&medium),
        medium,
        fallback_regular: Some(font("inter_regular")),
        fallback_medium: Some(font("inter_medium")),
    })
}

const DECKS: &[(&str, &str)] = &[("Made-up Aggro", "Golf Myth"), ("Control", "Echo Gem"), ("Alpha", "Nobody")];

/// Who the names in the words are: the case's cards, the made-up decks and the terms.
pub struct Names(Vec<(String, CardStats)>);

impl Names {
    pub fn read(input: &Value) -> Self {
        Self(stats_of(input))
    }

    pub fn stats(&self, name: &str) -> Option<CardStats> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone())
    }

    pub fn all(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|(n, _)| n)
    }

    fn card(&self, name: &str) -> Option<String> {
        self.0.iter().map(|(n, _)| n).find(|n| guide_name_key(n) == guide_name_key(name)).cloned()
    }

    /// Asks `with` with the marks `which` names.
    pub fn marks<T>(&self, which: &str, with: impl FnOnce(BookMarks) -> T) -> T {
        let (card, stats) = (|n: &str| self.card(n), |n: &str| self.stats(n));
        let deck = |n: &str| DECKS.iter().find(|(d, _)| *d == n).map(|(_, cover)| (*cover).to_string());
        let frame = |n: &str| self.stats(n).map(|s| s.frame);
        with(match which {
            "none" => BookMarks::NONE,
            "terms" => BookMarks::TERMS,
            _ => BookMarks {
                card: Some(&card),
                deck: Some(&deck),
                terms: which != "no terms",
                frame: Some(&frame),
                stats: Some(&stats),
                refs: None,
            },
        })
    }
}

/// Asks `with` with a pen on `grid` that knows every name.
fn with_pen<T>(input: &Value, grid: BookGrid, with: impl FnOnce(&mut Pen) -> T) -> T {
    let faces = faces(input);
    Names::read(input).marks("all", |marks| {
        let mut pen = Pen::new(&faces, "Wisp", grid);
        pen.marks = marks;
        with(&mut pen)
    })
}

const GRIDS: &[BookGrid] = &[book_grid::PHONE, book_grid::SLIDES, book_grid::DESK, book_grid::WIDE, book_grid::MARGIN];

// ---- a drawing in words ------------------------------------------------------------------------------------------------

fn numbers(all: &[f32]) -> String {
    all.iter().map(|x| float_to_string(*x)).collect::<Vec<_>>().join(" ")
}

fn at(a: &Area) -> String {
    numbers(&[a.x, a.top, a.w, a.h])
}

fn or_dash(dash: Option<f32>) -> String {
    dash.map_or("-".to_string(), float_to_string)
}

fn shape(s: &Shape) -> String {
    let seg = |g: &Seg| match g {
        Seg::Move(x, y) => format!("M {}", numbers(&[*x, *y])),
        Seg::To(x, y) => format!("L {}", numbers(&[*x, *y])),
        Seg::Curve(all) => format!("C {}", numbers(all)),
        Seg::Close => "Z".to_string(),
    };
    s.segs.iter().map(seg).collect::<Vec<_>>().join(" ")
}

pub fn lines(ops: &[Op], step: &str, out: &mut Vec<String>) {
    for op in ops {
        let mut inner: &[Op] = &[];
        let said = match op {
            Op::FillRect { area, gray } => format!("rect {} {}", at(area), float_to_string(*gray)),
            Op::StrokeRect { area, gray, line, dash } => {
                format!("box {} {} {}", at(area), numbers(&[*gray, *line]), or_dash(*dash))
            }
            Op::Line { from, to, gray, width, dash } => {
                format!("line {} {}", numbers(&[from.0, from.1, to.0, to.1, *gray, *width]), or_dash(*dash))
            }
            Op::Fill { shape: s, gray } => format!("fill {} {}", float_to_string(*gray), shape(s)),
            Op::Stroke { shape: s, gray, width, dash, round } => {
                format!("stroke {} {} {round} {}", numbers(&[*gray, *width]), or_dash(*dash), shape(s))
            }
            Op::Text(t) => {
                let all = [t.size, t.x, t.baseline, t.gray, t.tracking];
                format!("text {} {} {}", t.weight.name(), numbers(&all), t.text)
            }
            Op::Card { name, area } => format!("card {} {name}", at(area)),
            Op::Artwork { name, area } => format!("art {} {name}", at(area)),
            Op::Back(area) => format!("back {}", at(area)),
            Op::FillRgb { area, rgb } => format!("rgb {} {rgb}", at(area)),
            Op::Paint { area, role } => format!("paint {} {role}", at(area)),
            Op::Tag { tag, area } => format!("tag {} {tag}", at(area)),
            Op::Group { kind, ops } => {
                inner = ops;
                format!("group {kind}")
            }
            Op::Clip { area, ops } => {
                inner = ops;
                format!("clip {}", at(area))
            }
            Op::Faded { alpha, ops } => {
                inner = ops;
                format!("faded {}", float_to_string(*alpha))
            }
        };
        out.push(format!("{step}{said}"));
        lines(inner, &format!("{step}  "), out);
    }
}

pub fn drawing(d: &Drawing) -> Value {
    let mut out = vec![numbers(&[d.width, d.height])];
    lines(&d.ops, "", &mut out);
    Value::Array(out.iter().map(|l| said(l)).collect())
}

// ---- guide-ink ---------------------------------------------------------------------------------------------------------

fn grids() -> Value {
    let kind = |name: &str, t: &Type| {
        [name.to_string(), format!("{} {}", numbers(&[t.size, t.lead, t.wrap_lead]), t.weight.name())]
    };
    let mut out: Vec<Value> = GRIDS
        .iter()
        .map(|g| {
            let sizes = [g.width, g.height, g.column, g.gutter, g.margin, g.top, g.head_line];
            let rest = [g.folio_line.unwrap_or(-1.0), g.line(), g.between_margins()];
            let spans: Vec<Value> = (0..=11)
                .flat_map(|n| [bits(g.span(n)), bits(g.x(n)), bits(g.line_y(n)), json!(g.next_field(n))])
                .collect();
            let counts = [-5.0, 0.0, 0.01, 0.03, 24.0, 24.02, 24.03, 100.0].map(|h| g.lines_of(h));
            let types = [kind("label", &g.scale.label), kind("body", &g.scale.body), kind("big", &g.scale.big)];
            json!({
                "name": g.name,
                "numbers": sizes.iter().chain(&rest).map(|x| bits(*x)).collect::<Vec<_>>(),
                "counts": [g.columns, g.lines, g.field_lines],
                "types": types,
                "spans": spans,
                "lines": counts,
            })
        })
        .collect();
    out.push(bits(book_grid::card_height(52.0)));
    Value::Array(out)
}

fn face_answers(input: &Value) -> Value {
    let faces = faces(input);
    let texts = list(input, "texts");
    let each = [Weight::Regular, Weight::Medium, Weight::Bold, Weight::Mono].map(|w| {
        let f = faces.by_weight(w);
        let said = |t: &String| {
            let runs = f.runs(t);
            let runs: Vec<String> =
                runs.iter().map(|r| format!("{}{}", if r.fallback { "~" } else { "" }, r.text)).collect();
            let mut widths = [12.0, 16.0, 24.0].map(|s| bits(f.width(t, s, 0.0))).to_vec();
            widths.push(bits(f.width(t, 24.0, -0.24)));
            json!({ "runs": runs, "widths": widths })
        };
        let caps = [12.0, 16.0, 24.0].map(|s| bits(f.cap_height(s)));
        json!({ "weight": w.name(), "caps": caps, "texts": texts.iter().map(said).collect::<Vec<_>>() })
    });
    json!(each)
}

fn mark(m: Option<&BookMark>) -> Value {
    let or = |frame: &Option<String>| frame.clone().unwrap_or("-".to_string());
    match m {
        None => Value::Null,
        Some(BookMark::Card { name, card, frame }) => json!(["card", name, card, or(frame)]),
        Some(BookMark::Deck { name, cover, frame }) => json!(["deck", name, cover, or(frame)]),
        Some(BookMark::Term { name, term }) => json!(["term", name, term.id]),
    }
}

fn refs(name: &str) -> Option<(String, String)> {
    let (said, to) = match name {
        "#fig" => ("Figure 1.1", "a/1"),
        "^n" => ("\u{b9}", "notes"),
        _ => return None,
    };
    Some((said.to_string(), to.to_string()))
}

fn set(input: &Value) -> Value {
    let faces = faces(input);
    let grid = *GRIDS.iter().find(|g| g.name == text(input, "grid")).expect("a grid");
    let which = text(input, "marks");
    let (label, body, big) = (grid.scale.label, grid.scale.body, grid.scale.big);
    let width = grid.span(5);
    Names::read(input).marks(which, |marks| {
        let mut p = Pen::new(&faces, "Wisp", grid);
        p.marks = if which == "all" { marks.with_refs(&refs) } else { marks };
        let each = |t: &String| {
            let mut heights: Vec<Value> = [label, body, big]
                .iter()
                .flat_map(|k| [bits(p.set_height(t, width, *k)), json!(p.line_count(t, width, *k))])
                .collect();
            heights.push(bits(p.set_height(t, 60.0, Setting::from(body).at_most(2))));
            let drawn = p.record(width, |p| {
                let mut y = p.set(t, 8.0, 24.0, width, body);
                y += p.set(t, 0.0, y, width, Setting { gray: 0.5, ..label.into() });
                y += p.set(t, 0.0, y, 120.0, Setting::from(big).in_face(Weight::Medium).at_most(2));
                p.right(t, width, y, label);
                y += p.label(t, 1.0, y, 90.0);
                y
            });
            let words: Vec<Value> =
                book_marks::words(t, &p.marks).iter().map(|(w, m)| json!([w, mark(m.as_ref())])).collect();
            json!({ "heights": heights, "drawn": drawing(&drawn), "words": words })
        };
        Value::Array(list(input, "texts").iter().map(each).collect())
    })
}

fn pen_words(input: &Value) -> Value {
    let (names, texts) = (list(input, "names"), list(input, "texts"));
    with_pen(input, book_grid::PHONE, |p| {
        let mut fit: Vec<String> = texts.iter().map(|t| p.fit(t, Weight::Regular, 16.0, 100.0)).collect();
        fit.push(p.fit("abc", Weight::Regular, 16.0, 1.0));
        let mut wrap: Vec<Vec<String>> = texts.iter().map(|t| p.wrap(t, Weight::Medium, 12.0, 80.0, 0.5)).collect();
        wrap.push(p.wrap("abc", Weight::Medium, 12.0, 1.0, 0.0));
        let medium = |t: &str| p.faces.medium.width(t, pen::PLACEHOLDER, 0.0);
        let boxes = [(52.0, 76.0), (90.0, 36.0)];
        let blank: Vec<Vec<String>> =
            names.iter().chain(&texts).flat_map(|n| boxes.map(|(w, h)| pen::placeholder(n, &medium, w, h))).collect();
        let boxes = [(0.0, 0.0, 52.0, 52.0), (3.0, 5.0, 100.0, 40.0), (0.0, 0.0, 10.0, 90.0)];
        let cover: Vec<Value> = boxes
            .iter()
            .map(|(x, y, w, h)| pen::cover_art(Area::new(*x, *y, *w, *h)))
            .flat_map(|a| [a.x, a.top, a.w, a.h])
            .map(bits)
            .collect();
        let cards = p.record(100.0, |p| {
            p.printed("Alpha Wisp", 1.0, 2.0, 52.0, false);
            p.printed("Bravo Wisp", 60.0, 2.0, 40.0, true);
            p.square("Nobody", 0.0, 90.0, 30.0);
            7.0
        });
        let fade = [0.0, 0.4, 0.41, 0.5, 0.75, 1.0].map(|t| bits(pen::fade(t)));
        let two = [0, 7, 12, 123, -1].map(pen::two);
        json!({
            "short": names.iter().map(|n| p.short(n)).collect::<Vec<_>>(),
            "fit": fit,
            "wrap": wrap,
            "placeholder": blank,
            "fade": fade,
            "two": two,
            "cover": cover,
            "cards": drawing(&cards),
        })
    })
}

fn who(input: &Value) -> Value {
    let (names, heads) = (list(input, "names"), list(input, "heads"));
    Names::read(input).marks(text(input, "marks"), |m| {
        let drawn: Vec<Value> =
            names.iter().filter_map(|n| m.resolve(n)).map(|k| drawing(&book_marks::drawing(&k, 11.52))).collect();
        let known: Vec<Value> =
            names.iter().flat_map(|n| [json!(m.frame_of(n)), json!(m.stats_of(n).is_some())]).collect();
        json!({
            "resolved": names.iter().map(|n| mark(m.resolve(n).as_ref())).collect::<Vec<_>>(),
            "titled": heads.iter().map(|h| m.titled(h)).collect::<Vec<_>>(),
            "deckIn": heads.iter().map(|h| mark(m.deck_in(h).as_ref())).collect::<Vec<_>>(),
            "body": m.body("Set it in the Main Phase."),
            "terms": m.terms,
            "known": known,
            "drawn": drawn,
        })
    })
}

fn symbols() -> Value {
    let marks = Names(Vec::new());
    let one = |s: f32, draw: &dyn Fn(&mut Ink)| {
        let mut ink = Ink::default();
        draw(&mut ink);
        drawing(&ink.drawing(s, s))
    };
    let mut out: Vec<Value> = marks.marks("terms", |_| {
        neue_core::ai::report::book::book_glossary::TERMS
            .iter()
            .flat_map(|t| [8.0, 12.0, 40.0].map(|s| one(s, &|ink| glossary_symbols::draw(ink, t.id, 1.5, 2.5, s))))
            .collect()
    });
    out.extend(['M', 'B', 'E'].map(|c| one(20.0, &|ink| glossary_symbols::draw_phase(ink, c, 0.0, 0.0, 20.0, true))));
    Value::Array(out)
}

/// A painter that puts down what it is handed, as a recording ink does.
#[derive(Default)]
struct Again {
    held: Vec<(Vec<Op>, Option<Area>)>,
    ops: Vec<Op>,
}

impl Painter for Again {
    fn paint(&mut self, op: Op) {
        self.ops.push(op);
    }

    fn open(&mut self, _: &Op, area: Option<Area>) {
        self.held.push((std::mem::take(&mut self.ops), area));
    }

    fn close(&mut self, op: &Op) {
        let (outer, moved) = self.held.pop().expect("one opened");
        let inner = std::mem::replace(&mut self.ops, outer);
        self.ops.push(match op.clone() {
            Op::Group { kind, .. } => Op::Group { kind, ops: inner },
            Op::Clip { .. } => Op::Clip { area: moved.expect("a clip's place"), ops: inner },
            Op::Faded { alpha, .. } => Op::Faded { alpha, ops: inner },
            other => panic!("{other:?} holds nothing"),
        });
    }
}

fn moved(input: &Value) -> Value {
    let base = with_pen(input, book_grid::PHONE, |p| {
        p.record(50.0, |p| {
            let small = Area::new(1.0, 1.0, 2.0, 3.0);
            p.ink.fill_rect(1.0, 2.0, 3.0, 4.0, 0.5);
            p.ink.stroke_rect(Area::new(1.0, 2.0, 3.0, 4.0), 0.0, 1.0, Some(2.0));
            p.ink.dashed_line((0.0, 0.0), (1.0, 1.0), 0.0, 1.0, 3.0);
            p.ink.fill(Shape::circle(5.0, 5.0, 2.0), 0.1);
            p.ink.stroke(Shape::polygon(&[(0.0, 0.0), (1.0, 2.0), (3.0, 4.0)]), 0.0, 1.0, None, true);
            p.ink.text(Weight::Regular, 16.0, (1.0, 2.0), "a\u{30fb}b", 0.0, 0.0);
            p.ink.text(Weight::Regular, 16.0, (1.0, 2.0), "", 0.0, 0.0);
            p.ink.card("Alpha Wisp", small);
            p.ink.artwork("Alpha Wisp", small);
            p.ink.back(small);
            p.ink.fill_rgb(small, 255);
            p.ink.paint(small, "xyz");
            p.group("figure", |p| {
                p.ink.clip(Area::new(1.0, 2.0, 3.0, 4.0), |ink| {
                    ink.faded(0.5, |ink| {
                        ink.card("Bravo Wisp", Area::new(9.0, 9.0, 9.0, 9.0));
                        ink.tag("card:x", Area::new(1.0, 2.0, 3.0, 4.0));
                    });
                });
            });
            50.0
        })
    });
    let mut again = Again::default();
    base.paint(&mut again, 10.0, 20.5);
    let painted = Drawing { width: 1.0, height: 1.0, ops: again.ops };
    let mut ink = Ink::default();
    ink.replay(&base, 10.0, 20.5);
    assert_eq!(ink.drawing(1.0, 1.0), painted, "a drawing recorded again is what a painter is handed");
    let named = |all: Vec<(&str, Area)>| -> Vec<String> {
        all.iter().map(|(n, a)| format!("{n} {}", float_to_string(a.x))).collect()
    };
    json!({
        "drawn": drawing(&base),
        "moved": drawing(&painted),
        "cards": named(base.cards()),
        "tags": named(base.tags()),
        "flat": base.flat().len(),
    })
}

fn frames(input: &Value) -> Value {
    let names = Names::read(input);
    let kind = |n: &str| {
        names.stats(n).map(|s| match s.frame.as_str() {
            "spell" => 'S',
            "trap" => 'T',
            _ => 'M',
        })
    };
    let each = |l: &String| {
        let line: Line = kotlinx::decode(l, &guide_book::JSON).expect("a line");
        let states = book_kinds::frame_states(&line, &kind);
        states.iter().map(|f| json!([f.up, f.down, f.active, f.changed])).collect::<Vec<_>>()
    };
    json!(list(input, "lines").iter().map(each).collect::<Vec<_>>())
}

fn engine(web: &str) -> Value {
    let edges: Vec<Edge> = web
        .split(' ')
        .filter_map(|e| e.split_once('>'))
        .map(|(a, b)| Edge { from: a.to_string(), to: b.to_string(), verb: "v".to_string() })
        .collect();
    let l = EngineLayout::of(&edges).expect("a web Kotlin lays out");
    json!({
        "rows": l.rows,
        "edges": l.edges.iter().map(|e| format!("{}>{}", e.from, e.to)).collect::<Vec<_>>(),
        "hubs": l.hubs,
        "rowOf": (["a", "c", "nobody"].map(|c| l.row_of(c))),
    })
}

pub fn guide_ink(input: &Value) -> Value {
    match text(input, "op") {
        "grids" => grids(),
        "faces" => face_answers(input),
        "set" => set(input),
        "pen" => pen_words(input),
        "marks" => who(input),
        "symbols" => symbols(),
        "colours" => {
            let each = |f: &Value| {
                let (above, below) = book_marks::bands(f.as_str());
                json!([above, below, book_marks::pendulum(f.as_str())])
            };
            Value::Array(field(input, "frames").as_array().expect("frames").iter().map(each).collect())
        }
        "moved" => moved(input),
        "frames" => frames(input),
        "guess" => {
            let book = book_of(text(input, "book"));
            json!(list(input, "names").iter().map(|n| book_kinds::guess_kind(&book, n)).collect::<Vec<_>>())
        }
        "engine" => Value::Array(list(input, "webs").iter().map(|w| engine(w)).collect()),
        other => panic!("no such question: {other}"),
    }
}

// ---- guide-drawings ----------------------------------------------------------------------------------------------------

fn chart(input: &Value) -> Value {
    let Block::Chart(b) = kotlinx::decode(text(input, "block"), &guide_book::JSON).expect("a block") else {
        panic!("not a chart");
    };
    let asked = field(input, "asked").as_array().expect("decks");
    let shown = if b.computed() { asked.len() } else { 1 };
    let each = |a: &Value| {
        let (deck, held, most) = (int(&a[0]), int(&a[1]), int(&a[2]));
        let Some(m) = book_charts::model(&b, deck, held, if deck == 5 { " " } else { "starters" }, most) else {
            return Value::Null;
        };
        json!([book_grid::PHONE, book_grid::DESK].map(|g| {
            with_pen(input, g, |p| drawing(&p.record(g.span(6), |p| book_charts::draw(p, &m, 24.0, g.span(6)))))
        }))
    };
    Value::Array(asked[..shown].iter().map(each).collect())
}

fn formula(input: &Value) -> Value {
    let t = text(input, "math");
    json!([book_grid::PHONE, book_grid::DESK].map(|g| {
        with_pen(input, g, |p| -> Result<Value, book_math::Fault> {
            let whole = book_math::laid(p, &book_math::parse(t)?);
            let room = g.span(5);
            let rows = book_math::rows(p, t, room)?;
            let rows = rows.map(|rows| rows.iter().flat_map(|(b, x)| [bits(b.w), bits(*x)]).collect::<Vec<_>>());
            let mut height = Ok(None);
            let drawn = p.record(room, |p| {
                height = book_math::set(p, t, 4.0, 24.0, room);
                1.0
            });
            Ok(json!({
                "box": ([whole.w, whole.up, whole.down].map(bits)),
                "fits": book_math::fits_phone(p, t)?,
                "rows": rows,
                "height": height?.map(bits),
                "drawn": drawing(&drawn),
            }))
        })
        .unwrap_or_else(|fault| json!({ "at": fault.at }))
    }))
}

fn visual(input: &Value) -> Value {
    let names = Names::read(input);
    let width = if int(field(input, "width")) == 352 { 352.0 } else { 704.0 };
    let chosen: Vec<i32> = field(input, "chosen").as_array().expect("targets").iter().map(int).collect();
    let v = CannonsVisual::new(Cannons::of(&list(input, "extra"), &|n| names.stats(n)), &chosen, width);
    let grid = if book_visuals::phone(width) { book_grid::PHONE } else { book_grid::SLIDES };
    with_pen(input, grid, |p| {
        Value::Array(v.parts.iter().map(|part| drawing(&p.record(width, |p| v.draw_part(p, part)))).collect())
    })
}

pub fn guide_drawings(input: &Value) -> Value {
    match text(input, "op") {
        "chart" => chart(input),
        "wholes" => {
            let share = |v: &Value| {
                let bits = u64::from_str_radix(text(v, "bits"), 16).expect("bits");
                assert_eq!(double_bits(f64::from_bits(bits)), *v);
                book_charts::whole(f64::from_bits(bits))
            };
            json!(field(input, "shares").as_array().expect("shares").iter().map(share).collect::<Vec<_>>())
        }
        "math" => formula(input),
        "visual" => visual(input),
        "palette" => {
            let roles = book_visuals::PALETTE.iter().map(|(r, ..)| *r).chain(["nobody"]);
            let hex = book_visuals::hex;
            json!(
                roles
                    .map(|r| [r.to_string(), hex(book_visuals::light(r)), hex(book_visuals::dark(r))])
                    .collect::<Vec<_>>()
            )
        }
        other => panic!("no such question: {other}"),
    }
}
