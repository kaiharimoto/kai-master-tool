//! The mouse and the finger on Shootout, as data: ported from `core/input/ShootoutInput.kt`. A table pair beside
//! [`super::desk_mouse`] and [`super::desk_touch`], because a hand being judged is not a deck being built: its
//! cards are read, never moved. The help dialog renders both.
//!
//! Parity lane: `page-gestures`.

kotlin_enum! {
    /// `ShootoutTarget`: what the press is on, with the heading the help lists it under.
    pub enum ShootoutTarget {
        /// The five answers.
        Answer = "ANSWER",
        /// A hand being judged.
        Trial = "TRIAL",
        /// A hand in a comparison.
        Hand = "HAND",
        /// A card in a hand.
        Card = "CARD",
        /// A number in the results.
        Number = "NUMBER",
        /// Ai's answer, supervised.
        Verdict = "VERDICT",
    }
}

impl ShootoutTarget {
    /// `heading`: what the help lists the target's gestures under.
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::Answer => "The five answers",
            Self::Trial => "A hand being judged",
            Self::Hand => "A hand in a comparison",
            Self::Card => "A card in a hand",
            Self::Number => "A number in the results",
            Self::Verdict => "Ai's answer, supervised",
        }
    }
}

kotlin_enum! {
    /// `ShootoutAction`: what a gesture does.
    pub enum ShootoutAction {
        /// The hand answered on the five-point scale.
        Answer = "ANSWER",
        /// This hand, of the two.
        Prefer = "PREFER",
        /// The card's name and text, read without leaving the trial.
        Read = "READ",
        /// The trials behind the number, listed.
        OpenTrials = "OPEN_TRIALS",
        /// Ai's answer taken as the person's (supervised, stage 3).
        Accept = "ACCEPT",
        /// The card marked as the one that decided the hand, or unmarked (stage 4, S4.1).
        MarkDeciding = "MARK_DECIDING",
    }
}

/// `ShootoutBinding`: one row of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShootoutBinding {
    /// What the press is on.
    pub target: ShootoutTarget,
    /// The words of the gesture, as the help prints them.
    pub gesture: &'static str,
    /// What it does.
    pub action: ShootoutAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// A row of a table.
const fn bind(
    target: ShootoutTarget,
    gesture: &'static str,
    action: ShootoutAction,
    description: &'static str,
) -> ShootoutBinding {
    ShootoutBinding { target, gesture, action, description }
}

/// `ShootoutMouse.all`: the mouse's table, in Kotlin's order.
pub static MOUSE: &[ShootoutBinding] = &[
    bind(ShootoutTarget::Answer, "Click", ShootoutAction::Answer, "Answer with it"),
    bind(ShootoutTarget::Hand, "Click", ShootoutAction::Prefer, "Open with this hand rather than the other"),
    bind(ShootoutTarget::Card, "Hover", ShootoutAction::Read, "Read it below the hands"),
    bind(
        ShootoutTarget::Card,
        "Click",
        ShootoutAction::MarkDeciding,
        "In your hand being rated: mark it as the card that decided it; again to unmark",
    ),
    bind(ShootoutTarget::Number, "Click", ShootoutAction::OpenTrials, "List the trials behind it"),
    bind(
        ShootoutTarget::Verdict,
        "Click Accept",
        ShootoutAction::Accept,
        "Take Ai's answer as yours; an answer box corrects it",
    ),
];

/// `ShootoutTouch.all`: the finger's table, in Kotlin's order.
pub static TOUCH: &[ShootoutBinding] = &[
    bind(ShootoutTarget::Answer, "Tap", ShootoutAction::Answer, "Answer with it"),
    bind(
        ShootoutTarget::Trial,
        "Swipe right or left",
        ShootoutAction::Answer,
        "A win or a loss; a long swipe is the clear one",
    ),
    bind(ShootoutTarget::Trial, "Swipe up", ShootoutAction::Answer, "A coin flip"),
    bind(ShootoutTarget::Hand, "Tap", ShootoutAction::Prefer, "Open with this hand rather than the other"),
    bind(ShootoutTarget::Card, "Press and hold", ShootoutAction::Read, "Read it below the hands"),
    bind(
        ShootoutTarget::Card,
        "Tap",
        ShootoutAction::MarkDeciding,
        "In your hand being rated: mark it as the card that decided it; again to unmark",
    ),
    bind(ShootoutTarget::Number, "Tap", ShootoutAction::OpenTrials, "List the trials behind it"),
    bind(
        ShootoutTarget::Verdict,
        "Tap Accept",
        ShootoutAction::Accept,
        "Take Ai's answer as yours; an answer box corrects it",
    ),
];
