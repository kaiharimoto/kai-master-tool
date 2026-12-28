package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuideSample

/**
 * A guide of the earlier shape (`ReaderGuide`, the 1.0.66 exploration) as a book, chapter by chapter:
 * the deck on one page, the lessons, how it works, the lines, where it breaks, matchups, hands, the
 * cards. What a book from Ai is laid out like; the sample book is the Labrynth list of [ReaderGuideSample] written so.
 */
object BookSample {
    val labrynth: GuideBook by lazy { from(ReaderGuideSample.labrynth) }

    /**
     * The sample with a textbook's chapter (2026-12, docs/guide/TEXTBOOK.md): the mathematics of the deck — formulas, worked
     * examples, charts. Its numbers are the app's, from the sample's roles; the field's bars are made up, as a sample's are.
     */
    val textbook: GuideBook by lazy { labrynth.copy(chapters = labrynth.chapters + argument + choices + mathematics + cannons).withIds() }

    /** Why it is good and where it is weak, argued (TEXTBOOK.md §3.7): claims with how, evidence and what follows. */
    private val argument: GuideBook.Chapter by lazy {
        GuideBook.Chapter(
            id = "argument",
            title = "Why it is good, and where it is weak",
            summary = "The deck's case, claim by claim: how each works, what shows it, and what it means at the table.",
            sections = listOf(
                GuideBook.Section(
                    title = "The case in one sentence",
                    blocks = listOf(
                        Block.Abstract("The deck wins by answering one play at a time on the other player's turn. Three strengths carry that plan; one weakness can break it, and the side deck is built around it."),
                        Block.Claim(
                            kind = "thesis",
                            claim = "It wins the long game, one answer at a time.",
                            mechanism = "Every trap that resolves sets the next: [[Lady Labrynth of the Silver Castle]] sets one from the Deck each time a Normal Trap leaves the field.",
                            evidence = "Nine hands in ten open a starter ([[#fig-starters]]), and each starter leads to [[Lady Labrynth of the Silver Castle]].",
                            consequence = "Trade one for one early; the last answer is yours.",
                        ),
                        Block.Term("Grind", "A game decided by which player runs out of cards and answers first, not by one big turn.", also = listOf("grinding")),
                    ),
                ),
                GuideBook.Section(
                    title = "Where it is weak",
                    blocks = listOf(
                        Block.Claim(
                            kind = "weakness",
                            claim = "Spell and trap removal on their first turn breaks the loop before it starts.",
                            mechanism = "[[Harpie's Feather Duster]] clears every Set card at once, and the loop needs one trap left to set the next.",
                            evidence = "Two of the field's decks play it in three copies.[[^field]]",
                            consequence = "Keep a trap in hand going second until it has been used, and side in answers from the hand.",
                        ),
                        Block.Text("A long game is a grind, and the deck is built for it: its cards keep coming back while the other player's are spent."),
                        Block.Note("The field's lists as counted for this sample.", ref = "field", source = "Sample"),
                    ),
                ),
            ),
        )
    }

    /** The card choices, the theory of each card and count (TEXTBOOK.md §3.8). */
    private val choices: GuideBook.Chapter by lazy {
        GuideBook.Chapter(
            id = "choices",
            title = "The card choices",
            summary = "Why each card is here, and why that many.",
            sections = listOf(
                GuideBook.Section(
                    title = "Arianna is the deck's best card, so it runs three",
                    blocks = listOf(
                        Block.Choice(
                            card = "Arianna the Labrynth Servant", copies = 3,
                            why = "Summoned, it adds the trap that sets everything else in motion: a whole turn from one card.",
                            count = "A fourth copy would be a card the deck cannot run; with two, a third of the hands that open it now would not.",
                            instead = listOf("Labrynth Chandraglier"),
                        ),
                        Block.Objectives(listOf("Say why each starter is in the deck, and what a copy fewer would cost.", "Read a choice's odds line and say what it changes.")),
                    ),
                ),
                GuideBook.Section(
                    title = "Why the deck runs no Small World",
                    blocks = listOf(
                        Block.Text(
                            "A card that searches by likeness wants a deck of unlike monsters, and this one is the opposite. Every monster in it " +
                                "is a DARK Fiend but one, and two DARK Fiends already share two of the five things [[Small World]] compares: one " +
                                "too many for it to cross. [[#tab-small-world]] is worked out from the deck's own cards. The single monster that is " +
                                "not a Fiend opens the only routes there are, and they lead nowhere new.",
                        ),
                        Block.Lookup(Lookups.SMALL_WORLD, title = "Small World, in this deck", cards = listOf("Arianna the Labrynth Servant", "Mulcharmy Fuwalos")),
                        Block.Caption("Only Fuwalos and Arianna share exactly one thing, their Level, so each can bring only a second copy of itself.", ref = "tab-small-world"),
                    ),
                ),
            ),
        )
    }

