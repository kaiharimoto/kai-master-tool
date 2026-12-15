//! A candidate's pictures against the reference: presence, tokens, layout, then the raster.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::picture::{Picture, distance, parse_rgb, show_rgb};
use crate::reference::{Line, Reference, Shot, Sidecar, band, square};
use crate::{BASELINE_DP, INK_EDGE_PX, INK_LEVEL, LEVELS, MASS_SUSPECT, WIDTH_DP};

/// What a candidate says about one of its pictures. Only what the comparison reads is required: a toolkit's own
/// sidecar may say more.
#[derive(Clone, Debug, Deserialize)]
pub struct CandidateSidecar {
    /// The picture's name.
    pub name: String,
    /// What drew it: at least a name, for the report.
    pub renderer: Value,
    /// Every setting changed from the toolkit's defaults, in words. A trial that tuned nothing says so with none.
    #[serde(default)]
    pub settings: Vec<String>,
    /// What its own layout measured for each line, in the reference's order.
    pub lines: Vec<CandidateLine>,
}

/// What a candidate measured for one line.
///
/// Every measure may be left out or written as null: a toolkit that cannot say one says so that way. The line is
/// then wrong at the layout step, and its pixels are still compared. A measure of the wrong kind (words where a
/// number belongs) is a sidecar that does not read, and that picture's failure.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct CandidateLine {
    /// The box the line took, in pixels.
    #[serde(rename = "box", default)]
    pub frame: CandidateFrame,
    /// Its layout's numbers, in pixels.
    #[serde(default)]
    pub measured: CandidateMeasured,
}

/// A candidate line's box, in pixels. Only its height is compared.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct CandidateFrame {
    /// Pixels across, as the toolkit says it: whole or not.
    #[serde(default)]
    pub width: Option<f64>,
    /// Pixels down.
    #[serde(default)]
    pub height: Option<f64>,
}

/// A candidate line's layout, in pixels.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct CandidateMeasured {
    /// From the line's left to its right.
    #[serde(default)]
    pub width: Option<f64>,
    /// The baseline, from the box's top.
    #[serde(default)]
    pub baseline: Option<f64>,
}

/// One picture of a candidate, or why there is none.
pub type CandidateShot = Result<(Picture, CandidateSidecar), String>;

/// A candidate: for each of the reference's names, its picture and sidecar.
#[derive(Clone, Debug, Default)]
pub struct Candidate {
    /// The shots by name. A name with no entry was never looked for, and is reported missing.
    pub shots: BTreeMap<String, CandidateShot>,
}

impl Candidate {
    /// Reads `<name>.png` and `<name>.json` for every name the reference holds. A file that is not there, or
    /// does not read, is kept as that picture's failure: the comparison never skips a name.
    pub fn read(dir: &Path, reference: &Reference) -> Self {
        let shots = reference.shots.keys().map(|name| (name.clone(), read_shot(dir, name))).collect();
        Self { shots }
    }

    /// The reference as a candidate: what a perfect port hands in.
    pub fn of(reference: &Reference) -> Self {
        let shots = reference.shots.iter().map(|(name, shot)| (name.clone(), as_candidate(shot))).collect();
        Self { shots }
    }
}

/// A reference shot read the way a candidate's is.
pub fn as_candidate(shot: &Shot) -> CandidateShot {
    let sidecar =
        serde_json::from_slice(&shot.sidecar_bytes).map_err(|e| format!("{}.json: {e}", shot.sidecar.name))?;
    Ok((shot.picture.clone(), sidecar))
}

fn read_shot(dir: &Path, name: &str) -> CandidateShot {
    let png = fs::read(dir.join(format!("{name}.png"))).map_err(|e| format!("{name}.png: {e}"))?;
    let json = fs::read(dir.join(format!("{name}.json"))).map_err(|e| format!("{name}.json: {e}"))?;
    let picture = Picture::decode(&png).map_err(|why| format!("{name}.png: {why}"))?;
    let sidecar: CandidateSidecar = serde_json::from_slice(&json).map_err(|e| format!("{name}.json: {e}"))?;
    if sidecar.name != name {
        return Err(format!("{name}.json says it is {:?}", sidecar.name));
    }
    Ok((picture, sidecar))
}

