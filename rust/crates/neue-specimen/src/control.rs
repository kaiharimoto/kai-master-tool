//! Candidates that are wrong on purpose, and whether the comparison notices each.
//!
//! Every control starts from the reference handed in as a candidate, which is a perfect port, and changes one
//! picture in one way. It is noticed when the comparison says exactly what is expected of the touched picture and
//! finds every other picture untouched. Two of them are right on purpose (the reference itself, and a measure moved
//! by less than its tolerance): a comparison that refuses those is as useless as one that accepts everything.

use crate::compare::{Candidate, CandidateShot, Class, Level, LineReport, PictureReport, as_candidate, compare};
use crate::picture::{Picture, distance, parse_rgb};
use crate::reference::{Reference, Shot, band, square};
use crate::{BASELINE_DP, WIDTH_DP};

/// One control and what came of it.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// What was done to the candidate.
    pub name: String,
    /// What the comparison has to say about the touched picture.
    pub expected: String,
    /// What it said.
    pub found: String,
    /// Whether the two agree and no other picture was disturbed.
    pub noticed: bool,
}

/// What a control expects of the picture it touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expect {
    /// Nothing wrong, and no pixel different.
    Equal,
    /// A problem at this level.
    Problem(Level),
    /// A problem at this level, and its text further from the reference than a quarter of a pixel.
    ProblemBeyond(Level),
    /// A problem at this level and at no other, with the picture's pixels still compared and found equal.
    ProblemOnly(Level),
    /// Nothing wrong below the raster, exactly this class, and no line whose ink reads as the other cut.
    Class(Class),
    /// Text further from the reference than a quarter of a pixel and every line's ink nearer the family's other
    /// cut, whatever the candidate's own measures say.
    OtherCut,
}

impl Expect {
    fn word(self) -> String {
        match self {
            Self::Equal => "equal, nothing wrong".to_owned(),
            Self::Problem(level) => format!("refused at {level:?}"),
            Self::ProblemBeyond(level) => format!("refused at {level:?}, raster beyond"),
            Self::ProblemOnly(level) => format!("refused at {level:?} alone, raster equal"),
            Self::Class(class) => format!("nothing wrong, raster {}, no line's ink suspect", class.word()),
            Self::OtherCut => "raster beyond, every line's ink nearer the other cut".to_owned(),
        }
    }

    fn met(self, report: &PictureReport) -> bool {
        let has = |level: Level| report.problems.iter().any(|problem| problem.level == level);
        match self {
            Self::Equal => report.is_equal(),
            Self::Problem(level) => has(level),
            Self::ProblemBeyond(level) => has(level) && report.class() == Some(Class::Beyond),
            Self::ProblemOnly(level) => {
                has(level)
                    && report.problems.iter().all(|problem| problem.level == level)
                    && report.class() == Some(Class::Equal)
            }
            Self::Class(class) => report.problems.is_empty() && report.class() == Some(class) && suspects(report) == 0,
            Self::OtherCut => {
                report.class() == Some(Class::Beyond)
                    && !report.lines.is_empty()
                    && suspects(report) == report.lines.len()
            }
        }
    }
}

/// How many of the picture's lines hold ink that reads as the family's other cut.
fn suspects(report: &PictureReport) -> usize {
    report.lines.iter().filter(|line| LineReport::weight_suspect(line)).count()
}

fn found(report: &PictureReport) -> String {
    let mut levels: Vec<Level> = report.problems.iter().map(|problem| problem.level).collect();
    levels.sort_unstable();
    levels.dedup();
    let class = report.class().map_or("not compared", Class::word);
    let first = report.problems.first().map_or(String::new(), |problem| format!(" ({})", problem.what));
    let ink = match (suspects(report), report.lines.len()) {
        (0, _) => String::new(),
        (some, all) => format!(", ink suspect on {some} of {all} lines"),
    };
    if levels.is_empty() {
        format!("nothing wrong, raster {class}{ink}")
    } else {
        format!("refused at {levels:?}, raster {class}{ink}{first}")
    }
}