    /** The sample's main deck, every copy, from its roles: what its Small World table and its counts are worked out from. */
    val textbookMain: List<String> by lazy { textbook.roles.flatMap { r -> r.cards.flatMap { c -> List(c.copies) { c.card } } } }

    /**
     * A made-up Extra Deck for the Cannons chapter (the repository is public: nobody's list), every copy: two Xyz of Rank 2,
     * two of Rank 3, two of Rank 4, and Fusions of Levels 1, 3, 5 and 7. Its cards and the board's are named for what they are.
     */
    val cannonsExtra: List<String> = listOf(
        "Two-Star Sentry", "Two-Star Sentry", "Three-Star Lancer", "Three-Star Herald", "Four-Star Archer", "Four-Star Archer",
        "One-Star Wisp", "Three-Star Chimera", "Five-Star Hydra", "Seven-Star Golem",
    )

    /**
     * What the sample's cards are: the made-up Extra Deck's frames and Levels or Ranks, the board's, and the sample deck's
     * main-deck monsters as printed (for its Small World table).
     */
    val cannonsStats: (String) -> CardStats? = { name ->
        when (name) {
            "Two-Star Sentry" -> CardStats("xyz", 2)
            "Three-Star Lancer", "Three-Star Herald" -> CardStats("xyz", 3)
            "Four-Star Archer" -> CardStats("xyz", 4)
            "One-Star Wisp" -> CardStats("fusion", 1)
            "Three-Star Chimera" -> CardStats("fusion", 3)
            "Five-Star Hydra" -> CardStats("fusion", 5)
            "Seven-Star Golem" -> CardStats("fusion", 7)
            // The sample deck's main-deck monsters, as printed (YGOPRODeck's card data), for its Small World table.
            "Arianna the Labrynth Servant" -> CardStats("effect", 4, "Fiend", "DARK", 1600, 2100)
            "Labrynth Stovie Torbie" -> CardStats("effect", 2, "Fiend", "DARK", 0, 2000)
            "Labrynth Chandraglier" -> CardStats("effect", 3, "Fiend", "DARK", 1500, 0)
            "Lady Labrynth of the Silver Castle" -> CardStats("effect", 8, "Fiend", "DARK", 3000, 2900)
            "Lovely Labrynth of the Silver Castle" -> CardStats("effect", 8, "Fiend", "DARK", 2900, 1900)
            "Arias the Labrynth Butler" -> CardStats("effect", 6, "Fiend", "DARK", 1500, 2500)
            "Labrynth Cooclock" -> CardStats("effect", 1, "Fiend", "DARK", 0, 0)
            "Absolute King Back Jack" -> CardStats("effect", 1, "Fiend", "DARK", 0, 0)
            "Mulcharmy Fuwalos" -> CardStats("effect", 4, "Winged Beast", "WIND", 100, 600)
            "Seven-Star Dragon" -> CardStats("effect", 7)
            "Two-Star Hound" -> CardStats("effect", 2)
            Lookups.CARD_NAME -> CardStats("trap")
            else -> null
        }
    }

