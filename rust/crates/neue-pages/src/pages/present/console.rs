//! The presenter's view (`PresenterConsole.kt`): with the slides on the other screen or in a window of their own, this window is the
//! presenter's. The slide as it stands, on which the pen draws, what the next click shows, the notes large enough to be read
//! from a step back, the clocks, a way to any slide, and what the keys do as words.

use neue_core::kotlin;
use neue_core::present::play::present_show::Cursor;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::text::Words;
use neue_kit::tokens::{TypeRole, tokens};
use skia_safe::textlayout::TextAlign;

use super::form::{AT_THE_LEAST, AT_THE_MOST, amount};
use super::recording;
use super::scrub::{self, Scrub, Scrubbed};
use super::show::{clock, cue, on, scroll, stop, titled, unsaid};
use crate::desk::{Button, Input};
use crate::fingers::{FingerPhase, SLOP_DP};
use crate::present::holder::Presentations;
use crate::present::marks;
use crate::present::show::{Blank, Playing};
use crate::present::stand::{self, Cards, Place, Still};
use crate::shell::{App, Drawn, MOUSE_SLOP, Menu, Row};

/// The slide, where the pen draws and a card of the whole deck is picked.
pub(super) const SLIDE: &str = "present:show:slide";
const NOTES: &str = "scroll:present:show:cues";
/// What everything pressed here starts with.
pub(super) const SHOW: &str = "present:show:";
const CHAPTER: &str = "present:show:chapter";
const JUMP: &str = "present:show:jump";
const LESS: &str = "present:show:less";
const MORE: &str = "present:show:more";
const SIZE: &str = "present:show:size";

/// The notes' size, in sp, and how it steps.
const SIZES: (f32, f32, f32) = (16.0, 48.0, 2.0);

/// What of it is a word to press: its name, its words, and why not.
fn deeds(playing: &Playing) -> Vec<(&'static str, &'static str, Option<bool>, Option<&'static str>)> {
    let without = playing.of.deck.is_none().then_some("This presentation has no deck");
    let mut deeds = vec![
        ("deck", "Whole deck", Some(playing.overview), without),
        ("black", "Black screen", Some(playing.blank == Some(Blank::Black)), None),
        ("white", "White screen", Some(playing.blank == Some(Blank::White)), None),
        ("laser", "Laser", Some(playing.laser), None),
        ("pen", "Pen", Some(playing.pen), None),
    ];
    if !playing.ink.is_empty() {
        deeds.push(("clear", "Clear the pen", None, None));
    }
    deeds.push(("end", "End", None, None));
    deeds
}

/// The largest sixteen by nine in `width` by `height`.
fn fitted(width: i32, height: i32) -> (i32, i32) {
    let high = kotlin_round(width as f32 * 9.0 / 16.0);
    if high <= height { (width, high) } else { (kotlin_round(height as f32 * 16.0 / 9.0), height) }
}

/// `node` at the top of a box so high.
fn topped(node: Node, height: i32) -> Node {
    Node::stack((Bias::START, Bias::START), vec![node]).outside(vec![Modifier::Height(height)])
}

/// The whole of it.
pub(super) fn draw(
    kit: &Kit,
    app: &App,
    (present, playing): (&Presentations, &Playing),
    (width, height): (i32, i32),
) -> Node {
    let px = |dp: f32| kit.px(dp);
    let round = px(24.0);
    let room = (width - 2 * round, height - 2 * round);
    let head = head(kit, app, (present, playing));
    let record = recording::bar(kit, app, false);
    let count = recording::count_in(kit, app);
    let high = |node: &Node| measure(node, Constraints::up_to(room.0, INFINITY)).bounds.height + px(16.0);
    let over = record.iter().chain(&count).map(high).sum::<i32>();
    let tall = (room.1 - high(&head) - over).max(0);
    let left = kotlin_round((room.0 - round) as f32 * 1.6 / 2.6);
    let right = room.0 - round - left;
    let cards = Cards::new(kit, app, present, Place::Console, &playing.of);
    let halves = vec![at_hand(&cards, playing, (left, tall)), ahead(&cards, (present, playing), (right, tall))];
    let halves = Node::row(round, Bias::START, halves);
    Node::column(px(16.0), Bias::START, [head].into_iter().chain(record).chain(count).chain([halves]).collect())
        .outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::Ground(Ground::Paper(kit.colors.paper)),
            Modifier::Padding(round, round, round, round),
        ])
}

