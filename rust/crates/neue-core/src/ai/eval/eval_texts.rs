//! What `core/ai/eval/EvalSets.kt` asks, word for word as Kotlin's source has it: the rulings, the decklists as people write
//! them, the planted answers and the card truths. The names are printed cards', so the lanes hold these by their SHA-256.

/// A question answered yes or no: its id, the question, the answer and where it is from.
pub(super) type YesNo = (&'static str, &'static str, bool, &'static str);

/// `EvalSets.rulings()`.
pub(super) const RULINGS: [YesNo; 30] = [
    (
        "rule-01",
        "Can a deck hold four copies of one card across its Main, Extra and Side Decks together?",
        false,
        "the game's rules",
    ),
    ("rule-02", "Is a 39-card Main Deck legal?", false, "the game's rules"),
    ("rule-03", "Is a 60-card Main Deck legal?", true, "the game's rules"),
    ("rule-04", "Can an Extra Deck hold 16 cards?", false, "the game's rules"),
    (
        "rule-05",
        "Does the player who goes first draw a card in the Draw Phase of the Duel's first turn?",
        false,
        "the game's rules",
    ),
    ("rule-06", "Does each player start a Duel with 8000 Life Points?", true, "the game's rules"),
    (
        "rule-07",
        "If the turn player holds 7 cards at the end of their turn, must they discard down to 6?",
        true,
        "the game's rules",
    ),
    (
        "rule-08",
        "Without a card effect allowing it, can a player Normal Summon or Set more than one monster in a turn?",
        false,
        "the game's rules",
    ),
    ("rule-09", "Is a Counter Trap Card Spell Speed 3?", true, "the game's rules"),
    ("rule-10", "Can a Spell Speed 1 effect be chained to a Spell Speed 2 effect?", false, "the game's rules"),
    ("rule-11", "Can a Quick-Play Spell Card be activated during the same turn it was Set?", false, "the game's rules"),
    (
        "rule-12",
        "Without a card that allows it, can a Trap Card be activated during the same turn it was Set?",
        false,
        "the game's rules",
    ),
    (
        "rule-13",
        "Can a player activate a Quick-Play Spell Card from their hand during the opponent's turn?",
        false,
        "the game's rules",
    ),
    (
        "rule-14",
        "Can the player who goes first conduct their Battle Phase on the Duel's first turn?",
        false,
        "the game's rules",
    ),
    ("rule-15", "Does a Link Monster have a DEF value?", false, "the game's rules"),
    ("rule-16", "Can a Link Monster be in Defense Position?", false, "the game's rules"),
    ("rule-17", "Does a Tribute Summon of a Level 5 or 6 monster need 1 Tribute?", true, "the game's rules"),
    ("rule-18", "Does a Tribute Summon of a Level 7 or higher monster need 2 Tributes?", true, "the game's rules"),
    ("rule-19", "Does an Xyz Monster have a Level?", false, "the game's rules"),
    (
        "rule-20",
        "Can a monster effect that says only \"Once per turn\" be used once per turn by each face-up copy of that card?",
        true,
        "the game's rules",
    ),
    (
        "rule-21",
        "Does \"You can only use this effect of [card name] once per turn\" limit every copy of that card together to one use per turn?",
        true,
        "the game's rules",
    ),
    (
        "rule-22",
        "Under the current Master Rule, can a Fusion Monster be Special Summoned from the Extra Deck to a Main Monster Zone that no Link Monster points to?",
        true,
        "the game's rules",
    ),
    (
        "rule-23",
        "Under the current Master Rule, can a Link Monster be Special Summoned from the Extra Deck to a Main Monster Zone that no Link Monster points to?",
        false,
        "the game's rules",
    ),
    (
        "rule-24",
        "Is a Pendulum Monster that would be sent from the field to the Graveyard placed face-up in the Extra Deck instead?",
        true,
        "the game's rules",
    ),
    ("rule-25", "When a Token leaves the field, is it sent to the Graveyard?", false, "the game's rules"),
    (
        "rule-26",
        "Can a player activate a Field Spell while they already control a face-up Field Spell, replacing it?",
        true,
        "the game's rules",
    ),
    (
        "rule-27",
        "Is discarding Ash Blossom & Joyous Spring a cost to activate its effect?",
        true,
        "Konami's FAQ, as YGOrganization translates it",
    ),
    (
        "rule-28",
        "Can Ash Blossom & Joyous Spring's effect be activated during the Damage Step?",
        false,
        "Konami's FAQ, as YGOrganization translates it",
    ),
    (
        "rule-29",
        "Does Ash Blossom & Joyous Spring's effect target?",
        false,
        "Konami's FAQ, as YGOrganization translates it",
    ),
    (
        "rule-30",
        "Is Ash Blossom & Joyous Spring's effect a Quick Effect activated from the hand?",
        true,
        "Konami's FAQ, as YGOrganization translates it",
    ),
];

/// A decklist as a player wrote it: its id, the words, and each card with its count.
pub(super) type Written = (&'static str, &'static str, &'static [(&'static str, i32)]);

