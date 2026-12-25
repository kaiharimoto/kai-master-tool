//! What a plan's app was told, over many made-up runs that end at every moment: nothing said is lost, and nothing it had begun
//! on is told it twice.

use std::collections::BTreeSet;

use neue_core::ai::chat::{ChatTurn, Role};
use neue_core::ai::cli;
use neue_core::ai::queued::{self, Queued};

/// Numbers in a fixed order that looks like none.
struct Dice(u64);

impl Dice {
    fn under(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

/// The app's conversation of what it was told, and what it was handed and has not begun on.
#[derive(Default)]
struct Program {
    holds: BTreeSet<String>,
    handed: Vec<(BTreeSet<String>, bool)>,
}

impl Program {
    /// A message begins: it has read what was handed over before the last turning. How many are left over.
    fn begins(&mut self) -> Option<usize> {
        let (read, left): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.handed).into_iter().partition(|(_, ready)| *ready);
        self.handed = left;
        let any = !read.is_empty();
        self.holds.extend(read.into_iter().flat_map(|(words, _)| words));
        any.then_some(self.handed.len())
    }
}

#[test]
fn nothing_said_is_lost_or_told_twice() {
    let mut dice = Dice(470);
    let (mut again, mut queued_left) = (0, 0);
    for _ in 0..4_000 {
        let (mut turns, mut said, mut program) = (Vec::<ChatTurn>::new(), BTreeSet::new(), Program::default());
        for _ in 0..8 {
            let word = format!("w{}", said.len());
            said.insert(word.clone());
            turns.push(ChatTurn::user(&word, None, 0, Vec::new()));
            let before: BTreeSet<String> = cli::unheard(&turns).iter().map(|t| t.person_text()).collect();
            again += before.len();
            let told: BTreeSet<String> = before.iter().cloned().chain([word]).collect();
            assert!(told.is_disjoint(&program.holds), "told again: {told:?} of {:?}", program.holds);
            assert!(said.iter().all(|w| told.contains(w) || program.holds.contains(w)), "lost: {turns:?}");
            program.handed = vec![(told, true)];
            // How far it comes before it is stopped.
            for step in 0..dice.under(7) {
                match if step == 0 { 0 } else { dice.under(3) } {
                    0 => {
                        if let Some(left) = program.begins() {
                            cli::taken(&mut turns, left);
                        }
                    }
                    1 => program.handed.iter_mut().for_each(|(_, ready)| *ready = true),
                    _ => {
                        let word = format!("w{}", said.len());
                        said.insert(word.clone());
                        turns.push(queued::turn(&[Queued { text: word.clone() }], 1));
                        program.handed.push(([word].into(), false));
                    }
                }
            }
            queued_left += program.handed.iter().filter(|(_, ready)| !ready).count();
            // It had said something, or not.
            if dice.under(2) == 0 {
                let begun =
                    turns.iter().rev().find(|t| t.role == Role::User && !t.has_queued()).is_some_and(|t| t.taken);
                if begun {
                    cli::answered(&mut turns, ChatTurn::assistant("So.", 1));
                }
            }
        }
    }
    assert!(again > 1_000 && queued_left > 1_000, "{again} {queued_left}");
}
