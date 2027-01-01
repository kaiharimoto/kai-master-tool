//! What the app's own players do at a match's table, where they once did it wrong: each test is one bug, by its number in
//! `docs/rust/BUGS.md`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::effects::card_script::{Op, Rel};
use neue_core::duel::effects::fx_engine::{self, Chooser, Decision, FxMove, FxPlay};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelEntry, DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::matches::ai_match::{AiMatch, Cut, Player};
use neue_core::duel::matches::match_door::MatchDoor;
use neue_core::duel::matches::match_referee::{self, Cued, MatchMemo, MatchRules, Next};
use neue_core::duel::matches::match_table::{MatchTable, Reaches};
use neue_core::duel::net::{duel_host, duel_wire};
use neue_core::duel::record::duel_results::Engine;
use neue_core::duel::record::hand_count;
use neue_core::duel::search::deciders;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::greedy_player::GreedyPlayer;
use neue_core::duel::search::ladder::ladder::{self, LadderBook, LadderGame, LadderMatch, LadderRoster};
use neue_core::duel::search::ladder::{ladder_ratings, ladder_words};
use neue_core::duel::search::regret::{self, Ask};
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::{self, GateRecord, SearchVersion};
use neue_core::duel::search::seat_door::{Choose, CueKind, DoorPlayer, FirstChoice, SeatDoor};
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::turn_search::Root;
use neue_core::duel::search::worlds::{self, Prior};
use neue_core::duel::state::{PileKind, ZoneKind};

/// Made-up monsters of the reference cards, with the ATK printed on them.
const KNIGHT_2100: i32 = 900_000_004;
const PAWN_1500: i32 = 900_000_006;
/// One no hand can Summon, for want of Tributes.
const COLOSSUS: i32 = 900_000_003;
/// A Quick-Play Spell that destroys a monster, a Counter Trap, a Normal Trap, a Spell that mills and gains 100 LP, and one that
/// asks which of two things it does.
const FLASH: i32 = 900_000_032;
const CROSSROADS: i32 = 900_000_038;
const DENIAL: i32 = 900_000_033;
const SNARE: i32 = 900_000_039;
const MILL: i32 = 900_000_044;

/// A table of two at the second turn, which is seat 1's, each seat dealt these five cards.
struct Sat {
    game: DuelGame,
}

impl Sat {
    fn with(hands: [[i32; 5]; 2]) -> Self {
        // A deck of forty and its hand's five on top, wherever the shuffle put them: they are fetched by hand.
        let seat = |hand: [i32; 5]| SeatSetup {
            main: hand.iter().copied().chain(std::iter::repeat_n(PAWN_1500, 35)).collect(),
            ..SeatSetup::default()
        };
        let header = DuelHeader { seed: 7, seats: hands.map(seat).to_vec(), ..DuelHeader::default() };
        let mut out = Self { game: DuelGame::start(&header, 0).expect("a duel") };
        out.does(&[DuelAction::EndTurn]);
        for (seat, hand) in (0..).zip(hands) {
            let back = |u: &i32| (*u, Place::pile(seat, PileKind::Deck, None));
            let held: Vec<_> = out.game.state.seats[usize::from(seat == 1)].hand.iter().map(back).collect();
            for (uid, to) in held {
                out.moved(uid, to, None);
            }
            for code in hand {
                let uid = out.of(seat, code, PileKind::Deck);
                out.moved(uid, Place::pile(seat, PileKind::Hand, None), None);
            }
        }
        out.does(&[DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 })]);
        out
    }

    /// Set out before the match, by nobody.
    fn does(&mut self, actions: &[DuelAction]) {
        self.by(None, actions);
    }

    /// Made at the table by a seat, or by nobody.
    fn by(&mut self, seat: Option<i32>, actions: &[DuelAction]) {
        let r = self.game.act(actions, seat, 0, false, None, &[]).expect("a table that holds");
        assert_eq!(r.problem, None);
        self.game = r.game;
    }

    fn moved(&mut self, uid: i32, to: Place, pos: Option<CardPosition>) {
        self.does(&[DuelAction::Move(action::Move { uid, to, pos, how: None, over: false })]);
    }

    /// A card of this code in a seat's pile.
    fn of(&self, seat: i32, code: i32, pile: PileKind) -> i32 {
        let s = &self.game.state;
        let of_code = |u: &&i32| s.card(**u).is_some_and(|c| c.code == code);
        *s.seat(seat).expect("a seat").pile(pile).iter().find(of_code).expect("the card is there")
    }

    /// One of its hand put into a Monster Zone.
    fn monster(&mut self, seat: i32, code: i32, index: i32, pos: CardPosition) -> i32 {
        let uid = self.of(seat, code, PileKind::Hand);
        let to = Place::Zone(action::Zone { seat, kind: ZoneKind::Monster, index });
        self.moved(uid, to, Some(pos));
        uid
    }

    fn battle(&mut self) {
        self.does(&[DuelAction::Phase(action::Phase { phase: DuelPhase::Battle })]);
    }

    /// The match's table, seat 1 cued.
    fn table(self, kind: CueKind) -> MatchTable {
        self.ruled(kind, MatchRules::default())
    }

    fn ruled(self, kind: CueKind, rules: MatchRules) -> MatchTable {
        let rules = MatchRules { pace_ms: 0, ..rules };
        let mut t = MatchTable::new(self.game, Rc::new(bench::kit().catalog), rules, Reaches::default());
        t.begin_cue(1, Some(kind));
        t
    }
}