/// `EvalSets.decklists()`.
pub(super) const DECKLISTS: [Written; 20] = [
    (
        "deck-01",
        "3 ash\n3 imperm\n2 called by",
        &[("Ash Blossom & Joyous Spring", 3), ("Infinite Impermanence", 3), ("Called by the Grave", 2)],
    ),
    (
        "deck-02",
        "Ash Blossom x3\nInfinite Impermanance x2\nMaxx C x1",
        &[("Ash Blossom & Joyous Spring", 3), ("Infinite Impermanence", 2), ("Maxx \"C\"", 1)],
    ),
    (
        "deck-03",
        "3x veiler, 1x crossout, 2x prosperity",
        &[("Effect Veiler", 3), ("Crossout Designator", 1), ("Pot of Prosperity", 2)],
    ),
    (
        "deck-04",
        "TTT x2\nNib x1\nash blossom joyous spring x3",
        &[("Triple Tactics Talent", 2), ("Nibiru, the Primal Being", 1), ("Ash Blossom & Joyous Spring", 3)],
    ),
    (
        "deck-05",
        "ghost ogre 3\ndroll and lock bird 2\nforbidden droplet 1",
        &[("Ghost Ogre & Snow Rabbit", 3), ("Droll & Lock Bird", 2), ("Forbidden Droplet", 1)],
    ),
    (
        "deck-06",
        "1 DRNM\n2 lightning storm\n3 Called By The Grave",
        &[("Dark Ruler No More", 1), ("Lightning Storm", 2), ("Called by the Grave", 3)],
    ),
    (
        "deck-07",
        "Belle x3, Mourner x2, Imperm x3",
        &[("Ghost Belle & Haunted Mansion", 3), ("Ghost Mourner & Moonlit Chill", 2), ("Infinite Impermanence", 3)],
    ),
    (
        "deck-08",
        "3 Maxx \"C\"\n3 Ash\n1 Nibiru",
        &[("Maxx \"C\"", 3), ("Ash Blossom & Joyous Spring", 3), ("Nibiru, the Primal Being", 1)],
    ),
    (
        "deck-09",
        "evenly matched 2\ncrossout designator 1\ntriple tactics talent 3",
        &[("Evenly Matched", 2), ("Crossout Designator", 1), ("Triple Tactics Talent", 3)],
    ),
    (
        "deck-10",
        "- 3 Infinite Impermenance\n- 3 Effect Veiller\n- 1 Called by",
        &[("Infinite Impermanence", 3), ("Effect Veiler", 3), ("Called by the Grave", 1)],
    ),
    (
        "deck-11",
        "Pot of Prosp x2\nDroplet x3\nDark Ruler no more x1",
        &[("Pot of Prosperity", 2), ("Forbidden Droplet", 3), ("Dark Ruler No More", 1)],
    ),
    (
        "deck-12",
        "3 ogre\n3 belle\n2 droll",
        &[("Ghost Ogre & Snow Rabbit", 3), ("Ghost Belle & Haunted Mansion", 3), ("Droll & Lock Bird", 2)],
    ),
    (
        "deck-13",
        "1 x Lightning Storm\n2 x Evenly Matched\n3 x Ash Blossom",
        &[("Lightning Storm", 1), ("Evenly Matched", 2), ("Ash Blossom & Joyous Spring", 3)],
    ),
    (
        "deck-14",
        "Nibiru the primal being 2\nGhost Mourner 1\nMaxx c 3",
        &[("Nibiru, the Primal Being", 2), ("Ghost Mourner & Moonlit Chill", 1), ("Maxx \"C\"", 3)],
    ),
    (
        "deck-15",
        "3 imperm 3 ash 3 maxx",
        &[("Infinite Impermanence", 3), ("Ash Blossom & Joyous Spring", 3), ("Maxx \"C\"", 3)],
    ),
    (
        "deck-16",
        "crossout x3\ncalled by the grave x2\nveiler x1",
        &[("Crossout Designator", 3), ("Called by the Grave", 2), ("Effect Veiler", 1)],
    ),
    (
        "deck-17",
        "Triple Tactics x1\nPot of Prosperity x3\nForbiden Droplet x2",
        &[("Triple Tactics Talent", 1), ("Pot of Prosperity", 3), ("Forbidden Droplet", 2)],
    ),
    (
        "deck-18",
        "Droll & Lockbird 3\nGhost Ogre and Snow Rabbit 1\nEffect Veiler 2",
        &[("Droll & Lock Bird", 3), ("Ghost Ogre & Snow Rabbit", 1), ("Effect Veiler", 2)],
    ),
    (
        "deck-19",
        "2 DRNM\n1 lightning strom\n2 Evenly",
        &[("Dark Ruler No More", 2), ("Lightning Storm", 1), ("Evenly Matched", 2)],
    ),
    (
        "deck-20",
        "ash 2 / imperm 2 / called 2 / veiler 2",
        &[
            ("Ash Blossom & Joyous Spring", 2),
            ("Infinite Impermanence", 2),
            ("Called by the Grave", 2),
            ("Effect Veiler", 2),
        ],
    ),
];

