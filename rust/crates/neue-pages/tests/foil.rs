//! The light on the cards' foil and a card full screen, as a window has them: the pointer over the page as it was painted, a
//! clock kept by hand, and a frame drawn only when something says so. Pictures are held to one another here, never to the
//! studio's (`foil_shots.rs`), so these run wherever the app does.

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::showcase;
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

/// The builder on the scene whose cards have something written across their tops, foiled, in a window as wide as a desk's.
fn desk() -> Hands {
    foiled(Form::Desk, (1920, 1080), 1.0)
}

fn foiled(form: Form, size: (i32, i32), density: f32) -> Hands {
    let scene = common::folder().join("../foil/scene");
    let mut hands = Hands::on(common::scene_in(&scene), form, size, density);
    hands.app.update_settings(|s| s.foil = "holo".to_string());
    hands.app.take_unsaved();
    hands.lay_out();
    hands
}

/// The page painted as the window paints it, and what is under a pointer that did not move found again: its pixels.
fn painted(hands: &mut Hands) -> Vec<u8> {
    let info = ImageInfo::new(hands.size, ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    hands.page.paint(surface.canvas());
    hands.app.faces.lights().settle();
    let mut pixels = vec![0; info.compute_min_byte_size()];
    assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)), "its pixels");
    pixels
}

/// The rows and columns two paintings differ in: left, top, right, bottom; none when they are the same.
fn differs(hands: &Hands, first: &[u8], then: &[u8]) -> Option<[usize; 4]> {
    let width = usize::try_from(hands.size.0).expect("a width");
    let at = first
        .chunks(4)
        .zip(then.chunks(4))
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| (i % width, i / width));
    at.fold(None, |found: Option<[usize; 4]>, (x, y)| {
        let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
        Some([left.min(x), top.min(y), right.max(x), bottom.max(y)])
    })
}

fn key(hands: &mut Hands, name: &str) {
    hands.dispatch(Input::Key(name, false, false, false));
}

fn click(hands: &mut Hands, at: (f32, f32)) {
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
}

fn press(hands: &Hands, name: &str) -> [f32; 4] {
    hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name}"))
}

fn middle(r: [f32; 4]) -> (f32, f32) {
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}

fn repainted(hands: &Hands) -> bool {
    hands.app.faces.lights().take_repaint()
}

const POOL_CARD: &str = "card:pool:0";

#[test]
fn the_light_follows_the_pointer_over_one_card_and_goes_back() {
    let mut hands = desk();
    let rest = painted(&mut hands);
    assert!(!repainted(&hands) && hands.shell.wakes(&hands.app, hands.clock).is_none(), "nothing moves");
    let at = hands.rect(POOL_CARD);
    let corner = (at[0] + 12.0, at[1] + 12.0);
    // Onto the card, which is ringed as well; then across it, which lays nothing out.
    hands.dispatch(Input::Moved(at[0] + 20.0, at[1] + 20.0));
    painted(&mut hands);
    repainted(&hands);
    let outcome = hands.dispatch(Input::Moved(corner.0, corner.1));
    assert!(!outcome.redraw && repainted(&hands), "the page is painted again and not laid out: {outcome:?}");
    let begun = painted(&mut hands);
    hands.wait(60);
    let going = painted(&mut hands);
    hands.wait(400);
    let there = painted(&mut hands);
    repainted(&hands);
    assert!(hands.shell.wakes(&hands.app, hands.clock).is_none(), "it is there, and nothing asks for a frame");
    let moved = differs(&hands, &begun, &going).expect("on its way");
    assert!(differs(&hands, &going, &there).is_some(), "and further");
    let inside =
        |r: [usize; 4]| r[0] as f32 >= at[0] && r[1] as f32 >= at[1] && (r[2] as f32) < at[2] && (r[3] as f32) < at[3];
    assert!(inside(moved), "{moved:?} is not within {at:?}");
    // Laid out again and not painted yet, it is still on the card.
    hands.lay_out();
    hands.dispatch(Input::Tick);
    let same = painted(&mut hands);
    assert_eq!(differs(&hands, &there, &same), None);
    // A pointer that stands still asks for nothing.
    hands.dispatch(Input::Moved(corner.0, corner.1));
    assert!(!repainted(&hands));
    hands.dispatch(Input::Left);
    hands.wait(400);
    let back = painted(&mut hands);
    // The card read beside the deck is another now.
    let column = hands.rect("scroll:column-card")[0];
    let left = differs(&hands, &rest, &back);
    assert!(left.is_none_or(|d| d[0] as f32 >= column - 40.0), "its light is as it was: {left:?} from {column}");
}

