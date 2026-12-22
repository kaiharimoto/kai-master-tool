package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.insight.Candidate
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypotheses
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypothesis
import com.kaiharimoto.mastertool.core.ai.brain.insight.Miners
import com.kaiharimoto.mastertool.core.ai.brain.insight.Promotion
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/*
 * R6.4a, `ai-insight`: what the app finds by counting the person's own games and the brain, a finding fixed before it is
 * tested and read only on later games, and the entry the person makes of one their games supported.
 */
internal object ParityAiInsight {
    private val plain = Json { }
    private const val FOX = 900000001
    private const val HERALD = 900000002
    private const val SNARE = 900000003
    private val names = mapOf(FOX to "Ember Fox", HERALD to "Tide Herald", SNARE to "Snare Lover")
    private val name = { c: Int -> names[c] ?: "card $c" }

    private fun game(i: Int, result: String, cards: List<Int> = emptyList(), at: Long = i.toLong(), deck: String? = "deck-1", source: String? = null, by: String? = null, opening: List<Int>? = null) =
        TestGame("g$i", at, deck, "web-2", "Tidal Glass", TestGame.FIRST, result = result, keyCards = cards, source = source, by = by, opening = opening)

    /** [marks]: `L` lost or `W` won with [card], `l` or `w` without it, one a game. */
    private fun games(marks: String, card: Int = FOX, from: Long = 101) = marks.mapIndexed { i, m -> game(i, m.uppercase(), if (m.isUpperCase()) listOf(card, SNARE) else listOf(HERALD), from + i) }
    private fun written(l: List<TestGame>) = plain.encodeToJsonElement(ListSerializer(TestGame.serializer()), l)
    private fun <T> texts(s: kotlinx.serialization.KSerializer<T>, all: List<T>) = all.map { plain.encodeToString(s, it) }
    private fun found(c: List<Candidate>) = texts(Candidate.serializer(), c)

    private val candidate = Candidate("loss:$FOX", Miners.LOSSES, "Games with Ember Fox were lost.", 7, 9, FOX, listOf("g1"))
    private val h1 = Hypothesis("h1", candidate.id, "The Fox loses games.", "More losses with it.", card = FOX, registeredAt = 100, alpha = Hypotheses.alphaFor(0))
    private val supported = h1.copy(status = Hypotheses.SUPPORTED, withLost = 18, withGames = 20, withoutLost = 5, withoutGames = 21, p = 0.00123456, decidedAt = 300)

    fun lane(): ParityLane {
        val a = Asking()
        miners(a)
        hypotheses(a)
        promotion(a)
        return ParityLane("ai-insight", "com.kaiharimoto.mastertool.core.ai.brain.insight: Candidate, Miners, Hypothesis, Hypotheses, Promotion", a.cases)
    }

