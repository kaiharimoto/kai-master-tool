//! Ai on the desktop (`DeskAvatar.kt`, `docs/world/DESKTOP.md` §5): where it stands, the plate that says what it is doing, and
//! the ring that breathes while it waits on the person. **The one thing on the desktop that moves by itself**: its place is
//! [`crate::world::desk::Avatar`]'s, whose loop runs only while a hop, a follow or a dwell is unsettled; the ring breathes only
//! while somebody is there. Its face is one of [`crate::ai::face`]'s, wearing what its work is.

use neue_core::ai::avatar::expression::Expression;
use neue_core::world::desk::avatar_status::{self, AvatarStatus, CAPTION_DESK, CAPTION_PHONE, Plate, Standing};
use neue_core::world::desk::world_icons;
use neue_kit::grounds::Ground;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Turned, measure};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::view::View;
use super::{AVATAR, icons, marks};
use crate::ai::face;
use crate::shell::App;
use crate::world::Worlds;
use crate::world::desk::{PHONE_SIZE, SIZE};

/// The ring's side past the avatar's, drawn in and breathed out, and the room it has, dp.
const RING_IN: f32 = 8.0;
const RING_OUT: f32 = 20.0;
const RING_ROOM: f32 = 24.0;
/// The plate's sign, dp.
const SIGN: f32 = 16.0;

/// `avatarStatus`: what it says now.
pub(super) fn status(worlds: &Worlds) -> Option<AvatarStatus> {
    let a = &worlds.desk.avatar;
    let doing = a.doing.as_ref().map(|d| (d, a.doing_since));
    let outcome = a.outcome.as_ref().map(|o| (o, a.outcome_at));
    avatar_status::resolve(doing, outcome, &worlds.talk.now, worlds.now())
}

/// The face its work gives it on the desktop, while it is at any.
pub(crate) fn wears(app: &App) -> Option<Expression> {
    status(app.held::<Worlds>()?).map(|status| status.kind.expression())
}

/// How the plate stands beside it.
fn plate(worlds: &Worlds, status: Option<&AvatarStatus>, (avatar, recede): (bool, bool)) -> Plate {
    let desk = &worlds.desk;
    let at = Standing {
        avatar_on: avatar,
        asleep: desk.avatar.asleep(),
        at_home: desk.avatar.home(),
        recede,
        person_took_over: desk.recede_broken,
    };
    avatar_status::plate(status, at)
}

/// Whether the ring breathes: it is out on the desktop, and waits on the person.
pub(super) fn breathes(worlds: &Worlds, prefs: (bool, bool)) -> bool {
    let status = status(worlds);
    let out = prefs.0 && !worlds.desk.avatar.asleep();
    out && status.as_ref().is_some_and(AvatarStatus::pulses) && plate(worlds, status.as_ref(), prefs) != Plate::None
}

impl View<'_> {
    pub(super) fn avatar_status(&self) -> Option<AvatarStatus> {
        status(self.worlds)
    }

    /// `DeskAvatarLayer`, over a page `size` pixels: nothing while it is asleep at home, or kept there.
    pub(super) fn avatar(&self, size: (i32, i32)) -> Option<Node> {
        let (avatar, prefs) = (&self.worlds.desk.avatar, &self.app.settings().world);
        if avatar.asleep() || !prefs.avatar {
            return None;
        }
        let on = (prefs.avatar, prefs.recede);
        let wide = (if self.phone() { PHONE_SIZE } else { SIZE }) as f32;
        let (pose, density) = (avatar.pose, self.kit.density);
        let (x, y) = (pose.at.x as f32, pose.at.y as f32);
        let corner = |of: f32| (self.px(x - of / 2.0), self.px(y - of / 2.0));
        let (mut at, mut parts) = (Vec::new(), Vec::new());
        let status = self.avatar_status();
        let pulsing = breathes(self.worlds, on);
        if pulsing {
            let (breath, room) = (self.page.breath, wide + RING_ROOM);
            let square = wide * density + (RING_IN + (RING_OUT - RING_IN) * breath) * density;
            let colours = (self.kit.colors.ink, self.kit.colors.paper);
            at.push(corner(room));
            parts.push(Node::space().outside(vec![
                Modifier::Width(self.px(room)),
                Modifier::Height(self.px(room)),
                Modifier::Alpha(pose.alpha),
                marks::ring(colours, square, breath, density),
                Modifier::Named("world:ring".into()),
            ]));
        }
        // Its landing squashes it by 14 % at the most: the layer has one scale, where Kotlin's has one each way.
        let squash = if pose.squash > 0.0 { (std::f32::consts::PI * pose.squash).sin() } else { 0.0 };
        let turned = Turned { degrees: pose.lean, scale: 1.0 - 0.04 * squash, about: (0.5, 0.92) };
        at.push(corner(wide));
        parts.push(face::in_the_world(self.kit, self.app, wide).outside(vec![
            Modifier::Width(self.px(wide)),
            Modifier::Height(self.px(wide)),
            Modifier::Turned(turned),
            Modifier::Alpha(pose.alpha),
            Modifier::Press(Press::new(AVATAR).caption("Thoughts").handed()),
        ]));
        let plate = plate(self.worlds, status.as_ref(), on);
        if let Some(said) = status.filter(|_| plate != Plate::None)
            && avatar_status::on_page(pose.at, avatar.bounds.as_ref(), f64::from(wide))
        {
            let reach = f64::from(if pulsing { wide + RING_OUT } else { wide });
            let node = self.plate_of(&said, plate == Plate::Full).outside(vec![Modifier::Alpha(pose.alpha)]);
            let sized = measure(&node, Constraints::up_to(INFINITY, INFINITY)).bounds;
            let dp = |px: i32| f64::from(px as f32 / density);
            let bounds = avatar.bounds.as_ref();
            let spot = avatar_status::place(pose.at, reach, dp(sized.width), dp(sized.height), bounds);
            at.push((self.px(spot.x as f32), self.px(spot.y as f32)));
            parts.push(node);
        }
        Some(Node::place(at, parts).outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)]))
    }

    /// `StatusPlate`: a sign and a few words on paper with an ink edge, or the sign alone.
    fn plate_of(&self, said: &AvatarStatus, full: bool) -> Node {
        let words = said.words(if self.phone() { CAPTION_PHONE } else { CAPTION_DESK });
        let ink = self.kit.colors.ink;
        let mut row = vec![icons::icon(world_icons::sign(said.kind.sign()), self.px(SIGN), ink)];
        if full {
            let text = |words: &str, role| self.kit.nu_text(words, role, ink, Some(1), TextAlign::Left);
            let mut line = vec![text(&words.verb, Role::Text)];
            // A file's name is itself, in the voice of a name.
            let role = if words.named { Role::Label } else { Role::Text };
            line.extend(words.subject.as_deref().map(|subject| text(subject, role)));
            row.push(Node::row(self.px(4.0), Bias::CENTER, line));
        }
        let (across, down) = (self.px(6.0), self.px(3.0));
        Node::row(self.px(6.0), Bias::CENTER, row).outside(vec![
            Modifier::Ground(Ground::Paper(self.kit.colors.paper)),
            marks::border(ink, self.kit.density),
            Modifier::Padding(across, down, across, down),
            Modifier::Describes(said.text()),
        ])
    }
}