/// How near a picture's text is to the reference's, by the largest difference of any pixel in the lines' bands.
///
/// Moving a line by a fraction `s` of a pixel changes an edge pixel by at most `s` of the range, so the classes read
/// as distances: [`Class::Eighth`] is text within an eighth of a pixel of the reference's, [`Class::Quarter`] within
/// a quarter. They are bounds on the worst pixel; the counts beside them say how many pixels are near it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    /// No pixel differs.
    Equal,
    /// No pixel differs by more than 32 levels of 255.
    Eighth,
    /// No pixel differs by more than 64 levels.
    Quarter,
    /// Some pixel differs by more.
    Beyond,
}

impl Class {
    /// The class a word names: `equal`, `eighth`, `quarter` or `beyond`.
    pub fn of(word: &str) -> Option<Self> {
        match word {
            "equal" => Some(Self::Equal),
            "eighth" => Some(Self::Eighth),
            "quarter" => Some(Self::Quarter),
            "beyond" => Some(Self::Beyond),
            _ => None,
        }
    }

    /// The class of a largest difference.
    pub fn of_distance(max: u8) -> Self {
        match max {
            0 => Self::Equal,
            1..=32 => Self::Eighth,
            33..=64 => Self::Quarter,
            _ => Self::Beyond,
        }
    }

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            Self::Equal => "equal",
            Self::Eighth => "eighth",
            Self::Quarter => "quarter",
            Self::Beyond => "beyond",
        }
    }
}

/// Which promise a problem breaks. A picture with any problem is not compared further up: there is no raster
/// verdict for a picture that is the wrong size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The picture or its sidecar is missing, unreadable, or the wrong size.
    Presence,
    /// A colour that involves no text is not the reference's: the page, or a swatch.
    Tokens,
    /// A line is not where the reference's is, or there is ink where no line is.
    Layout,
}

/// One thing wrong with a picture.
#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    /// The promise it breaks.
    pub level: Level,
    /// Whether it is in what the render said of itself, in its sidecar, and not in what its picture holds.
    pub said: bool,
    /// What is wrong, with the numbers.
    pub what: String,
}

/// The difference between two pictures over some pixels.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Raster {
    /// How many pixels were compared.
    pub pixels: u64,
    /// How many of them are ink in either picture: anything that is not the page's own colour.
    pub ink: u64,
    /// How many differ by more than each of [`LEVELS`].
    pub over: [u64; 5],
    /// The largest difference.
    pub max: u8,
    /// The sum of the differences.
    pub sum: u64,
}

impl Raster {
    fn add(&mut self, other: &Raster) {
        self.pixels += other.pixels;
        self.ink += other.ink;
        for (mine, theirs) in self.over.iter_mut().zip(other.over) {
            *mine += theirs;
        }
        self.max = self.max.max(other.max);
        self.sum += other.sum;
    }

    /// Its class.
    pub fn class(&self) -> Class {
        Class::of_distance(self.max)
    }

    /// The mean difference over the ink, in levels: how far off a pixel of text is on average.
    pub fn mean(&self) -> f64 {
        if self.ink == 0 { 0.0 } else { self.sum as f64 / self.ink as f64 }
    }

    /// Of the ink, the share that differs by more than `LEVELS[at]`. A pixel that is the page's colour in both
    /// pictures differs by nothing, so the pixels counted are ink wherever the page itself is right; a page of
    /// another colour is a problem of tokens, and this share is then past one.
    fn share(&self, at: usize) -> f64 {
        if self.ink == 0 { 0.0 } else { self.over[at] as f64 / self.ink as f64 }
    }
}

/// Where 0, 32 and 64 levels stand in [`LEVELS`].
const OVER_0: usize = 0;
const OVER_32: usize = 2;
const OVER_64: usize = 3;
const _: () = assert!(LEVELS[OVER_0] == 0 && LEVELS[OVER_32] == 32 && LEVELS[OVER_64] == 64);