fn in_gy(t: &MatchTable, uid: i32) -> bool {
    t.state().place_of(uid).is_some_and(|p| matches!(p, Place::Pile(p) if p.kind == PileKind::Gy))
}

/// B1069: the attacker went first, the table forgot its attack with it, and the monster it fought was then the other
/// player's card, which only an effect sends away.
#[test]
fn two_monsters_of_equal_atk_both_leave() {
    let mut sat = Sat::with([[KNIGHT_2100; 5], [KNIGHT_2100; 5]]);
    let target = sat.monster(0, KNIGHT_2100, 1, CardPosition::FaceUpAtk);
    let other = sat.monster(0, KNIGHT_2100, 3, CardPosition::FaceUpAtk);
    let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
    sat.battle();
    let mut t = sat.table(CueKind::Play);
    let mut door = MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit());
    let (said, refused) = door.ops(&["a m3 om2"]);
    assert!(!refused, "{said}");
    assert!(door.settle(), "the battle is made whole");
    // What battle does not send away is still the other player's.
    assert!(door.ops(&["g om4"]).1);
    assert!(in_gy(&t, attacker) && in_gy(&t, target) && !in_gy(&t, other));
}

/// The cue's last move was the first half of a battle: the monster was destroyed, and nobody took the
/// life points off it.
#[test]
fn a_battle_is_made_whole_on_the_last_move_of_a_cue() {
    for cue_moves in [2, 3] {
        let mut sat = Sat::with([[PAWN_1500; 5], [KNIGHT_2100; 5]]);
        let target = sat.monster(0, PAWN_1500, 1, CardPosition::FaceUpAtk);
        sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
        sat.battle();
        let mut t = sat.ruled(CueKind::Play, MatchRules { cue_moves, ..MatchRules::default() });
        let mut door = MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit());
        assert!(!door.ops(&["a m3 om2"]).1);
        assert!(door.settle(), "the battle is made with {cue_moves} moves");
        // And what the cue has made is not begun anew by it.
        assert!(door.ops(&["m2"]).1, "{cue_moves} moves are spent");
        assert!(in_gy(&t, target));
        assert_eq!(t.state().seat(0).expect("a seat").lp, 7400, "{cue_moves} moves");
    }
}

/// A monster given by the word "tribute" is a Tribute in the log and to the count; one sent to the GY by another word is not
/// (B1753). Nor is a Tribute a Summon yet: nobody is asked about it.
#[test]
fn a_tribute_typed_is_a_tribute() {
    let kit = bench::kit();
    for (lines, short) in [
        (&["tribute m1", "m2 tribute", "s h1 m3"][..], 0),
        (&["tribute m1 m2", "s h1 m3"], 0),
        (&["g m1", "send m2", "s h1 m3"], 1),
        (&["tribute m1", "s h1 m3"], 1),
    ] {
        let mut sat = Sat::with([[PAWN_1500; 5], [COLOSSUS, PAWN_1500, PAWN_1500, PAWN_1500, PAWN_1500]]);
        for index in [0, 1] {
            sat.monster(1, PAWN_1500, index, CardPosition::FaceUpAtk);
        }
        let windows = duel_wire::SUMMONS.to_string();
        let mut t = sat.ruled(CueKind::Play, MatchRules { windows, ..MatchRules::default() });
        for line in lines {
            assert!(!typed(&mut t, 1, CueKind::Play, &[line]), "{line} of {lines:?}");
        }
        let count = hand_count::of(&t.game, &kit.catalog).expect("a log that holds");
        assert_eq!(count[1].tributes, short, "{lines:?}");
        let said = duel_host::lines(&t.game, 0, Some(1), &kit.catalog).expect("its lines");
        let tributes = said.iter().filter(|l| l.text.contains(" Tributes ")).count();
        assert_eq!(
            tributes,
            lines.iter().map(|l| l.matches("tribute").count() * l.matches(" m").count().max(1)).sum::<usize>()
        );
    }
}

/// The app's search, or one that is told to stop before it has weighed anything.
fn search(cancelled: bool) -> SearchPlayer {
    SearchPlayer::new(
        Rc::new(|_| Prior::Blank),
        Strength::Fast,
        Rc::new(move || cancelled),
        search_version::v0(),
        Box::new(|_, _| {}),
    )
}

/// B232: each card was named by its place before the first was Set, and the hand had closed up by then.
#[test]
fn the_cards_a_search_chose_are_the_cards_it_sets() {
    let mut t = Sat::with([[COLOSSUS; 5], [DENIAL, SNARE, FLASH, COLOSSUS, COLOSSUS]]).table(CueKind::Play);
    search(false).cue(&mut MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()));
    let s = t.state();
    let code = |u: &i32| s.card(*u).expect("a card").code;
    let mut set: Vec<i32> = s.seats[1].spells.iter().flatten().map(code).collect();
    set.sort_unstable();
    assert_eq!(set, [FLASH, DENIAL, SNARE]);
    assert_eq!(s.seats[1].monsters.iter().flatten().count(), 0);
}