#[test]
fn a_card_kept_is_the_card_drawn() {
    // A tilt of nothing is the same light, and lights a card that is drawn anew at every frame.
    for foil in ["holo", "classic"] {
        for names in ["foil", "outline", "printed"] {
            let mut hands = desk();
            hands.app.update_settings(|s| (s.foil, s.foil_names) = (foil.to_string(), names.to_string()));
            hands.lay_out();
            let first = painted(&mut hands);
            let again = painted(&mut hands);
            assert_eq!(differs(&hands, &first, &again), None, "{foil}, {names}: put down again");
            hands.app.faces.lights().tip(Some((0.0, 0.0)));
            let drawn = painted(&mut hands);
            // The card read stands by itself, and its classic foil has no light at all until a hand gives it one.
            let same = differs(&hands, &first, &drawn);
            assert_eq!(same, None, "{foil}, {names}: drawn anew");
        }
    }
}

#[test]
fn a_name_is_stamped_only_in_holo_and_only_where_there_is_one() {
    let said = |foil: &str, names: &str, scene: &str| {
        let mut hands = Hands::on(common::scene_in(&common::folder().join(scene)), Form::Desk, (1920, 1080), 1.0);
        hands.app.update_settings(|s| (s.foil, s.foil_names) = (foil.to_string(), names.to_string()));
        hands.lay_out();
        painted(&mut hands)
    };
    let written = "../foil/scene";
    assert_ne!(said("holo", "foil", written), said("holo", "printed", written));
    assert_ne!(said("holo", "foil", written), said("holo", "outline", written));
    assert_eq!(said("classic", "foil", written), said("classic", "printed", written), "the classic foil stamps none");
    assert_eq!(said("off", "foil", written), said("off", "outline", written));
    // The builder's own scene has nothing written on its cards.
    assert_eq!(said("holo", "foil", "."), said("holo", "printed", "."), "no letters, no stamp");
}

#[test]
fn what_stands_over_a_card_is_between_it_and_the_light() {
    let mut hands = desk();
    painted(&mut hands);
    let at = hands.middle(POOL_CARD);
    hands.dispatch(Input::Chosen(DeskAction::Palette));
    assert!(hands.app.covered());
    painted(&mut hands);
    repainted(&hands);
    hands.dispatch(Input::Moved(at.0, at.1));
    painted(&mut hands);
    assert!(!repainted(&hands) && !hands.app.faces.lights().take_repaint(), "the palette is over it");
    key(&mut hands, "escape");
    for by in [1.0, 2.0] {
        painted(&mut hands);
        hands.dispatch(Input::Moved(at.0 + by, at.1));
    }
    assert!(repainted(&hands), "and then it is not");
}

#[test]
fn a_card_scrolled_under_the_pools_head_is_not_lit_there() {
    let mut hands = desk();
    painted(&mut hands);
    // Above the pool's first row stands its head.
    let first = hands.rect(POOL_CARD);
    hands.dispatch(Input::Wheel(neue_pages::desk::Wheel {
        notches: 1.0,
        shift: false,
        system: neue_pages::desk::WheelSystem::Linux,
        lines: 3.0,
    }));
    painted(&mut hands);
    repainted(&hands);
    hands.dispatch(Input::Moved(first[0] + 30.0, first[1] - 12.0));
    painted(&mut hands);
    assert!(!repainted(&hands), "the head is not a card");
}