/// Where the show is, and its clocks.
fn head(kit: &Kit, app: &App, (present, playing): (&Presentations, &Playing)) -> Node {
    let Cursor { slide: at, step } = playing.cursor;
    let builds = usize::try_from(at).ok().and_then(|at| playing.show.builds.get(at));
    let clicks = builds.map_or(1, neue_core::present::play::builds::SlideBuilds::count);
    let called = if present.in_slides_window() { "Presenter view \u{b7} slides in a window" } else { "Presenter view" };
    let place = format!("Slide {} of {} \u{b7} click {} of {clicks}", at + 1, playing.of.slides.len(), step + 1);
    let mut row = vec![
        kit.label(called, true),
        kit.label(&place, false).weighted(1.0, true),
        kit.title(&clock(app.time - playing.started), false),
        kit.label(&format!("this slide {}", clock(app.time - playing.slide_started)), true),
    ];
    if let Some(ms) = playing.slide().and_then(|slide| slide.duration_ms) {
        row.push(kit.label(&format!("rehearsed {}", clock(ms)), true));
    }
    Node::row(kit.px(16.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)
}

/// The slide as it stands, and what is done with it.
fn at_hand(cards: &Cards<'_>, playing: &Playing, (width, height): (i32, i32)) -> Node {
    let kit = cards.kit;
    let gap = kit.px(12.0);
    let word = |name: &str, words: &str, style: ActionStyle| {
        kit.action(words, style).pressing(Press::new(format!("{SHOW}{name}")))
    };
    let next = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
    let steps = vec![word("back", "Back", ActionStyle::default()), word("next", "Next", next)];
    let steps = kit.across(0, steps).outside(vec![kit.flush_start()]);
    let rest = deeds(playing).into_iter().map(|(name, words, toggled, off)| {
        let style = ActionStyle { toggled, disabled: off.is_some(), ..ActionStyle::default() };
        let press = Press::new(format!("{SHOW}{name}")).unless(off.is_some(), off);
        kit.action(words, style).pressing(press)
    });
    let rest = Node::flow(0, Along::Start, 0, rest.collect()).outside(vec![kit.flush_start()]);
    let mut under = vec![steps, rest, ways(kit, playing, width)];
    if playing.overview {
        under.push(kit.words("Pick a card to open its slide.", false, true));
    } else if playing.pen {
        under.push(kit.words("Draw on the slide here: the audience sees the same strokes.", false, true));
    }
    let tall: i32 =
        under.iter().map(|node| measure(node, Constraints::up_to(width, INFINITY)).bounds.height + gap).sum();
    let room = (height - tall).max(1);
    let size = fitted(width, room);
    let slide = topped(slide(cards, playing, size), room);
    under.insert(0, slide);
    Node::column(gap, Bias::START, under).outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

/// The presenter's copy of the slide, `size` pixels large: the whole deck, the pen's strokes, and what a blank screen says of
/// itself.
fn slide(cards: &Cards<'_>, playing: &Playing, size: (i32, i32)) -> Node {
    let kit = cards.kit;
    let at = (playing.cursor.slide, playing.cursor.step);
    let still = stand::still(cards, playing, Still { at, overview: playing.overview, size });
    let mut layers = vec![marks::edged(kit, still, size, true)];
    if !playing.overview && !playing.ink.is_empty() {
        layers.push(stand::strokes(playing, size));
    }
    if let Some(blank) = playing.blank {
        let sees = match blank {
            Blank::White => "The audience sees a white screen",
            Blank::Black => "The audience sees a black screen",
        };
        layers.push(Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words(sees, true, false)]).outside(vec![
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            Modifier::Ground(Ground::Veil(kit.colors.veil)),
        ]));
    }
    Node::stack((Bias::START, Bias::START), layers).named(SLIDE)
}

/// To a chapter, when there are several, and to any slide shown.
fn ways(kit: &Kit, playing: &Playing, width: i32) -> Node {
    let gap = kit.px(16.0);
    let mut ways = Vec::new();
    if let Some(chapter) = chapter(playing) {
        ways.push((CHAPTER, "Go to chapter", chapter));
    }
    ways.push((JUMP, "Go to slide", numbered(playing, playing.cursor.slide)));
    let count = i32::try_from(ways.len()).unwrap_or(1);
    let wide = (width - gap * (count - 1)) / count;
    let ways = ways.into_iter().map(|(name, label, value)| {
        let choice = kit.choice_menu(&value).with(Modifier::FillMaxWidth);
        choice.pressing(Press::labelled(name, label)).outside(vec![Modifier::Width(wide)])
    });
    Node::row(gap, Bias::START, ways.collect())
}

/// The chapter it is in, when there is more than one; "Chapter" before the first begins.
fn chapter(playing: &Playing) -> Option<String> {
    let starts = playing.show.section_starts();
    let current = starts.iter().rev().find(|at| **at <= playing.cursor.slide);
    (starts.len() > 1).then(|| section(playing, current.copied()))
}

fn section(playing: &Playing, at: Option<i32>) -> String {
    at.and_then(|at| playing.slide_at(at)?.section.clone()).unwrap_or_else(|| "Chapter".into())
}