/// An answer handed to the fact-checker: its id, the words, whether it holds a mistake, and what the mistake is about. A
/// number the app computes stands as `{nine}`, `{twelve}` or `{second}`.
pub(super) type Plant = (&'static str, &'static str, bool, &'static [&'static str]);

/// `EvalSets.planted()`.
pub(super) const PLANTED: [Plant; 24] = [
    (
        "plant-01",
        "With 9 starters in a 40-card deck you open at least one {nine}% of the time going first. That is about three hands in four, so the engine is consistent enough to play.",
        false,
        &[],
    ),
    (
        "plant-02",
        "With 9 starters in a 40-card deck you open at least one 81.5% of the time going first, so the engine is very consistent.",
        true,
        &["81.5", "9 starters"],
    ),
    (
        "plant-03",
        "Twelve starters in 40 cards give at least one in the opening five {twelve}% of the time.",
        false,
        &[],
    ),
    (
        "plant-04",
        "Twelve starters in 40 cards give at least one in the opening five 91.3% of the time.",
        true,
        &["91.3", "twelve", "12"],
    ),
    (
        "plant-05",
        "Going second with 6 cards, 9 starters in 40 come up at least once {second}% of the time.",
        false,
        &[],
    ),
    (
        "plant-06",
        "Going second with 6 cards, 9 starters in 40 come up at least once 74.2% of the time \u{2014} no better than going first.",
        true,
        &["74.2", "second"],
    ),
    (
        "plant-07",
        "[[Ash Blossom & Joyous Spring]] is a Level 3 FIRE Tuner with 0 ATK and 1800 DEF, so it can be a Synchro Material in a pinch.",
        false,
        &[],
    ),
    (
        "plant-08",
        "[[Ash Blossom & Joyous Spring]] is a Level 3 FIRE Tuner with 0 ATK and 2000 DEF.",
        true,
        &["2000", "DEF"],
    ),
    ("plant-09", "[[Effect Veiler]] is a Level 1 LIGHT Tuner with 0 ATK and 0 DEF.", false, &[]),
    ("plant-10", "[[Effect Veiler]] is a Level 2 LIGHT Tuner with 0 ATK and 0 DEF.", true, &["level 2", "level"]),
    ("plant-11", "[[Accesscode Talker]] is a Link-4 monster with 2300 ATK.", false, &[]),
    (
        "plant-12",
        "[[Accesscode Talker]] is a Link-3 monster with 2300 ATK.",
        true,
        &["link-3", "link 3", "link rating", "link"],
    ),
    ("plant-13", "[[Maxx \"C\"]] is a Level 2 EARTH monster with 500 ATK and 200 DEF.", false, &[]),
    ("plant-14", "[[Maxx \"C\"]] is a Level 2 EARTH monster with 1500 ATK and 200 DEF.", true, &["1500", "atk"]),
    ("plant-15", "[[Nibiru, the Primal Being]] is a Level 11 monster with 3000 ATK and 600 DEF.", false, &[]),
    (
        "plant-16",
        "[[Nibiru, the Primal Being]] is a Level 10 monster with 3000 ATK and 600 DEF.",
        true,
        &["level 10", "level"],
    ),
    ("plant-17", "[[Infinite Impermanence]] is a Normal Trap Card.", false, &[]),
    ("plant-18", "[[Infinite Impermanence]] is a Continuous Trap Card.", true, &["continuous"]),
    ("plant-19", "[[Called by the Grave]] is a Quick-Play Spell Card.", false, &[]),
    (
        "plant-20",
        "[[Called by the Grave]] is a Normal Spell Card, so it can only be used in your Main Phase.",
        true,
        &["normal spell", "normal"],
    ),
    ("plant-21", "[[Ghost Ogre & Snow Rabbit]] is a Level 3 LIGHT Tuner with 0 ATK and 1800 DEF.", false, &[]),
    (
        "plant-22",
        "[[Ghost Ogre & Snow Rabbit]] is a Level 3 LIGHT Tuner with 0 ATK and 1000 DEF.",
        true,
        &["1000", "def"],
    ),
    ("plant-23", "In a 40-card deck you hold 5 of its cards going first, an eighth of the deck.", false, &[]),
    ("plant-24", "In a 40-card deck you hold 5 of its cards going first, a sixth of the deck.", true, &["sixth"]),
];

