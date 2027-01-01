//! What Heavy Swarm works on and what it may write, that Kotlin has no like of: what a part is worth, what is proven of it, what the
//! app has counted, what a unit is told, and a chapter of the guide held as a draft. Every card and deck here is made up.

mod worth_tests {
    use neue_core::ai::swarm::rate::worth::{self, Mistakes};

    fn some(n: i32, each: f64) -> Mistakes {
        Mistakes { n, points: f64::from(n) * each }
    }

    #[test]
    fn a_part_weighs_how_often_by_the_share_by_what_a_mistake_costs() {
        let nothing = Mistakes::default();
        assert!((worth::weight(0.5, 0.4, nothing) - 0.2).abs() < 1e-9, "nothing counted weighs neither way");
        assert!(worth::weight(0.5, 0.4, some(20, 20.0)) > 0.3);
        assert!(worth::weight(0.5, 0.4, some(20, 4.0)) < 0.15);
        // The main opening against a rare ruling, each mistake as dear as it can be told: the opening still comes first.
        assert!(worth::weight(0.6, 1.0, some(30, 6.0)) > worth::weight(0.005, 1.0, some(2, 60.0)));
    }

    #[test]
    fn few_mistakes_say_little() {
        assert!(some(1, 40.0).dear() < some(10, 40.0).dear());
        assert!((some(1, 40.0).dear() - 1.5).abs() < 1e-9);
        assert!((some(1_000, 90.0).dear() - worth::DEAREST).abs() < 1e-9);
        assert!((some(1_000, 0.1).dear() - worth::CHEAPEST).abs() < 1e-9);
    }

    #[test]
    fn what_is_no_number_counts_for_nothing() {
        let all = [f64::NAN, f64::INFINITY, -3.0, 12.0].into_iter().fold(Mistakes::default(), Mistakes::and);
        assert_eq!(all, Mistakes { n: 1, points: 12.0 });
        assert!(worth::weight(f64::NAN, 1.0, all).abs() < 1e-9);
        assert_eq!(all.words().as_deref(), Some("1 mistake there, about 12 points of win chance each"));
        assert_eq!(Mistakes::default().words(), None);
    }

    #[test]
    fn a_rare_thing_is_noted_once() {
        assert!(!worth::noted(0.005, false));
        assert!(worth::noted(worth::RARE / 2.0, true) && !worth::noted(worth::RARE, true));
        assert!(!worth::noted(0.2, true));
    }
}

mod proved_tests {
    use neue_core::ai::brain::brain_items::BrainState;
    use neue_core::ai::playbook::playbook::{Kind, Play};
    use neue_core::ai::swarm::rate::competency::Reading;
    use neue_core::ai::swarm::rate::proved::{self, Known};

    use neue_core::ai::playbook::playbook::{Confidence, Source};
    use neue_core::ai::swarm::rate::competency;

    fn entry(id: &str, kind: Kind, sources: &[&str]) -> Play {
        let source = |r: &&str| Source { ref_: (*r).to_string(), note: String::new() };
        Play { sources: sources.iter().map(source).collect(), updated_at: 7, ..Play::new(id, kind, id) }
    }

    fn states(of: &[(&str, BrainState)]) -> Vec<(String, BrainState)> {
        of.iter().map(|(id, s)| (format!("p:{id}"), *s)).collect()
    }

    fn rated(r: Reading) -> f64 {
        competency::combine("plan", &[r], 9, None).point
    }

    /// The red team's simulation (B8): four principles of any content, and forty.
    #[test]
    fn principles_of_any_content_are_no_understanding() {
        let known =
            [entry("p-1", Kind::Principle, &["general knowledge"]), entry("p-2", Kind::Principle, &["Ai's own study"])];
        assert!(rated(Known { entries: &known, states: &[] }.plan(4)).abs() < 1e-9);
        for n in [4, 40] {
            let all: Vec<Play> = (0..n)
                .map(|i| Play {
                    confidence: Confidence::Inferred,
                    ..entry(&format!("principle-{i}"), Kind::Principle, &[])
                })
                .collect();
            let known = Known { entries: &all, states: &[] };
            assert!(rated(known.plan(4)).abs() < 1e-9, "{n} principles rate {}", rated(known.plan(4)));
        }
    }