/// B230: a trigger that goes on the chain as its last link resolves is a new link, and the other seat is asked about it.
#[test]
fn a_new_link_is_not_taken_for_the_one_that_resolved() {
    let mut sat = Sat::with([[COLOSSUS; 5], [MILL, SNARE, FLASH, COLOSSUS, COLOSSUS]]);
    let (mill, flash) = (sat.of(1, MILL, PileKind::Hand), sat.of(1, FLASH, PileKind::Hand));
    let link =
        |uid| DuelAction::ChainAdd(action::ChainAdd { seat: 1, uid: Some(uid), note: "".into(), targets: Vec::new() });
    sat.does(&[link(mill)]);
    let before = sat.game.clone();
    let rules = MatchRules::default();
    let memo = MatchMemo { passed_on: Some(1), turn: 2, ..MatchMemo::default() };
    let cued = Cued { seat: 1, kind: CueKind::Resolve, moves: 1, failed: None, tokens: 0 };
    // Nothing done: the table resolves the link.
    let (_, left) = match_referee::after(&before, &before, &cued, &memo, &rules);
    assert_eq!(left.len(), 1);
    // Another card's link, and the same card's again.
    for next in [flash, mill] {
        let mut sat = Sat { game: before.clone() };
        sat.does(&[DuelAction::ChainResolve]);
        sat.does(&[link(next)]);
        let (memo, left) = match_referee::after(&before, &sat.game, &cued, &memo, &rules);
        assert_eq!((memo.passed_on, left), (None, Vec::new()));
        let asked = match_referee::next(&sat.game, &memo, &rules).expect("a table that holds");
        assert_eq!(asked, Next::Cue { seat: 0, kind: CueKind::Chain });
    }
}

/// One of the seat's own cards activated, and passed on by the other seat.
fn activated(t: &mut MatchTable, code: i32, kind: CueKind) {
    let s = t.state();
    let uid = *s.seats[1].hand.iter().find(|u| s.card(**u).is_some_and(|c| c.code == code)).expect("in the hand");
    t.begin_cue(1, Some(kind));
    let m = FxMove::Activate { uid, effect: "e1".into() };
    assert_eq!(MatchDoor::new(t, 1, kind, bench::kit()).engine(&m, &mut FirstChoice), None);
    t.begin_cue(0, Some(CueKind::Respond));
    let (said, refused) = MatchDoor::new(t, 0, CueKind::Respond, bench::kit()).ops(&["pass"]);
    assert!(!refused, "{said}");
}

/// The seat's own link, both having passed on it.
fn cued_to_resolve(t: &mut MatchTable, player: &mut dyn DoorPlayer) {
    t.begin_cue(1, Some(CueKind::Resolve));
    player.cue(&mut MatchDoor::new(t, 1, CueKind::Resolve, bench::kit()));
}

/// B231: a search with no time to weigh its choices typed a pass, which nobody takes there.
#[test]
fn a_search_out_of_time_resolves_its_own_link_all_the_same() {
    let mut t = Sat::with([[COLOSSUS; 5], [MILL, SNARE, FLASH, COLOSSUS, COLOSSUS]]).table(CueKind::Play);
    activated(&mut t, MILL, CueKind::Play);
    cued_to_resolve(&mut t, &mut search(true));
    assert!(t.state().chain.is_empty());
    assert_eq!(t.state().seats[1].lp, 8100);
}