#[test]
fn the_phones_tilt_lights_every_card_no_finger_is_over() {
    let mut hands = foiled(Form::Phone { tall: true }, (1080, 2400), 2.625);
    let rest = painted(&mut hands);
    hands.app.faces.lights().tip(Some((0.5, -0.4)));
    assert!(repainted(&hands), "every card is painted again");
    let tipped = painted(&mut hands);
    let all = differs(&hands, &rest, &tipped).expect("lit");
    assert!(all[2] - all[0] > 900 && all[3] - all[1] > 1_200, "the deck and the pool: {all:?}");
    hands.app.faces.lights().tip(Some((0.5, -0.4)));
    assert!(!repainted(&hands), "held still");
    // Under a finger the light is the finger's.
    let at = hands.middle("card:main:4");
    hands.finger(0, FingerPhase::Down, at);
    for by in [2.0, 3.0] {
        hands.finger(0, FingerPhase::Moved, (at.0 + by, at.1));
        painted(&mut hands);
    }
    assert!(repainted(&hands));
    hands.finger(0, FingerPhase::Up, (at.0 + 3.0, at.1));
    hands.app.faces.lights().tip(None);
    hands.wait(1_000);
    repainted(&hands);
    painted(&mut hands);
    assert!(!repainted(&hands) && hands.shell.wakes(&hands.app, hands.clock).is_none());
}

#[test]
fn with_no_foil_a_moving_pointer_paints_nothing() {
    let mut hands = desk();
    hands.app.builder.prefs.foil = false;
    hands.lay_out();
    painted(&mut hands);
    let at = hands.middle(POOL_CARD);
    hands.dispatch(Input::Moved(at.0, at.1));
    painted(&mut hands);
    for by in 1..6 {
        let outcome = hands.dispatch(Input::Moved(at.0 + by as f32, at.1));
        assert!(!outcome.redraw && !repainted(&hands));
    }
}

/// The main deck's card `at` shown full screen, all the way in.
fn shown(hands: &mut Hands, at: usize) {
    let id = hands.app.builder.deck.main[at];
    let card = hands.app.builder.cards.by_id(id).expect("a card").clone();
    showcase::open(&mut hands.app, &card);
    hands.lay_out();
    hands.wait(400);
    painted(hands);
    repainted(hands);
}

#[test]
fn a_card_full_screen_turns_with_the_pointer_and_lays_nothing_out() {
    let mut hands = desk();
    let deck = hands.app.builder.deck.clone();
    shown(&mut hands, 3);
    assert!(showcase::is_open(&hands.app) && hands.shell.wakes(&hands.app, hands.clock).is_none(), "it has come");
    let level = painted(&mut hands);
    hands.dispatch(Input::Moved(400.0, 200.0));
    hands.wait(400);
    let left = painted(&mut hands);
    repainted(&hands);
    assert!(differs(&hands, &level, &left).is_some());
    let outcome = hands.dispatch(Input::Moved(410.0, 200.0));
    assert!(!outcome.redraw && repainted(&hands), "{outcome:?}");
    // Its art alone, and the card again, by the two controls, which stand still.
    let art = press(&hands, "showcase:art");
    click(&mut hands, middle(art));
    assert_eq!(press(&hands, "showcase:art").map(f32::to_bits), art.map(f32::to_bits));
    let alone = painted(&mut hands);
    assert!(differs(&hands, &left, &alone).is_some());
    let whole = middle(press(&hands, "showcase:card"));
    click(&mut hands, whole);
    assert!(showcase::is_open(&hands.app));
    // Anywhere else closes it.
    click(&mut hands, (960.0, 540.0));
    assert!(!showcase::is_open(&hands.app) && hands.app.faces.wanted_whole().is_none());
    assert_eq!(hands.app.builder.deck, deck);
    shown(&mut hands, 5);
    key(&mut hands, "escape");
    assert!(!showcase::is_open(&hands.app));
    shown(&mut hands, 5);
    assert!(hands.shell.back(&mut hands.app) && !showcase::is_open(&hands.app), "Back closes it");
}

