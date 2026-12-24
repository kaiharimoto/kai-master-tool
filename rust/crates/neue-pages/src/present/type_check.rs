//! Whether a slide's words can be read by whoever watches it at 1080p (`SlideTypeCheck.kt`), asked of the painter's own faces,
//! tracking, line breaks and shrinking.

use neue_core::kotlin;
use neue_core::present::ai::present_report::SMALLEST;
use neue_core::present::play::present_show::CompiledShow;
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::Element;
use neue_core::present::profile_review::Finding;
use neue_kit::layout::kotlin_round;

use super::paint::MAX_MEASURE;
use super::paint::words::{Setting, fitted, role_look};

/// One element's words as they are drawn (`Measure`).
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    /// What it is called: its name, its first words, or "Text".
    pub subject: String,
    /// How much of its own size it is drawn at.
    pub fit: f32,
    /// The smallest of its words, in pixels of a 1080p slide.
    pub size: f32,
    /// It does not fit its box however small.
    pub overflows: bool,
    /// Its lines, as they break.
    pub lines: Vec<String>,
}

impl Measure {
    /// `issue()`: what is wrong with it, in words.
    pub fn issue(&self) -> Option<String> {
        let subject = &self.subject;
        if self.overflows {
            Some(format!("{subject} does not fit. Widen the text box or split the explanation."))
        } else if self.size < SMALLEST {
            Some(format!("{subject} reads at {} px. Give it more room.", kotlin_round(self.size)))
        } else if self.fit < 0.76 {
            Some(format!("{subject} shrinks to {}%. Check the line breaks.", kotlin_round(self.fit * 100.0)))
        } else {
            None
        }
    }
}

fn subject(e: &Element) -> String {
    if !kotlin::is_blank(&e.name) {
        return e.name.clone();
    }
    let words = e.plain_text();
    let first: Vec<u16> = kotlin::lines(&words).first().copied().unwrap_or_default().encode_utf16().take(40).collect();
    let first = String::from_utf16_lossy(&first);
    if kotlin::is_blank(&first) { "Text".to_string() } else { first }
}

/// `measure(…)`: every element with words on slide `i` of `show`.
pub fn measure(set: Setting<'_>, show: &CompiledShow, i: i32) -> Vec<Measure> {
    let slide = usize::try_from(i).ok().and_then(|i| show.presentation.slides.get(i));
    let Some(slide) = slide else { return Vec::new() };
    let stage = show.stage(i);
    let said = slide.elements.iter().filter(|e| e.kind == Element::TEXT && !kotlin::is_blank(&e.plain_text()));
    said.map(|e| {
        let room = geometry::of(e, &stage);
        let within = |v: f32, least: i32| kotlin_round(v - 2.0 * e.padding).clamp(least, MAX_MEASURE) as f32;
        let (w, h) = (within(room.w, 1), within(room.h, 0));
        let (fit, laid) = fitted(|fit| set.text(&e.paras, &e.role, fit, 1.0, w), h, e.fit == Element::FIT_SHRINK);
        let look = role_look(&e.role, set.theme);
        let sizes = e.paras.iter().flat_map(|p| &p.runs).map(|run| run.style.size.unwrap_or(look.size));
        let smallest = sizes.reduce(f32::min).unwrap_or(look.size);
        let overflows = laid.height() > h;
        Measure { subject: subject(e), fit, size: smallest * fit, overflows, lines: laid.lines() }
    })
    .collect()
}

/// `findings(measures, i)`: what is wrong with them, on slide `i`.
pub fn findings(measures: &[Measure], i: i32) -> Vec<Finding> {
    measures.iter().filter_map(Measure::issue).map(|message| Finding { slide: Some(i), message }).collect()
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::{Para, Presentation, RunStyle, Slide};
    use neue_core::present::themes;
    use neue_kit::text::Raster;

    use super::super::paint::faces::SlideFaces;
    use super::*;

    fn asked(e: Element) -> Vec<Measure> {
        let slide = Slide { elements: vec![e], ..Slide::new("s") };
        let show = CompiledShow::new(Presentation { slides: vec![slide], ..Presentation::new("p", "P") });
        let (faces, theme) = (SlideFaces::new().expect("the faces"), themes::of(themes::PAPER));
        measure(Setting { faces: &faces, theme: &theme, raster: Raster::compose() }, &show, 0)
    }

    fn words(text: &str, size: f32, w: f32, h: f32) -> Element {
        let style = RunStyle { size: Some(size), ..RunStyle::new() };
        Element { w, h, paras: vec![Para::of(text, style, Para::ALIGN_LEFT)], ..Element::new("e", Element::TEXT) }
    }

    #[test]
    fn words_with_room_say_nothing_and_the_rest_say_what_to_do() {
        let issue = |e: Element| asked(e).first().and_then(Measure::issue);
        assert_eq!(issue(words("A line", 40.0, 900.0, 200.0)), None);
        assert_eq!(asked(words("  ", 40.0, 900.0, 200.0)), []);
        let small = Element { name: "The note".into(), ..words("A line", 20.4, 900.0, 200.0) };
        assert_eq!(issue(small).as_deref(), Some("The note reads at 20 px. Give it more room."));
        let long = "made up ".repeat(30);
        let tight = asked(words(&long, 60.0, 900.0, 330.0)).remove(0);
        assert!((0.5..0.76).contains(&tight.fit), "{tight:?}");
        let told = tight.issue().expect("an issue");
        let head = "made up made up made up made up made up ";
        assert_eq!(told, format!("{head} shrinks to {}%. Check the line breaks.", kotlin_round(tight.fit * 100.0)));
        let never = Element { fit: Element::FIT_NONE.into(), ..words("A\u{e9}b two", 90.0, 200.0, 100.0) };
        assert_eq!(asked(never.clone())[0].lines, ["A\u{e9}b", "two"]);
        assert_eq!(
            issue(never).as_deref(),
            Some("A\u{e9}b two does not fit. Widen the text box or split the explanation.")
        );
    }

    #[test]
    fn a_finding_names_its_slide() {
        let all = asked(words("A line", 10.0, 900.0, 200.0));
        let found = findings(&all, 3);
        assert_eq!((found.len(), found[0].slide), (1, Some(3)));
    }
}