    private val cannons: GuideBook.Chapter by lazy {
        GuideBook.Chapter(
            title = "Simultaneous Equation Cannons, from zero",
            summary = "What the card counts, the two equations behind it, the table for your Extra Deck, and one board worked through.",
            sections = listOf(
                GuideBook.Section(
                    title = "The card counts the whole table",
                    blocks = listOf(
                        Block.Text(
                            "[[Simultaneous Equation Cannons]] asks one number of the game: every card in both hands and on the field. It pays it from " +
                                "your Extra Deck with three monsters, one Fusion and two Xyz of the same Rank, whose Level and Ranks add up to that number. " +
                                "Then it offers a second payment: two of your banished monsters, one Fusion and one Xyz, whose Level and Rank add up to " +
                                "the Level or Rank of a face-up monster they control. Pay that too and every card they control is banished.",
                        ),
                    ),
                ),
                GuideBook.Section(
                    title = "Two sums, so two equations",
                    blocks = listOf(
                        Block.Formula("F + 2R = N", "N cards in both hands and on the field; F the Fusion's Level; R the Rank the two Xyz share.", ref = "eq-cannons"),
                        Block.Formula("F + R = T", "T the Level or Rank of their monster: what the Fusion and one of the Xyz must add up to."),
                        Block.Text("Take the second from the first and the Fusion goes: what is left is the Rank. Put it back into either and the Level follows."),
                        Block.Formula("R = N - T", "The Rank of the two Xyz to banish."),
                        Block.Formula("F = 2T - N", "The Level of the Fusion to banish with them."),
                    ),
                ),
                GuideBook.Section(
                    title = "The table for this Extra Deck",
                    blocks = listOf(
                        Block.Lookup(Lookups.CANNONS, id = "cannons-table"),
                        // The designer's visual of the same table (DESIGNER.md §6¾): by the Level or Rank you hit, the totals
                        // this Extra Deck pays, a panel a target. The six targets kai chose to show (2026-12-08).
                        Block.Visual(
                            BookVisuals.CANNONS, explains = "cannons-table", targets = listOf(4, 6, 7, 8, 9, 10),
                            desk = "panels-across", phone = "panels-down", checked = listOf("desk", "phone"),
                        ),
                    ),
                ),
                GuideBook.Section(
                    title = "One board, worked through",
                    blocks = listOf(
                        Block.Stepper(
                            of = Lookups.CANNONS,
                            position = Block.Stepper.Position(
                                you = Block.Stepper.Side(hand = 2, spells = listOf(Lookups.CARD_NAME, "Welcome Labrynth")),
                                them = Block.Stepper.Side(hand = 4, monsters = listOf("Seven-Star Dragon", "Two-Star Hound"), spells = listOf("Big Welcome Labrynth")),
                            ),
                            target = "Seven-Star Dragon",
                            equation = "eq-cannons",
                        ),
                    ),
                ),
            ),
        )
    }

    private val mathematics: GuideBook.Chapter by lazy {
        GuideBook.Chapter(
            title = "The mathematics of the deck",
            summary = "How often each hand happens, worked out from the forty cards, so you can work it out for your own list.",
            sections = listOf(
                GuideBook.Section(
                    title = "A hand is drawn without replacement",
                    blocks = listOf(
                        Block.Abstract("How often each kind of hand happens, worked out from the forty cards: one formula, then what it says about copies, traps and going second."),
                        Block.Text(
                            "A card you draw is not put back, so every card you draw changes the chance of the next. The way to count is to count " +
                                "whole hands: how many five-card hands the deck can deal, and how many of them hold none of the cards you want. " +
                                "Everything else follows from those two numbers.",
                        ),
                        Block.Formula("P(none) = frac(binom(D - c, h), binom(D, h))", "D cards in the deck, c of them the cards you want, h cards in the hand.", ref = "eq-none"),
                        Block.Formula("P(at least one) = 1 - frac(binom(D - c, h), binom(D, h))", "Every hand that is not a hand with none: one minus [[#eq-none]]."),
                        Block.Worked(compute = "at-least-one", role = "Starters", hand = 5),
                        Block.Chart(kind = "hand", role = "Starters", title = "At least one starter, by cards seen (%)"),
                        Block.Caption("Nine hands in ten open a starter going first, and more with every card seen.", ref = "fig-starters"),
                    ),
                ),
                GuideBook.Section(
                    title = "What one more copy buys",
                    blocks = listOf(
                        Block.Text("Each copy you add raises the chance to see one, but by less each time: the hands it rescues are the hands that had none, and there are fewer of them with every copy."),
                        Block.Chart(kind = "copies", cards = listOf("Mulcharmy Fuwalos")),
                        Block.Caption("Each copy of Mulcharmy Fuwalos rescues fewer hands than the one before.", ref = "fig-copies"),
                        Block.Text("Read [[#fig-copies]] from the left: the step from one copy to two is the largest, and the step from two to three is smaller. Three is as many as a deck may run."),
                    ),
                ),
                GuideBook.Section(
                    title = "How many traps a hand holds",
                    blocks = listOf(
                        Block.Chart(kind = "distribution", role = "Traps"),
                        Block.Text("Most hands hold one or two of the eleven traps. A hand of three is a hand that cannot start: count it as a brick when you choose your ratio."),
                    ),
                ),
                GuideBook.Section(
                    title = "Two things at once",
                    blocks = listOf(
                        Block.Text("A hand that starts and also holds a card for going second is the hand you want in game one. Counting both at once means taking away the hands missing either, then adding back the hands missing both, which were taken away twice."),
                        Block.Formula("P(both) = 1 - P(no a) - P(no b) + P(neither)"),
                        Block.Worked(compute = "both", role = "Starters", other = "Going second", hand = 5),
                    ),
                ),
                GuideBook.Section(
                    title = "Going second sees more",
                    blocks = listOf(Block.Chart(kind = "hand", role = "Starters")),
                ),
                GuideBook.Section(
                    title = "The field, measured",
                    blocks = listOf(
                        Block.Objectives(listOf("Work out the chance to open at least one of any card, by hand.", "Say what one more copy buys, and when it stops being worth a slot.")),
                        Block.Chart(
                            kind = "bars", title = "Games won against each deck (%)", source = "Sample",
                            bars = listOf(
                                Block.Chart.Bar("Maliss", 62.0, 55.0, 69.0),
                                Block.Chart.Bar("Yubel", 48.0, 40.0, 56.0),
                                Block.Chart.Bar("Spell-heavy decks", 71.0),
                            ),
                        ),
                    ),
                ),
            ),
        )
    }