/// B233, and the same of the search: the chain is resolving, and its next link is resolved and not passed on.
#[test]
fn the_link_under_one_that_has_resolved_is_resolved_too() {
    let players: [&mut dyn DoorPlayer; 2] = [&mut GreedyPlayer, &mut search(true)];
    for player in players {
        let mut sat = Sat::with([[KNIGHT_2100; 5], [MILL, SNARE, FLASH, COLOSSUS, COLOSSUS]]);
        sat.monster(0, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
        let mut t = sat.table(CueKind::Play);
        activated(&mut t, MILL, CueKind::Play);
        activated(&mut t, FLASH, CueKind::Resolve);
        cued_to_resolve(&mut t, player);
        assert_eq!((t.state().chain.len(), t.state().seats[0].monsters.iter().flatten().count()), (1, 0));
        cued_to_resolve(&mut t, player);
        assert_eq!((t.state().chain.len(), t.state().seats[1].lp), (0, 8100));
    }
}

/// The table a seat's search plays on, the other seat's hidden cards guessed from a deck of this one card.
fn world(game: &DuelGame, seat: i32, code: i32) -> (Seen, FxTable) {
    let kit = bench::kit();
    let seen = Seen::of(game, seat, &kit, "self");
    let prior = Prior::Decklist { main: vec![code; 60], extra: Vec::new() };
    let state = worlds::deal(&seen, &prior, 1, &kit, worlds::HOLD_BACK).remove(0).game.state;
    let table = FxTable { state, fx: Rc::new(seen.fx.clone()), book: kit.book.clone(), facts: kit.facts, seed: 0 };
    (seen, table.current())
}

/// Seat 1's Trap, Set as its turn stands, with a monster of seat 0's for it to take.
fn trap_set() -> (Sat, i32) {
    let mut sat = Sat::with([[KNIGHT_2100; 5], [SNARE, COLOSSUS, COLOSSUS, COLOSSUS, COLOSSUS]]);
    sat.monster(0, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
    let uid = sat.of(1, SNARE, PileKind::Hand);
    let to = Place::Zone(action::Zone { seat: 1, kind: ZoneKind::Spell, index: 3 });
    let (pos, how) = (Some(CardPosition::FaceDownDef), Some("set".into()));
    sat.by(Some(1), &[DuelAction::Move(action::Move { uid, to, pos, how, over: false })]);
    (sat, uid)
}

/// B13: anybody at the table saw the card being Set, and that it waits a turn.
#[test]
fn a_hidden_card_set_this_turn_waits_in_the_searchs_worlds_too() {
    let (mut sat, _) = trap_set();
    for waits in [true, false] {
        let (_, t) = world(&sat.game, 0, SNARE);
        let uid = t.state.seats[1].spells[3].expect("the card that was Set");
        assert_eq!(t.state.card(uid).expect("a card").code, SNARE);
        assert_eq!(fx_engine::refusal(&t, 1, uid, "e1").is_some(), waits);
        sat.by(Some(1), &[DuelAction::EndTurn]);
    }
}

/// B97: a card put on the chain while it lies face-down to the seat is a card there, and no more.
#[test]
fn a_search_is_never_told_what_lies_face_down_on_the_chain() {
    let (mut sat, uid) = trap_set();
    let link = action::ChainAdd { seat: 1, uid: Some(uid), note: "".into(), targets: Vec::new() };
    sat.by(Some(1), &[DuelAction::ChainAdd(link)]);
    let (seen, t) = world(&sat.game, 0, KNIGHT_2100);
    let link = &seen.fx.links[0];
    assert_eq!((link.link, link.seat, link.card), (1, 1, 0));
    assert!(link.effect.is_empty() && Some(link.uid) == t.state.chain[0].uid && link.uid != uid);
    assert!(!format!("{:?}", seen.fx).contains(&SNARE.to_string()));
    // Its own player's search knows it.
    assert_eq!(world(&sat.game, 1, KNIGHT_2100).0.fx.links[0].card, SNARE);
}

/// B57: a Spell of the reference cards' as it is, but "your opponent chooses" which of its two effects is used.
#[test]
fn an_effect_that_lets_the_other_seat_choose_asks_the_other_seat() {
    struct Noting(Vec<(Decision, i32)>, i32);
    impl Chooser for Noting {
        fn choose(&mut self, d: &Decision) -> Vec<i32> {
            self.0.push((d.clone(), self.1));
            deciders::first(d)
        }
    }
    let kit = bench::kit();
    let mut script = fx_ref::all_scripts().into_iter().find(|s| s.card == CROSSROADS).expect("the card");
    for who in [Rel::You, Rel::Them] {
        let Op::Choose(choose) = &mut script.effects[0].does[0].op else { panic!("a choice of two") };
        choose.who = who;
        let sat = Sat::with([[COLOSSUS; 5], [CROSSROADS, COLOSSUS, COLOSSUS, COLOSSUS, COLOSSUS]]);
        let uid = sat.of(1, CROSSROADS, PileKind::Hand);
        let (_, t) = world(&sat.game, 1, COLOSSUS);
        let mut t = FxTable { book: fx_ref::book_with(&kit.facts, std::slice::from_ref(&script)), ..t };
        let mut asked = Noting(Vec::new(), 1);
        for (seat, m) in [(1, FxMove::Activate { uid, effect: "e1".into() }), (0, FxMove::Pass), (1, FxMove::Pass)] {
            asked.1 = seat;
            let FxPlay::Done(made) = fx_engine::play(&t, seat, &m, &mut asked) else { panic!("{m:?} is made") };
            t = FxTable { state: made.state, fx: Rc::new(made.fx), ..t };
        }
        let option = asked.0.iter().find(|(d, _)| matches!(d, Decision::Option { .. })).expect("asked which");
        assert_eq!(deciders::of(&option.0, &t.state, option.1), i32::from(who == Rel::You));
    }
}

/// B1035: one Set monster held every attack off for as long as its player liked.
#[test]
fn a_search_attacks_a_monster_it_cannot_see_and_the_battle_is_fought() {
    let mut sat = Sat::with([[PAWN_1500; 5], [KNIGHT_2100, COLOSSUS, COLOSSUS, COLOSSUS, COLOSSUS]]);
    let target = sat.monster(0, PAWN_1500, 1, CardPosition::FaceDownDef);
    let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
    let mut t = sat.table(CueKind::Play);
    search(false).cue(&mut MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()));
    assert!(in_gy(&t, target) && !in_gy(&t, attacker));
    assert_eq!(t.state().seats[0].lp, 8000);
}

/// A monster of 1100 ATK that lets its player draw a card where it goes to the GY.
const ECHO: i32 = 900_000_040;
/// A Spell that destroys every monster on the field.
const PURGE: i32 = 900_000_043;

/// A lone monster of its, before one or two stronger ones of seat 1's.
fn before_an_echo(attackers: i32) -> (Sat, i32) {
    let mut sat = Sat::with([[ECHO; 5], [KNIGHT_2100, KNIGHT_2100, COLOSSUS, COLOSSUS, COLOSSUS]]);
    let target = sat.monster(0, ECHO, 1, CardPosition::FaceUpAtk);
    for index in 0..attackers {
        sat.monster(1, KNIGHT_2100, 2 + index, CardPosition::FaceUpAtk);
    }
    (sat, target)
}

const EVERY: [Strength; 3] = [Strength::Fast, Strength::Strong, Strength::Max];

/// B1808: no turn went on from a battle that had set off an effect, so the app never attacked such a monster, or ended its turn where
/// it had and another attack was left.
#[test]
fn a_search_attacks_a_monster_whose_loss_sets_off_an_effect() {
    for strength in EVERY {
        for (attackers, lp) in [(1, 7000), (2, 4900)] {
            let (sat, target) = before_an_echo(attackers);
            let mut t = sat.table(CueKind::Play);
            let mut app = search(false);
            app.strength = strength;
            app.cue(&mut MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()));
            assert!(in_gy(&t, target), "{strength:?}, {attackers}");
            assert!(t.state().seats[0].lp <= lp, "{strength:?}, {attackers}: {}", t.state().seats[0].lp);
            assert_eq!(t.state().turn, 3, "its turn is over");
        }
    }
}

