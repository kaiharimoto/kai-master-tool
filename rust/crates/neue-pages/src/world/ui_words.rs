//! `UiWords.kt`: an app's screen in words, for Ai trying its own app: each widget a line, further in as it nests, with the id
//! the next event needs and its value.

use neue_core::kotlin;
use neue_core::world::apps::ui_node::{Ui, UiNode, UiOption};

use super::runs::first;

/// `MAX_LINES`: a larger screen says how many more.
const MAX_LINES: usize = 160;

/// `UiWords.num`: a whole number as one.
fn num(d: f64) -> String {
    if (d - d.floor()).abs() == 0.0 && d.abs() < 1e15 { format!("{}", d as i64) } else { kotlin::double_to_string(d) }
}

fn id(id: Option<&str>) -> String {
    id.map(|id| format!(" [{id}]")).unwrap_or_default()
}

fn unless_blank(words: &str, said: impl FnOnce(&str) -> String) -> String {
    if kotlin::is_blank(words) { String::new() } else { said(words) }
}

fn values(options: &[UiOption], most: usize) -> String {
    options.iter().take(most).map(|o| o.value.as_str()).collect::<Vec<_>>().join(", ")
}

struct Lines {
    out: Vec<String>,
    more: usize,
}

impl Lines {
    fn line(&mut self, depth: usize, words: &str) {
        if self.out.len() >= MAX_LINES {
            self.more += 1;
        } else {
            self.out.push(format!("{}{words}", "  ".repeat(depth)));
        }
    }

    fn under(&mut self, depth: usize, words: &str, children: &[UiNode]) {
        self.line(depth, words);
        for child in children {
            self.walk(child, depth + 1);
        }
    }