/// What ranks one render against another, in the order `rust/trials/README.md` gives. The first number that differs
/// decides, and less is better in every one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranking {
    /// How many pictures have a problem of presence.
    pub presence: usize,
    /// How many pictures have a problem of tokens.
    pub tokens: usize,
    /// How many problems of layout there are.
    pub layout: usize,
    /// How many of those are in the pictures: a line's ink away from the reference's, or ink where no line is.
    pub layout_drawn: usize,
    /// How many of them are in what the render's own layout said: a measure that is off, or one it could not say.
    pub layout_said: usize,
    /// Of the pixels that are ink in either picture, the share that differs by more than 32 levels.
    pub over32: f64,
    /// The share that differs by more than 64 levels.
    pub over64: f64,
    /// The mean difference over those pixels, in levels.
    pub mean: f64,
    /// The class: the worst pixel of any line. `None` when a picture's pixels could not be compared. The shares
    /// and the mean are then over the pictures that were, which `presence` says first.
    pub class: Option<Class>,
}

impl Ranking {
    /// Which of two renders is the nearer: `Less` when it is this one.
    pub fn order(&self, other: &Self) -> Ordering {
        // A render with a picture that was not compared is behind every class.
        let class = |ranking: &Self| (ranking.class.is_none(), ranking.class);
        self.presence
            .cmp(&other.presence)
            .then(self.tokens.cmp(&other.tokens))
            .then(self.layout.cmp(&other.layout))
            .then(self.over32.total_cmp(&other.over32))
            .then(self.over64.total_cmp(&other.over64))
            .then(self.mean.total_cmp(&other.mean))
            .then(class(self).cmp(&class(other)))
    }
}

/// The ink's box in a line's band, in pixels from the line's own corner: left, top, right, bottom, the last two
/// exclusive.
pub type InkBox = (i64, i64, i64, i64);

/// One line of one picture, compared.
#[derive(Clone, Debug, Serialize)]
pub struct LineReport {
    /// The line's number, from 1.
    pub line: usize,
    /// The reference's width and the candidate's, in pixels.
    pub width: (f64, f64),
    /// The reference's baseline and the candidate's, in pixels from the box's top.
    pub baseline: (f64, f64),
    /// The reference's ink.
    pub ink: Option<InkBox>,
    /// The candidate's ink.
    pub candidate_ink: Option<InkBox>,
    /// How much ink the reference's line holds and how much the candidate's: the sum, over the band, of each
    /// pixel's distance from the page, in whole pixels of solid ink.
    pub mass: (f64, f64),
    /// The pixels of its band.
    pub raster: Raster,
}

impl LineReport {
    /// The candidate's ink over the reference's. The family's two cuts differ by about a quarter on every line of
    /// the specimen, so a ratio beyond [`MASS_SUSPECT`] is nearer the other cut than the right one. A diagnosis and
    /// no verdict: a renderer that sets its text's gamma another way moves this too, most of all in the dark looks.
    pub fn mass_ratio(&self) -> f64 {
        self.mass.1 / self.mass.0
    }

    /// Whether the line's ink reads as the other cut's.
    pub fn weight_suspect(&self) -> bool {
        !within(self.mass_ratio(), 1.0, MASS_SUSPECT)
    }
}

/// One picture, compared.
#[derive(Clone, Debug, Serialize)]
pub struct PictureReport {
    /// The picture's name.
    pub name: String,
    /// Everything wrong with it below the raster.
    pub problems: Vec<Problem>,
    /// Its lines. Empty when the picture could not be read at its size.
    pub lines: Vec<LineReport>,
    /// Its lines' bands together. `None` when the picture could not be read at its size.
    pub raster: Option<Raster>,
    /// What the candidate said drew it.
    pub renderer: Value,
    /// The settings the candidate said it changed.
    pub settings: Vec<String>,
}

impl PictureReport {
    /// Its class, when its pixels were compared.
    pub fn class(&self) -> Option<Class> {
        self.raster.as_ref().map(Raster::class)
    }

    /// Nothing wrong and no pixel different.
    pub fn is_equal(&self) -> bool {
        self.problems.is_empty() && self.class() == Some(Class::Equal)
    }

    /// Something wrong in the picture itself.
    fn problem(&mut self, level: Level, what: String) {
        self.problems.push(Problem { level, said: false, what });
    }

    /// Something wrong in what the render said of itself.
    fn said(&mut self, level: Level, what: String) {
        self.problems.push(Problem { level, said: true, what });
    }
}

/// A candidate, compared with the reference.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    /// One entry for each of the reference's pictures, in name order. Never fewer.
    pub pictures: Vec<PictureReport>,
}