/// The same monster, but its loss may take every monster of the attacker's with it: for 1000 life points that is no attack to make.
#[test]
fn a_search_leaves_a_monster_alone_whose_loss_costs_it_more() {
    let kit = bench::kit();
    let all = fx_ref::all_scripts();
    let purge = all.iter().find(|s| s.card == PURGE).expect("the card").effects[0].does.clone();
    let mut echo = all.into_iter().find(|s| s.card == ECHO).expect("the card");
    echo.effects[0].does = purge;
    let kit = GoldfishKit { book: fx_ref::book_with(&kit.facts, std::slice::from_ref(&echo)), ..kit };
    let (sat, _) = before_an_echo(2);
    let seen = Seen::of(&sat.game, 1, &kit, "self");
    for strength in EVERY {
        let d = regret::decide(&seen, &Prior::Blank, &kit, &Ask::new(strength.worlds(), strength.moves()));
        let of = |root: &Root| d.all.iter().find(|w| w.root == *root).map(|w| w.mean);
        let (fight, rest) = (of(&Root::Battle).expect("weighed"), of(&Root::End(Vec::new())).expect("weighed"));
        assert!(d.choice.as_ref().is_some_and(|c| c.root != Root::Battle), "{strength:?}: {fight} {rest}");
    }
}

/// B1809: in a match of two Ais the player whose effect an attack sets off is asked, before the turn goes on, and once.
#[test]
fn whose_effect_an_attack_sets_off_is_asked_whether_to_use_it() {
    let (sat, target) = before_an_echo(2);
    let begun = sat.game.cursor;
    let players = vec![Player::Door(Box::new(search(false))), Player::Door(Box::new(search(false)))];
    let engines = vec![Engine::default(), Engine::default()];
    let quiet = Rc::new(RefCell::new(|_: &str| {}));
    let mut m = AiMatch::new(sat.table(CueKind::Play), players, engines, quiet, Some(bench::kit()));
    let (asked, cues) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let counts = cues.clone();
    m.cut = Box::new(move || {
        counts.set(counts.get() + 1);
        (counts.get() > 12).then_some(Cut::Stopped)
    });
    let heard = asked.clone();
    m.table.on_move = Box::new(move |g| {
        let draws =
            |e: &DuelEntry| e.seat == Some(0) && matches!(&e.action, DuelAction::ChainAdd(c) if c.uid == Some(target));
        heard.set(g.played()[begun..].iter().filter(|e| draws(e)).count());
    });
    m.run().expect("a table that holds");
    assert_eq!(asked.get(), 1, "its player drew for it");
}

/// B1824: in the app's own games a player with a Trap Set is asked as it is attacked. It was asked on activations alone, and lost with
/// its Traps Set: here the attack is its last.
#[test]
fn a_player_of_the_app_s_own_is_asked_as_it_is_attacked() {
    for (rules, left) in [(MatchRules::of_the_app_s_own(10), 2000), (MatchRules::default(), 0)] {
        let mut sat = Sat::with([[SNARE, COLOSSUS, COLOSSUS, COLOSSUS, COLOSSUS], [KNIGHT_2100; 5]]);
        let trap = sat.of(0, SNARE, PileKind::Hand);
        let zone = Place::Zone(action::Zone { seat: 0, kind: ZoneKind::Spell, index: 2 });
        sat.moved(trap, zone, Some(CardPosition::FaceDownDef));
        sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
        sat.does(&[DuelAction::Lp(action::Lp { seat: 0, delta: 0, set: Some(2000) })]);
        // Its one attack and no other: what it holds stays in its hand.
        let players = vec![Player::Door(Box::new(search(false))), Player::Door(Box::new(Attacks))];
        let quiet = Rc::new(RefCell::new(|_: &str| {}));
        let engines = vec![Engine::default(), Engine::default()];
        let mut m = AiMatch::new(sat.ruled(CueKind::Play, rules), players, engines, quiet, Some(bench::kit()));
        let turn = Rc::new(Cell::new(0));
        let now = turn.clone();
        m.table.on_move = Box::new(move |g| now.set(g.state.turn));
        m.cut = Box::new(move || (turn.get() > 2).then_some(Cut::Stopped));
        m.run().expect("a table that holds");
        assert_eq!(m.table.state().seats[0].lp, left);
    }
}

/// Attacks directly with what it has, and ends its turn.
struct Attacks;

impl DoorPlayer for Attacks {
    fn engine(&self) -> String {
        "attacks".to_string()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        if door.kind() != CueKind::Play {
            return;
        }
        door.settle();
        match door.seen().view().phase {
            DuelPhase::Main1 => drop(door.ops(&["bp"])),
            DuelPhase::Battle if door.ops(&["a m3 direct"]).1 => drop(door.ops(&["end"])),
            DuelPhase::Battle => drop(door.settle()),
            _ => drop(door.ops(&["end"])),
        }
    }
}

/// A game the players and the referee played as they did before is kept, and never counted with one played since.
#[test]
fn the_ladder_counts_no_game_of_before_the_mends() {
    let roster = LadderRoster::built_in();
    let owed = ladder::owed(&LadderBook::default(), &roster, "b");
    let played = |pairing| LadderGame {
        seed: owed[0].seed.n,
        players: owed[0].players.clone(),
        winner: Some(0),
        how: "lp".to_string(),
        turns: 3,
        bench: "b".to_string(),
        at: 0,
        pairing,
    };
    let book = LadderBook::default().with(played(2));
    assert_eq!((book.on("b").len(), ladder::owed(&book, &roster, "b").len()), (0, owed.len()));
    let book = book.with(played(ladder::PAIRING));
    assert_eq!((book.games.len(), book.on("b").len()), (2, 1));
    assert_eq!(ladder::owed(&book, &roster, "b").len(), owed.len() - 1);
}

