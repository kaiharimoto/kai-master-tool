//! What of Chessy stands over the whole window (`NeueApp.kt`'s last layers): her copies, over the page and its menus, and her
//! room over them. The window asks here and nowhere else: what is drawn, what an input does, what Esc and Back put away, and
//! when the next tick is wanted.

use neue_core::ai::chessy::chessy::CHESSY_NAME;
use neue_core::ai::chessy::chessy_amie::AmieReaction;
use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use super::crew::Crew;
use super::drawer;
use super::petting::{self, Out, Petting};
use super::pictures::Pictures;
use super::room;
use super::sounds::Audio;
use crate::cursor;
use crate::desk::{Button, Input, Outcome};
use crate::fingers::{Finger, FingerPhase};
use crate::shell::{App, Drawn, Held};

/// What everything to press in her room is called by.
const WORDS: &str = "chessy:";

/// Her layers over a window `size` pixels, the lowest first, the pointer at `pointer`.
pub fn draw(kit: &Kit, app: &App, size: (i32, i32), pointer: Option<(f32, f32)>) -> Vec<Node> {
    let all = app.held::<Pictures>().and_then(Pictures::here);
    let mut layers: Vec<Node> = app.held::<Crew>().and_then(|crew| crew.draw(kit, all, size.0)).into_iter().collect();
    if let Some(out) = app.held::<Petting>().and_then(|petting| petting.out.as_deref()) {
        layers.push(room::draw(kit, app, out, all, (CHESSY_NAME, petting::sounds(app)), pointer));
    }
    layers
}

/// Whether she has the whole window: every hand is hers, and what is under her is not touched.
pub fn covers(app: &App) -> bool {
    app.held::<Petting>().is_some_and(Petting::is_open)
}

/// Her petting mode opened, over a window as it is drawn now (`openAmie`).
pub fn open_petting(app: &mut App, drawn: &Drawn<'_>, time: i64) {
    app.with(|_: &mut Pictures, _| ());
    app.with(|petting: &mut Petting, app| petting.open(app, (drawn.size, drawn.density), time));
}

/// And closed (`closeAmie`): what she says as she goes back to the chat box, for whoever draws her there.
pub fn close_petting(app: &mut App) -> Option<AmieReaction> {
    app.desk.caption = None;
    app.with(|petting: &mut Petting, _| petting.close())
}

/// Esc or Back: the drawer of her gifts first, then her room. Whether there was anything.
pub fn back(app: &mut App) -> bool {
    if !covers(app) {
        return false;
    }
    let drawer = app.with(|petting: &mut Petting, _| {
        let open = petting.out.as_mut().filter(|out| out.drawer);
        open.map(|out| out.draws(false)).is_some()
    });
    if !drawer {
        let said = close_petting(app);
        app.with(|waves: &mut Waves, _| waves.0 = said);
    }
    true
}

/// Between two of her frames, however many clocks of hers are due: sixty a second.
const FRAME_MS: i64 = 17;

/// When she was last given a tick.
struct Beat(i64);

impl Held for Beat {
    fn make(_app: &App) -> Self {
        Beat(i64::MIN)
    }
}

/// What she said as she went back, until whoever draws her in the chat box takes it.
#[derive(Default)]
pub struct Waves(pub Option<AmieReaction>);

impl Held for Waves {
    fn make(_app: &App) -> Self {
        Waves::default()
    }
}

/// Does `what` with her room, when she is out.
fn within<R>(app: &mut App, what: impl FnOnce(&mut Out, &mut Audio, &mut App) -> R) -> Option<R> {
    app.with(|petting: &mut Petting, app| {
        let mut out = petting.out.take()?;
        let done = what(&mut out, &mut petting.audio, app);
        petting.out = Some(out);
        Some(done)
    })
}

/// Whether what is under a point is one of her room's own words, which the window presses, captions and scrolls as it does a
/// page's.
fn word(drawn: &Drawn<'_>, at: (f32, f32)) -> bool {
    drawn.placed.pressed(at.0, at.1).is_some_and(|(press, _)| press.name.starts_with(WORDS))
}

/// What the pointer passes over in the drawer of her gifts is looked at. Whether it is another.
pub fn hovers(app: &mut App, drawn: &Drawn<'_>, (x, y): (f32, f32)) -> bool {
    if !app.held::<Petting>().is_some_and(Petting::drawer) {
        return false;
    }
    let over = drawn.placed.pressed(x, y).and_then(|(press, _)| press.name.strip_prefix(drawer::GIFT));
    over.is_some_and(|id| within(app, |out, _, _| out.looks_at(id)).unwrap_or(false))
}

