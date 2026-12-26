
// Not part of the app's tests: some 5,000 made-up lines kept from the log as combos and played again (reviewer C, B1078 and B1079).
// Put at the end of rust/crates/neue-core/tests/combo_kept.rs, and run with
//   LINES=/some/folder/lines.json cargo test -p neue-core --test combo_kept many_lines -- --nocapture
// It says each line that is not played as it was, and writes them all for `ComboLinesTest.kt`, which plays them in Kotlin.
// SEAT=1 plays and keeps them from the second seat, with life points among the moves (B1242); without it, the first seat's as ever.
fn me() -> i32 {
    std::env::var("SEAT").ok().and_then(|n| n.parse().ok()).unwrap_or(0)
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// By code, since a combo plays with either copy; a Deck is known by its cards and not by their order.
fn seen(s: &DuelState) -> String {
    let mut all: Vec<String> = s
        .cards
        .values()
        .map(|c| {
            let place = match s.place_of(c.uid) {
                Some(Place::Pile(p)) => format!("{} {:?}", p.seat, p.kind),
                Some(Place::Zone(z)) => format!("{} {:?} {}", z.seat, z.kind, z.index),
                other => format!("{other:?}"),
            };
            let faced = matches!(s.place_of(c.uid), Some(Place::Zone(_))) || place.contains("Banished");
            format!("{} {place} {}", c.code, if faced { format!("{:?}", c.pos) } else { String::new() })
        })
        .collect();
    all.sort();
    let chain: Vec<_> = s.chain.iter().map(|l| l.uid.and_then(|u| s.card(u)).map(|c| c.code)).collect();
    format!("{all:?} chain {chain:?} lp {:?}", s.seats.iter().map(|x| x.lp).collect::<Vec<_>>())
}

struct Many;
impl DuelCatalog for Many {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        Some(match code {
            1 => DuelCardInfo::new("Paper Lantern", CardKind::Monster),
            2 => DuelCardInfo::new("Paper Kite", CardKind::Monster),
            3 => DuelCardInfo::new("Quiet Bell", CardKind::Spell),
            4 => DuelCardInfo::new("Slow Trap", CardKind::Trap),
            5 => DuelCardInfo::new("Old Field", CardKind::FieldSpell),
            6 => DuelCardInfo::new("Tall Kite", CardKind::ExtraMonster),
            c => DuelCardInfo::new(
                &format!("Hidden Thing {c}"),
                if c % 2 == 0 { CardKind::Monster } else { CardKind::Trap },
            ),
        })
    }
}

/// One move of the seat's, as a person might make it; none where it cannot be made. `PILES` lets a card be turned over in a pile.
fn one(g: &DuelGame, r: &mut Rng) -> Option<DuelGame> {
    use DuelVerb::{
        Activate, Banish, BanishDown, DeckBottom, DeckTop, Extra, Flip, Grave, Hand, Move, Position, Set, Special, Summon,
    };
    let all = [
        Activate, Summon, Special, Set, Position, Flip, Grave, Banish, BanishDown, Hand, DeckTop, DeckBottom, Extra,
        DuelVerb::Place, Move,
    ];
    let s = &g.state;
    let mine = me() as usize;
    if std::env::var_os("SEAT").is_some() && r.below(8) == 0 {
        let seat = r.below(2) as i32;
        let set = (r.below(2) == 0).then(|| 1000 * (1 + r.below(7)) as i32);
        let a = DuelAction::Lp(action::Lp { seat, delta: if set.is_some() { 0 } else { 500 - 100 * r.below(10) as i32 }, set });
        return g.act(&[a], Some(me()), 0, false, None, &[]).ok().filter(|m| m.problem.is_none()).map(|m| m.game);
    }
    let mut uids: Vec<i32> = s.seats[mine].hand.to_vec();
    uids.extend(s.cards.values().filter(|c| matches!(s.place_of(c.uid), Some(Place::Zone(_)))).map(|c| c.uid));
    uids.extend(s.seats[mine].gy.iter().chain(s.seats[mine].banished.iter()).copied());
    uids.extend(s.seats[mine].extra.first().copied());
    if r.below(5) == 0 {
        uids = s.seats[mine].deck.to_vec();
    }
    let uid = uids[r.below(uids.len())];
    let verb = all[r.below(all.len())];
    let card = s.card(uid)?;
    let (own, code) = (card.owner == me(), card.code);
    // The other seat's two Set cards now and then.
    if !own && r.below(6) != 0 {
        return None;
    }
    let monster = [1, 2, 6].contains(&code);
    let here = matches!(s.place_of(uid), Some(Place::Zone(_)));
    let piles = std::env::var_os("PILES").is_some();
    if here && verb == Special || own && code == 5 && here || verb == Flip && !here && !piles || !own && !here {
        return None;
    }
    if monster && [Activate, DuelVerb::Place].contains(&verb) {
        return None;
    }
    let zone = (r.below(2) == 0 && (!here || verb == Move) && code != 5).then(|| Zone {
        seat: me(),
        kind: if monster { ZoneKind::Monster } else { ZoneKind::Spell },
        index: r.below(5) as i32,
    });
    let a = verbs::actions(s, me(), uid, verb, &Many, &With { zone, ..With::default() }, &mut Cancels).ok()?;
    if a.problem.is_some() || a.actions.is_empty() {
        return None;
    }
    let made = g.act(&a.actions, Some(me()), 0, false, None, &[]).ok()?;
    made.problem.is_none().then_some(made.game)
}