/// A seat's typed lines in one cue, and whether the last was refused.
fn typed(t: &mut MatchTable, seat: i32, kind: CueKind, ops: &[&str]) -> bool {
    t.begin_cue(seat, Some(kind));
    ops.iter().map(|op| MatchDoor::new(t, seat, kind, bench::kit()).ops(&[op]).1).last().unwrap_or_default()
}

/// Two of equal ATK, one attacks the other, and the other seat answers with a card that touches neither.
fn answered() -> (MatchTable, i32, i32) {
    let mut sat = Sat::with([[KNIGHT_2100, FLASH, COLOSSUS, COLOSSUS, COLOSSUS], [KNIGHT_2100; 5]]);
    let target = sat.monster(0, KNIGHT_2100, 1, CardPosition::FaceUpAtk);
    let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
    sat.battle();
    let mut t = sat.table(CueKind::Play);
    assert!(!typed(&mut t, 1, CueKind::Play, &["a m3 om2"]));
    let s = t.state();
    let at = s.seats[0].hand.iter().position(|u| s.card(*u).is_some_and(|c| c.code == FLASH)).expect("in the hand") + 1;
    assert!(!typed(&mut t, 0, CueKind::Respond, &[&format!("a h{at}")]));
    typed(&mut t, 1, CueKind::Chain, &["pass"]);
    assert!(!typed(&mut t, 0, CueKind::Resolve, &["resolve"]));
    assert!(t.state().chain.is_empty() && !in_gy(&t, attacker) && !in_gy(&t, target));
    (t, attacker, target)
}

/// An attack that was answered is still fought once the chain is done.
#[test]
fn an_answered_attack_is_still_fought() {
    let (mut t, attacker, target) = answered();
    t.begin_cue(1, Some(CueKind::Play));
    assert!(MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).settle(), "the battle is still owed");
    assert!(in_gy(&t, attacker) && in_gy(&t, target));
}

/// B1069 after an answer: typed with its own monster first, the other half is refused as before.
#[test]
fn two_of_equal_atk_both_leave_after_an_answer_too() {
    let (mut t, attacker, target) = answered();
    typed(&mut t, 1, CueKind::Play, &["g m3", "g om2"]);
    assert!(in_gy(&t, attacker) && in_gy(&t, target));
}

/// The attacker lost: battle sends nothing of the other player's away.
#[test]
fn a_monster_that_won_its_battle_is_not_sent_away_by_it() {
    let mut sat = Sat::with([[KNIGHT_2100; 5], [PAWN_1500; 5]]);
    let target = sat.monster(0, KNIGHT_2100, 1, CardPosition::FaceUpAtk);
    sat.monster(1, PAWN_1500, 2, CardPosition::FaceUpAtk);
    sat.battle();
    let mut t = sat.table(CueKind::Play);
    let last = typed(&mut t, 1, CueKind::Play, &["a m3 om2", "g m3", "lp -600", "g om2"]);
    assert!(last && !in_gy(&t, target));
}

/// A typed attack on a Set monster turns it up, as the app's own players' does: neither seat can fight by a card it cannot see.
#[test]
fn a_typed_attack_turns_a_set_monster_up_too() {
    let mut sat = Sat::with([[KNIGHT_2100; 5], [PAWN_1500; 5]]);
    let target = sat.monster(0, KNIGHT_2100, 1, CardPosition::FaceDownDef);
    sat.monster(1, PAWN_1500, 2, CardPosition::FaceUpAtk);
    sat.battle();
    let mut t = sat.table(CueKind::Play);
    typed(&mut t, 1, CueKind::Play, &["a m3 om2"]);
    assert!(t.state().card(target).is_some_and(|c| c.face_up()));
}

/// A version that won its place by games of before the mends keeps it until its deals are played anew, and says so.
#[test]
fn a_verdict_of_earlier_rules_stands_and_is_asked_again() {
    let verdict = GateRecord {
        wins: 9,
        losses: 1,
        ties: 14,
        p: 0.01,
        bar: 0.05,
        pass: true,
        bench: "b".to_string(),
        at: 0,
        pairing: 2,
    };
    let version =
        SearchVersion { verdict: Some(verdict), ..search_version::apply(&search_version::v0(), "hold up", 2, 0) };
    let versions = search_version::all(&[version]);
    let roster = LadderRoster::new(versions.clone());
    let said = |book: &LadderBook, roster: &LadderRoster| {
        ladder_words::of(&ladder_ratings::reading(book, roster, "b"), roster, None, 0)
    };
    let game = |m: LadderMatch, winner: Option<i32>| LadderGame {
        seed: m.seed.n,
        players: m.players,
        winner,
        how: "lp".to_string(),
        turns: 3,
        bench: "b".to_string(),
        at: 0,
        pairing: ladder::PAIRING,
    };
    let first = ladder::owed(&LadderBook::default(), &roster, "b");
    let begun = LadderBook { games: vec![game(first[0].clone(), None)], ..LadderBook::default() };
    assert_eq!(roster.in_use_version().n, 2);
    assert!(ladder_words::judge(&begun, &versions, "b", 5).is_empty());
    assert!(said(&begun, &roster).contains("It won under earlier rules"), "{}", said(&begun, &roster));
    // Every deal played anew, and level.
    let book = LadderBook { games: first.into_iter().map(|m| game(m, None)).collect(), ..LadderBook::default() };
    let judged = ladder_words::judge(&book, &versions, "b", 5);
    let now = judged[0].verdict.clone().expect("judged");
    assert!(!now.pass && now.current());
    let roster = LadderRoster::new(search_version::all(&judged));
    assert_eq!(roster.in_use_version().n, 0);
    assert!(!said(&book, &roster).contains("earlier rules"));
    // An older build's record says nothing of how it was played.
    let text = search_version::encode(&judged[0]).expect("it writes");
    assert!(text.contains("\"pairing\""));
}