#[test]
fn the_deck_under_a_card_full_screen_stands_still() {
    let mut hands = foiled(Form::Tablet, (1600, 1000), 1.0);
    hands.app.faces.lights().tip(Some((0.2, 0.1)));
    let before = painted(&mut hands);
    shown(&mut hands, 2);
    hands.app.faces.lights().tip(Some((-0.7, 0.6)));
    assert!(repainted(&hands), "the card shown turns");
    let over = painted(&mut hands);
    let turned = differs(&hands, &before, &over).expect("it covers the page");
    assert!(turned[3] - turned[1] > 700, "{turned:?}");
    key(&mut hands, "escape");
    let after = painted(&mut hands);
    assert!(differs(&hands, &before, &after).is_some(), "and the deck is lit as the phone is held now");
}

#[test]
fn a_face_alone_leans_by_its_pose_and_fills_its_place_at_rest() {
    use neue_core::motion::lean_pose::LeanPose;
    let hands = desk();
    let card = hands.app.builder.cards.by_id(hands.app.builder.deck.main[0]).expect("a card").clone();
    // How much of its place the face covers, painted on nothing.
    let covered = |pose: Option<LeanPose>| {
        let face = neue_pages::foil::face(&hands.kit, &hands.app.faces, &card, (200, 292), pose);
        let info = skia_safe::ImageInfo::new_n32_premul((200, 292), None);
        let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
        let whole = neue_kit::layout::Constraints::up_to(200, 292);
        neue_kit::layout::measure(&face, whole).paint(surface.canvas());
        let mut pixels = vec![0_u8; info.compute_min_byte_size()];
        assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)));
        pixels.chunks_exact(4).filter(|p| p[3] == 255).count()
    };
    let (plain, rest) = (covered(None), covered(Some(LeanPose::REST)));
    // The foil is on the edge as well, where a picture that is not quite its shape leaves a line.
    assert!(plain <= rest && rest == 200 * 292, "{plain} {rest}");
    let leant = covered(Some(LeanPose { rotation_y: 20.0, ..LeanPose::REST }));
    assert!(leant < rest * 98 / 100, "turned aside it is narrower: {leant} of {rest}");
}