#[test]
fn many_lines() {
    use neue_core::duel::log::DuelCodec;
    use neue_core::duel::view::DuelSight;
    let mut out: Vec<String> = Vec::new();
    let (mut own, mut theirs, mut leaks) = (0, 0, 0);
    for seed in 1..=6000_u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mine: Vec<i32> = (0..40).map(|i| 1 + i % 5).collect();
        let mut seats = vec![
            SeatSetup { name: "Sam".into(), main: mine, extra: vec![6; 6], ..SeatSetup::default() },
            SeatSetup { name: "Lamp".into(), main: (10..50).collect(), ..SeatSetup::default() },
        ];
        let (seat, other) = (me(), 1 - me());
        if seat == 1 {
            seats.reverse();
        }
        let header = DuelHeader { id: "k".into(), seed: seed as i64, seats, ..DuelHeader::default() };
        let mut g = DuelGame::of(&DuelRecord { header, ..DuelRecord::default() }).expect("a duel");
        let does = |g: &DuelGame, seat: i32, a: DuelAction| g.act(&[a], Some(seat), 0, false, None, &[]).expect("made").game;
        g = does(&g, 0, DuelAction::Draw(action::Draw { seat: 0, n: 5 }));
        g = does(&g, 1, DuelAction::Draw(action::Draw { seat: 1, n: 5 }));
        for kind in [ZoneKind::Monster, ZoneKind::Spell] {
            let to = Place::Zone(Zone { seat: other, kind, index: 1 });
            let set = moves(g.state.seats[other as usize].hand[0], to, Some(CardPosition::FaceDownDef), Some("set"));
            g = does(&g, other, set);
        }
        if seat == 1 {
            g = does(&g, 0, DuelAction::EndTurn);
        }
        for _ in 0..r.below(12) {
            g = one(&g, &mut r).unwrap_or(g);
        }
        let from = g.clone();
        for _ in 0..1 + r.below(5) {
            g = one(&g, &mut r).unwrap_or(g);
        }
        if g.cursor == from.cursor {
            continue;
        }
        let reader = Reader { catalog: &Many, seat: Some(seat), secret: 0 };
        let steps = combo_recorder::steps(&from.state, &g.entries[from.cursor..g.cursor], reader).expect("read");
        // The name of a card the seat never saw is in none of them.
        let ever = |n: i32| (0..=g.cursor).any(|i| DuelSight::sees(&g.state_at(i).expect("a table"), n, Some(seat)));
        for c in g.state.cards.values().filter(|c| c.owner == other && !ever(c.uid)) {
            let name = format!("Hidden Thing {}", c.code);
            if steps.iter().any(|x| x.ends_with(&name) || x.contains(&format!("{name} "))) {
                leaks += 1;
                eprintln!("NAMED {seed} {steps:?}");
            }
        }
        let with = Playing { catalog: &Many, secret: 0, shortcuts: None, guess: None, over: false };
        let run = combos::plan(&from.state, seat, &steps, with).expect("read");
        let (want, got) = (seen(&g.state), if run.ok() {
            let end = run.steps.iter().fold(from.state.clone(), |s, (_, made)| {
                rules::apply_all(&s, made, Some(seat)).expect("a table that holds").expect("made")
            });
            seen(&end)
        } else {
            format!("{:?}", run.problem)
        });
        let same = got == want;
        let foreign = steps.iter().any(|x| x.contains("Hidden"));
        theirs += i32::from(!same && foreign);
        own += i32::from(!same && !foreign);
        if !same {
            eprintln!("NOT AS IT WAS {seed} {steps:?}\n   from {}\n   want {want}\n   got  {got}", seen(&from.state));
        }
        let kept = |g: &DuelGame| DuelCodec::encode(&g.record("k", None, None, 0)).expect("writes");
        out.push(format!(
            "{{\"seed\":{seed},\"same\":{same},\"steps\":{steps:?},\"from\":{},\"to\":{}}}",
            kept(&from),
            kept(&g)
        ));
    }
    eprintln!("LINES {}; not as they were: {own}, and {theirs} that name the other seat's cards; hidden names {leaks}", out.len());
    if let Some(at) = std::env::var_os("LINES") {
        std::fs::write(at, format!("[{}]", out.join(",\n"))).expect("written");
    }
}