/// An input while she has the window: her hand's, or none where the window is to answer it itself, for a key, for one of her
/// room's own words, and for all of it while the drawer of her gifts is open.
pub fn input(app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Option<Outcome> {
    if !covers(app) {
        return None;
    }
    if app.held::<Petting>().is_some_and(Petting::drawer) {
        app.desk.caption = None;
        return None;
    }
    let pressed = app.held::<Petting>().and_then(|p| p.out.as_deref()).is_some_and(Out::pressed);
    let hers = |at: (f32, f32)| !word(drawn, at);
    within(app, |out, audio, app| {
        out.lay(drawn.size, drawn.density);
        match input {
            Input::Moved(x, y) => {
                out.moves(audio, (x, y), true, time);
                let mine = pressed || hers((x, y));
                points(app, drawn, out, (x, y), !mine);
                return mine.then(Outcome::done);
            }
            Input::Pressed(x, y, Button::Primary, _) if hers((x, y)) => out.press(audio, (x, y), false, time),
            Input::Released(_, _, Button::Primary) if pressed => out.lets_go(app, audio, time),
            Input::Left => {
                app.desk.caption = None;
                out.leaves();
            }
            Input::Finger(finger) => return touches(app, out, audio, finger, hers((finger.x, finger.y)), time),
            Input::Wheel(_) => return Some(Outcome::taken()),
            Input::Pressed(x, y, ..) if hers((x, y)) => return Some(Outcome::taken()),
            _ => return None,
        }
        Some(Outcome::done())
    })
    .flatten()
}

/// One finger's part: the first that comes down on her or her room has her until it lifts, and a second is nobody's.
fn touches(app: &mut App, out: &mut Out, audio: &mut Audio, finger: Finger, hers: bool, time: i64) -> Option<Outcome> {
    let at = (finger.x, finger.y);
    if finger.phase == FingerPhase::Down && !hers && !out.pressed() {
        return None;
    }
    if !out.takes_finger(finger.id, finger.phase) {
        return out.pressed().then(Outcome::taken);
    }
    match finger.phase {
        FingerPhase::Down => out.press(audio, at, true, time),
        FingerPhase::Moved => out.moves(audio, at, false, time),
        FingerPhase::Up => out.lets_go(app, audio, time),
        FingerPhase::Cancelled => out.loses(),
    }
    Some(Outcome::done())
}

/// One of her room's own words was pressed. None for a name that is not hers.
pub fn chose(app: &mut App, name: &str, time: i64) -> Option<Outcome> {
    if !name.starts_with(WORDS) {
        return None;
    }
    match name {
        room::SOUND => {
            app.update_settings(|s| s.ai.pet_sound = !s.ai.pet_sound);
            app.with(|petting: &mut Petting, app| petting.sound(app));
        }
        room::BYE => {
            back(app);
        }
        drawer::CLOSE => {
            within(app, |out, _, _| out.draws(false));
        }
        drawer::TAKE => {
            within(app, |out, audio, _| {
                let item = out.looked();
                if out.times(&item.id) > 0 {
                    out.takes_out(audio, &item, time as f64 / 1000.0);
                }
            });
        }
        _ => {
            if let Some(id) = name.strip_prefix(drawer::GIFT) {
                within(app, |out, _, _| out.looks_at(id));
            }
        }
    }
    Some(Outcome::done())
}

/// The pointer's caption in her room.
fn points(app: &mut App, drawn: &Drawn<'_>, out: &Out, at: (f32, f32), word: bool) {
    let (hook, target) = room::target(out, at);
    let over = (!word && !out.pressed()).then_some(&target);
    app.desk.caption = over
        .and_then(|target| cursor::caption(app.desk.caption.as_ref(), (&hook, Some(target)), None, at, drawn.density));
}

/// Whether the pointer at `at` is her paw, and whether it is pressed: anywhere in her room but over its words and its toy box.
/// None where it is the window's own triangle.
pub fn paw(app: &App, at: (f32, f32)) -> Option<bool> {
    let out = app.held::<Petting>()?.out.as_deref()?;
    let words = 64.0 * out.place.px;
    let hers = !out.drawer && out.place.slot_at(at).is_none() && at.1 > words;
    hers.then(|| out.pressed())
}

/// A tick at `time`. Whether anything of her is to be drawn again.
pub fn tick(app: &mut App, drawn: &Drawn<'_>, time: i64) -> bool {
    let copies = app.held::<Crew>().is_some_and(|crew| !crew.is_empty());
    if !copies && !covers(app) {
        return false;
    }
    app.with(|beat: &mut Beat, _| beat.0 = time);
    let mut again = app.with(|pictures: &mut Pictures, _| pictures.follow());
    if copies {
        again |= app.with(|crew: &mut Crew, app| crew.tick(time, &app.ambient));
    }
    if covers(app) {
        again |= app.with(|petting: &mut Petting, app| petting.sound(app));
    }
    let room = within(app, |out, audio, app| {
        out.lay(drawn.size, drawn.density);
        out.tick(app, audio, time)
    });
    again | room.unwrap_or(false)
}

/// When she next wants one. Her clocks are each their own, and what is due within a frame of the last waits for the next.
pub fn wakes(app: &App, time: i64) -> Option<i64> {
    let copies = app.held::<Crew>().and_then(|crew| crew.wakes(time, &app.ambient));
    let room = app.held::<Petting>().and_then(|petting| {
        let out = petting.out.as_deref()?;
        // Sound stops as the window is left, and comes back with it.
        let turned = (petting.audio.on() != petting::sounds(app)).then_some(time);
        turned.or_else(|| out.wakes(app, time))
    });
    let soonest = app.held::<Beat>().map_or(i64::MIN, |beat| beat.0.saturating_add(FRAME_MS));
    [copies, room].into_iter().flatten().min().map(|at| at.max(soonest))
}