/// The picture most controls touch: Light, standard contrast, density 1.
const LIGHT: &str = "specimen-light-1x";
/// A density 2 picture, so a control is not only ever tried where a dp is a pixel.
const DARK_2X: &str = "specimen-dark-2x";

/// The controls being run, and what came of each so far.
struct Controls<'a> {
    reference: &'a Reference,
    outcomes: Vec<Outcome>,
}

impl Controls<'_> {
    /// Hands the reference in as a candidate with the picture `touched` changed by `change`, and keeps whether the
    /// comparison says `expect` of it and nothing of any other picture.
    fn control(&mut self, name: &str, touched: &str, expect: Expect, change: &dyn Fn(&Shot, &mut CandidateShot)) {
        let mut candidate = Candidate::of(self.reference);
        let shot = &self.reference.shots[touched];
        change(shot, candidate.shots.get_mut(touched).expect("a candidate made of the reference holds every name"));
        let report = compare(self.reference, &candidate);
        let mine = report.pictures.iter().find(|picture| picture.name == touched).expect("a report holds every name");
        let others = report.pictures.iter().filter(|picture| picture.name != touched).all(PictureReport::is_equal);
        self.outcomes.push(Outcome {
            name: format!("{name} ({touched})"),
            expected: expect.word(),
            found: if others { found(mine) } else { format!("{}, and another picture was disturbed", found(mine)) },
            noticed: others && expect.met(mine),
        });
    }
}

/// Runs every control against `reference`.
pub fn run(reference: &Reference) -> Vec<Outcome> {
    let mut controls = Controls { reference, outcomes: Vec::new() };
    right_on_purpose(&mut controls);
    presence(&mut controls);
    tokens(&mut controls);
    layout(&mut controls);
    measures(&mut controls);
    raster(&mut controls);
    drawn_wrong_by_the_studio(&mut controls);
    controls.outcomes
}

fn right_on_purpose(controls: &mut Controls) {
    controls.control("the reference itself", LIGHT, Expect::Equal, &|_, _| {});
    controls.control("a width less than its tolerance off", LIGHT, Expect::Equal, &|_, shot| {
        measure(shot, |line| line.measured.width = line.measured.width.map(|width| width + WIDTH_DP * 0.8));
    });
    controls.control("a baseline less than its tolerance off", DARK_2X, Expect::Equal, &|_, shot| {
        measure(shot, |line| line.measured.baseline = line.measured.baseline.map(|at| at - BASELINE_DP * 2.0 * 0.8));
    });
}

fn presence(controls: &mut Controls) {
    let reference = controls.reference;
    controls.control("a picture that is not there", DARK_2X, Expect::Problem(Level::Presence), &|_, shot| {
        *shot = Err("specimen-dark-2x.png: no such file".to_owned());
    });
    controls.control("a picture half the size", DARK_2X, Expect::Problem(Level::Presence), &|_, shot| {
        let small = &reference.shots["specimen-dark-1x"].picture;
        picture(shot, |p| *p = small.clone());
    });
    controls.control("a sidecar one line short", LIGHT, Expect::Problem(Level::Presence), &|_, shot| {
        if let Ok((_, side)) = shot {
            side.lines.pop();
        }
    });
}

fn tokens(controls: &mut Controls) {
    for touched in [LIGHT, DARK_2X, "specimen-material-high-1x"] {
        controls.control("the page one level off", touched, Expect::Problem(Level::Tokens), &|shot, candidate| {
            let paper = paper(shot);
            picture(candidate, |p| {
                each(p, |rgb| {
                    if *rgb == paper {
                        *rgb = nudge(paper);
                    }
                });
            });
        });
        let expect = Expect::Problem(Level::Tokens);
        controls.control("one pixel of a swatch one level off", touched, expect, &|shot, candidate| {
            let (left, top, right, bottom) = square(&shot.sidecar.swatches[1], shot.sidecar.density);
            let at = (u32::midpoint(left, right), u32::midpoint(top, bottom));
            picture(candidate, |p| p.set_rgb(at.0, at.1, nudge(p.rgb(at.0, at.1))));
        });
    }
}