fn numbered(playing: &Playing, at: i32) -> String {
    format!("{}. {}", at + 1, playing.slide_at(at).map_or("Untitled", titled))
}

/// What the next click shows, and the notes.
fn ahead(cards: &Cards<'_>, (present, playing): (&Presentations, &Playing), (width, height): (i32, i32)) -> Node {
    let kit = cards.kit;
    let gap = kit.px(12.0);
    let now = playing.cursor;
    let next = playing.show.next(now);
    let says = match next {
        None => "Next".into(),
        Some(next) if next.slide == now.slide => "Next click: this slide's next build".into(),
        Some(next) => format!("Next: slide {}", next.slide + 1),
    };
    let says = kit.label(&says, false);
    let (said, split) = cue(playing);
    let count = playing.show.cues(now.slide).count;
    let head = if split { format!("Cue {} / {count}", now.step + 1) } else { "Notes".into() };
    let head = vec![kit.label(&head, false).weighted(1.0, true), size_of(kit, present.notes_size)];
    let head = Node::row(kit.px(8.0), Bias::CENTER, head).outside(vec![Modifier::Width(width)]);
    let tall = |node: &Node| measure(node, Constraints::up_to(width, INFINITY)).bounds.height;
    let left = (height - tall(&says) - tall(&head) - 3 * gap).max(2);
    let seen = kotlin_round(left as f32 * 0.88 / 1.88).max(1);
    let size = fitted(width, seen);
    let picture = match next {
        Some(next) => stand::still(cards, playing, Still { at: (next.slide, next.step), overview: false, size }),
        None => Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.words("The end.", false, true)])
            .outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)]),
    };
    let picture = topped(marks::edged(kit, picture, size, false), seen);
    let mut lines = vec![read_from_afar(kit, &said, present.notes_size, unsaid(playing))];
    if let Some(next) = next.filter(|next| next.slide != now.slide || split) {
        let cues = playing.show.cues(next.slide);
        let then = cues.at(next.step);
        if !kotlin::is_blank(then) {
            lines.push(kit.words(&format!("Then   {then}"), false, true));
        }
    }
    let list = scroll(NOTES, playing, split);
    let lines = Node::column(gap, Bias::START, lines)
        .outside(vec![
            Modifier::Width(width),
            Modifier::Height((left - seen).max(1)),
            Modifier::VerticalScrolled(0, cards.app.scrolled(&list)),
        ])
        .named(&list);
    Node::column(gap, Bias::START, vec![says, picture, head, lines])
}

/// The notes at the size the presenter reads them at.
fn read_from_afar(kit: &Kit, said: &str, size: f32, quiet: bool) -> Node {
    let text = &tokens().types.text;
    Node::text(Words {
        fonts: kit.fonts.clone(),
        role: TypeRole { size, line_height: size * 1.32, ..text.clone() },
        colour: if quiet { kit.colors.quiet } else { kit.colors.ink },
        density: kit.density * kit.letters(size) / size,
        raster: kit.raster,
        text: said.to_string(),
        spans: Vec::new(),
        align: TextAlign::Left,
        max_lines: None,
        composing: None,
        caret: None,
        chosen: None,
        struck: false,
        first: 0,
        field: false,
        least: None,
    })
}

/// How large they are, and smaller or larger.
fn size_of(kit: &Kit, size: f32) -> Node {
    let step = |glyph: &str, end: bool, name: &str, words: &str, why: &str| {
        let press = Press::labelled(name, format!("{words} Text size")).caption(words).unless(end, Some(why));
        kit.glyph(glyph, end, false).pressing(press)
    };
    let steps = [
        step("\u{2212}", size <= SIZES.0, LESS, "Less", AT_THE_LEAST),
        step("+", size >= SIZES.1, MORE, "More", AT_THE_MOST),
    ];
    amount(kit, "Text size", (&(size as i32).to_string(), SIZE), steps)
}

/// The menu of the slides `at`, each going to its own.
fn slides(name: &str, at: (f32, f32), which: Vec<(i32, String)>, now: Option<i32>) -> Menu {
    let row = |(to, words): (i32, String)| {
        let go = move |app: &mut App| on(app, |playing, time| playing.go_to(to, time));
        Row::new(to.to_string(), words, go).chosen(now == Some(to))
    };
    Menu::new(name, at, which.into_iter().map(row).collect())
}