    #[allow(clippy::too_many_lines)] // Each widget's line, once.
    fn walk(&mut self, node: &UiNode, depth: usize) {
        let say = match &node.ui {
            Ui::Col { children, .. } => return children.iter().for_each(|child| self.walk(child, depth)),
            Ui::Row { children, .. } => return self.under(depth, "row:", children),
            Ui::Grid { children, columns, .. } => return self.under(depth, &format!("grid of {columns}:"), children),
            Ui::Section { title, children } => {
                return self.under(depth, &format!("section \u{201c}{title}\u{201d}:"), children);
            }
            Ui::Divider | Ui::Space { .. } => return,
            Ui::Kv { rows } => return rows.iter().take(40).for_each(|(k, v)| self.line(depth, &format!("{k}: {v}"))),
            Ui::Table { id: of, columns, rows, more, pickable, .. } => {
                let picks = if *pickable { " (rows pickable: pick with the row's number from 0)" } else { "" };
                self.line(depth, &format!("table{}: {}{picks}", id(of.as_deref()), columns.join(" | ")));
                rows.iter().take(12).for_each(|row| self.line(depth + 1, &row.join(" | ")));
                let all = rows.len() + more;
                if all > 12 {
                    self.line(depth + 1, &format!("\u{2026} {} more rows", all - 12));
                }
                return;
            }
            Ui::Text { text, .. } => format!("text: {}", first(text, 200)),
            Ui::Stat { value, label, note } => {
                let label = unless_blank(label, |l| format!(" \u{2014} {l}"));
                format!("stat: {value}{label}{}", unless_blank(note, |n| format!(" ({n})")))
            }
            Ui::Note { text } => format!("note: {}", first(text, 200)),
            Ui::Markdown { text } => {
                let top = kotlin::lines(text).first().copied().unwrap_or_default();
                format!("markdown: {}\u{2026}", first(top, 160))
            }
            Ui::Button { id: of, label, primary, copy, open, disabled } => {
                let mut said = format!("button \u{201c}{label}\u{201d}{}", id(Some(of)));
                said.push_str(if *primary { " (primary)" } else { "" });
                said.push_str(if *disabled { " (disabled)" } else { "" });
                said.push_str(&open.as_ref().map(|to| format!(" opens {to}")).unwrap_or_default());
                said.push_str(if copy.is_some() { " copies text" } else { "" });
                said
            }
            Ui::Input { id: of, label, value, number, .. } => {
                let number = if *number { " (number)" } else { "" };
                format!("input \u{201c}{label}\u{201d}{} = \u{201c}{value}\u{201d}{number}", id(Some(of)))
            }
            Ui::Stepper { id: of, label, value, min, max, .. } => amount("stepper", (of, label), [*value, *min, *max]),
            Ui::Slider { id: of, label, value, min, max, .. } => amount("slider", (of, label), [*value, *min, *max]),
            Ui::Select { id: of, label, value, options } => {
                let more = if options.len() > 12 { "\u{2026}" } else { "" };
                format!("{}{more}", choice("select", (of, label), value.as_deref(), &values(options, 12)))
            }
            Ui::Segmented { id: of, label, value, options } => {
                choice("segmented", (of, label), value.as_deref(), &values(options, usize::MAX))
            }
            Ui::Toggle { id: of, label, value } => {
                format!("toggle \u{201c}{label}\u{201d}{} = {value}", id(Some(of)))
            }
            Ui::Checks { id: of, label, options, values: on } => {
                let of = id(Some(of));
                format!("checks \u{201c}{label}\u{201d}{of} = [{}] of {}", on.join(", "), values(options, 12))
            }
            Ui::CardPicker { id: of, label, value } => {
                let value = value.map_or_else(|| "none".to_string(), |v| v.to_string());
                format!("card picker \u{201c}{label}\u{201d}{} = {value} (send a passcode)", id(Some(of)))
            }
            Ui::DeckPicker { id: of, label, value } => {
                let value = value.as_deref().unwrap_or("none");
                format!("deck picker \u{201c}{label}\u{201d}{} = {value} (send a deck's id)", id(Some(of)))
            }
            Ui::Cards { id: of, cards, pickable } => {
                let cards = cards.iter().take(20).map(String::as_str).collect::<Vec<_>>().join(", ");
                format!("cards{}: {cards}{}", id(of.as_deref()), if *pickable { " (pickable)" } else { "" })
            }
            Ui::Card { card, large, label, id: of, pickable } => {
                let mut said = format!("card{}: {card}", id(of.as_deref()));
                said.push_str(&unless_blank(label, |l| format!(" \u{2014} {l}")));
                said.push_str(if *large { " (large)" } else { "" });
                said.push_str(if *pickable { " (pickable)" } else { "" });
                said
            }
            Ui::Board { kind, title, .. } => {
                format!("board {}{}", kind.serial_name(), unless_blank(title, |t| format!(" \u{201c}{t}\u{201d}")))
            }
            Ui::Progress { value, label } => {
                format!("progress {}%{}", (value * 100.0) as i32, unless_blank(label, |l| format!(" \u{2014} {l}")))
            }
            Ui::Empty { text } => format!("empty: {text}"),
            Ui::Broken { kind, why } => format!("BROKEN {kind}: {why}"),
            Ui::Unknown { kind } => format!("unknown widget \u{201c}{kind}\u{201d} (a newer version's)"),
        };
        self.line(depth, &say);
    }
}

fn amount(what: &str, (of, label): (&str, &str), [value, min, max]: [f64; 3]) -> String {
    let of = id(Some(of));
    format!("{what} \u{201c}{label}\u{201d}{of} = {} ({}\u{2013}{})", num(value), num(min), num(max))
}

fn choice(what: &str, (of, label): (&str, &str), value: Option<&str>, among: &str) -> String {
    format!("{what} \u{201c}{label}\u{201d}{} = {} of {among}", id(Some(of)), value.unwrap_or("none"))
}

/// `UiWords.describe(root)`.
pub fn describe(root: &UiNode) -> String {
    let mut lines = Lines { out: Vec::new(), more: 0 };
    lines.walk(root, 0);
    if lines.more > 0 {
        lines.out.push(format!("\u{2026} {} more lines", lines.more));
    }
    let said = lines.out.join("\n");
    if said.is_empty() { "(an empty screen)".to_string() } else { said }
}