fn layout(controls: &mut Controls) {
    let expect = Expect::Problem(Level::Layout);
    for touched in [LIGHT, DARK_2X] {
        controls.control("one pixel of the page one level off", touched, expect, &|_, candidate| {
            picture(candidate, |p| {
                let at = (p.width() - 1, p.height() - 1);
                p.set_rgb(at.0, at.1, nudge(p.rgb(at.0, at.1)));
            });
        });
        controls.control("a line moved two pixels right", touched, expect, &|shot, candidate| {
            picture(candidate, |p| slide(shot, p, 1, 2, 0));
        });
        controls.control("a line moved two pixels down", touched, expect, &|shot, candidate| {
            picture(candidate, |p| slide(shot, p, 4, 0, 2));
        });
        controls.control("a line rubbed out", touched, expect, &|shot, candidate| {
            let paper = paper(shot);
            let (top, bottom) = band(&shot.sidecar.lines[2], shot.sidecar.density);
            picture(candidate, |p| (top..bottom).for_each(|y| (0..p.width()).for_each(|x| p.set_rgb(x, y, paper))));
        });
    }
}

/// What a candidate says of its own layout, past what is allowed. The measures are in pixels and the tolerances in
/// dp, so the density 2 picture is moved by twice as much.
fn measures(controls: &mut Controls) {
    let expect = Expect::ProblemOnly(Level::Layout);
    controls.control("a width more than its tolerance off", LIGHT, expect, &|_, shot| {
        measure(shot, |line| line.measured.width = line.measured.width.map(|width| width + WIDTH_DP * 1.2));
    });
    controls.control("a width more than its tolerance off", DARK_2X, expect, &|_, shot| {
        measure(shot, |line| line.measured.width = line.measured.width.map(|width| width - WIDTH_DP * 2.0 * 1.2));
    });
    controls.control("a baseline more than its tolerance off", LIGHT, expect, &|_, shot| {
        measure(shot, |line| line.measured.baseline = line.measured.baseline.map(|at| at - BASELINE_DP * 1.2));
    });
    controls.control("a width that is not a number", LIGHT, expect, &|_, shot| {
        measure(shot, |line| line.measured.width = Some(f64::NAN));
    });
    controls.control("a box one pixel taller", LIGHT, expect, &|_, shot| {
        measure(shot, |line| line.frame.height = line.frame.height.map(|height| height + 1.0));
    });
    controls.control("a box half a pixel taller", DARK_2X, expect, &|_, shot| {
        measure(shot, |line| line.frame.height = line.frame.height.map(|height| height + 0.5));
    });
    // A toolkit that cannot say a measure leaves it out. That is wrong at the layout step and nowhere else: the
    // picture is still read, and its pixels still compared.
    controls.control("a width the render could not say", LIGHT, expect, &|_, shot| {
        measure(shot, |line| line.measured.width = None);
    });
    controls.control("a baseline the render could not say", DARK_2X, expect, &|_, shot| {
        measure(shot, |line| line.measured.baseline = None);
    });
    controls.control("a box the render could not say", LIGHT, expect, &|_, shot| {
        measure(shot, |line| line.frame.height = None);
    });
}

/// Nothing is wrong that the steps before the raster see, and the class still says how far off the text is.
fn raster(controls: &mut Controls) {
    for touched in [LIGHT, DARK_2X] {
        for (levels, class) in [(1, Class::Eighth), (40, Class::Quarter), (100, Class::Beyond)] {
            let name = format!("one pixel of text {levels} levels off");
            controls.control(&name, touched, Expect::Class(class), &|shot, candidate| {
                picture(candidate, |p| blot(shot, p, levels));
            });
        }
    }
    controls.control("a line moved one pixel right", LIGHT, Expect::Class(Class::Beyond), &|shot, candidate| {
        picture(candidate, |p| slide(shot, p, 1, 1, 0));
    });
}