/// What a slow computer lives by (`docs/release/SLOW.md`): a card nothing moved on is shaded once, however often the page is laid
/// out before it is painted, as one turn of a wheel does, and whether or not an edge of the page cuts it.
#[test]
fn a_card_is_not_shaded_again_for_a_page_laid_out_again() {
    let mut hands = desk();
    let first = painted(&mut hands);
    let shaded = |hands: &Hands| hands.app.faces.lights().shaded_anew();
    let once = shaded(&hands);
    let foiled = u64::try_from(hands.page.targets("card:").len()).expect("a count");
    assert!(once > 40 && foiled > 40, "{once} shaded of {foiled}");
    for _ in 0..4 {
        for _ in 0..5 {
            hands.lay_out();
        }
        let then = painted(&mut hands);
        assert_eq!(differs(&hands, &first, &then), None, "to the pixel");
    }
    assert_eq!(shaded(&hands), once, "every one of them from what was kept");

    // Turned by a wheel's notch, the pool's last row is cut by the window's edge: shaded where it came to, and then kept.
    let pool = hands.page.targets("wheel:pool").first().expect("the pool").1;
    hands.dispatch(Input::Moved(f32::midpoint(pool[0], pool[2]), pool[3] - 4.0));
    let wheel = Wheel { notches: 1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
    hands.dispatch(Input::Wheel(wheel));
    hands.dispatch(Input::Left);
    hands.wait(1_000);
    hands.lay_out();
    painted(&mut hands);
    let turned = painted(&mut hands);
    let settled = shaded(&hands);
    assert!(settled > once, "the wheel turned the pool");
    hands.lay_out();
    let then = painted(&mut hands);
    assert_eq!(differs(&hands, &turned, &then), None);
    assert_eq!(shaded(&hands), settled, "the ones an edge cuts too");
}

/// Nor is one that is out of sight, as most of a long list is.
#[test]
fn a_card_out_of_sight_is_not_shaded() {
    let mut hands = desk();
    let first = painted(&mut hands);
    let shaded = |hands: &Hands| hands.app.faces.lights().shaded_anew();
    // Another foil, so that nothing kept is of use, and an opening the deck alone shows in.
    hands.app.update_settings(|s| s.foil = "classic".into());
    hands.lay_out();
    let once = shaded(&hands);
    let deck = hands.page.targets("card:main:");
    let [left, top, right, foot] = deck[0].1;
    let mut surface = skia_safe::surfaces::raster_n32_premul(hands.size).expect("a surface");
    surface.canvas().clip_rect(skia_safe::Rect::new(left, top, right, foot), None, false);
    hands.page.paint(surface.canvas());
    let seen = shaded(&hands) - once;
    assert!((1..=9).contains(&seen), "the one in the opening and what touches it, of {}: {seen}", deck.len());
    // Seen, they are all there.
    let whole = painted(&mut hands);
    assert!(differs(&hands, &first, &whole).is_some());
    assert!(shaded(&hands) - once > 40);
}

/// A card that is raised, as the one chosen is, is drawn in a layer that scales it: kept as it came out there too.
#[test]
fn a_raised_card_is_not_shaded_again_either() {
    let mut hands = desk();
    let rest = painted(&mut hands);
    let at = middle(hands.rect("card:main:14"));
    click(&mut hands, at);
    hands.dispatch(Input::Left);
    hands.wait(1_000);
    hands.lay_out();
    let chosen = painted(&mut hands);
    assert!(differs(&hands, &rest, &chosen).is_some(), "it is raised");
    let shaded = hands.app.faces.lights().shaded_anew();
    hands.lay_out();
    let again = painted(&mut hands);
    assert_eq!(differs(&hands, &chosen, &again), None);
    assert_eq!(hands.app.faces.lights().shaded_anew(), shaded);
}

/// A pool card whose copies are all in the deck is drawn faded, in a layer of its own that the page does not have yet: kept out
/// of that layer, it is the same the second time.
#[test]
fn a_faded_card_is_the_same_the_second_time() {
    for density in [1.0, 1.5] {
        let mut hands = foiled(Form::Desk, (1920, 1080), density);
        let at = middle(hands.rect(POOL_CARD));
        let whole = painted(&mut hands);
        for _ in 0..3 {
            hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
            hands.dispatch(Input::Released(at.0, at.1, Button::Secondary));
        }
        hands.dispatch(Input::Left);
        hands.wait(1_000);
        hands.lay_out();
        let first = painted(&mut hands);
        assert!(differs(&hands, &whole, &first).is_some(), "it is faded");
        for _ in 0..2 {
            let again = painted(&mut hands);
            assert_eq!(differs(&hands, &first, &again), None, "at {density}");
        }
    }
}

/// The pool turned by a wheel after it was painted, and one turned before it ever was: the same page, though the first has cards
/// kept from where they stood. Skia rounds a scaled picture by its place, so a few pixels may be a shade off, and no card is
/// missing.
#[test]
fn a_page_scrolled_is_the_page_painted_fresh() {
    let turned = |seen: bool| {
        let mut hands = desk();
        let pool = hands.page.targets("wheel:pool").first().expect("the pool").1;
        for notches in [1.0, 1.0, -1.0] {
            if seen {
                painted(&mut hands);
            }
            hands.dispatch(Input::Moved(f32::midpoint(pool[0], pool[2]), pool[3] - 4.0));
            hands.dispatch(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 }));
            hands.dispatch(Input::Left);
            hands.wait(1_000);
        }
        hands.lay_out();
        painted(&mut hands)
    };
    let (kept, fresh) = (turned(true), turned(false));
    let off = kept.iter().zip(&fresh).map(|(a, b)| a.abs_diff(*b)).filter(|off| *off > 2);
    let (many, most) = off.fold((0, 0), |(many, most), off| (many + 1, off.max(most)));
    assert!(most <= 16 && many <= 2_000, "{many} are more than two off, {most} at most");
}