/// B1192: another Field Spell is Set, activated or placed over one's own, which goes to the GY; the other seat's stays.
#[test]
fn a_field_spell_takes_the_place_of_ones_own() {
    const GROUNDS: i32 = 900_000_051;
    for op in ["e h1", "a h1", "e h1 fz", "a h1 fz", "place h1 fz", "place h1"] {
        let mut sat = Sat::with([[GROUNDS; 5], [GROUNDS; 5]]);
        let put = |sat: &mut Sat, seat: i32| {
            let uid = sat.of(seat, GROUNDS, PileKind::Hand);
            let to = Place::Zone(action::Zone { seat, kind: ZoneKind::Field, index: 0 });
            sat.moved(uid, to, Some(CardPosition::FaceUpAtk));
            uid
        };
        let (theirs, own) = (put(&mut sat, 0), put(&mut sat, 1));
        let new = sat.game.state.seats[1].hand[0];
        let mut t = sat.table(CueKind::Play);
        assert!(!typed(&mut t, 1, CueKind::Play, &[op]), "{op}");
        assert!(in_gy(&t, own), "{op}");
        assert_eq!((t.state().seats[0].field, t.state().seats[1].field), (Some(theirs), Some(new)), "{op}");
    }
}

/// A Ritual Summon is not lost by materials that do not make it: the table takes some that do, and says so.
#[test]
fn a_summon_is_made_with_other_materials_where_those_chosen_do_not() {
    const ORACLE: i32 = 900_000_023;
    const RITE: i32 = 900_000_031;
    /// One of two Level 4s, which alone is too little for a Level 6.
    struct Pawn;
    impl Choose for Pawn {
        fn choose(&mut self, d: &Decision, cards: &[Option<i32>]) -> Vec<i32> {
            let at = cards.iter().position(|c| *c == Some(PAWN_1500));
            at.map_or_else(|| deciders::first(d), |i| vec![i32::try_from(i).expect("a hand")])
        }
    }
    let mut t = Sat::with([[COLOSSUS; 5], [RITE, ORACLE, PAWN_1500, PAWN_1500, KNIGHT_2100]]).table(CueKind::Play);
    activated(&mut t, RITE, CueKind::Play);
    t.begin_cue(1, Some(CueKind::Resolve));
    let why = MatchDoor::new(&mut t, 1, CueKind::Resolve, bench::kit()).engine(&FxMove::Pass, &mut Pawn);
    assert_eq!(why, None);
    let s = t.state();
    let stands = |u: &i32| s.card(*u).is_some_and(|c| c.code == ORACLE);
    assert!(s.chain.is_empty() && s.seats[1].monsters.iter().flatten().any(stands));
    let said = |e: &DuelEntry| matches!(&e.action, DuelAction::Note(n) if n.text.contains("the table chose others"));
    assert!(t.game.played().iter().any(said));
}

/// A direct attack is fought past the monsters it was declared past, and not past one that has come since.
#[test]
fn a_direct_attack_is_fought_unless_a_monster_has_come() {
    for came in [false, true] {
        let mut sat = Sat::with([[PAWN_1500; 5], [KNIGHT_2100; 5]]);
        sat.monster(0, PAWN_1500, 1, CardPosition::FaceUpAtk);
        let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
        sat.battle();
        sat.by(Some(1), &[DuelAction::Attack(action::Attack { seat: 1, attacker, target: None })]);
        if came {
            sat.monster(0, PAWN_1500, 3, CardPosition::FaceUpAtk);
        }
        let mut t = sat.table(CueKind::Play);
        assert_eq!(MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).settle(), !came);
        assert_eq!(t.state().seats[0].lp, if came { 8000 } else { 5900 });
    }
}

/// Damage its player has dealt by hand settles a battle, whatever the number: a card may have changed it.
#[test]
fn a_battle_settled_by_hand_is_not_fought_again() {
    for (by, dealt, owed) in [(1, -900, false), (0, -2100, false), (0, -1000, true)] {
        let mut sat = Sat::with([[PAWN_1500; 5], [KNIGHT_2100; 5]]);
        let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
        sat.battle();
        sat.by(Some(1), &[DuelAction::Attack(action::Attack { seat: 1, attacker, target: None })]);
        sat.by(Some(by), &[DuelAction::Lp(action::Lp { seat: 0, delta: dealt, set: None })]);
        let mut t = sat.table(CueKind::Play);
        assert_eq!(MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).settle(), owed, "{by} {dealt}");
    }
}

/// "I respond" holds a battle back until something is done.
#[test]
fn a_battle_waits_for_a_player_who_said_they_respond() {
    let mut sat = Sat::with([[PAWN_1500; 5], [KNIGHT_2100; 5]]);
    let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
    sat.battle();
    sat.by(Some(1), &[DuelAction::Attack(action::Attack { seat: 1, attacker, target: None })]);
    sat.by(Some(0), &[DuelAction::Answer(action::Answer { seat: 0, respond: true })]);
    let mut t = sat.table(CueKind::Play);
    assert!(!MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).settle());
}