/// The studio's own wrong pictures: the mistakes a toolkit makes without saying so.
fn drawn_wrong_by_the_studio(controls: &mut Controls) {
    let reference = controls.reference;
    for wrong in &reference.controls {
        let expect = match wrong.fault.as_str() {
            "weights" | "fallback" => Expect::ProblemBeyond(Level::Layout),
            "token" => Expect::Problem(Level::Tokens),
            // A fault this does not know has no expectation it could meet: it is reported as not noticed.
            _ => Expect::Equal,
        };
        let name = format!("drawn wrong by the studio: {}", wrong.what);
        controls.control(&name, &wrong.shot.sidecar.name, expect, &|_, shot| *shot = as_candidate(&wrong.shot));
    }
    // The same wrong weights from a candidate whose sidecar repeats the reference's measures, as one would that
    // copied them instead of asking its own layout. Nothing it says of itself is wrong then, so only the pixels
    // can tell: where each line's ink ends, the raster's class, and how much ink each line holds.
    for wrong in reference.controls.iter().filter(|wrong| wrong.fault == "weights") {
        let name = "the studio's wrong weights, with the reference's measures copied in";
        controls.control(name, &wrong.shot.sidecar.name, Expect::OtherCut, &|right, shot| {
            let mut lying = as_candidate(&wrong.shot);
            if let (Ok((_, side)), Ok((_, copied))) = (&mut lying, as_candidate(right)) {
                side.lines = copied.lines;
            }
            *shot = lying;
        });
    }
}

fn paper(shot: &Shot) -> [u8; 3] {
    parse_rgb(&shot.sidecar.paper_drawn).expect("a reference that was read holds a colour here")
}

/// A colour one level away, on every channel.
fn nudge(rgb: [u8; 3]) -> [u8; 3] {
    rgb.map(|channel| if channel == 255 { 254 } else { channel + 1 })
}

fn picture(shot: &mut CandidateShot, change: impl FnOnce(&mut Picture)) {
    if let Ok((picture, _)) = shot {
        change(picture);
    }
}

/// Changes the second line's measures: the candidate's own account of its layout.
fn measure(shot: &mut CandidateShot, change: impl FnOnce(&mut crate::compare::CandidateLine)) {
    if let Ok((_, side)) = shot {
        change(&mut side.lines[1]);
    }
}

fn each(picture: &mut Picture, mut change: impl FnMut(&mut [u8; 3])) {
    for y in 0..picture.height() {
        for x in 0..picture.width() {
            let mut rgb = picture.rgb(x, y);
            change(&mut rgb);
            picture.set_rgb(x, y, rgb);
        }
    }
}

/// Moves the ink of line `index` by `dx`, `dy` inside its own band, leaving the page's colour behind.
fn slide(shot: &Shot, picture: &mut Picture, index: usize, dx: u32, dy: u32) {
    let (top, bottom) = band(&shot.sidecar.lines[index], shot.sidecar.density);
    let paper = paper(shot);
    let width = picture.width();
    let before = picture.clone();
    for y in top..bottom {
        for x in 0..width {
            let from = if x >= dx && y >= top + dy { before.rgb(x - dx, y - dy) } else { paper };
            picture.set_rgb(x, y, from);
        }
    }
}

/// Changes one pixel of solid ink in the first line by `levels`, toward the page: the ink's box does not move.
fn blot(shot: &Shot, picture: &mut Picture, levels: u8) {
    let paper = paper(shot);
    let ink = parse_rgb(&format!("#{}", &shot.sidecar.tokens[&shot.sidecar.lines[0].colour][3..]))
        .expect("a token that was read");
    let (top, bottom) = band(&shot.sidecar.lines[0], shot.sidecar.density);
    for y in top..bottom {
        for x in 0..picture.width() {
            if picture.rgb(x, y) == ink && distance(ink, paper) == 255 {
                picture.set_rgb(x, y, ink.map(|channel| if channel == 0 { levels } else { 255 - levels }));
                return;
            }
        }
    }
    panic!("the first line of {} has no pixel of solid ink", shot.sidecar.name);
}