    private fun miners(a: Asking) {
        val all = listOf(
            game(1, "L"), game(2, "W", source = "person"), game(3, "L", source = "lounge"), game(4, "D"), game(5, "L", source = "ai"), game(6, "L", source = "self"), game(7, "W", source = "ai-vs-ai"), game(8, "L", by = "ai"), game(9, "L", by = "person"), game(10, "L", deck = "deck-2"),
            game(11, "W", deck = null), game(12, "X"), game(13, "L", listOf(FOX, FOX, SNARE)), game(14, "W", listOf(FOX), opening = listOf(HERALD, HERALD)), game(15, "W", listOf(FOX), opening = emptyList()),
        )
        a.ask("which games count", "counted", "games" to written(all), "deck" to "deck-1") { listOf(Miners.counted(all, "deck-1").map { it.id }, all.map { Miners.cardsOf(it).toList() }) }
        val sets = listOf(
            "none" to emptyList(), "seven of nine" to games("LLLLLLLWW" + "wwwwwwwwwwl"), "four of four" to games("LLLL" + "wwww"), "five of five" to games("LLLLL" + "wwwww"), "just under the margin" to games("LLWWWWWWWW" + "llwwwwwwww"),
            "at the margin" to games("LLLWW" + "lwwww" + "llwwwwwwww"), "two cards" to games("LLLLLLWW" + "wwww") + games("LLLLLW", 900000009, 200) + games("wwwwwwwww", from = 300), "drawn and Ai's" to games("LLLLL" + "wwww") + game(90, "D", listOf(FOX)) + game(91, "W", listOf(FOX), by = "ai"),
        )
        for ((n, g) in sets) a.ask("lost with a card: $n", "losses", "games" to written(g), "deck" to "deck-1", "names" to names) { found(Miners.lossesByCard(g, "deck-1", name)) }
        val items = BrainState.entries.mapIndexed { i, s -> BrainItem("p:line-$i", "playbook", "line", "Line $i", emptyList(), s, "why $i", "ai") }
        a.ask("disagreements", "disagreements", "items" to items.map { listOf(it.id, it.title, it.state.word, it.why) }) { found(Miners.disagreements(items)) }
        fun decisions(phase: String, against: String, marks: String) = marks.mapIndexed { i, m -> Miners.Decision(phase, against, when (m) { 'm' -> "MISTAKE"; 'b' -> "BLUNDER"; 'i' -> "INACCURACY"; else -> null }, "$phase$i") }
        val played = listOf(
            "none" to emptyList(), "one cluster" to decisions("Battle Phase", " Tidal Glass ", "mbmbm.......") + decisions("Main Phase 1", "Tidal Glass", "..........m..........."), "four" to decisions("Battle Phase", "Tidal Glass", "mmmm") + decisions("Main Phase 1", "Tidal Glass", "......"),
            "inaccuracies" to decisions("Battle Phase", "Tidal Glass", "iiiiiiii") + decisions("End", "Tidal Glass", "...."), "no phase" to decisions("", "Tidal Glass", "mmmmmm") + decisions("End", " ", "mmmmmm") + decisions("End", "x", "............"),
            "two clusters" to decisions("Main Phase 1", "\u00c9mber \u0130 & Co.", "mmmmmm..") + decisions("End", "--Glass \ud83c\udccf--", "bbbbbbb.") + decisions("Draw", "Glass", "."  + ".".repeat(30)), "many of one duel" to decisions("End", "Glass " + "x".repeat(60), "m".repeat(25)).mapIndexed { i, d -> d.copy(ref = "r${i % 7}") } + decisions("Draw", "Glass", ".".repeat(30)),
            "at the margin" to decisions("End", "Glass", "mmmmm.....") + decisions("Draw", "Glass", "mmmmmmm" + ".".repeat(18)),
        )
        for ((n, d) in played) a.ask("misplays: $n", "misplays", "decisions" to d.map { listOf(it.phase, it.against, it.mark, it.ref) }) { found(Miners.misplays(d)) }
        fun hands(cards: List<Int>, marks: String) = marks.mapIndexed { i, m -> Miners.Hand(cards, m == 'x', "${cards.first()}-${i % 21}") }
        val dealt = listOf(
            "none" to emptyList(), "seven of nine" to hands(listOf(FOX, SNARE), "xxxxxxx..") + hands(listOf(HERALD), "x" + ".".repeat(20)), "four" to hands(listOf(FOX), "xxxx") + hands(listOf(HERALD), "...."), "two copies" to hands(listOf(FOX, FOX), "xxxxx") + hands(listOf(HERALD), "....."),
            "many" to hands(listOf(FOX), "x".repeat(30)) + hands(listOf(SNARE), "xxxxxx.") + hands(listOf(HERALD), ".".repeat(60)),
        )
        for ((n, d) in dealt) a.ask("dead ends: $n", "deadEnds", "hands" to d.map { listOf(it.cards, it.noLine, it.ref) }, "names" to names) { found(Miners.deadEnds(d, name)) }
        val lifts = listOf(Miners.Lift("kind:STARTER", "going first", "Two starters", 4.0, 30), Miners.Lift("group:Traps 0", "going second!", "No traps", -9.5, 41), Miners.Lift("mix", "going first", "A mix", 9.5, 12), Miners.Lift("", "", "", 0.0, 0))
        a.ask("Shootout's lifts", "shootout", "lifts" to lifts.map { listOf(it.key, it.stratum, it.words, it.points, it.trials) }) { found(Miners.shootout(lifts)) }
        a.ask("fixed", "fixed") {
            listOf(Miners.LOSSES, Miners.CONTRADICTED, Miners.MISPLAYS, Miners.DEAD_ENDS, Miners.SHOOTOUT, Miners.MIN_GAMES, Miners.MARGIN, Miners.MIN_MISPLAYS, Hypotheses.LEDGER_RATE, Hypotheses.REGISTERED, Hypotheses.SUPPORTED, Hypotheses.REFUTED, Hypotheses.INCONCLUSIVE, Hypotheses.FAMILY_ALPHA, Hypotheses.NEED, Promotion.KIND, TestGame.LOSS)
        }
    }