/// B1035: the other seat says nothing in its cue, and the referee passes for it: the attacked monster is turned up all the same.
#[test]
fn a_set_monster_is_turned_up_where_the_referee_passes_for_its_player() {
    let mut sat = Sat::with([[KNIGHT_2100; 5], [PAWN_1500; 5]]);
    let target = sat.monster(0, KNIGHT_2100, 1, CardPosition::FaceDownDef);
    sat.monster(1, PAWN_1500, 2, CardPosition::FaceUpAtk);
    sat.battle();
    let rules = MatchRules { pace_ms: 0, windows: "full".to_string(), ..MatchRules::default() };
    let mut t = MatchTable::new(sat.game, Rc::new(bench::kit().catalog), rules, Reaches::default());
    typed(&mut t, 1, CueKind::Play, &["a m3 om2"]);
    assert!(t.state().window.is_some());
    let pass = DuelAction::Answer(action::Answer { seat: 0, respond: false });
    // As `AiMatch` makes what `match_referee::after` says.
    assert!(t.table(Some(0), &[pass], Some("Seat 1 passed.")).expect("a table that holds"));
    assert!(t.state().card(target).is_some_and(|c| c.face_up()));
}

/// Damage taken as life points set outright ("lp 5900") settles the battle as "lp -2100" does.
#[test]
fn a_battle_settled_by_life_points_set_is_not_fought_again() {
    let mut sat = Sat::with([[PAWN_1500; 5], [KNIGHT_2100; 5]]);
    let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
    sat.battle();
    sat.by(Some(1), &[DuelAction::Attack(action::Attack { seat: 1, attacker, target: None })]);
    sat.by(Some(0), &[DuelAction::Lp(action::Lp { seat: 0, delta: 0, set: Some(5900) })]);
    let mut t = sat.table(CueKind::Play);
    assert!(!MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).settle());
    assert_eq!(t.state().seats[0].lp, 5900);
}

/// An attack answered by a card that has no written effect is left to whoever knows what it did, and that is said once; one
/// answered by a card that has is fought.
#[test]
fn a_battle_answered_by_an_unwritten_card_is_left_to_the_players() {
    for (answer, fought) in [(PAWN_1500, false), (FLASH, true)] {
        let mut sat = Sat::with([[KNIGHT_2100, PAWN_1500, FLASH, COLOSSUS, COLOSSUS], [KNIGHT_2100; 5]]);
        assert_eq!(bench::kit().book.has(answer), fought);
        let target = sat.monster(0, KNIGHT_2100, 1, CardPosition::FaceUpAtk);
        let attacker = sat.monster(1, KNIGHT_2100, 2, CardPosition::FaceUpAtk);
        sat.battle();
        sat.by(Some(1), &[DuelAction::Attack(action::Attack { seat: 1, attacker, target: Some(target) })]);
        let uid = sat.of(0, answer, PileKind::Hand);
        let link = action::ChainAdd { seat: 0, uid: Some(uid), note: "".into(), targets: Vec::new() };
        sat.by(Some(0), &[DuelAction::ChainAdd(link)]);
        sat.by(Some(0), &[DuelAction::ChainResolve]);
        let mut t = sat.table(CueKind::Play);
        for _ in 0..2 {
            assert_eq!(MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).settle(), fought);
            if fought {
                break;
            }
        }
        assert_eq!(in_gy(&t, target) && in_gy(&t, attacker), fought);
        let said = |e: &&DuelEntry| matches!(&e.action, DuelAction::Note(n) if n.text.contains("is not written here"));
        assert_eq!(t.game.played().iter().filter(said).count(), usize::from(!fought));
        // The players' own hand is not held back.
        if !fought {
            let (words, refused) = MatchDoor::new(&mut t, 1, CueKind::Play, bench::kit()).ops(&["g m3; g om2"]);
            assert!(!refused, "{words}");
        }
    }
}

/// B1817: a player of the app's ended its turn with seven cards and more in its hand, and kept them all.
#[test]
fn a_player_of_the_apps_ends_its_turn_with_six_cards_in_hand() {
    for windows in [duel_wire::OFF, duel_wire::FULL] {
        let players: [&mut dyn DoorPlayer; 3] = [&mut GreedyPlayer, &mut search(false), &mut search(true)];
        for player in players {
            let mut sat = Sat::with([[COLOSSUS; 5], [COLOSSUS, COLOSSUS, COLOSSUS, KNIGHT_2100, DENIAL]]);
            sat.does(&[DuelAction::Draw(action::Draw { seat: 1, n: 5 })]);
            let rules = MatchRules { windows: windows.into(), ..MatchRules::default() };
            let mut t = sat.ruled(CueKind::Play, rules);
            for _ in 0..30 {
                if t.state().active != 1 {
                    break;
                }
                let asked = t.state().window.is_some();
                let (who, kind) = if asked { (0, CueKind::Respond) } else { (1, CueKind::Play) };
                t.begin_cue(who, Some(kind));
                let mut door = MatchDoor::new(&mut t, who, kind, bench::kit());
                if asked {
                    door.ops(&["pass"]);
                } else {
                    player.cue(&mut door);
                }
            }
            let s = t.state();
            assert_eq!((s.active, s.seats[1].hand.len()), (0, 6), "{} {windows}", player.engine());
            assert!(!s.seats[1].gy.is_empty());
            // The search keeps its one Counter Trap, Set or held; the other, which plays none, its strongest monsters.
            assert!(
                player.engine() == "greedy"
                    || !s.seats[1].gy.iter().any(|u| s.card(*u).is_some_and(|c| c.code == DENIAL)),
                "{}",
                player.engine()
            );
        }
    }
}