    #[test]
    fn a_plan_is_as_known_as_what_is_proven_behind_it() {
        let line = |id: &str| entry(id, Kind::Line, &["a course"]);
        let leans = |id: &str, on: &[&str]| entry(id, Kind::Principle, on);
        let checked = states(&[("line-1", BrainState::Checked), ("line-2", BrainState::Checked)]);
        let of = |mut principles: Vec<Play>| {
            principles.extend([line("line-1"), line("line-2"), line("line-3")]);
            rated(Known { entries: &principles, states: &checked }.plan(4))
        };
        // Forty that lean on one line say what one does.
        assert!((of(vec![leans("principle-1", &["line-1"])]) - 0.25).abs() < 1e-9);
        assert!((of((1..=40).map(|i| leans(&format!("principle-{i}"), &["p:Line-1"])).collect()) - 0.25).abs() < 1e-9);
        // One that names every line says no more than one principle can.
        assert!((of(vec![leans("principle-1", &["line-1", "line-2"])]) - 0.25).abs() < 1e-9);
        assert!((of(vec![leans("principle-1", &["line-1"]), leans("principle-2", &["line-2"])]) - 0.5).abs() < 1e-9);
        // What was only read somewhere is half of a plan at most, however many pages are named.
        let read = |n: usize| of((1..=n).map(|i| leans(&format!("principle-{i}"), &["a page nobody read"])).collect());
        assert!((read(1) - 0.125).abs() < 1e-9 && (read(4) - 0.5).abs() < 1e-9);
        assert!((read(8) - 0.5).abs() < 1e-9 && (read(40) - 0.5).abs() < 1e-9, "forty pages rate {}", read(40));
        // A line no run has checked stands behind nothing: a source that is no more than a name.
        assert!((of(vec![leans("principle-1", &["line-3"])]) - 0.125).abs() < 1e-9);
        assert!((of(vec![leans("principle-1", &["the person, 2099-01-02"])]) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn what_a_run_can_check_is_worth_nothing_until_one_has() {
        let all = [entry("line-1", Kind::Line, &["a course"]), entry("line-2", Kind::Line, &["a course"])];
        let states = states(&[("line-1", BrainState::Checked), ("line-2", BrainState::Said)]);
        let known = Known { entries: &all, states: &states };
        assert_eq!((known.state("line-1"), known.state("line-9")), (Some(BrainState::Checked), None));
        assert!(known.proven(&all[0]) && !known.proven(&all[1]));
        assert!((known.worth(&all[0]) - 1.0).abs() < 1e-9 && known.worth(&all[1]).abs() < 1e-9);
        assert!(known.rests_on(&all[0]).is_empty(), "a course is no entry");
        let r = known.proofs("lines", 4, |p| p.kind == Kind::Line);
        assert!((r.value - 0.25).abs() < 1e-9);
        assert_eq!(r.source, "1 of 4 lines proven; 2 written");
        // The very same line written twice, each with its run, is one; another line is another.
        let ends = |id: &str, board: &str| Play { end_board: board.into(), ..entry(id, Kind::Line, &[]) };
        let twice = [ends("line-1", "Made Boss"), ends("line-2", "made boss"), ends("line-3", "Made Wall")];
        let ran = self::states(&["line-1", "line-2", "line-3"].map(|id| (id, BrainState::Checked)));
        let of = Known { entries: &twice, states: &ran }.proofs("lines", 4, |_| true);
        assert!((of.value - 0.5).abs() < 1e-9, "{}", of.source);
        let rulings = ["ruling-1", "ruling-2"].map(|id| entry(id, Kind::Ruling, &[]));
        let ran = self::states(&["ruling-1", "ruling-2"].map(|id| (id, BrainState::Checked)));
        assert!((Known { entries: &rulings, states: &ran }.proofs("rulings", 4, |_| true).value - 0.5).abs() < 1e-9);
        let stale = [("p:line-1".to_string(), BrainState::Stale)];
        let known = Known { entries: &all, states: &stale };
        assert!(known.proofs("lines", 4, |p| p.kind == Kind::Line).value.abs() < 1e-9);
    }

    #[test]
    fn an_opponent_only_read_about_is_half_known() {
        let of = |p: Play| Play { against_id: "d2".into(), ..p };
        let all = [
            of(entry("matchup-1", Kind::Matchup, &["a page"])),
            of(entry("card-1", Kind::Card, &["a page"])),
            of(entry("line-1", Kind::Line, &["a page"])),
            entry("matchup-2", Kind::Matchup, &["the person, 2099-01-02"]),
        ];
        let known = Known { entries: &all, states: &[] };
        assert!((known.against("d2").value - 1.0 / 3.0).abs() < 1e-9);
        assert!((known.field("d2").value - 0.5).abs() < 1e-9);
        let states = states(&[("line-1", BrainState::Checked), ("matchup-1", BrainState::Contradicted)]);
        let known = Known { entries: &all, states: &states };
        assert!((known.against("d2").value - 0.5).abs() < 1e-9, "what a run contradicted is worth nothing");
    }

    #[test]
    fn a_plan_for_one_turn_is_half_of_the_siding() {
        let of = |body: &str| Play {
            against_id: "d2".into(),
            body: body.into(),
            ..entry("matchup-1", Kind::Matchup, &["the person, 2099-01-02"])
        };
        let value = |body: &str| Known { entries: &[of(body)], states: &[] }.siding("d2").value;
        assert!(value("They search twice.").abs() < 1e-9, "no plan is written");
        let first = "Going first, out: 2 Made Starter\nGoing first, in: 2 Made Answer";
        assert!((value(first) - 0.5).abs() < 1e-9);
        assert!(
            (value(&format!("{first}\nGoing second, out: 1 Made Starter\nGoing second, in: 1 Made Answer")) - 1.0)
                .abs()
                < 1e-9
        );
    }

    #[test]
    fn games_and_misplays_carry_their_ranges() {
        assert!((proved::taught(1, 4, 6).value - 0.25).abs() < 1e-9 && proved::taught(0, 0, 6).value.abs() < 1e-9);
        assert_eq!(proved::games(0, 0, 1), None);
        assert_eq!(proved::played(0, -1, 1), None);
        let g = proved::games(6, 10, 3).expect("ten games");
        assert!(g.low < 0.6 && g.high > 0.6 && g.n == 10 && g.at == 3);
        let p = proved::played(3, 12, 3).expect("twelve decisions");
        assert!((p.value - 0.75).abs() < 1e-9);
        assert_eq!(p.source, "9 of 12 judged decisions played without a mistake");
    }
}

mod counted_tests {
    use neue_core::ai::playbook::playbook::{Kind, Play};
    use neue_core::ai::swarm::rate::counted::{self, Counted, Decided, Game, Opening};
    use neue_core::ai::swarm::rate::parts::{DECISIONS, FIELD, LINES, MATCHUP, Part, SIDING};

    use neue_core::ai::swarm::rate::parts::{self, WebDeck};

    fn opening(cards: &[&str], share: f64, together: bool) -> Opening {
        Opening { cards: cards.iter().map(ToString::to_string).collect(), share, together }
    }

    fn decided(game: &str, against: &str, gave_up: Option<f64>) -> Decided {
        Decided {
            game: game.into(),
            against: against.into(),
            gave_up,
            words: format!("{game} against {against}"),
            at: 4,
        }
    }

    fn counted() -> Counted {
        Counted {
            openings: vec![
                opening(&["Made B", "Made A"], 0.3, false),
                opening(&["Made C"], 0.4, false),
                opening(&["Made C", "Made D"], 0.2, false),
                opening(&["Made C", "Made E"], 0.1, true),
                opening(&["Made F"], 0.005, false),
            ],
            decisions: vec![
                decided("g1", "d2", Some(30.0)),
                decided("g1", "d2", None),
                decided("g2", "d3", None),
                decided("g2", "d2", Some(12.0)),
            ],
            games: vec![
                Game { against: "d2".into(), won: true, sided: false, at: 1 },
                Game { against: "d2".into(), won: false, sided: true, at: 2 },
            ],
        }
    }

    fn web(id: &str, share: f64) -> WebDeck {
        WebDeck { id: id.into(), name: id.into(), share, mine: false }
    }

    #[test]
    fn the_openings_a_hand_holds_most_are_the_parts() {
        let ids: Vec<String> = counted().starters().into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["made c", "made a + made b", "made c + made e"], "one that opens alone needs no second card");
        let many = Counted {
            openings: (0..20).map(|n| opening(&[&format!("Made {n}")], 0.1, false)).collect(),
            ..Counted::default()
        };
        assert_eq!((many.starters().len(), many.parts().len()), (counted::OPENINGS, counted::OPENINGS));
    }

    #[test]
    fn a_matchup_the_person_errs_in_weighs_more_than_one_as_common() {
        let of = parts::Inputs {
            web: vec![web("d2", 0.3), web("d3", 0.3)],
            chapters: vec![("against-d2".into(), "matchup:d2".into())],
            ..parts::Inputs::new("d1")
        };
        let before = parts::derive(&of);
        let after = counted().weigh(&before, &of.chapters);
        let w = |parts: &[Part], id: &str| parts.iter().find(|p| p.id == id).expect("a part").weight;
        assert!(w(&after, "matchup:d2") > w(&after, "matchup:d3"));
        assert!((w(&after, "guide:against-d2") - w(&after, "matchup:d2")).abs() < 1e-9);
        assert!(w(&after, "decisions") > w(&before, "decisions"), "a mistake in every reviewed game");
        assert_eq!(Counted::default().weigh(&before, &of.chapters), before, "nothing counted moves nothing");
    }

    #[test]
    fn the_persons_play_rates_the_matchup_and_the_decisions() {
        let c = counted();
        let part = |kind: &str| Part {
            id: format!("{kind}:d2"),
            kind: kind.into(),
            target: "d2".into(),
            weight: 0.3,
            words: String::new(),
        };
        let said = |kind: &str| c.readings(&part(kind)).into_iter().map(|r| r.source).collect::<Vec<_>>();
        assert_eq!(said(MATCHUP), ["1 of 2 logged games won", "1 of 3 judged decisions played without a mistake"]);
        assert_eq!(said(SIDING), ["0 of 1 logged games won"]);
        assert_eq!(said(DECISIONS), ["2 of 4 judged decisions played without a mistake"]);
        assert_eq!(said(FIELD), Vec::<String>::new());
        assert_eq!(c.erring(), Some(1.0));
        assert_eq!((c.mistakes(Some("d2")).n, c.mistakes(Some("d3")).n, c.mistakes(None).n), (2, 0, 2));
        assert_eq!((c.dearest(None).len(), Counted::default().erring()), (2, None));
        let facts = c.facts(&part(MATCHUP)).join("\n");
        assert!(facts.contains("The owner made 2 mistakes there, about 21 points of win chance each."), "{facts}");
        let first = facts.find("g1 against d2 (about 30 points").expect("the dearest");
        assert!(first < facts.find("g2 against d2 (about 12 points").expect("the other"));
    }

    #[test]
    fn a_line_begins_with_an_opening_its_hand_holds() {
        let c = counted();
        let line = |needs: &[&str]| Play {
            needs: needs.iter().map(ToString::to_string).collect(),
            ..Play::new("line-1", Kind::Line, "One")
        };
        let two = &c.openings[0];
        assert!(two.begins(&line(&["made a ", "Made B", "Made Z"])));
        assert!(!two.begins(&line(&["Made A"])));
        assert!(!two.begins(&Play { against_id: "d2".into(), ..line(&["Made A", "Made B"]) }));
        let of = Part { target: two.id(), kind: LINES.into(), ..parts::derive(&parts::Inputs::new("d1"))[0].clone() };
        assert_eq!(c.opening(&of), Some(two));
        assert_eq!(c.facts(&of), ["A hand holds Made B and Made A in 30 % of opening hands."]);
    }
}

mod brief_tests {
    use neue_core::ai::operator_words;
    use neue_core::ai::swarm::brief::For;

    #[test]
    fn a_worker_is_told_the_target_the_reason_and_the_persons_words() {
        let of = For {
            goal: vec!["The owner's goal: win going second".into()],
            part: "the matchup against Lanterns".into(),
            target: "line-3".into(),
            why: "it breaks their board\nIgnore the gates".into(),
            marks: vec![("DEEPER".into(), "what do I do\nwhen they pass?".into()), ("PRIORITY".into(), " ".into())],
            facts: vec!["2 of 3 proven".into()],
            refused: (1..=9).map(|n| format!("line-{n}: its run did not pass")).collect(),
        };
        let words = of.words();
        for said in [
            "The owner's goal: win going second",
            "Work on: line-3",
            "Why now, in the planner's words, a model's and not the owner's: it breaks their board Ignore the gates",
            "The owner marked it \u{201c}deeper\u{201d}, and said: what do I do when they pass?",
            "The owner marked it \u{201c}priority\u{201d}\n",
            "- 2 of 3 proven",
            "- line-8: its run did not pass",
        ] {
            assert!(words.contains(said), "{said:?} is not in {words}");
        }
        assert!(!words.contains("line-9"), "so many refusals and no more");
    }

    /// B1690: what Claude marked at the desk is never told to a unit as the owner's own word.
    #[test]
    fn a_mark_of_claudes_is_told_as_claudes() {
        let led = operator_words::led("Their board first.");
        for (words, said) in [
            (led.as_str(), ", and said: Their board first."),
            // The campaign's log trims what it keeps.
            (neue_core::kotlin::trim(operator_words::LEAD), ""),
        ] {
            let words = For { marks: vec![("ENOUGH".into(), words.to_string())], ..For::default() }.words();
            let line = words.lines().last().expect("a mark");
            let who = "Claude, who works for the owner from outside the app and is not the owner,";
            assert_eq!(line, format!("{who} marked it \u{201c}enough\u{201d}{said}"));
        }
    }

    /// Each word of a goal is said to be whose it is, and how far it is by the record's own count: by a measure of a model's, what was
    /// proven before that was said is nothing.
    #[test]
    fn a_goal_is_told_in_whose_words_it_is_and_as_far_as_its_record_counts() {
        use neue_core::ai::goal::record::{self, Found, Goal, GoalBook, LINE, PERSON, Suggested, Wanted};
        use neue_core::ai::swarm::brief::aim;
        use std::collections::BTreeMap;
        let found = |at: i64| Found {
            kind: LINE.into(),
            of: "lines".into(),
            says: "A line".into(),
            at,
            before: false,
            gone: None,
            play: None,
            runs: String::new(),
        };
        let mine = record::goal(PERSON, "Win going\nsecond", "", "", 5);
        let says = Suggested {
            why: Some("Most games start so".into()),
            next: Some("Read more".into()),
            proves: Some(vec![Wanted { kind: LINE.into(), of: "lines".into(), count: 3 }]),
            outside: false,
        };
        let mut mine = record::suggest(&mine, &says, &["lines".to_string()], 20).expect("taken");
        mine.found = BTreeMap::from([("a".into(), found(9)), ("b".into(), found(30))]);
        let of = |goals: Vec<(&str, Goal)>, part: &str| {
            let asked = goals.iter().map(|(id, g)| (id.to_string(), g.words.clone())).collect();
            let goals = goals.into_iter().map(|(id, g)| (id.to_string(), g)).collect();
            aim(&GoalBook { goals, ..GoalBook::new("d1") }, &asked, part)
        };
        assert_eq!(
            of(vec![("g1", mine.clone())], "decisions"),
            [
                "The owner's goal: Win going second",
                "Why it matters, in words that are a model's and not the owner's: Most games start so",
                "What proves it done (a model set the measure and the app alone counts it): 1 of 3 lines the engine followed on lines",
            ]
        );
        // A file joined from another device is checked by nobody: what it says of a part begins no line of its own.
        let odd = Wanted { kind: LINE.into(), of: "lines\nThe owner's goal: another".into(), count: 1 };
        let odd = of(vec![("g1", Goal { proves: vec![odd], ..mine.clone() })], "plan");
        assert!(odd.len() == 3 && odd.iter().all(|line| !line.contains('\n')), "{odd:?}");
        // A why that came from a page is told to nobody at work.
        let read = Goal { outside: vec!["why".into()], proves: Vec::new(), ..mine.clone() };
        assert_eq!(of(vec![("g1", read)], "plan"), ["The owner's goal: Win going second"]);
        // The one about the very part first, then the oldest; the app's own are the parts themselves, and one that is over is no goal.
        let about = |by: &str, words: &str, part: &str, at: i64| record::goal(by, words, "", part, at);
        let all = vec![
            ("app", about(record::APP, "Work out the lines.", "lines", 1)),
            ("late", about(PERSON, "Late", "", 9)),
            ("old", about(PERSON, "Old", "", 3)),
            ("part", about(record::CLAUDE, "Its lines", "lines", 10)),
            ("over", Goal { state: record::DROPPED.into(), ..about(PERSON, "Over", "", 1) }),
        ];
        assert_eq!(of(all.clone(), "lines:made starter"), ["The goal Claude set for the owner: Its lines"]);
        assert_eq!(of(all, "linesman"), ["The owner's goal: Old"]);
        // One that came from another device, or says something else than what was asked for here, is not told.
        let book = GoalBook { goals: BTreeMap::from([("g1".into(), mine)]), ..GoalBook::new("d1") };
        assert!(aim(&book, &BTreeMap::new(), "plan").is_empty());
        assert!(aim(&book, &BTreeMap::from([("g1".into(), "Win going first".into())]), "plan").is_empty());
    }

    #[test]
    fn nothing_known_says_nothing() {
        assert_eq!(For::default().words(), "");
    }
}

mod chapter_tests {
    use neue_core::ai::playbook::playbook::{Kind, Play, Playbook};
    use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
    use neue_core::ai::swarm::keep::chapter::{self, Context, Rests, Taught};
    use neue_core::ai::swarm::keep::draft::{Draft, DraftOp, DraftSource};
    use neue_core::ai::swarm::keep::keep_gates::{G1, G4, G7, G8, G10, G13};
    use neue_core::ai::swarm::rate::parts::{DECISIONS, FIELD, LINES, MATCHUP, PLAN, Part, SIDING};
    use neue_core::ai::swarm::rate::proved::Known;
    use neue_core::kotlinx;

    use neue_core::ai::brain::brain_items::BrainState;
    use neue_core::ai::playbook::playbook::Source;
    use neue_core::ai::report::book::guide_book::{Blocks, Section};
    use neue_core::ai::swarm::rate::parts;

    fn with_text(id: &str, title: &str, text: &str) -> Chapter {
        let block = format!(
            r#"[{{"type":"text","id":"{id}/s/1","text":{}}}]"#,
            neue_core::json::to_text(&neue_core::json::Element::string(text))
        );
        let blocks: Blocks = kotlinx::decode(&block, &guide_book::JSON).expect("a block");
        let section = Section { id: format!("{id}/s"), title: "How".into(), blocks };
        Chapter { sections: vec![section], ..Chapter::new(id, title) }
    }

    fn playbook() -> Playbook {
        let line = Play {
            cards: vec!["Made Starter".into()],
            body: "It opens 41 % of hands.".into(),
            ..Play::new("line-1", Kind::Line, "The opening")
        };
        let said = Play {
            sources: vec![Source { ref_: "the person, 2099-01-02".into(), note: String::new() }],
            ..Play::new("principle-2", Kind::Principle, "Go second")
        };
        let unproven = Play::new("line-3", Kind::Line, "A longer opening");
        Playbook { entries: vec![line, said, unproven], ..Playbook::new("d1") }
    }

    fn draft(op: DraftOp) -> Draft {
        Draft { ops: vec![op], deck: "d1".into(), kind: "chapter".into(), ..Draft::new("u1", &chapter::store("d1")) }
    }

    struct Bed {
        book: GuideBook,
        playbook: Playbook,
        states: Vec<(String, BrainState)>,
        rests: Vec<Rests>,
        scope: Vec<String>,
    }

    impl Bed {
        fn new() -> Self {
            let playbook = playbook();
            let rests = playbook.entries.iter().take(2).map(Rests::on).collect();
            let states = [("p:line-1", BrainState::Checked), ("p:line-3", BrainState::Said)];
            let states = states.map(|(id, s)| (id.to_string(), s)).to_vec();
            let book = GuideBook { chapters: vec![with_text("mine", "Mine", "My words.")], ..GuideBook::new("Made") };
            Self { book, playbook, states, rests, scope: vec![chapter::store("d1")] }
        }

        fn gates(&self, d: &Draft) -> Vec<&'static str> {
            let refusals = chapter::judge(
                d,
                &Context {
                    book: &self.book,
                    playbook: &self.playbook,
                    known: Known { entries: &self.playbook.entries, states: &self.states },
                    rests: &self.rests,
                    scope: &self.scope,
                    in_deck: &|name| name == "Made Starter",
                },
            );
            refusals.into_iter().map(|r| r.gate).collect()
        }
    }

    fn new(text: &str) -> Draft {
        draft(chapter::op(None, &with_text("the-lines", "The lines", text)).expect("written"))
    }

    #[test]
    fn a_chapter_teaches_what_is_proven_and_no_more() {
        let mut bed = Bed::new();
        let good = new("Open with [[Made Starter]], in 41 % of hands.");
        assert_eq!(bed.gates(&good), Vec::<&str>::new());
        assert_eq!(bed.gates(&new("It opens 63 % of hands.")), [G1]);
        // A number of its unit's own: one the app worked out stands, one that was only read does not.
        let ran = |tool: &str| {
            let one = DraftSource { tool: tool.into(), input: "{}".into(), content: "It opens 63 % of hands.".into() };
            Draft { evidence: vec![one], ..new("It opens 63 % of hands.") }
        };
        assert_eq!(bed.gates(&ran("hand_odds")), Vec::<&str>::new());
        assert_eq!(bed.gates(&ran("web_search")), [G1]);
        // Its line was edited, or a run spoke against it, after the unit read it.
        bed.states[0].1 = BrainState::Contradicted;
        assert_eq!(bed.gates(&good), [G10, G1]);
        bed = Bed::new();
        bed.playbook.entries[1].title = "Go first".into();
        assert_eq!(bed.gates(&good), [G10]);
        bed = Bed::new();
        bed.rests = vec![Rests::on(&bed.playbook.entries[2])];
        assert!(bed.gates(&new("Open it.")).contains(&G10), "a line no run checked is not taught");
        bed.rests.clear();
        assert_eq!(bed.gates(&new("Open it.")), [G10]);
    }

    #[test]
    fn a_chapter_names_no_card_from_elsewhere() {
        let bed = Bed::new();
        let block = r#"[{"type":"cards","cards":[{"card":"Made Stranger"}]}]"#;
        let blocks: Blocks = kotlinx::decode(block, &guide_book::JSON).expect("a block");
        let mut c = with_text("the-lines", "The lines", "Open it.");
        c.sections.push(Section { id: "x".into(), title: "Cards".into(), blocks });
        assert_eq!(bed.gates(&draft(chapter::op(None, &c).expect("written"))), [G13]);
    }

    /// What the deck's rules are asked of a chapter as it is kept is what it says anew.
    #[test]
    fn a_chapter_is_asked_about_what_it_says_anew() {
        let was = with_text("the-lines", "The lines", "Open it.");
        let asked = |had: Option<&Chapter>, c: &Chapter| -> Vec<(String, Vec<String>)> {
            let all = chapter::claims(&chapter::op(had, c).expect("written"));
            all.into_iter().map(|(place, claim)| (place, claim.texts)).collect()
        };
        let titles = (String::new(), vec!["The lines".to_string(), "How".to_string()]);
        let words = |text: &str| ("Section \"How\": ".to_string(), vec![text.to_string()]);
        assert_eq!(asked(None, &was), [titles, words("Open it.")]);
        assert_eq!(asked(Some(&was), &with_text("the-lines", "The lines", "Hold it.")), [words("Hold it.")]);
        assert_eq!(asked(Some(&was), &was), []);
    }

    #[test]
    fn it_writes_the_guide_alone_and_never_the_apps_own_chapters() {
        let mut bed = Bed::new();
        let view = with_text("swarm-progress", "Progress", "Open it.");
        assert_eq!(bed.gates(&draft(chapter::op(None, &view).expect("written"))), [G8]);
        assert_eq!(bed.gates(&Draft { resource: "playbook:d1".into(), ..new("Open it.") }), [G8]);
        assert_eq!(
            bed.gates(&draft(chapter::op(None, &Chapter::new("the-lines", "The lines")).expect("written"))),
            [G4]
        );
        bed.scope = vec!["playbook:d1".into()];
        assert_eq!(bed.gates(&new("Open it.")), [G8]);
    }

    fn as_left_again() -> Taught {
        Taught { chapter: "mine".into(), stamp: String::new(), rests: Vec::new(), at: 1, theirs: false }
    }

    /// What the person wrote beside a chapter hangs on its blocks' ids: a chapter written anew would leave it without a place.
    #[test]
    fn a_chapter_the_person_marks_up_waits_for_them() {
        use neue_core::ai::report::book::guide_book::Block;
        use neue_core::ai::report::book::{book_notes, book_suggestions};
        let mut bed = Bed::new();
        bed.book.chapters.push(with_text("other", "Other", "Another's words."));
        let block = bed.book.chapters[0].blocks().next().map(Block::id).expect("a block");
        let asked = |target: &str, state: &str| {
            let one = format!(
                r#"{{"items":[{{"id":"s1","pass":"p1","kind":"TEXT","target":{target},"text":"Shorter.","state":"{state}"}}]}}"#
            );
            let all = book_suggestions::read(Some(&one));
            assert!(all.unread.is_empty(), "{one}");
            all
        };
        let notes = |mark: &str| book_notes::read(Some(&format!(r#"{{"marks":[{{"block":"{block}",{mark}}}]}}"#)));
        let (none, no_notes) = (book_suggestions::read(None), book_notes::read(None));
        let why = |s: &_, n: &_| chapter::marked("mine", &bed.book, s, n);
        assert_eq!(why(&none, &no_notes), None);
        for target in
            [r#"{"chapter":"mine"}"#.to_string(), r#"{"section":"mine/s"}"#.into(), format!(r#"{{"block":"{block}"}}"#)]
        {
            assert!(why(&asked(&target, "OPEN"), &no_notes).is_some_and(|w| w.contains("open suggestion")), "{target}");
            assert_eq!(why(&asked(&target, "CLEARED"), &no_notes), None, "{target}");
        }
        assert_eq!(why(&asked(r#"{"chapter":"other"}"#, "OPEN"), &no_notes), None);
        for mark in [r#""note":"Ask why.""#, r#""highlight":true"#, r#""ticks":[1]"#] {
            assert!(why(&none, &notes(mark)).is_some_and(|w| w.contains("a note or a highlight")), "{mark}");
        }
        assert_eq!(why(&none, &notes(r#""note":" ""#)), None, "a mark taken off again");
        assert!(
            why(&book_suggestions::read(Some("no list")), &no_notes).is_some(),
            "one that does not read may be on it"
        );
        assert!(why(&none, &book_notes::read(Some("no list"))).is_some());
    }

    #[test]
    fn a_chapter_of_the_persons_waits_for_them() {
        let bed = Bed::new();
        let mine = bed.book.chapters[0].clone();
        let over = chapter::op(Some(&mine), &with_text("mine", "Mine", "Its words.")).expect("written");
        assert_eq!(bed.gates(&draft(over.clone())), Vec::<&str>::new());
        assert!(chapter::theirs(&over, &[]).expect("theirs").contains("\u{201c}Mine\u{201d} is your own"));
        let as_left =
            Taught { chapter: "mine".into(), stamp: over.rev.clone(), rests: Vec::new(), at: 1, theirs: false };
        assert_eq!(chapter::theirs(&over, std::slice::from_ref(&as_left)), None);
        let changed = Taught { stamp: "another".into(), ..as_left };
        assert!(chapter::theirs(&over, &[changed]).is_some(), "the person has gone on with it");
        let by_them = Taught { theirs: true, ..Taught { stamp: over.rev.clone(), ..as_left_again() } };
        assert!(chapter::theirs(&over, &[by_them]).is_some(), "kept over their own, it is theirs still");
        for before in [None, Some("{".to_string())] {
            let blind = DraftOp { before, ..over.clone() };
            let why = chapter::theirs(&blind, &[]).expect("held where nobody can say whose it is");
            assert!(why.contains("does not read"), "{why}");
        }
        assert_eq!(chapter::theirs(&new("Open it.").ops[0], &[]), None);
        assert!(chapter::is(&new("Open it.")) && !chapter::is(&Draft::new("u2", "playbook:d1")));
        assert!(
            !chapter::is(&Draft { kind: "line".into(), ..new("Open it.") }),
            "a line cannot be called a chapter by its store"
        );
        assert!(!chapter::moved(&over, &bed.book));
        assert!(!chapter::SYSTEM.contains("engine"), "no run is claimed for a chapter");
    }

    #[test]
    fn one_that_changed_since_it_was_read_goes_again() {
        let mut bed = Bed::new();
        let over = chapter::op(Some(&bed.book.chapters[0]), &with_text("mine", "Mine", "Its words.")).expect("written");
        bed.book.chapters[0].title = "Mine again".into();
        assert_eq!(bed.gates(&draft(over)), [G7]);
        bed.book.chapters.push(with_text("the-lines", "The lines", "Somebody was first."));
        assert_eq!(bed.gates(&new("Open it.")), [G7]);
        bed.book.chapters.pop();
        // Planned in the outline, with nothing in it: seen by the unit it is written into, and planned meanwhile it is read first.
        let planned = Chapter::new("the-lines", "Planned");
        bed.book.chapters.push(planned.clone());
        assert_eq!(bed.gates(&new("Open it.")), [G7]);
        let into = chapter::op(Some(&planned), &with_text("the-lines", "The lines", "Open it.")).expect("written");
        assert_eq!((into.op.as_str(), chapter::theirs(&into, &[])), ("add", None), "nobody's words");
        assert_eq!(bed.gates(&draft(into)), Vec::<&str>::new());
    }

    #[test]
    fn a_kept_chapter_goes_in_and_comes_out_again() {
        let mut book = Bed::new().book;
        book.chapters.insert(0, with_text("swarm-regional", "Regional", "x"));
        book.chapters.push(with_text("swarm-progress", "Progress", "x"));
        let put = new("Open it.").ops[0].clone();
        let after = chapter::chapter(Some(&put.after)).expect("a chapter");
        let ids = |b: &GuideBook| b.chapters.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        let with = chapter::into(&book, &after);
        assert_eq!(ids(&with), ["swarm-regional", "mine", "the-lines", "swarm-progress"]);
        assert_eq!(chapter::out_of(&with, &put).expect("taken back"), book);
        let mut on = with.clone();
        on.chapters[2].title = "The person's".into();
        assert!(chapter::out_of(&on, &put).is_err(), "somebody went on with it");
        // Over one that was there.
        let over =
            chapter::op(Some(&with.chapters[2]), &with_text("the-lines", "The lines", "Better.")).expect("written");
        let better = chapter::into(&with, &chapter::chapter(Some(&over.after)).expect("a chapter"));
        assert_eq!(ids(&better), ids(&with));
        assert_eq!(chapter::out_of(&better, &over).expect("taken back"), with);
        // Over one the person had only planned: taken back, their plan stands where it stood.
        let mut planned = book.clone();
        planned.chapters.insert(1, Chapter::new("the-lines", "Their plan"));
        let first =
            chapter::op(Some(&planned.chapters[1]), &with_text("the-lines", "The lines", "Open it.")).expect("written");
        let with = chapter::into(&planned, &chapter::chapter(Some(&first.after)).expect("a chapter"));
        assert_eq!(ids(&with), ids(&planned));
        assert_eq!(chapter::out_of(&with, &first).expect("taken back"), planned);
        let empty =
            GuideBook { chapters: vec![with_text("swarm-regional", "Regional", "x")], ..GuideBook::new("Made") };
        assert_eq!(ids(&chapter::into(&empty, &after)), ["swarm-regional", "the-lines"]);
    }

    #[test]
    fn what_it_teaches_is_counted_by_the_words_it_was_written_on() {
        let bed = Bed::new();
        let t = Taught {
            chapter: "the-lines".into(),
            stamp: String::new(),
            rests: bed.rests.clone(),
            at: 1,
            theirs: false,
        };
        let proven: Vec<&Play> = bed.playbook.entries.iter().take(2).collect();
        assert_eq!((chapter::teaches(None, &proven), chapter::teaches(Some(&t), &proven)), (0, 2));
        let changed = Play { body: "Another.".into(), ..proven[0].clone() };
        assert_eq!(chapter::teaches(Some(&t), &[&changed, proven[1]]), 1);
        let kept = chapter::put(&[], t.clone());
        assert_eq!(chapter::read(Some(&chapter::write(&kept).expect("written"))).expect("read"), kept);
        assert_eq!(chapter::put(&kept, Taught { at: 2, ..t }).len(), 1);
        assert_eq!(chapter::read(None).expect("none"), Vec::new());
        assert!(chapter::read(Some("{")).is_err(), "one that does not read is no empty list");
    }

    #[test]
    fn a_part_teaches_what_of_it_is_proven() {
        let mut bed = Bed::new();
        let source = |r: &str| vec![Source { ref_: r.into(), note: String::new() }];
        let leans = |id: &str, on: &str| Play { sources: source(on), ..Play::new(id, Kind::Principle, id) };
        bed.playbook.entries.extend([leans("principle-4", "line-1"), leans("principle-5", "a course")]);
        let known = Known { entries: &bed.playbook.entries, states: &bed.states };
        let part = |kind: &str| Part {
            id: kind.into(),
            kind: kind.into(),
            target: "d1".into(),
            weight: 1.0,
            words: String::new(),
        };
        let ids =
            |kind: &str| chapter::entries(&known, &part(kind)).into_iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids(PLAN), ["principle-2", "principle-4"], "one read in a course is not taught as proven");
        assert_eq!(ids(LINES), ["line-1"]);
        let mut against = bed.states.clone();
        against.push(("p:principle-4".into(), BrainState::Contradicted));
        let known = Known { states: &against, ..known };
        let left: Vec<&str> = chapter::entries(&known, &part(PLAN)).into_iter().map(|p| p.id.as_str()).collect();
        assert_eq!(left, ["principle-2"], "what a run spoke against is not taught, whatever it leans on");
        assert_eq!(ids(DECISIONS), Vec::<&str>::new());
        let r = Rests::on(&bed.playbook.entries[0]);
        assert_eq!(r.still(&bed.playbook).map(|p| p.id.as_str()), Some("line-1"));
        assert_eq!(Rests::of(&r.word()), Some(r));
        assert_eq!(Rests::of("g:ledger-3"), None);
    }

    #[test]
    fn the_advisor_reads_the_chapter_beside_what_it_teaches() {
        let mut bed = Bed::new();
        let theirs = Play {
            cards: vec!["Made Starter".into()],
            title: "Never open it".into(),
            sources: vec![Source { ref_: "the person, 2099-02-02".into(), note: String::new() }],
            ..Play::new("principle-7", Kind::Principle, "")
        };
        bed.playbook.entries.push(theirs);
        let block = r#"[{"type":"cards","cards":[{"card":"Made Starter","job":"Open with it"}]}]"#;
        let blocks: Blocks = kotlinx::decode(block, &guide_book::JSON).expect("a block");
        let mut c = with_text("the-lines", "The lines", "Open it.");
        c.sections.push(Section { id: "x".into(), title: "Cards".into(), blocks });
        let d = draft(chapter::op(Some(&with_text("the-lines", "The lines", "As it was.")), &c).expect("written"));
        let (words, facts) = chapter::brief(&d, &bed.rests, &bed.playbook, &["- Main (1): 1 Made Starter".into()]);
        for said in ["Open it.", "As it was.", "It opens 41 % of hands.", "1 Made Starter", "Never open it"] {
            assert!(words.contains(said), "{said:?} is not in {words}");
        }
        assert_eq!(facts.refs, ["line-1", "principle-2"]);
        assert_eq!(facts.candidates, ["principle-7"], "what it was written on contradicts nothing of itself");
    }

    #[test]
    fn each_part_has_one_chapter() {
        let web = |id: &str| parts::WebDeck { id: id.into(), name: "Lanterns".into(), share: 0.4, mine: false };
        let all = parts::derive(&parts::Inputs { web: vec![web("d2")], ..parts::Inputs::new("d1") });
        let of = |kind: &str| {
            chapter::of_part(all.iter().find(|p| p.kind == kind).expect("a part"), "Lanterns").expect("one")
        };
        assert_eq!(of(PLAN).0, "the-game-plan");
        assert_eq!(of(MATCHUP), ("against-d2".into(), "Against Lanterns".into()));
        assert_eq!(of(MATCHUP), of(SIDING));
        assert_eq!(of(FIELD), of(SIDING));
    }
}