    private fun hypotheses(a: Asking) {
        val ids = listOf("deck-1", "", "a/b", "D\u00e9ck")
        a.ask("paths", "paths", "ids" to ids) { ids.map(Hypotheses::path) }
        val stored = listOf(
            Hypotheses.write(listOf(supported, h1)), null, "", " \n", "[]", "{}", "[{broken",
            """[{"id":"h1","candidate":"loss:1","statement":"s","shows":"w","card":1,"registeredAt":5,"alpha":0.025}]""",
            """[{"id":"h1","candidate":"loss:1","statement":"s","shows":"w","card":1,"registeredAt":5,"alpha":0.025,"p":null,"status":"judged","later":{"a":[1]}}]""", """[{"id":"h1"}]""", """[{"id":"h1","candidate":"c","statement":"s","shows":"w","card":1,"registeredAt":5,"alpha":0.1,"need":null}]""",
        )
        for (t in stored + ParityStir.documents("hypotheses", stored.filterNotNull())) a.ask("stored", "stored", "text" to t) { Hypotheses.read(t).let { listOf(it.size, Hypotheses.write(it)) } }
        a.ask("alphas", "alphas", "ks" to listOf(0, 1, 2, 9, 60, 1100)) { listOf(0, 1, 2, 9, 60, 1100).map(Hypotheses::alphaFor) }
        val open = listOf(h1, h1.copy(id = "h2", candidate = "loss:$SNARE", status = Hypotheses.REFUTED), h1.copy(id = "h3", candidate = "loss:$HERALD", status = Hypotheses.INCONCLUSIVE), h1.copy(id = "h4", candidate = "loss:$FOX", status = Hypotheses.REFUTED), supported.copy(id = "h5", candidate = "loss:9"))
        val tries = listOf(null, candidate, candidate.copy(id = "loss:$SNARE"), candidate.copy(id = "loss:$HERALD", card = HERALD), candidate.copy(id = "loss:9"), candidate.copy(id = "new"), candidate.copy(card = 0), candidate.copy(miner = Miners.MISPLAYS))
        for (from in listOf(emptyList(), open)) for ((statement, shows) in listOf("  The Fox loses. " to " More losses. ", "x".repeat(700) to "y".repeat(598) + "\ud83c\udccf and more", " " to "w", "s" to "\n")) {
            a.ask("registered", "register", "all" to Hypotheses.write(from), "candidates" to tries.map { c -> c?.let { plain.encodeToString(Candidate.serializer(), it) } }, "statement" to statement, "shows" to shows, "now" to 900L) {
                tries.map { c -> Hypotheses.register(from, c, statement, shows, 900).fold({ plain.encodeToString(Hypothesis.serializer(), it.last()) }, { it.message }) }
            }
        }
        val runs = listOf(
            "nothing yet" to emptyList(), "too few without" to games("L".repeat(25) + "w".repeat(19)), "too few with" to games("L".repeat(19) + "w".repeat(30)), "supported" to games("L".repeat(18) + "WW" + "lllll" + "w".repeat(16)), "refuted" to games("LL" + "W".repeat(18) + "l".repeat(15) + "w".repeat(5)),
            "inconclusive" to games("L".repeat(10) + "W".repeat(10) + "l".repeat(9) + "w".repeat(11)), "all lost" to games("L".repeat(20) + "l".repeat(20)), "near its share" to games("L".repeat(14) + "W".repeat(6) + "l".repeat(8) + "w".repeat(12)), "lost a little less with it" to games("L".repeat(10) + "W".repeat(10) + "l".repeat(13) + "w".repeat(7)), "lost less with it, near its share" to games("L".repeat(8) + "W".repeat(12) + "l".repeat(14) + "w".repeat(6)),
            "the games that suggested it" to games("L".repeat(18) + "WW" + "lllll" + "w".repeat(16), from = 60), "one at the moment" to games("L".repeat(18) + "WW" + "lllll" + "w".repeat(16), from = 100),
        )
        for ((n, g) in runs) a.ask("judged: $n", "judge", "all" to texts(Hypothesis.serializer(), listOf(h1, h1.copy(id = "h2", alpha = 0.3), h1.copy(id = "h3", need = 25), supported)), "games" to written(g), "deck" to "deck-1", "now" to 900L) {
            Hypotheses.judge(listOf(h1, h1.copy(id = "h2", alpha = 0.3), h1.copy(id = "h3", need = 25), supported), g, "deck-1", 900).map { h -> listOf(plain.encodeToString(Hypothesis.serializer(), h.copy(p = null)), h.p?.let(::Near)) }
        }
        val zs = listOf(listOf(18, 20, 5, 21), listOf(0, 20, 0, 20), listOf(20, 20, 20, 20), listOf(1, 3, 2, 7))
        a.ask("z", "zs", "of" to zs) { zs.map { (k1, n1, k2, n2) -> Hypotheses.z(k1, n1, k2, n2) } }
        a.ask("in words", "words", "all" to texts(Hypothesis.serializer(), listOf(h1, supported)), "names" to names) { listOf(h1, supported).map { Hypotheses.words(it, name) } }
    }

    private fun promotion(a: Asking) {
        val all = listOf(supported, h1, supported.copy(promoted = "principle-9"), supported.copy(promoted = " ", withGames = 19), supported.copy(withoutGames = 19), supported.copy(p = null, statement = " \n said \n"), supported.copy(p = 0.00005, alpha = 0.00015, status = Hypotheses.REFUTED), supported.copy(p = 0.12345, alpha = 1.0))
        val play = ParityAiPlaybook.fox
        a.ask("made an entry", "promote", "all" to texts(Hypothesis.serializer(), all), "book" to ParityAiPlaybook.text(com.kaiharimoto.mastertool.core.ai.playbook.Playbook("d", listOf(play, play.copy(cards = emptyList()))))) {
            all.map { h -> listOf(Promotion.refusal(h), Promotion.ref(h), ParityAiPlaybook.draft(Promotion.draft(h, "Ember Fox"))) + listOf(play, play.copy(cards = emptyList())).map { plain.encodeToString(BrainCheck.serializer(), Promotion.record(it, h, 77)) } }
        }
    }
}
