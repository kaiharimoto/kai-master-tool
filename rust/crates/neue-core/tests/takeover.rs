//! `core/commonTest/.../ai/chessy/TakeoverTest.kt` and `TakeoverHornTest.kt`, whole: at most two flashes and never three
//! a second, a glow that never flashes, what is on the window at once, and kai's own tuning of the horn.

// Kotlin holds these numbers as they are, not nearly.
#![allow(clippy::float_cmp)]

use std::iter::successors;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::takeover::{self, AI_ON, Beat, CUES, END, HEADS, LINE_VOICES, LINES, Sound, WARNINGS};
use neue_core::ai::chessy::takeover_horn as horn;

/// Every moment from the start to the end, `step` seconds apart.
fn times(step: f32) -> impl Iterator<Item = f32> {
    successors(Some(0.0_f32), move |t| Some(t + step)).take_while(|t| *t <= END)
}

fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).expect("a few"))
}

#[test]
fn the_beats_follow_one_another_to_the_end() {
    let spans = Beat::ENTRIES.map(Beat::span);
    assert_eq!(spans[0].0, 0.0);
    assert_eq!(spans[spans.len() - 1].1, END);
    for pair in spans.windows(2) {
        assert_eq!(pair[0].1, pair[1].0);
    }
    assert_eq!(Beat::at(7.0), Beat::Chaos);
    assert_eq!(Beat::at(AI_ON + 1.0), Beat::Ai);
}

#[test]
fn no_more_than_two_flashes_never_three_a_second_and_the_glow_never_flashes() {
    // a flash: the window going from lit to fully dark
    let mut flashes = 0;
    let mut dark = false;
    let mut at = Vec::new();
    for t in times(0.005) {
        let now = takeover::dark(t) >= 0.99;
        if now && !dark {
            flashes += 1;
            at.push(t);
        }
        dark = now;
    }
    assert_eq!(flashes, 2);
    assert!(at.windows(2).all(|w| w[1] - w[0] >= 1.0 / 3.0), "{at:?}");
    // the glow breathes at 0.8 Hz: under the three-a-second line, and never full
    assert!(std::hint::black_box(takeover::GLOW_HZ) <= 1.0);
    assert!(times(0.01).all(|t| takeover::glow(t) <= 0.9));
}

#[test]
fn her_boxes_type_in_order_and_are_gone_when_ai_is_back() {
    for line in &LINES {
        assert!(line.typed_by() < line.at + line.life, "{} is typed before its box goes", line.text);
        assert_eq!(takeover::typed(line, line.at), 0);
        assert_eq!(usize::try_from(takeover::typed(line, line.at + line.life)), Ok(line.units()));
    }
    assert!(takeover::shown_lines(AI_ON + 0.5).is_empty());
    // at most two boxes at once, and on a phone two at once never stand in the same band (above her, or below)
    for t in times(0.01) {
        let shown = takeover::shown_lines(t);
        assert!(shown.len() <= 2, "{t}: {}", shown.len());
        if let [a, b] = shown[..] {
            assert!((a.tall.top < 40.0) != (b.tall.top < 40.0), "{t}: two boxes on one side of her");
        }
    }
}

#[test]
fn ai_wins_back_the_window_once_knocked_back() {
    assert_eq!(takeover::clean_share(25.0), 0.0);
    assert!(takeover::restored(takeover::KNOCK_AT - 0.1) > 30.0);
    assert!(takeover::restored(takeover::KNOCK_AT + 0.5) < 20.0, "she knocks it back");
    assert_eq!(takeover::clean_share(takeover::RESTORED_AT), 1.0);
    assert!(takeover::patching(takeover::FIGHT_AT + 0.4) && !takeover::patching(takeover::RESTORE_AT + 0.9));
    assert_eq!(takeover::push(AI_ON), 1.0);
    assert_eq!(takeover::chessy_mood(takeover::KNOCK_AT + 0.2), Expression::Angry);
    assert_eq!(takeover::ai_face(AI_ON + 0.1), Expression::Surprised);
}

#[test]
fn the_soundtrack_is_in_order_and_the_horn_is_kais() {
    assert!(CUES.windows(2).all(|w| w[0].at <= w[1].at));
    let horns: Vec<_> = CUES.iter().filter(|c| c.sound == Sound::Horn).collect();
    assert!(horns.len() >= 6);
    assert!(horns.iter().all(|h| h.at >= takeover::CALM_TO && h.at < takeover::SNAP_AT));
    assert_eq!(horns[0].len, horn::BLAST_S);
    assert_eq!(CUES.iter().filter(|c| c.sound == Sound::Restore).count(), 10);
    assert!(CUES.iter().all(|c| (0.0..=END).contains(&c.at)));
    // kai, 1.1.35: no snare-like tick and no static
    assert!(!CUES.iter().any(|c| matches!(c.sound, Sound::Tick | Sound::Static)));
    // kai, 1.1.36: once Ai holds her, her voice is heard only with her lines, never with her shoves
    let voices: Vec<_> = CUES.iter().filter(|c| c.sound == Sound::Voice).collect();
    assert!(!voices.iter().any(|v| v.at >= AI_ON));
    assert_eq!(voices.len(), LINES.len().min(LINE_VOICES.len()) + 1);
}