impl Report {
    /// Every problem, with its picture's name.
    pub fn problems(&self) -> impl Iterator<Item = (&str, &Problem)> {
        self.pictures
            .iter()
            .flat_map(|picture| picture.problems.iter().map(move |problem| (picture.name.as_str(), problem)))
    }

    /// The worst class of any picture, or `None` when a picture's pixels could not be compared.
    pub fn class(&self) -> Option<Class> {
        self.pictures
            .iter()
            .map(PictureReport::class)
            .try_fold(Class::Equal, |worst, class| class.map(|c| worst.max(c)))
    }

    /// Every picture's lines' bands together.
    pub fn raster(&self) -> Raster {
        let mut total = Raster::default();
        for raster in self.pictures.iter().filter_map(|picture| picture.raster.as_ref()) {
            total.add(raster);
        }
        total
    }

    /// Whether the candidate is at least as near as `require`: no problem anywhere, and no picture in a worse class.
    pub fn passes(&self, require: Class) -> bool {
        self.problems().next().is_none() && self.class().is_some_and(|class| class <= require)
    }

    /// Whether the candidate is within R3's bound (`--require bounded`): no problem anywhere, every picture compared,
    /// and over all the lines together no more of the ink off than [`crate::BOUND_ANY`], [`crate::BOUND_OVER_64`] and
    /// [`crate::BOUND_MEAN`] allow.
    pub fn within_bound(&self) -> bool {
        let total = self.raster();
        self.problems().next().is_none()
            && self.class().is_some()
            && total.share(OVER_0) <= crate::BOUND_ANY
            && total.share(OVER_64) <= crate::BOUND_OVER_64
            && total.mean() <= crate::BOUND_MEAN
    }

    /// What ranks this candidate against another.
    pub fn ranking(&self) -> Ranking {
        let pictures = |level: Level| {
            self.pictures.iter().filter(|picture| picture.problems.iter().any(|problem| problem.level == level)).count()
        };
        let layout = |said: bool| {
            self.problems().filter(|(_, problem)| problem.level == Level::Layout && problem.said == said).count()
        };
        let total = self.raster();
        Ranking {
            presence: pictures(Level::Presence),
            tokens: pictures(Level::Tokens),
            layout: layout(false) + layout(true),
            layout_drawn: layout(false),
            layout_said: layout(true),
            over32: total.share(OVER_32),
            over64: total.share(OVER_64),
            mean: total.mean(),
            class: self.class(),
        }
    }
}

/// Compares every picture the reference holds with the candidate's.
pub fn compare(reference: &Reference, candidate: &Candidate) -> Report {
    let pictures = reference
        .shots
        .iter()
        .map(|(name, shot)| match candidate.shots.get(name) {
            Some(Ok((picture, sidecar))) => compare_shot(shot, picture, sidecar),
            Some(Err(why)) => absent(name, why.clone()),
            None => absent(name, format!("{name}: the candidate holds no such picture")),
        })
        .collect();
    Report { pictures }
}

fn absent(name: &str, why: String) -> PictureReport {
    PictureReport {
        name: name.to_owned(),
        problems: vec![Problem { level: Level::Presence, said: false, what: why }],
        lines: Vec::new(),
        raster: None,
        renderer: Value::Null,
        settings: Vec::new(),
    }
}

/// A line's rows in the picture: the first, and one past the last.
type Rows = (u32, u32);
/// A swatch's pixels: left, top, right, bottom, the last two exclusive.
type Square = (u32, u32, u32, u32);
/// The page's colour in the candidate, and in the reference.
type Pages = ([u8; 3], [u8; 3]);

