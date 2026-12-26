//! What the Item tab asks of a picture, cards, a number, a table and a chart.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::present::present_model::{Chart, ChartSeries, Element, Stat, shape_name};

use super::super::cards::For;
use super::super::form::{Form, Hold};
use super::super::menus;
use super::{Of, on_elements, quiet, sentence, words};
use crate::menus::Ask;
use crate::shell::App;

impl Of<'_> {
    pub(super) fn picture(form: &mut Form, e: &Element) {
        let replace = form
            .word("Replace", |app| super::super::ask_picture(app, super::super::Picks::Replace, Ask::ChoosePicture))
            .opens();
        let name = |fit: &str| if fit == Element::FIT_COVER { "Fill".to_string() } else { "Fit".to_string() };
        let fits = words(&[Element::FIT_COVER, Element::FIT_CONTAIN], &e.image_fit, name, |app, fit| {
            on_elements(app, "Fit", None, |e| Element { image_fit: fit.into(), ..e });
        });
        let holds = vec![Hold::Flow(vec![replace]), form.one(fits)];
        form.part("Picture", None, holds);
        let shapes = [
            Element::SHAPE_RECT,
            Element::SHAPE_ROUNDED,
            Element::SHAPE_ELLIPSE,
            Element::SHAPE_DIAMOND,
            Element::SHAPE_STAR,
        ];
        let shapes = words(
            &shapes,
            &e.shape,
            |s| shape_name(s).into(),
            |app, shape| {
                on_elements(app, "Mask", None, |e| {
                    let corner = if shape == Element::SHAPE_ROUNDED { 32.0 } else { e.corner };
                    Element { shape: shape.into(), corner, ..e }
                });
            },
        );
        let menu = form.menu("Shape", shapes);
        form.part("Shape", None, vec![menu]);
        Self::border(form, e, false);
        let paste = menus::key_of(DeskAction::PresentPaste).unwrap_or_default();
        let line =
            format!("A picture can be pasted ({paste}) or dropped on the slide too: it comes in as a new picture.");
        form.alone(vec![quiet(&line)]);
    }

    pub(super) fn cards(&self, form: &mut Form, e: &Element) {
        let several = e.kind == Element::CARDS;
        let choose = form.word("Choose", |app| super::super::cards::open(app, &For::Replace)).opens();
        let mut holds = vec![Hold::Flow(vec![choose])];
        if several {
            let ways = [Element::CARDS_ROW, Element::CARDS_FAN, Element::CARDS_GRID];
            let ways = words(&ways, &e.card_layout, sentence, |app, way| {
                on_elements(app, "Layout", None, |e| Element { card_layout: way.into(), ..e });
            });
            holds.push(form.one(ways));
        }
        let names: Vec<&str> = e.cards.iter().filter_map(|id| self.card(*id)).map(|card| card.name.as_str()).collect();
        let names = names.join(", ");
        holds.push(quiet(if kotlin::is_blank(&names) { "No cards yet" } else { &names }));
        form.part(if several { "Cards" } else { "Card" }, None, holds);
        if several {
            let names = form.switch("Names under the cards", None, e.card_labels, |app, on| {
                on_elements(app, "Names", None, |e| Element { card_labels: on, ..e });
            });
            form.alone(vec![names]);
        }
    }

    pub(super) fn stat(form: &mut Form, stat: &Stat) {
        let mut one = |label: Option<&str>, value: String, none: &'static str, set: fn(&mut Stat, &str)| {
            let own = stat.clone();
            form.field(label, &value, none, move |app, words| {
                let mut next = own.clone();
                set(&mut next, words);
                on_elements(app, "Number", Some("stat"), |e| Element { stat: Some(next.clone()), ..e });
            })
        };
        let number = one(Some("Number"), stat.value.clone(), "", |s, v| s.value = v.into());
        let counts = vec![
            one(None, stat.label.clone(), "", |s, v| s.label = v.into()),
            one(None, stat.sub.clone(), "A line under it", |s, v| s.sub = v.into()),
        ];
        form.alone(vec![number]);
        form.part("What it counts", None, counts);
    }

    pub(super) fn table(form: &mut Form, table: &[Vec<String>]) {
        let text = table.iter().map(|row| row.join(" | ")).collect::<Vec<_>>().join("\n");
        let rows = form.notes(&text, "Matchup | First | Second", |app, words| {
            let lines = words.lines().filter(|line| !kotlin::is_blank(line));
            let cells = |line: &str| line.split('|').map(|cell| kotlin::trim(cell).to_string()).collect();
            let table: Vec<Vec<String>> = lines.map(cells).collect();
            on_elements(app, "Table", Some("table"), |e| Element { table: table.clone(), ..e });
        });
        form.part("Rows", Some("one a line, cells split by |"), vec![rows]);
    }

    pub(super) fn chart(form: &mut Form, chart: &Chart) {
        fn put(app: &mut App, key: Option<&str>, chart: &Chart) {
            on_elements(app, "Chart", key, |e| Element { chart: Some(chart.clone()), ..e });
        }
        let kinds = [Chart::COLUMN, Chart::BAR, Chart::LINE, Chart::PIE, Chart::DONUT];
        let own = chart.clone();
        let kinds = words(&kinds, &chart.kind, sentence, move |app, kind| {
            put(app, None, &Chart { kind: kind.into(), ..own.clone() });
        });
        let menu = form.menu("Chart", kinds);
        form.part("Chart", None, vec![menu]);
        let own = chart.clone();
        let labels = form.field(None, &chart.labels.join(", "), "", move |app, words| {
            let labels = words.split(',').map(kotlin::trim).filter(|label| !label.is_empty());
            put(app, Some("chart"), &Chart { labels: labels.map(str::to_string).collect(), ..own.clone() });
        });
        form.part("Labels", Some("split by commas"), vec![labels]);
        let own = chart.clone();
        let values = form.notes(&series(&chart.series), "Win rate: 60, 45, 52", move |app, words| {
            put(app, Some("chart"), &Chart { series: read_series(words), ..own.clone() });
        });
        form.part("Values", Some("one series a line: name: 1, 2, 3"), vec![values]);
        let own = chart.clone();
        let percent = form.switch("Percentages", None, chart.percent, move |app, on| {
            put(app, None, &Chart { percent: on, max: on.then_some(100.0), ..own.clone() });
        });
        form.alone(vec![percent]);
    }
}

/// A chart's series as they are written: a line each, its name before its numbers.
fn series(all: &[ChartSeries]) -> String {
    let number = |v: &f32| {
        if v.round().to_bits() == v.to_bits() { super::super::form::shown(*v) } else { kotlin::float_to_string(*v) }
    };
    let line = |s: &ChartSeries| format!("{}: {}", s.name, s.values.iter().map(number).collect::<Vec<_>>().join(", "));
    all.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The same read back; what is no number is passed over.
fn read_series(text: &str) -> Vec<ChartSeries> {
    let line = |line: &str| {
        let (name, values) = line.split_once(':').unwrap_or(("", line));
        let values = values.split(',').filter_map(|v| kotlin::to_float_or_null(kotlin::trim(v))).collect();
        ChartSeries { name: kotlin::trim(name).to_string(), values, ..ChartSeries::new() }
    };
    text.lines().filter(|text| !kotlin::is_blank(text)).map(line).collect()
}