#[test]
fn her_lines_leave_a_pause_to_read_before_the_next() {
    // kai: "a slight pause between the cinematic's text box lines to give a bit of room for the user to read"
    for pair in LINES.windows(2) {
        let left = pair[1].at - pair[0].typed_by();
        assert!(left >= 0.8 || pair[1].at >= takeover::FIGHT_AT, "{}: {left}", pair[0].text);
    }
    assert_eq!(LINES.len(), LINE_VOICES.len());
    // her voice speaks each line, in her nya's sounds
    for line in &LINES {
        assert!(CUES.iter().any(|c| c.sound == Sound::Voice && c.at == line.at), "{}", line.text);
    }
}

#[test]
fn warning_windows_pile_up_through_the_alarm_and_the_chaos_and_are_gone_at_the_snap() {
    let w = &*WARNINGS;
    assert!(w.len() >= 20, "{}", w.len());
    assert!(w.iter().all(|w| w.born >= takeover::CALM_TO && w.born < takeover::SNAP_AT));
    assert!(w.iter().all(|w| (0.0..=1.0).contains(&w.x) && (0.0..=1.0).contains(&w.y)));
    let early = w.iter().filter(|w| w.born < takeover::CHAOS_AT).count();
    let alarm = count(early) / (takeover::CHAOS_AT - 2.7);
    let chaos = count(w.len() - early) / (takeover::SNAP_AT - takeover::CHAOS_AT);
    assert!(chaos > alarm * 1.5, "faster in the chaos: {alarm}, {chaos} a second");
    assert!(!w.iter().any(|w| takeover::warning_shown(w, takeover::SNAP_AT)));
    assert!(w.iter().filter(|w| takeover::warning_shown(w, 8.5)).count() >= 6);
}

#[test]
fn ai_holds_her_in_a_glitching_frame_and_she_pushes_back() {
    assert_eq!(takeover::contained(takeover::FIGHT_AT), 0.0);
    assert_eq!(takeover::contained(AI_ON), 1.0);
    assert!(takeover::frame_glitch(AI_ON) > 0.8, "the glitches fight the frame as it closes");
    let quiet = takeover::frame_glitch(takeover::PUSHES[1] - 0.3);
    assert!((0.1..=0.4).contains(&quiet), "never still: {quiet}");
    for at in takeover::PUSHES {
        assert!(takeover::frame_glitch(at + 0.12) > 0.9);
        assert_eq!(takeover::chessy_mood(at + 0.12), Expression::Angry);
    }
    assert!(takeover::looks_up(takeover::PUSH_AT + 0.5));
    // once held in the frame she faces the person instead (kai)
    assert!(!takeover::looks_up(AI_ON + 1.0));
    assert!(takeover::faces_you(AI_ON + 1.0));
}

#[test]
fn the_heads_come_in_the_chaos_only() {
    for h in HEADS.iter() {
        assert!(h.born >= takeover::CHAOS_AT && h.born < takeover::SNAP_AT);
        assert!(!takeover::head_shown(h, takeover::SNAP_AT + 0.01));
    }
}

#[test]
fn kais_horn_is_kept() {
    // kai's tuning, 2026-10-06: change these only on kai's word
    let shape = [
        horn::VOLUME,
        horn::PITCH_HZ,
        horn::SCOOP,
        horn::SCOOP_S,
        horn::SAG,
        horn::BLAST_S,
        horn::GAP_S,
        horn::CHAOS,
        horn::ATTACK_S,
        horn::RELEASE_S,
    ];
    assert_eq!(shape, [0.07, 55.0, 0.8, 0.055, 0.88, 0.75, 0.32, 0.82, 0.035, 0.25]);
    let reeds = [horn::DRIVE, horn::SPREAD_CENTS, horn::PULSE, horn::SUB, horn::AIR, horn::BRIGHT_HZ];
    assert_eq!(reeds, [4.0, 24.0, 0.65, 0.0, 0.18, 8300.0]);
    let bands = [horn::LOW_HZ, horn::LOW_DB, horn::MID_HZ, horn::MID_DB, horn::HIGH_HZ, horn::HIGH_DB];
    assert_eq!(bands, [160.0, 15.0, 1180.0, 1.5, 2500.0, 7.0]);
    assert_eq!([horn::FLUTTER_HZ, horn::FLUTTER_DEPTH, horn::ECHO], [23.0, 0.14, 0.46]);
}

#[test]
fn the_blasts_are_steady_then_quicker_and_stop_for_the_snap() {
    let b = horn::blasts(takeover::CALM_TO, takeover::CHAOS_AT, 8.8);
    assert_eq!(b[0].0, 2.0);
    assert!(b.iter().all(|(at, _)| *at < 8.8));
    let gaps = |chaos: bool| {
        let own: Vec<f32> = b.iter().map(|(at, _)| *at).filter(|at| (*at >= 6.0) == chaos).collect();
        own.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
    };
    assert!(gaps(false).iter().all(|g| (g - 1.07).abs() < 0.01), "{:?}", gaps(false));
    assert!(gaps(true).iter().all(|g| *g < 1.07), "{:?}", gaps(true));
}