/// Compares one picture with its reference.
pub fn compare_shot(reference: &Shot, picture: &Picture, sidecar: &CandidateSidecar) -> PictureReport {
    let side = &reference.sidecar;
    let mut report = PictureReport {
        name: side.name.clone(),
        problems: Vec::new(),
        lines: Vec::new(),
        raster: None,
        renderer: sidecar.renderer.clone(),
        settings: sidecar.settings.clone(),
    };
    let (width, height) = (side.canvas.width, side.canvas.height);
    if (picture.width(), picture.height()) != (width, height) {
        let found = (picture.width(), picture.height());
        report.problem(
            Level::Presence,
            format!("the picture is {} x {}, and the reference {width} x {height}", found.0, found.1),
        );
        return report;
    }
    let paper = parse_rgb(&side.paper_drawn).expect("a reference that was read holds a colour here");
    let pages = (picture.rgb(0, 0), paper);
    let squares: Vec<Square> = side.swatches.iter().map(|swatch| square(swatch, side.density)).collect();
    let bands: Vec<Rows> = side.lines.iter().map(|line| band(line, side.density)).collect();
    tokens(&mut report, side, picture, pages, &squares);
    page_is_clear(&mut report, picture, pages.0, &bands, &squares);
    if sidecar.lines.len() != side.lines.len() {
        report.said(
            Level::Presence,
            format!("the sidecar measures {} lines, and the specimen has {}", sidecar.lines.len(), side.lines.len()),
        );
    }
    let mut total = Raster::default();
    for (i, (line, &rows)) in side.lines.iter().zip(&bands).enumerate() {
        let scan = scan(reference, picture, line, rows, pages);
        total.add(&scan.raster);
        let line = judge(&mut report, i + 1, line, &scan, sidecar.lines.get(i).copied(), side.density);
        report.lines.push(line);
    }
    report.raster = Some(total);
    report
}

/// Tokens: the page's own colour, read where nothing is drawn, then each swatch, pixel for pixel.
fn tokens(report: &mut PictureReport, side: &Sidecar, picture: &Picture, (page, paper): Pages, squares: &[Square]) {
    if page != paper {
        report.problem(
            Level::Tokens,
            format!("the page is {}, and the reference's {}", show_rgb(page), side.paper_drawn),
        );
    }
    for (swatch, &(left, top, right, bottom)) in side.swatches.iter().zip(squares) {
        let drawn = parse_rgb(&swatch.drawn).expect("a reference that was read holds a colour here");
        let mut wrong = 0u64;
        let mut example = None;
        for y in top..bottom {
            for x in left..right {
                if picture.rgb(x, y) != drawn {
                    wrong += 1;
                    example.get_or_insert((x, y));
                }
            }
        }
        if let Some((x, y)) = example {
            let found = show_rgb(picture.rgb(x, y));
            report.problem(
                Level::Tokens,
                format!(
                    "the swatch {:?} is {found} at {x},{y}, and the reference's is {} ({wrong} pixels differ)",
                    swatch.name, swatch.drawn
                ),
            );
        }
    }
}

/// Layout: nothing but the page outside the lines' bands and the swatches.
fn page_is_clear(report: &mut PictureReport, picture: &Picture, page: [u8; 3], bands: &[Rows], squares: &[Square]) {
    let mut stray = 0u64;
    let mut example = None;
    for y in 0..picture.height() {
        if bands.iter().any(|&(a, b)| a <= y && y < b) {
            continue;
        }
        for x in 0..picture.width() {
            if squares.iter().any(|&(l, t, r, b)| l <= x && x < r && t <= y && y < b) {
                continue;
            }
            if picture.rgb(x, y) != page {
                stray += 1;
                example.get_or_insert((x, y));
            }
        }
    }
    if let Some((x, y)) = example {
        report.problem(
            Level::Layout,
            format!("{stray} pixels outside every line and swatch are not the page's colour, the first at {x},{y}"),
        );
    }
}

/// What one line's band holds in the two pictures.
struct Scan {
    raster: Raster,
    ink: Option<InkBox>,
    candidate_ink: Option<InkBox>,
    /// The sum of every pixel's distance from the page, in the reference and in the candidate.
    mass: (u64, u64),
}