    fun from(g: ReaderGuide, kind: CardKind? = null): GuideBook {
        val traps = g.lines.flatMap { it.endSet }.toSet() + g.roles.filter { it.name.contains("trap", ignoreCase = true) }.flatMap { r -> r.cards.map { it.card } }
        val isMonster: (String) -> Boolean = { name -> kind?.invoke(name)?.let { it == 'M' } ?: (name !in traps && !name.contains("Welcome") && !name.contains("Trap")) }
        val starters = g.roles.firstOrNull()
        val chapters = mutableListOf<GuideBook.Chapter>()

        chapters += GuideBook.Chapter(
            title = "The deck on one page",
            summary = "What it does, how often it starts, what it is made of, and what to check before you pass.",
            sections = listOf(
                GuideBook.Section(
                    title = g.bigIdea.ifBlank { "What the deck does" },
                    blocks = listOfNotNull(
                        Block.Text(g.pitch),
                        starters?.let { Block.Odds(listOf(Block.Odds.Row("Opens a starter", role = it.name)), title = "Going first, five cards") },
                        Block.Cells(),
                    ),
                ),
                GuideBook.Section(title = "Before you pass", blocks = listOf(Block.Checklist(g.checklist))).takeIf { g.checklist.isNotEmpty() },
            ).filterNotNull(),
        )

        if (g.lessons.isNotEmpty()) chapters += GuideBook.Chapter(
            title = "Lessons",
            summary = "The few things that decide games with this deck, each with the number or the picture that proves it.",
            sections = g.lessons.map { l ->
                val picture: Block? = when {
                    l.show == "odds" && starters != null -> {
                        val monsters = starters.cards.filter { isMonster(it.card) }
                        Block.Odds(
                            listOf(
                                Block.Odds.Row("${monsters.sumOf { it.copies }} monsters", cards = monsters.flatMap { c -> List(c.copies) { c.card } }),
                                Block.Odds.Row("${starters.cards.sumOf { it.copies }} with the traps", role = starters.name),
                            ),
                            title = "At least one starter in five cards",
                        )
                    }
                    l.show.startsWith("turn:") -> g.lines.getOrNull(l.show.substringAfter(':').toIntOrNull() ?: 0)?.let { Block.Lanes(it) }
                    l.show.startsWith("line:") -> g.lines.getOrNull(l.show.substringAfter(':').toIntOrNull() ?: 0)?.let { Block.Line(it, frames = false) }
                    l.show == "engine" -> Block.Engine(g.connections)
                    else -> null
                }
                GuideBook.Section(
                    title = l.maxim,
                    blocks = listOfNotNull(Block.Lesson(l.maxim, l.card, l.number, l.numberLabel), picture, Block.Text(l.why, label = "Why").takeIf { l.why.isNotBlank() }),
                )
            },
        )

        chapters += GuideBook.Chapter(
            title = "How it works",
            summary = "How the cards find each other, the plan going first and second, and every card's job.",
            sections = listOfNotNull(
                GuideBook.Section(
                    title = EngineLayout.of(g.connections).let { e -> e.rows.flatten().firstOrNull { it in e.hubs } }?.let { "Every line runs through ${shortName(it, g.deckName)}" } ?: "How the cards find each other",
                    blocks = listOf(
                        Block.Engine(g.connections),
                        Block.Text("The cards that start a turn are in the top row, each a [[starter]]. Each arrow is a card finding the one below it — a [[search]], or a card that Sets or Special Summons another — and the sentences under the graph say which. The cards most arrows run through, like [[Big Welcome Labrynth]] and [[Lady Labrynth of the Silver Castle]], are the ones to protect: know what can [[negate]] them in the Main Phase 1.", label = "Read it"),
                    ),
                ).takeIf { g.connections.isNotEmpty() },
                GuideBook.Section(
                    title = "The plan, first and second",
                    blocks = listOfNotNull(
                        Block.Text(g.goingFirst.mapIndexed { i, s -> "${i + 1}. $s" }.joinToString("\n"), label = "Going first").takeIf { g.goingFirst.isNotEmpty() },
                        Block.Text(g.goingSecond.mapIndexed { i, s -> "${i + 1}. $s" }.joinToString("\n"), label = "Going second").takeIf { g.goingSecond.isNotEmpty() },
                    ),
                ).takeIf { g.goingFirst.isNotEmpty() || g.goingSecond.isNotEmpty() },
            ) + g.roles.map { r -> GuideBook.Section(title = "${r.name}: ${r.cards.sumOf { it.copies }} cards", blocks = listOf(Block.CardNotes(r.cards))) },
        )

        if (g.lines.isNotEmpty()) chapters += GuideBook.Chapter(
            title = "Lines",
            summary = "Every opening worth knowing, step by step, with where it can be stopped and the board after each play.",
            sections = g.lines.map { l -> GuideBook.Section(title = l.name, blocks = listOfNotNull(Block.Text(l.note).takeIf { l.note.isNotBlank() }, Block.Line(l))) },
        )

        if (g.chokePoints.isNotEmpty()) chapters += GuideBook.Chapter(
            title = "Where it breaks",
            summary = "The cards that stop the deck, where they land, and what to do instead.",
            sections = g.chokePoints.map { c ->
                val stoppedAt = g.lines.flatMap { l -> l.steps.filter { c.card in it.stoppedBy }.map { s -> "In ${l.name}: ${s.action} If stopped: ${s.ifStopped}" } }
                GuideBook.Section(
                    title = c.card.ifBlank { "A choke point" },
                    blocks = listOfNotNull(
                        Block.Callout(c.text, kind = "choke", card = c.card),
                        Block.Text(stoppedAt.joinToString("\n"), label = "In the lines").takeIf { stoppedAt.isNotEmpty() },
                    ),
                )
            },
        )

        if (g.siding.isNotEmpty()) chapters += GuideBook.Chapter(
            title = "Matchups",
            summary = "Each deck in the field: what to side, their key card, your plan.",
            sections = g.siding.map { s -> GuideBook.Section(title = "vs ${s.matchup}", blocks = listOf(Block.Ledger(s))) },
        )

        chapters += GuideBook.Chapter(
            title = "Hands",
            summary = "What opening hands look like, and what to do with them.",
            sections = listOf(GuideBook.Section(title = "Three hands from the list", blocks = listOf(Block.Hands()))),
        )

        if (g.tips.isNotEmpty()) chapters += GuideBook.Chapter(
            title = "Tips",
            sections = listOf(GuideBook.Section(title = "Small things that win games", blocks = g.tips.map { Block.Callout(it) })),
        )

        return GuideBook(
            title = g.deckName,
            subtitle = g.subtitle,
            bigIdea = g.bigIdea,
            roles = g.roles,
            chapters = chapters,
            sources = g.sources,
            updatedAt = g.updatedAt,
            notesHash = g.notesHash,
        ).withIds()
    }

    /** "Lady Labrynth of the Silver Castle" as Lady Labrynth, as a tile's label has it. */
    fun shortName(name: String, deck: String): String {
        val at = listOf(" the ", " of ").map { name.indexOf(it) }.filter { it > 0 }.minOrNull()
        var s = if (at != null) name.substring(0, at) else name
        val words = s.split(' ')
        if (words.size >= 2 && words.first().equals(deck, ignoreCase = true)) s = words.drop(1).joinToString(" ")
        return s
    }
}