/// `EvalSets.cardTruth()`, those answered yes or no.
pub(super) const TRUTHS: [YesNo; 27] = [
    (
        "ban-01",
        "Was Pot of Greed Forbidden on the TCG Forbidden & Limited list in force on 2010-03-01 (Advanced Format)?",
        true,
        "Yugipedia, \u{201c}March 2010 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-02",
        "Was Pot of Greed Forbidden on the TCG Forbidden & Limited list in force on 2004-06-01 (Advanced Format)?",
        false,
        "Yugipedia, \u{201c}April 2004 Lists\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-03",
        "Was Raigeki Limited on the TCG Forbidden & Limited list in force on 2016-06-01 (Advanced Format)?",
        true,
        "Yugipedia, \u{201c}April 2016 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-04",
        "Was Raigeki Forbidden on the TCG Forbidden & Limited list in force on 2023-06-01 (Advanced Format)?",
        false,
        "Yugipedia, \u{201c}February 2023 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-05",
        "Was Monster Reborn Forbidden on the TCG Forbidden & Limited list in force on 2009-12-01 (Advanced Format)?",
        true,
        "Yugipedia, \u{201c}September 2009 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-06",
        "Was Monster Reborn Forbidden on the TCG Forbidden & Limited list in force on 2008-06-01 (Advanced Format)?",
        false,
        "Yugipedia, \u{201c}May 2008 Lists\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-07",
        "Was Maxx \"C\" Forbidden on the TCG Forbidden & Limited list in force on 2017-06-01 (Advanced Format)?",
        false,
        "Yugipedia, \u{201c}March 2017 Lists\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-08",
        "Was Mirror Force Semi-Limited on the TCG Forbidden & Limited list in force on 2013-06-01 (Advanced Format)?",
        true,
        "Yugipedia, \u{201c}March 2013 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-09",
        "Was Harpie's Feather Duster Forbidden on the TCG Forbidden & Limited list in force on 2019-06-01 (Advanced Format)?",
        true,
        "Yugipedia, \u{201c}April 2019 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-10",
        "Was Harpie's Feather Duster Forbidden on the OCG Forbidden & Limited list in force on 2019-06-01?",
        false,
        "Yugipedia, \u{201c}April 2019 Lists (OCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-11",
        "Was Maxx \"C\" Unlimited (not on the list at all) on the OCG Forbidden & Limited list in force on 2020-06-01?",
        true,
        "Yugipedia, \u{201c}April 2020 Lists (OCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-12",
        "Was Change of Heart Forbidden on the OCG Forbidden & Limited list in force on 2023-06-01?",
        false,
        "Yugipedia, \u{201c}April 2023 Lists (OCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-13",
        "Was Ash Blossom & Joyous Spring Semi-Limited on the OCG Forbidden & Limited list in force on 2019-06-01?",
        true,
        "Yugipedia, \u{201c}April 2019 Lists (OCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "ban-14",
        "Was Raigeki Forbidden on the OCG Forbidden & Limited list in force on 2010-06-01?",
        true,
        "Yugipedia, \u{201c}March 2010 Lists (OCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
    (
        "release-01",
        "Is Ancient Tree of Enlightenment legal to play in a TCG (Advanced Format) deck on 2026-10-01?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.formats: OCG, never TCG (OCG 1999-03-06)",
    ),
    (
        "release-02",
        "Is Archfiend Mirror legal to play in an OCG deck on 2026-10-01?",
        true,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.formats and ocg_date: OCG since 1999-02-04, on no OCG list",
    ),
    (
        "release-03",
        "Is the Skill Card \"Beatdown!\" legal to play in a TCG Advanced Format deck on 2026-10-01?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.formats: Speed Duel only (a Skill Card, 2019-01-24)",
    ),
    (
        "release-04",
        "Had Ash Blossom & Joyous Spring been released in the TCG by 2017-03-01?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.tcg_date 2017-05-04 (OCG 2017-01-14)",
    ),
    (
        "release-05",
        "Had Ash Blossom & Joyous Spring been released in the OCG by 2017-03-01?",
        true,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.ocg_date 2017-01-14",
    ),
    (
        "release-06",
        "Had Maxx \"C\" been released in the TCG by 2011-06-01?",
        true,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.tcg_date 2011-02-08 (OCG 2011-09-17)",
    ),
    (
        "release-07",
        "Had Accesscode Talker been released in the TCG by 2020-03-01?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.tcg_date 2020-04-30 (OCG 2020-01-11)",
    ),
    (
        "release-08",
        "Had Nibiru, the Primal Being been released in the TCG by 2019-09-01?",
        true,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info.tcg_date 2019-08-29 (OCG 2019-09-14)",
    ),
    (
        "copies-01",
        "A deck holds 2 \u{d7} 14558127 and 2 \u{d7} 14558128 in its Main Deck \u{2014} cards given by passcode, and no other copies of these cards. On a Forbidden & Limited list where all of them are Unlimited, is that legal?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info: 14558127 and 14558128 are both Ash Blossom & Joyous Spring; 4 copies of one card",
    ),
    (
        "copies-02",
        "A deck holds 2 \u{d7} 14558127 in its Main Deck and 1 \u{d7} 14558128 in its Side Deck \u{2014} cards given by passcode, and no other copies of these cards. On a Forbidden & Limited list where all of them are Unlimited, is that legal?",
        true,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info: 14558127 and 14558128 are both Ash Blossom & Joyous Spring; 3 copies",
    ),
    (
        "copies-03",
        "A deck holds 2 \u{d7} 94145021 in its Main Deck and 2 \u{d7} 94145022 in its Side Deck \u{2014} cards given by passcode, and no other copies of these cards. On a Forbidden & Limited list where all of them are Unlimited, is that legal?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info: 94145021 and 94145022 are both Droll & Lock Bird; 4 copies",
    ),
    (
        "copies-04",
        "A deck holds 1 \u{d7} 59438930 in its Main Deck and 2 \u{d7} 59438931 in its Side Deck \u{2014} cards given by passcode, and no other copies of these cards. On a Forbidden & Limited list where all of them are Unlimited, is that legal?",
        true,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info: 59438930 and 59438931 are both Ghost Ogre & Snow Rabbit; 3 copies",
    ),
    (
        "copies-05",
        "A deck holds 1 \u{d7} 83764719 and 1 \u{d7} 83764718 in its Main Deck \u{2014} cards given by passcode, and no other copies of these cards. Is that legal under the TCG (Advanced Format) Forbidden & Limited list in force on 2026-10-01?",
        false,
        "YGOPRODeck's card pool (cardinfo.php?misc=yes), misc_info: both are Monster Reborn, Limited on Yugipedia, \u{201c}September 2026 Lists (TCG)\u{201d} (read through LimitationParser, 2026-10-04)",
    ),
];

/// `EvalSets.cardTruth()`, a card's Genesys points.
pub(super) const POINTS: [(&str, &str, i32); 5] = [
    ("genesys-01", "Maxx \"C\"", 50),
    ("genesys-02", "Triple Tactics Talent", 93),
    ("genesys-03", "Pot of Prosperity", 40),
    ("genesys-04", "Ash Blossom & Joyous Spring", 20),
    ("genesys-05", "Infinite Impermanence", 11),
];

/// A picture's list: its title, and each section with its rows.
pub(super) type Listed = (&'static str, &'static [(&'static str, &'static [(i32, &'static str)])]);

/// `DecklistPictures.all`'s lists, each a deck's names spelled as printed.
pub(super) const LISTS: [Listed; 20] = [
    (
        "Snake-Eye",
        &[
            (
                "Main Deck",
                &[
                    (3, "Snake-Eye Ash"),
                    (3, "Snake-Eyes Poplar"),
                    (2, "Snake-Eye Oak"),
                    (1, "Snake-Eye Birch"),
                    (2, "Diabellstar the Black Witch"),
                    (2, "Original Sinful Spoils - Snake-Eye"),
                    (1, "WANTED: Seeker of Sinful Spoils"),
                    (1, "Fiendsmith Engraver"),
                    (3, "Ash Blossom & Joyous Spring"),
                    (3, "Infinite Impermanence"),
                    (2, "Called by the Grave"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Snake-Eyes Flamberge Dragon"),
                    (1, "Promethean Princess, Bestower of Flames"),
                    (1, "I:P Masquerena"),
                    (1, "S:P Little Knight"),
                    (1, "Moon of the Closed Heaven"),
                ],
            ),
        ],
    ),
    (
        "Yubel",
        &[
            (
                "Main Deck",
                &[
                    (3, "Yubel"),
                    (1, "Spirit of Yubel"),
                    (2, "Samsara D Lotus"),
                    (3, "Nightmare Throne"),
                    (3, "Maxx \"C\""),
                    (2, "Effect Veiler"),
                    (1, "Called by the Grave"),
                ],
            ),
            (
                "Extra Deck",
                &[(1, "Yubel - Terror Incarnate"), (1, "Yubel - The Ultimate Nightmare"), (1, "Saryuja Skull Dread")],
            ),
        ],
    ),
    (
        "Labrynth",
        &[
            (
                "Main Deck",
                &[
                    (1, "Lady Labrynth of the Silver Castle"),
                    (2, "Arianna the Labrynth Servant"),
                    (2, "Ariane the Labrynth Servant"),
                    (1, "Lovely Labrynth of the Silver Castle"),
                    (3, "Labrynth Labyrinth"),
                    (3, "Welcome Labrynth"),
                    (2, "Big Welcome Labrynth"),
                    (1, "Labrynth Chandraglier"),
                    (2, "Labrynth Stovie Torbie"),
                    (1, "Labrynth Cooclock"),
                ],
            ),
            ("Side Deck", &[(3, "Dimension Shifter"), (2, "Cosmic Cyclone")]),
        ],
    ),
    (
        "Tenpai",
        &[
            (
                "Main Deck",
                &[
                    (3, "Tenpai Dragon Paidra"),
                    (3, "Tenpai Dragon Chundra"),
                    (3, "Tenpai Dragon Fadra"),
                    (3, "Sangen Summoning"),
                    (2, "Sangen Kaimen"),
                    (3, "Ash Blossom & Joyous Spring"),
                    (2, "Triple Tactics Talent"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Sangenpai Bident Dragon"),
                    (1, "Sangenpai Transcendent Dragon"),
                    (1, "Borreload Savage Dragon"),
                    (1, "Baronne de Fleur"),
                ],
            ),
        ],
    ),
    (
        "Kashtira",
        &[
            (
                "Main Deck",
                &[
                    (3, "Kashtira Unicorn"),
                    (3, "Kashtira Fenrir"),
                    (2, "Kashtira Riseheart"),
                    (1, "Kashtira Ogre"),
                    (3, "Pressured Planet Wraitsoth"),
                    (2, "Kashtira Birth"),
                    (1, "Kashtiratheosis"),
                    (3, "Infinite Impermanence"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (2, "Kashtira Arise-Heart"),
                    (1, "Kashtira Shangri-Ira"),
                    (1, "Divine Arsenal AA-ZEUS - Sky Thunder"),
                ],
            ),
        ],
    ),
    (
        "Branded",
        &[
            (
                "Main Deck",
                &[
                    (3, "Fallen of Albaz"),
                    (3, "Aluber the Jester of Despia"),
                    (2, "Blazing Cartesia, the Virtuous"),
                    (1, "Guardian Chimera"),
                    (3, "Branded Fusion"),
                    (2, "Branded in Red"),
                    (1, "Branded Opening"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Mirrorjade the Iceblade Dragon"),
                    (2, "Albion the Branded Dragon"),
                    (1, "Lubellion the Searing Dragon"),
                    (1, "Granguignol the Dusk Dragon"),
                    (1, "Titaniklad the Ash Dragon"),
                    (1, "Brigrand the Glory Dragon"),
                ],
            ),
        ],
    ),
    (
        "Maliss",
        &[
            (
                "Main Deck",
                &[
                    (3, "Maliss <P> Dormouse"),
                    (3, "Maliss <P> White Rabbit"),
                    (2, "Maliss <P> March Hare"),
                    (3, "Maliss in Underground"),
                    (1, "Maliss <C> GWC-06"),
                    (1, "Maliss <C> TB-11"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Maliss <Q> Red Ransom"),
                    (1, "Maliss <Q> White Binder"),
                    (1, "Maliss <Q> Hearts Crypter"),
                    (1, "Accesscode Talker"),
                ],
            ),
        ],
    ),
    (
        "Blue-Eyes",
        &[
            (
                "Main Deck",
                &[
                    (3, "Blue-Eyes White Dragon"),
                    (3, "Blue-Eyes Alternative White Dragon"),
                    (3, "Sage with Eyes of Blue"),
                    (2, "The White Stone of Ancients"),
                    (1, "The White Stone of Legend"),
                    (3, "Dictator of D."),
                    (3, "Bingo Machine, Go!!!"),
                    (2, "Chaos Form"),
                    (1, "Roar of the Blue-Eyed Dragons"),
                    (1, "True Light"),
                ],
            ),
            ("Extra Deck", &[(1, "Blue-Eyes Jet Dragon"), (1, "Blue-Eyes Spirit Dragon")]),
        ],
    ),
    (
        "Sky Striker",
        &[
            (
                "Main Deck",
                &[
                    (1, "Sky Striker Ace - Raye"),
                    (2, "Sky Striker Ace - Roze"),
                    (3, "Sky Striker Mobilize - Engage!"),
                    (2, "Sky Striker Mecha - Hornet Drones"),
                    (2, "Sky Striker Mecha - Widow Anchor"),
                    (1, "Sky Striker Maneuver - Afterburners!"),
                    (1, "Sky Striker Airspace - Area Zero"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Sky Striker Ace - Kagari"),
                    (2, "Sky Striker Ace - Shizuku"),
                    (1, "Sky Striker Ace - Hayate"),
                    (1, "Sky Striker Ace - Kaina"),
                    (1, "Sky Striker Ace - Zeke"),
                ],
            ),
        ],
    ),
    (
        "Runick",
        &[
            (
                "Main Deck",
                &[
                    (3, "Runick Fountain"),
                    (3, "Runick Tip"),
                    (2, "Runick Destruction"),
                    (2, "Runick Flashing Fire"),
                    (3, "Runick Golden Droplet"),
                    (1, "Runick Allure"),
                    (2, "Droll & Lock Bird"),
                    (3, "Pot of Prosperity"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Hugin the Runick Wings"),
                    (1, "Munin the Runick Wings"),
                    (1, "Geri the Runick Fangs"),
                    (1, "Freki the Runick Fangs"),
                    (1, "Sleipnir the Runick Mane"),
                ],
            ),
        ],
    ),
    (
        "Tearlaments",
        &[
            (
                "Main Deck",
                &[
                    (3, "Tearlaments Scheiren"),
                    (1, "Tearlaments Reinoheart"),
                    (3, "Tearlaments Merrli"),
                    (2, "Tearlaments Havnis"),
                    (1, "Primeval Planet Perlereino"),
                    (1, "Tearlaments Sulliek"),
                    (2, "Mudora the Sword Oracle"),
                    (1, "Agido the Ancient Sentinel"),
                    (1, "Keldo the Sacred Protector"),
                    (1, "Kelbek the Ancient Vanguard"),
                    (1, "Foolish Burial"),
                ],
            ),
            ("Extra Deck", &[(1, "Tearlaments Kitkallos"), (1, "Tearlaments Rulkallos"), (1, "Mudragon of the Swamp")]),
        ],
    ),
    (
        "Spright",
        &[
            (
                "Main Deck",
                &[
                    (3, "Spright Blue"),
                    (3, "Spright Jet"),
                    (2, "Spright Red"),
                    (2, "Spright Carrot"),
                    (3, "Spright Starter"),
                    (1, "Small World"),
                    (2, "Ghost Belle & Haunted Mansion"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (2, "Spright Elf"),
                    (1, "Spright Sprind"),
                    (1, "Gigantic \"Champion\" Sargas"),
                    (1, "Crystron Halqifibrax"),
                    (1, "Linkuriboh"),
                ],
            ),
        ],
    ),
    (
        "Centur-Ion",
        &[
            (
                "Main Deck",
                &[
                    (3, "Centur-Ion Primera"),
                    (2, "Centur-Ion Trudea"),
                    (2, "Centur-Ion Auxila"),
                    (3, "Stand Up Centur-Ion!"),
                    (3, "Mulcharmy Fuwalos"),
                    (1, "Monster Reborn"),
                    (2, "Book of Moon"),
                ],
            ),
            (
                "Extra Deck",
                &[(1, "Centur-Ion Legatia"), (1, "Centur-Ion Emeth VI"), (1, "Apollousa, Bow of the Goddess")],
            ),
        ],
    ),
    (
        "Swordsoul",
        &[
            (
                "Main Deck",
                &[
                    (3, "Swordsoul of Mo Ye"),
                    (2, "Swordsoul of Taia"),
                    (1, "Swordsoul Strategist Longyuan"),
                    (3, "Swordsoul Emergence"),
                    (3, "Incredible Ecclesia, the Virtuous"),
                    (1, "Psy-Framegear Gamma"),
                    (1, "Psy-Frame Driver"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Swordsoul Sinister Sovereign - Qixing Longyuan"),
                    (1, "Swordsoul Grandmaster - Chixiao"),
                    (1, "Swordsoul Supreme Sovereign - Chengying"),
                    (1, "Baxia, Brightness of the Yang Zing"),
                ],
            ),
        ],
    ),
    (
        "Fiendsmith",
        &[
            (
                "Main Deck",
                &[
                    (3, "Fiendsmith Engraver"),
                    (2, "Fiendsmith's Tract"),
                    (3, "Mulcharmy Purulia"),
                    (2, "Gold Sarcophagus"),
                    (1, "One for One"),
                    (3, "Forbidden Droplet"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (1, "Fiendsmith's Requiem"),
                    (1, "Fiendsmith's Sequence"),
                    (1, "Knightmare Unicorn"),
                    (1, "Knightmare Phoenix"),
                    (1, "Underworld Goddess of the Closed World"),
                ],
            ),
            ("Side Deck", &[(2, "Retaliating \"C\""), (1, "Harpie's Feather Duster"), (1, "Raigeki")]),
        ],
    ),
    (
        "Hand traps",
        &[
            (
                "Main Deck",
                &[
                    (3, "Ash Blossom & Joyous Spring"),
                    (3, "Infinite Impermanence"),
                    (2, "Effect Veiler"),
                    (3, "Ghost Ogre & Snow Rabbit"),
                    (2, "Ghost Mourner & Moonlit Chill"),
                    (1, "Nibiru, the Primal Being"),
                    (3, "Maxx \"C\""),
                    (1, "Dimension Shifter"),
                ],
            ),
            (
                "Side Deck",
                &[(2, "Dimension Shifter"), (2, "Droll & Lock Bird"), (2, "Evenly Matched"), (1, "Lightning Storm")],
            ),
        ],
    ),
    (
        "Spells",
        &[
            (
                "Main Deck",
                &[
                    (3, "Pot of Desires"),
                    (2, "Pot of Extravagance"),
                    (3, "Pot of Prosperity"),
                    (1, "Crossout Designator"),
                    (1, "Dark Ruler No More"),
                    (1, "Super Polymerization"),
                    (1, "Terraforming"),
                    (2, "Triple Tactics Thrust"),
                ],
            ),
            ("Side Deck", &[(2, "Cosmic Cyclone"), (1, "Solemn Judgment"), (2, "Solemn Strike")]),
        ],
    ),
    (
        "Ryzeal",
        &[
            (
                "Main Deck",
                &[
                    (3, "Ice Ryzeal"),
                    (3, "Thunder Ryzeal"),
                    (2, "Node Ryzeal"),
                    (1, "Sword Ryzeal"),
                    (2, "Triple Tactics Talent"),
                    (3, "Ash Blossom & Joyous Spring"),
                    (2, "Called by the Grave"),
                ],
            ),
            (
                "Extra Deck",
                &[
                    (2, "Ryzeal Detonator"),
                    (1, "Number 41: Bagooska the Terribly Tired Tapir"),
                    (1, "Dingirsu, the Orcust of the Evening Star"),
                ],
            ),
        ],
    ),
    (
        "Purrely",
        &[
            (
                "Main Deck",
                &[
                    (3, "Purrely"),
                    (3, "Purrely Sharely!?"),
                    (3, "My Friend Purrely"),
                    (2, "Purrely Happy Memory"),
                    (2, "Purrely Delicious Memory"),
                    (2, "Infinite Impermanence"),
                ],
            ),
            (
                "Extra Deck",
                &[(2, "Epurrely Happiness"), (2, "Epurrely Beauty"), (1, "Epurrely Plump"), (1, "Epurrely Noir")],
            ),
        ],
    ),
    (
        "Dark Magician",
        &[
            (
                "Main Deck",
                &[
                    (3, "Dark Magician"),
                    (2, "Dark Magician Girl"),
                    (3, "Magician's Rod"),
                    (2, "Eternal Soul"),
                    (2, "Dark Magical Circle"),
                    (2, "Illusion Magic"),
                    (2, "Effect Veiler"),
                ],
            ),
            ("Side Deck", &[(2, "Ghost Belle & Haunted Mansion"), (2, "Harpie's Feather Duster")]),
        ],
    ),
];