/// Reads one line's band in both pictures, pixel for pixel.
fn scan(reference: &Shot, picture: &Picture, line: &Line, (top, bottom): Rows, (page, paper): Pages) -> Scan {
    let density = reference.sidecar.density;
    let origin = (i64::from(line.x * density), i64::from(line.y * density));
    let mut scan = Scan { raster: Raster::default(), ink: None, candidate_ink: None, mass: (0, 0) };
    for y in top..bottom {
        for x in 0..picture.width() {
            let (ours, theirs) = (reference.picture.rgb(x, y), picture.rgb(x, y));
            let difference = distance(ours, theirs);
            scan.raster.pixels += 1;
            if ours != paper || theirs != page {
                scan.raster.ink += 1;
                scan.raster.sum += u64::from(difference);
            }
            for (count, level) in scan.raster.over.iter_mut().zip(LEVELS) {
                *count += u64::from(difference > level);
            }
            scan.raster.max = scan.raster.max.max(difference);
            let at = (i64::from(x) - origin.0, i64::from(y) - origin.1);
            scan.mass.0 += u64::from(distance(ours, paper));
            scan.mass.1 += u64::from(distance(theirs, page));
            if distance(ours, paper) > INK_LEVEL {
                grow(&mut scan.ink, at);
            }
            if distance(theirs, page) > INK_LEVEL {
                grow(&mut scan.candidate_ink, at);
            }
        }
    }
    scan
}

/// Whether two measures are within `tolerance` of each other. A measure that is not a number is within nothing.
fn within(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

/// Layout: where a line's ink is, and what the candidate's own layout says of the line.
fn judge(
    report: &mut PictureReport,
    number: usize,
    line: &Line,
    scan: &Scan,
    said: Option<CandidateLine>,
    density: u32,
) -> LineReport {
    match (scan.ink, scan.candidate_ink) {
        (Some(ours), Some(theirs)) => {
            let edges = [
                (ours.0, theirs.0, "left"),
                (ours.1, theirs.1, "top"),
                (ours.2, theirs.2, "right"),
                (ours.3, theirs.3, "bottom"),
            ];
            for (a, b, edge) in edges {
                if (a - b).abs() > INK_EDGE_PX {
                    report.problem(
                        Level::Layout,
                        format!("line {number}: its ink's {edge} is at {b}, and the reference's at {a}"),
                    );
                }
            }
        }
        (Some(_), None) => {
            report.problem(Level::Layout, format!("line {number}: no ink where the reference has a line"));
        }
        (None, _) => report.problem(Level::Layout, format!("line {number}: the reference itself has no ink here")),
    }
    // A sidecar one line short is said once, at Presence: the line has no measures to judge.
    if let Some(theirs) = said {
        judge_measures(report, number, line, theirs, density);
    }
    let theirs = said.unwrap_or_default().measured;
    LineReport {
        line: number,
        width: (line.measured.width, theirs.width.unwrap_or(f64::NAN)),
        baseline: (line.measured.baseline, theirs.baseline.unwrap_or(f64::NAN)),
        ink: scan.ink,
        candidate_ink: scan.candidate_ink,
        mass: (scan.mass.0 as f64 / 255.0, scan.mass.1 as f64 / 255.0),
        raster: scan.raster,
    }
}

/// What the candidate's own layout says of one line. A measure it left out is wrong here, like one that is off.
fn judge_measures(report: &mut PictureReport, number: usize, line: &Line, theirs: CandidateLine, density: u32) {
    // The reference's measures are in pixels at its own density, and the tolerances in dp.
    let pixels = f64::from(density);
    let mut wrong = |what: String| report.said(Level::Layout, format!("line {number}: {what}"));
    let ours = f64::from(line.frame.height);
    match theirs.frame.height {
        Some(found) if within(found, ours, 0.0) => {}
        Some(found) => wrong(format!("its box is {found} high, and the reference's {ours}")),
        None => wrong("the render says no height for its box".to_owned()),
    }
    let ours = line.measured.width;
    match theirs.measured.width {
        Some(found) if within(found, ours, WIDTH_DP * pixels) => {}
        Some(found) => wrong(format!("it measures {found} wide, and the reference {ours}")),
        None => wrong("the render's layout says no width".to_owned()),
    }
    let ours = line.measured.baseline;
    match theirs.measured.baseline {
        Some(found) if within(found, ours, BASELINE_DP * pixels) => {}
        Some(found) => wrong(format!("its baseline is at {found}, and the reference's at {ours}")),
        None => wrong("the render's layout says no baseline".to_owned()),
    }
}

fn grow(ink: &mut Option<InkBox>, at: (i64, i64)) {
    let (x, y) = at;
    *ink = Some(match *ink {
        None => (x, y, x + 1, y + 1),
        Some((left, top, right, bottom)) => (left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1)),
    });
}