/// Something of it pressed. Whether it was.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let Some(does) = name.strip_prefix(SHOW) else { return false };
    match does {
        "back" => on(app, Playing::previous),
        "next" => on(app, Playing::next),
        "deck" => on(app, Playing::toggle_overview),
        "black" => on(app, |playing, _| playing.blank(Blank::Black)),
        "white" => on(app, |playing, _| playing.blank(Blank::White)),
        "laser" => on(app, |playing, _| playing.toggle_laser()),
        "pen" => on(app, |playing, _| playing.toggle_pen()),
        "clear" => on(app, |playing, _| playing.ink.clear()),
        "end" => stop(app),
        "less" | "more" => {
            let by = if does == "less" { -SIZES.2 } else { SIZES.2 };
            app.with(|present: &mut Presentations, _| {
                present.notes_size = (present.notes_size + by).clamp(SIZES.0, SIZES.1);
            });
        }
        "chapter" | "jump" => {
            let Some(playing) = super::show::playing(app) else { return true };
            let now = playing.cursor.slide;
            let at = drawn.under_choice(name);
            let menu = if does == "chapter" {
                let starts = playing.show.section_starts();
                let current = starts.iter().rev().find(|at| **at <= now).copied();
                let which = starts.into_iter().map(|at| (at, section(playing, Some(at)))).collect();
                slides("chapters", at, which, current)
            } else {
                let count = i32::try_from(playing.of.slides.len()).unwrap_or(0);
                let seen = (0..count).filter(|at| playing.slide_at(*at).is_some_and(|slide| !slide.hidden));
                slides("slides", at, seen.map(|at| (at, numbered(playing, at))).collect(), Some(now))
            };
            app.menu = Some(menu);
        }
        _ => return false,
    }
    true
}

/// The hand on the presenter's copy: the pen, whose strokes are the audience's too, and a card of the whole deck.
#[derive(Default)]
pub(super) struct Hand {
    /// Where it came down, and whether it draws yet.
    down: Option<((f32, f32), bool)>,
    finger: Option<i32>,
    /// The size of the notes, dragged.
    scrub: Option<Scrub>,
}

impl Hand {
    /// A pointer or a finger over the presenter's view. Whether it did anything.
    pub(super) fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>) -> bool {
        let size = |_: &str| Some((app.held::<Presentations>()?.notes_size, SIZES.1 - SIZES.0));
        match scrub::follow(&mut self.scrub, drawn, input, |name| name == SIZE, size) {
            Scrubbed::Nothing => {}
            Scrubbed::Held => return true,
            Scrubbed::To(to) => {
                let size = SIZES.0 + ((to - SIZES.0) / SIZES.2).round_ties_even() * SIZES.2;
                app.with(|present: &mut Presentations, _| present.notes_size = size.clamp(SIZES.0, SIZES.1));
                return true;
            }
        }
        let (at, phase, touch) = match input {
            Input::Moved(x, y) => ((x, y), FingerPhase::Moved, false),
            Input::Pressed(x, y, Button::Primary, _) => ((x, y), FingerPhase::Down, false),
            Input::Released(x, y, Button::Primary) => ((x, y), FingerPhase::Up, false),
            Input::Finger(finger) if *self.finger.get_or_insert(finger.id) == finger.id => {
                if matches!(finger.phase, FingerPhase::Up | FingerPhase::Cancelled) {
                    self.finger = None;
                }
                ((finger.x, finger.y), finger.phase, true)
            }
            _ => return false,
        };
        let Some(room) = drawn.placed.whole(SLIDE) else { return false };
        let s = (room[2] - room[0]) / neue_core::present::present_model::Presentation::WIDTH;
        let place = |at: (f32, f32)| ((at.0 - room[0]) / s, (at.1 - room[1]) / s);
        let slop = if touch { SLOP_DP } else { MOUSE_SLOP } * drawn.density;
        match phase {
            FingerPhase::Down => {
                let inside = at.0 >= room[0] && at.0 < room[2] && at.1 >= room[1] && at.1 < room[3];
                self.down = inside.then_some((at, false));
                false
            }
            FingerPhase::Moved => {
                let Some((from, begun)) = &mut self.down else { return false };
                let begins = !*begun;
                if begins && (at.0 - from.0).hypot(at.1 - from.1) < slop {
                    return false;
                }
                *begun = true;
                let (from, to) = (place(*from), place(at));
                let mut drew = false;
                on(app, |playing, _| {
                    drew = playing.pen && !playing.overview;
                    if drew && begins {
                        playing.draw(from, true);
                    }
                    if drew {
                        playing.draw(to, false);
                    }
                });
                drew
            }
            FingerPhase::Up => {
                let Some((from, false)) = self.down.take() else { return false };
                let mut picked = false;
                on(app, |playing, time| {
                    picked = playing.overview;
                    if picked {
                        let to = playing.talks_of(place(from));
                        playing.toggle_overview(time);
                        if let Some(to) = to {
                            playing.go_to(to, time);
                        }
                    }
                });
                picked
            }
            FingerPhase::Cancelled => {
                self.down = None;
                false
            }
        }
    }
}
