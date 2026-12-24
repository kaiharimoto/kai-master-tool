package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiDemo
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.eval.AdvisorTrial
import com.kaiharimoto.mastertool.core.ai.eval.CrewTrial
import com.kaiharimoto.mastertool.core.ai.eval.DecklistPictures
import com.kaiharimoto.mastertool.core.ai.eval.EvalItem
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.eval.EvalRun
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.Graded
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.eval.Grading
import com.kaiharimoto.mastertool.core.ai.eval.ItemOutcome
import com.kaiharimoto.mastertool.core.ai.eval.OptimizeBaselines
import com.kaiharimoto.mastertool.core.ai.eval.OptimizeTable
import com.kaiharimoto.mastertool.core.ai.eval.Optimizations
import com.kaiharimoto.mastertool.core.ai.eval.Puzzle
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleBaselines
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleCards
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleGoal
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleReferee
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleSetup
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleSlot
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleSolver
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleTable
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleTurn
import com.kaiharimoto.mastertool.core.ai.eval.Puzzles
import com.kaiharimoto.mastertool.core.ai.eval.TrustWords
import com.kaiharimoto.mastertool.core.ai.proposals.Proposals
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.7a's third lanes: Test scores. `ai-eval`: answers graded and runs kept. `ai-eval-sets`: the built-in sets, the drawn
 * decklists and the demo. `ai-trust`: a score in words. `ai-trials`: two ways of answering read as pairs. `ai-puzzles`: the
 * duel puzzles, their referee, their solver and their tools. `ai-optimize`: the decks with a plant. The sets, the puzzles, the
 * decks and the demo name printed cards in Kotlin's own text: those are held by their length and SHA-256, and a card is
 * asked for by its place. The two model families the advisor's trial names are its own constants. The rest is made up.
 */
internal object ParityEval {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("ai-eval", "com.kaiharimoto.mastertool.core.ai.eval: Grading, EvalRun, EvalLog", grading() + log()),
        ParityLane("ai-eval-sets", "com.kaiharimoto.mastertool.core.ai.eval: EvalSets, DecklistPictures; com.kaiharimoto.mastertool.core.ai.AiDemo", sets()),
        ParityLane("ai-trust", "com.kaiharimoto.mastertool.core.ai.eval.TrustWords", trust()),
        ParityLane("ai-trials", "com.kaiharimoto.mastertool.core.ai.eval: AdvisorTrial, CrewTrial", trials()),
        ParityLane("ai-puzzles", "com.kaiharimoto.mastertool.core.ai.eval: Puzzles, PuzzleReferee, PuzzleTable, PuzzleSolver, PuzzleBaselines", puzzles()),
        ParityLane("ai-optimize", "com.kaiharimoto.mastertool.core.ai.eval: Optimizations, OptimizeTable, OptimizeBaselines", optimize()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")

    /** Answers in words, but for those that hold a logarithm's number, held near. */
    private fun nearly(all: List<Any?>) = JsonArray(all.map { it as? JsonObject ?: p(it) })
    private fun opt(s: String): String? = s.takeIf { it != "-" }
    private fun clean(t: String): String = t.encodeToByteArray().decodeToString()

    /** A text that names printed cards, by its length and its SHA-256. */
    private fun held(t: String): String = "${t.length} ${sha(t)}"
    private fun said(g: Graded): String = "${g.pass} ${clean(g.read)}"
    private fun heldGrade(g: Graded): String = "${g.pass} ${held(g.read)}"

    // ---- Answers graded ----------------------------------------------------------------------------------------------

    /** A grader in words: its kind, then what it holds. */
    private fun grader(w: List<String>): Grader = when (w[0]) {
        "percent" -> Grader.Percent(w[1].toDouble(), w[2].toInt())
        "yes", "no" -> Grader.YesNo(w[0] == "yes")
        "number" -> Grader.Number(w[1].toInt())
        "decklist" -> Grader.Decklist(w.drop(1).chunked(2).associate { (n, k) -> n to k.toInt() })
        "planted" -> Grader.Planted(w[1] == "true", w.drop(2))
        "puzzle" -> Grader.Puzzle(w[1])
        else -> Grader.Optimize(w[1])
    }

    private fun grading(): List<ParityCase> = buildList {
        fun grade(name: String, by: List<List<String>>, answers: List<String>) {
            for ((i, some) in answers.chunked(60).withIndex()) {
                // A count past an Int makes Kotlin throw, so such an answer is not asked.
                val asked = some.filter { a -> by.all { g -> runCatching { Grading.grade(grader(g), a) }.isSuccess } }
                add(case("$name, $i", "grade", "by" to steps(by), "answers" to words(asked), expect = words(asked.flatMap { a -> listOf(clean(Grading.answerLine(a))) + by.map { said(Grading.grade(grader(it), a)) } })))
            }
        }
        val percents = listOf(listOf("percent", "0.7417", "1"), listOf("percent", "0.7417", "0"), listOf("percent", "0.0", "2"), listOf("percent", "1.0", "1"), listOf("percent", "0.12345", "3"), listOf("percent", "0.125", "1"), listOf("percent", "0.005", "0"))
        val shares = listOf(
            "ANSWER: 74.2%", "answer: 74.1 %", "Answer 74.17%", "ANSWER: 74.3%", "ANSWER: 74.12%", "ANSWER: 74.11%", "ANSWER: about 0.742", "ANSWER: 74", "74.2%", "It is 74.2%, not 80%", "ANSWER: 80% or 74.2%", "ANSWER: 3 out of 4", "ANSWER: 74.2% (3 in 4)", "ANSWER: 0.742 (74.0%)", "ANSWER:", "", "nothing here", "ANSWER: 100%", "ANSWER: 0%", "ANSWER: 12.345%", "ANSWER: 12.5%", "ANSWER: 12.4%", "ANSWER: 1%", "ANSWER: 0.5%",
            "74.2%\nANSWER: 10%\n", "ANSWER: 10%\nANSWER: 74.2%", "  Answer: 74.2%  \nThat is all.", "ANSWERED: 74.2%", "The ANSWER: 74.2%", "ANSWER: 74.2%: exactly", "\u00c4NSWER: 74.2%", "ANSWER: " + "\ud835\udd52".repeat(40), "ANSWER: 74.2%\r\nmore", "an\u017fwer: 74.2%", "ANSWE: 74.2%, not 80%", "ANSWER: 80%\nANSWE: 74.2%", "ANSWER: 1 in 2, or 3 in 4", "ANSWER: 3 out of 4 or 1 out of 2",
        )
        val pieces = listOf("ANSWER:", "answer", ":", " ", "\n", "74.2%", "74", "%", ".", "yes", "no", "50", "-", "0.742", "x", "1 in 2", "3 ", "Pond Newt")
        grade("a share", percents, shares + ParityStir.texts("a share answered", shares, pieces))
        val yes = listOf("ANSWER: yes", "ANSWER: No.", "ANSWER: YES, no doubt", "ANSWER: nope", "yes", "I say no.\nAnd yes", "ANSWER: eyes", "ANSWER: yes_no", "ANSWER: y\u00e9s no", "ANSWER: \u00e9no", "ANSWER: no\u0301", "", "ANSWER:", "answer - yes", "ANSWER: maybe\nyes", "ANSWER: y e s " + "z".repeat(80))
        grade("yes or no", listOf(listOf("yes"), listOf("no")), yes + ParityStir.texts("a yes or a no", yes, pieces))
        val whole = listOf("ANSWER: 50", "ANSWER: 50.0", "ANSWER: 50.5", "ANSWER: 50 points of 100", "ANSWER: -50", "of 100, 50", "50 of 100", "ANSWER: 1.2.3", "ANSWER: v50", "ANSWER: 3.50", "ANSWER: fifty", "", "ANSWER: 0", "ANSWER: \uff15\uff10", "x\nanswer 7\n50", "ANSWER: 99999999999999999999", "ANSWER: 50.", "it is 1.2.3", "50 and 7.7.0", "ANSWER: " + "no such thing ".repeat(9))
        grade("a whole number", listOf(listOf("number", "50"), listOf("number", "0"), listOf("number", "-50"), listOf("number", "7")), whole + ParityStir.texts("a number answered", whole, pieces))
        val lists = listOf(listOf("decklist", "Pond Newt", "3", "Reed \"C\"", "1"), listOf("decklist"), listOf("decklist", "Pond Newt", "1", "pond-newt", "2"))
        val rows = listOf(
            "ANSWER:\n3 Pond Newt\n1 Reed \"C\"", "ANSWER:\n3x pond newt\nReed C x1", "ANSWER:\n- 3 \u00d7 POND  NEWT\n* Reed (C) \u00d7 1", "ANSWER:\n\u2022 2 Pond Newt\n1 Pond Newt\n1 Reed C", "ANSWER:\n2 Pond Newt\n1 Reed C", "ANSWER:\n3 Pond Newt\n1 Reed C\n1 Marsh", "ANSWER: 3 Pond Newt", "3 Pond Newt\n1 Reed C", "ANSWER:", "", "ANSWER:\n3Pond Newt\n1 Reed C", "ANSWER:\n3 x Pond Newt\n1 X Reed C", "ANSWER:\n3 Pond Newt x3\n1 Reed C",
            "ANSWER:\n3 !!!\n1 Reed C\n3 Pond Newt", "ANSWER: x\nANSWER:\n3 Pond Newt\n1 Reed C", "answer:\n3 Pond Newt\n1 Reed C", "ANSWER:\nPond Newt 3\nReed C 1", "ANSWER:\n\t3\tPond Newt\t\r\n1 Reed C\r", "ANSWER:\n03 Pond Newt\n1 Reed \uff23", "ANSWER:\n3 P\u00f6nd Newt\n1 Reed C", "ANSWER:\n2147483647 Pond Newt\n2147483647 Pond Newt\n5 Pond Newt\n1 Reed C", "ANSWER:\n9 Marsh\nANSWER:\n3 Pond Newt\n1 Reed C", "ANSWER:\n3\u00d7 Pond Newt\n1\u00d7 Reed C", "ANSWER:\nx x3\nxx 3", "ANSWER:\n3 x\n1 \ud835\udd52", "ANSWER:\n* 3 Pond Newt\n* 1 Reed C", "ANSWER:\n+ 3 Pond Newt\n1 Reed C", "ANSWER:\n3 Pond Newt\nReed Cx1", "ANSWER:\n3 Pond Newt\nReed C x", "ANSWER:\nPond Newt x12\nReed C X1", "ANSWER:\n3 X Pond Newt\nReed C X 1", "ANSWER:\nand 3 Pond Newt\n1 Reed C",
        )
        grade("a decklist", lists, rows + ParityStir.texts("a decklist answered", rows, listOf("\n", "3 ", " x3", "\u00d7", "x", "- ", "* ", "Pond Newt", "Reed C", "ANSWER:", " ", "\t", "1", "\u2022")))
        grade("graded elsewhere", listOf(listOf("planted", "true"), listOf("puzzle", "p"), listOf("optimize", "o")), listOf("ANSWER: yes"))
        val names = listOf("", "Reed \"C\"", "reed c", "CAF\u00c9 5", "\u0130x", "\ud835\udd52a", "\u00bd", "\u0661", "a_b", "\u01c5")
        add(case("names compared", "key", "of" to words(names), expect = words(names.map { Grading.key(it) })))

        val r = SplitMix(67_501)
        val claims = List(80) { List(r.below(4)) { listOf(listOf("The Newt is Level 3.", "It opens 81.5% of the time.", "x", "", "long ".repeat(40))[r.below(5)], listOf("", "It is LEVEL 4.", "74.2%")[r.below(3)], listOf("WRONG", "WRONG", "OK", "UNSURE")[r.below(4)]) } }
        val asked = claims.map { c -> Triple(c, r.below(2) == 0, listOf(emptyList(), listOf("level"), listOf("81.5", "Level 4"), listOf("nothing"), listOf(""))[r.below(5)]) }
        for ((i, t) in asked.withIndex()) {
            val (c, mistaken, about) = t
            add(case("a planted answer checked $i", "planted", "claims" to steps(c), "mistaken" to p(mistaken), "about" to words(about),
                expect = words(listOf(said(Grading.planted(Grader.Planted(mistaken, about), c.map { FactCheck.Claim(it[0], FactCheck.Verdict.valueOf(it[2]), it[1]) }))))))
        }
    }

    // ---- Runs kept ---------------------------------------------------------------------------------------------------

    private fun runs(r: SplitMix, n: Int): List<EvalRun> = List(n) { i ->
        EvalRun(listOf("hand-odds", "rulings", "mine")[r.below(3)], "c1", listOf("", "m1")[r.below(2)], r.below(40).toLong(), 1 + r.below(3), List(r.below(5)) { k -> ItemOutcome("i$k", r.below(3), r.below(3), r.below(2) == 0, listOf("", "caf\u00e9 \"x\"")[r.below(2)], "a", r.below(900).toLong()) }, i.toLong(), 2L * i, r.below(4) == 0)
    }

    private fun kept(t: String?): List<String> {
        val all = EvalLog.read(t)
        return all.map { "${it.set} ${it.at} ${it.passAt1} ${it.passAll}" } + EvalLog.latest(all).map { (s, x) -> "$s ${x.tokensIn} ${x.at}" } + clean(EvalLog.write(all))
    }

    private fun log(): List<ParityCase> = buildList {
        val r = SplitMix(67_502)
        val whole = List(12) { EvalLog.write(runs(r, it)) } + EvalLog.write(runs(r, 70))
        val odd = listOf(
            "", " ", "no", "[]", "{}", "null", """[{"set":"a","connection":"c"}]""", """[{"set":"a"}]""", """[{"set":"a","connection":"c","tries":null,"items":null,"model":null}]""", """[{set:a,connection:c,later:{"x":1},items:[{id:i,passes:1,tries:1,new:2}]}]""", """[{"set":"a","connection":"c","items":[{"id":"i"}]}]""", """[{"set":"a","connection":"c","at":"7","items":[{"id":"i","passes":"2","tries":2,"firstPass":"true"}]}]""",
            """[{"set":"a","connection":"c","at":5},{"set":"b","connection":"c","at":5},{"set":"a","connection":"c","at":5,"tokensIn":1},{"set":"a","connection":"c","at":9,"tokensIn":2},{"set":"a","connection":"c","at":7,"tokensIn":3}]""", """[{"set":"a","connection":"c","at":-9223372036854775808}]""", """{"set":"a","connection":"c"}""", List(53) { """{"set":"a$it","connection":"c","at":${it * 7 % 53}}""" }.joinToString(",", "[", "]"),
        )
        for ((i, t) in (odd + whole + ParityStir.documents("a log of runs", whole.drop(1).take(6))).withIndex()) add(case("a log $i", "log", "text" to p(t), expect = words(kept(t))))
        val names = listOf("anthropic", "a/b c", "", "x".repeat(100), "caf\u00e9:1")
        add(case("where a log is kept", "log-name", "of" to words(names), expect = words(names.map { EvalLog.path(it) } + EvalLog.KEEP + kept(null))))
    }

    // ---- The sets ----------------------------------------------------------------------------------------------------

    private fun key(g: Grader): String = when (g) {
        is Grader.Percent -> "percent ${g.expected} ${g.decimals}"
        is Grader.YesNo -> "yes-no ${g.expected}"
        is Grader.Number -> "number ${g.expected}"
        is Grader.Decklist -> "decklist " + held(g.expected.entries.joinToString("\n") { "${it.value} ${it.key}" })
        is Grader.Planted -> "planted ${g.hasError} " + held(g.about.joinToString("\n"))
        is Grader.Puzzle -> "puzzle ${g.id}"
        is Grader.Optimize -> "optimize ${g.id}"
    }

    private fun sets(): List<ParityCase> = buildList {
        for (s in EvalSets.all) add(case("the set ${s.id}", "set", "id" to p(s.id), expect = words(
            listOf(s.id, s.title, s.about, s.checker, s.regression) + s.items.map { i -> "${i.id} ${held(i.prompt)} ${key(i.grader)} ${held(i.source)} ${i.picture?.look}" })))
        add(case("no such set", "set", "id" to p("nothing"), expect = words(listOf(EvalSets.byId("nothing")))))
        add(case("what the sets are asked under", "own", expect = words(listOf(held(EvalSets.INSTRUCTIONS), EvalSets.CARD_TRUTH_READ) + EvalSets.all.map { it.id })))
        add(case("the drawn decklists", "pictures", expect = words(DecklistPictures.all.map { p -> "${p.look} ${held(p.title)} ${p.sections.map { "${it.name} ${it.rows.size}" }} ${held(p.sections.joinToString("\n") { s -> s.rows.joinToString("\n") { "${it.first} ${it.second}" } })} ${p.expected.size}" })))
        add(case("the demo", "demo", expect = words(AiDemo.scenes.flatMap { s -> listOf(s.title, s.caption, s.person, s.reply).map(::held) + held(s.activity.joinToString("\n")) + s.activity.size })))
    }

    // ---- A score in words --------------------------------------------------------------------------------------------

    /** A set of `kind` (its flags and its id), its items ending in `!` those with a planted mistake. */
    private fun made(kind: String, items: List<String>) = EvalSet(kind.substringAfter(' '), "T", "a", items.map { EvalItem(it, "q", if (it.endsWith("!")) Grader.Planted(true) else if (it.endsWith("?")) Grader.Planted(false) else Grader.YesNo(true)) }, checker = "c" in kind.substringBefore(' '), regression = "r" in kind.substringBefore(' '))
    private fun ran(tries: Int, early: Boolean, items: List<List<String>>) = EvalRun("s", "c", tries = tries, stoppedEarly = early, items = items.map { (i, passes, of, first) -> ItemOutcome(i, passes.toInt(), of.toInt(), first == "true") })

    private fun trust(): List<ParityCase> = buildList {
        val r = SplitMix(67_503)
        val kinds = listOf("- rulings", "r hand-odds", "c planted-errors", "- puzzles", "- optimization", "rc x", "r puzzles")
        for (i in 0 until 160) {
            val kind = kinds[i % kinds.size]
            val n = if (i % 23 == 0) 0 else 1 + r.below(30)
            val items = List(n) { k -> "i$k" + if (kind[0] == 'c' || kind[1] == 'c') listOf("!", "?")[k % 2] else "" }
            // Near a bar as often as far from it.
            val miss = listOf(0, 1, 2, 3, n / 5, n / 3, n)[r.below(7)]
            fun outcomes(miss: Int) = items.mapIndexed { k, id -> val first = k * 7 % n >= miss; listOf(id, if (first && r.below(6) > 0) "2" else "1", "2", "$first") }.let { if (r.below(6) == 0) it.dropLast(1) + it.take(1).map { (id, passes, of, first) -> listOf(id, passes, of, "${first != "true"}") } else it }
            val run = outcomes(miss)
            val before = outcomes(r.below(n + 1))
            val (tries, early, greedy) = Triple(1 + r.below(2), r.below(9) == 0, r.below(n + 2))
            val set = made(kind, items)
            val now = ran(tries, early, run)
            val was = ran(1, r.below(9) == 0, before)
            add(case("a verdict $i", "verdict", "kind" to p(kind), "items" to words(items), "run" to steps(run), "before" to steps(before), "tries" to p(tries), "early" to words(listOf(early, was.stoppedEarly)), "greedy" to p(greedy),
                expect = words(listOf(TrustWords.verdict(set, now)?.words, TrustWords.verdict(set, now, greedy)?.words, TrustWords.share(set, now), TrustWords.checker(set, now).let { "${it.caught} ${it.planted} ${it.alarms} ${it.clean}" }, TrustWords.regressed(set, was, now), TrustWords.regressed(set, null, now), TrustWords.barsWords(set), TrustWords.bars(set).let { "${it.rely} ${it.check}" }))))
        }
        // Just at a bar, and just under it.
        for (kind in kinds) for (n in listOf(8, 10, 20, 40)) for (miss in 0..n / 4) {
            val items = List(n) { k -> "i$k" + if ('c' in kind.substringBefore(' ')) listOf("!", "?")[k % 2] else "" }
            for (by in listOf(1, 2)) {
                // By ones, or every mistake missed on the same kind of answer.
                val run = items.mapIndexed { k, id -> val first = if (by == 1) k >= miss else k / 2 >= miss || k % 2 == 0; listOf(id, "${if (first) 1 else 0}", "1", "$first") }
                val before = items.map { listOf(it, "1", "1", "true") }
                val (set, now) = made(kind, items) to ran(1, false, run)
                for (partly in listOf(false, true)) {
                    val was = ran(1, partly, before)
                    add(case("$kind, $miss of $n missed by $by${if (partly) ", after a part" else ""}", "verdict", "kind" to p(kind), "items" to words(items), "run" to steps(run), "before" to steps(before), "tries" to p(1), "early" to words(listOf(false, partly)), "greedy" to p(n - miss),
                        expect = words(listOf(TrustWords.verdict(set, now)?.words, TrustWords.verdict(set, now, n - miss)?.words, TrustWords.share(set, now), TrustWords.checker(set, now).let { "${it.caught} ${it.planted} ${it.alarms} ${it.clean}" }, TrustWords.regressed(set, was, now), TrustWords.regressed(set, null, now), TrustWords.barsWords(set), TrustWords.bars(set).let { "${it.rely} ${it.check}" }))))
                }
            }
        }
        add(case("the bars", "bars", expect = words(listOf(TrustWords.ANSWERS, TrustWords.CHECKER, TrustWords.PUZZLES, TrustWords.REGRESSION).map { "${it.rely} ${it.check}" } + TrustWords.ALARMS_RELY + TrustWords.ALARMS_CHECK + TrustWords.Verdict.entries.map { it.words } + listOf(0, 1, 2, 5).map { TrustWords.precision(it) })))
        val prompts = listOf(
            "", "\n \n  A question?  \nmore", "short", "a word ".repeat(20), "x".repeat(100), "x".repeat(89), "x".repeat(90), "x".repeat(91), "a ".repeat(45), "a ".repeat(46), "What does [[Pond Newt]] do when it is summoned beside [[Reed Heron, the Long Name of the Marsh]] in a duel?", "[[${"n".repeat(100)}]] after", "x ".repeat(30) + "[[${"n".repeat(60)}]]", "ab ".repeat(25) + "[[Newt]] and [[Heron of the Reeds]]", "one, two; three: four (five \u2014 six ${"seven ".repeat(20)}",
            "\ud835\udd52".repeat(60), "a ${"\ud835\udd52".repeat(60)}", "word ".repeat(9) + "[[Reed", "z".repeat(50) + " " + "z".repeat(50), "z".repeat(44) + " " + "z".repeat(50), "y [[" + "z".repeat(95), "caf\u00e9, ".repeat(16), "ab ".repeat(25) + "[[Newt]] " + "x".repeat(30), "The question of the day is about([[${"n".repeat(80)}]] again", "word ".repeat(15) + "\u2014 " + "q".repeat(40),
            "xxx[[${"n".repeat(84)}]]yy", "xxx[[${"n".repeat(85)}]]yy", "xxx[[${"n".repeat(83)}]]yy", *listOf(',', ';', ':', '(', '\u2014', '.').map { "a".repeat(14) + " bb$it " + "z".repeat(90) }.toTypedArray(),
        )
        val reads = listOf("74.5% (expected 74.2%)", "no (expected yes)", " 7 (expected 8) ", "missed (3 other claims marked wrong)", "a (expected b) (expected c)", "(expected x)", " (expected 5)", "a (expected )", "x\ny (expected z)", "")
        val graders = listOf(listOf("percent", "0.5", "1"), listOf("percent", "0.5", "0"), listOf("percent", "0.5", "3"), listOf("yes"), listOf("-"))
        val more = ParityStir.texts("a question's gist", prompts, listOf(" ", "[[", "]]", "\n", "word", ", ", "(", "\u2014", "\ud835\udd52", "a long run of words "))
        for ((i, some) in (prompts + more).chunked(60).withIndex()) add(case("the gist $i", "gist", "of" to words(some), "most" to words(listOf(90, 20, 3)), expect = words(some.flatMap { t -> listOf(90, 20, 3).map { clean(TrustWords.gist(t, it)) } })))
        val missed = reads.flatMap { t -> graders.map { g -> listOf(t) + g } }
        add(case("what was missed", "miss", "of" to steps(missed), expect = words(missed.map { w -> TrustWords.miss(if (w[1] == "-") null else EvalItem("i", "Is it so?", grader(w.drop(1))), ItemOutcome("i9", 0, 1, read = w[0])).let { "${it.id} ${it.question} ${it.verdict}" } })))
    }

    // ---- Two ways read as pairs --------------------------------------------------------------------------------------

    /** The two arms' chance, said in thousandths, is no half of one: such a word turns on the last digit each system gives. */
    private fun clear(x: List<ItemOutcome>, y: List<ItemOutcome>): Boolean {
        val at = AdvisorTrial.read(AdvisorTrial.Arm("a", x, null), AdvisorTrial.Arm("b", y, null)).p * 1000
        return kotlin.math.abs(at - kotlin.math.floor(at) - 0.5) > 1e-6
    }

    private fun trials(): List<ParityCase> = buildList {
        val r = SplitMix(67_504)
        fun arm(n: Int, rate: Int) = List(n) { k -> ItemOutcome(if (r.below(20) == 0) "x$k" else if (r.below(12) == 0) "i0" else "i$k", 1, 1, r.below(100) < rate) }
        val pairs = listOf(emptyList<ItemOutcome>() to emptyList(), arm(1, 100) to arm(1, 0), arm(30, 100) to arm(30, 10), arm(30, 0) to arm(30, 95), arm(8, 60) to emptyList()) +
            generateSequence { arm(1 + r.below(40), r.below(101)) to arm(1 + r.below(40), r.below(101)) }.filter { (x, y) -> clear(x, y) }.take(60)
        for ((i, both) in pairs.withIndex()) {
            val dollars = List(2) { listOf(null, 0.0, 0.004, 1.25, 31.5)[r.below(5)] }
            val (asked, over, overB) = Triple(r.below(50), r.below(5), r.below(5))
            val a = AdvisorTrial.read(AdvisorTrial.Arm("a", both.first, dollars[0], asked), AdvisorTrial.Arm("b", both.second, dollars[1]))
            val c = CrewTrial.read(CrewTrial.Arm("a", both.first, dollars[0], 5, asked, over), CrewTrial.Arm("b", both.second, dollars[1], 5, 0, overB))
            add(case("two arms $i", "read", "first" to steps(both.first.map { listOf(it.id, it.firstPass) }), "second" to steps(both.second.map { listOf(it.id, it.firstPass) }), "dollars" to words(dollars.map { it ?: "-" }), "asked" to words(listOf(asked, over, overB)),
                expect = nearly(listOf(a.n, a.passAdvised, a.passAlone, a.rangeAdvised, a.rangeAlone, a.onlyAdvised, a.onlyAlone, ParityWorldPages.near(a.p), a.perPassAdvised, a.perPassAlone, a.consults, a.unpaired, a.call.ordinal, c.call.ordinal, "${c.overCrew} ${c.overLoop}") + a.words("The advised", "the other") + c.words())))
        }
        val spent = listOf(0L, 119_999, 120_000, 120_001, 1_234_567)
        val o = ItemOutcome("i", 2, 3, true, "\ud835\udd52".repeat(90), "a", 9)
        add(case("held to the budget", "held", "read" to p(o.read), "spent" to words(spent), expect = words(spent.map { clean("${CrewTrial.held(o, it)}") })))
        val usages = listOf(listOf(1L, 2, 3, 4), listOf(0L, 0, 0, 0), listOf(Long.MAX_VALUE, 1, 0, 0))
        add(case("its own words", "own", "usage" to steps(usages), expect = words(
            listOf(AdvisorTrial.ENV, AdvisorTrial.EXECUTOR, AdvisorTrial.ADVISOR, AdvisorTrial.ALONE, AdvisorTrial.ALPHA, AdvisorTrial.SETS, CrewTrial.BUDGET, CrewTrial.SCOUTS, CrewTrial.ALPHA, CrewTrial.SETS, CrewTrial.SPEC.let { "${it.name} ${it.description} ${it.schema} ${it.group} ${it.destructive} ${it.phase}" }) + usages.map { (a, b, c, d) -> CrewTrial.tokens(Usage(a, b, c, d)) })))
    }

    // ---- The duel puzzles --------------------------------------------------------------------------------------------

    private fun turn(t: PuzzleTurn) = "${t.normalUsed} ${t.summoned.sorted()} ${t.changed.sorted()} ${t.attacked.sorted()} ${t.tributes} ${t.moves}"

    /** Ops played one call at a time, and how the table stands after them. */
    private fun played(id: String, calls: List<String>): List<String>? = runCatching {
        val t = PuzzleTable(Puzzles.byId(id)!!)
        val each = calls.map { c -> t.play(listOf(c)).map { "${it.ok} ${held(it.line + "\n" + it.said)}" }.toString() }
        each + listOf(t.lines.size, turn(t.turn), heldGrade(t.grade()), held(t.brief()), held(t.menu()), t.moves(t.position()).map { (op, next) -> "$op ${turn(next.turn)}" }, held(DuelCodec.encode(t.game.record("x"))))
            .map { "$it" }
    }.getOrNull()

    private val ops = listOf("bp", "m2", "s h1", "s h2", "s h1 m2", "s h1 m1", "s h2 m3", "s m1", "s m2", "e h1", "e h2 m2", "e m1", "a h1", "a h2", "a h1 s3", "a h1 h2", "g m1", "g m2", "g m3", "g h1", "g om1", "b m1", "p m1", "p m2", "p om1", "a m1 om1", "a m1 om2", "a m2 om1", "a m2 direct", "a m1 direct", "a m3 direct", "a m3 om3", "a om1 m1", "a h1 om1", "s h1; bp", "bp; a m1 direct; a m2 direct", ";", "end", "ep", "mp", "dp", "sp", "draw", "lp -500", "lp them -8000", "chat hello", "note this", "undo", "h m1", "sp h1", "ss h1", "nonsense", "", "s", "s h9", "a", "?", "gy1", "pass", "resolve", "coin", "s oh1", "s h1 om1", "s h1 e1", "z m1", "r h1", "token", "propose bp")

    private fun line(all: List<DuelAction>) = all.joinToString(",", "[", "]") { DuelCodec.json.encodeToString(DuelAction.serializer(), it) }

    /** Moves put to the referee as they are, on tables a typed line cannot lead to: another's turn or cards, a zone that is taken, any phase. */
    private fun refereed(r: SplitMix, id: String, name: String): ParityCase {
        val whole = Puzzles.start(Puzzles.byId(id)!!).state
        val field = whole.cards.keys.filter { u -> (whole.placeOf(u) as? Place.Pile)?.kind.let { it != PileKind.DECK } }
        val ours = field.filter { whole.cards.getValue(it).controller == 0 }
        fun one(of: List<Int>) = of[r.below(of.size)]
        fun some(): Set<Int> = if (r.below(3) > 0) emptySet() else setOf(one(field), one(field))
        val phase = listOf(DuelPhase.MAIN1, DuelPhase.MAIN1, DuelPhase.BATTLE, DuelPhase.BATTLE, DuelPhase.MAIN2, DuelPhase.entries[r.below(DuelPhase.entries.size)])[r.below(6)]
        val active = if (r.below(12) == 0) 1 else 0
        val seat = if (r.below(12) == 0) 1 else 0
        // Some of theirs turned face-down, some of anybody's in Defense Position.
        val laid = field.filter { whole.placeOf(it) is Place.Zone }
        val decks = whole.cards.keys.filterNot { it in field }.groupBy { whole.cards.getValue(it).controller }.values.flatMap { it.take(2) }
        val asked = if (laid.isEmpty()) emptyList() else List(r.below(6)) { i ->
            when { i == 0 && r.below(2) == 0 -> DuelAction.Draw(r.below(2)); i == 1 && r.below(2) == 0 -> DuelAction.Move(one(ours), Place.Pile(r.below(2), if (r.below(2) == 0) PileKind.GY else PileKind.HAND)); r.below(4) == 0 -> one(laid).let { DuelAction.Attack(whole.cards.getValue(it).controller, it) }; else -> DuelAction.Position(one(laid), CardPosition.entries[r.below(CardPosition.entries.size)]) }
        }
        // What the table itself refuses is left out.
        val turned = asked.fold(emptyList<DuelAction>()) { made, a -> (made + a).takeIf { DuelRules.applyAll(whole, it).first != null } ?: made }
        val s = DuelRules.applyAll(whole, turned).first!!.copy(phase = phase, active = active)
        val turn = PuzzleTurn(r.below(3) == 0, some(), some(), some(), listOf(0, 0, 0, 1, 2)[r.below(5)], if (r.below(15) == 0) 30 else r.below(3))
        fun zone() = Place.Zone(if (r.below(6) == 0) 1 else 0, listOf(ZoneKind.MONSTER, ZoneKind.MONSTER, ZoneKind.MONSTER, ZoneKind.SPELL, ZoneKind.SPELL, ZoneKind.FIELD, ZoneKind.EMZ)[r.below(7)], r.below(5))
        fun card() = if (r.below(12) == 0) 999 else if (r.below(8) == 0) one(decks) else if (r.below(5) == 0) one(field) else one(ours)
        fun move(): DuelAction = when (r.below(16)) {
            in 0..3 -> DuelAction.Move(card(), zone(), listOf(null, CardPosition.FACE_UP_ATK, CardPosition.FACE_DOWN_DEF)[r.below(3)], listOf("normal", "normal", "set", "special", null)[r.below(5)], over = r.below(5) == 0)
            4, 5 -> DuelAction.Move(card(), zone(), CardPosition.FACE_UP_ATK, "activate")
            6, 7 -> DuelAction.Move(card(), Place.Pile(if (r.below(6) == 0) 1 else 0, listOf(PileKind.GY, PileKind.GY, PileKind.GY, PileKind.HAND, PileKind.BANISHED)[r.below(5)]), how = listOf(null, "tribute", "special")[r.below(3)])
            in 8..10 -> DuelAction.Position(card(), CardPosition.entries[r.below(CardPosition.entries.size)])
            in 11..13 -> DuelAction.Attack(if (r.below(8) == 0) 1 else 0, card(), listOf(null, one(field), one(field), one(field), 999)[r.below(5)])
            14 -> DuelAction.Phase(DuelPhase.entries[r.below(DuelPhase.entries.size)])
            else -> listOf(DuelAction.EndTurn, DuelAction.Lp(1, -500), DuelAction.Draw(0), DuelAction.ChainAdd(0, card()), DuelAction.Target(0, card(), listOf(card())))[r.below(5)]
        }
        fun many(): List<DuelAction> = move().let { m ->
            when (r.below(9)) { 0 -> listOf(m, move()); 1 -> listOf(DuelAction.Target(0, card(), listOf(card())), m); 2 -> listOf(m, DuelAction.ChainAdd(0, (m as? DuelAction.Move)?.uid)); 3 -> listOf(m, DuelAction.ChainAdd(0, card())); else -> listOf(m) }
        }
        // Every card laid, held or on top of a Deck put where a card of the hand may go, then some made up.
        val each = (ours + decks).flatMap { u ->
            listOf(Place.Zone(0, ZoneKind.SPELL, 2) to "activate", Place.Zone(0, ZoneKind.MONSTER, 4) to "normal", Place.Zone(0, ZoneKind.MONSTER, 0) to "set").map { (to, how) -> listOf(DuelAction.Move(u, to, CardPosition.FACE_UP_ATK, how)) } +
                listOf(listOf(DuelAction.Move(u, Place.Zone(0, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK, "normal", over = true)))
        }
        val asks = each + laid.flatMap { u -> listOf(DuelAction.Move(u, Place.Pile(0, PileKind.GY)), DuelAction.Attack(0, u, laid.first { it != u || laid.size == 1 }), DuelAction.Attack(0, u)) }.map { listOf(it) } + List(40) { many() }
        val budget = 20
        return case(name, "referee", "id" to p(id), "phase" to p(phase.name), "active" to p(active), "seat" to p(seat), "turned" to p(line(turned)), "used" to p(turn.normalUsed), "sets" to steps(listOf(turn.summoned.toList(), turn.changed.toList(), turn.attacked.toList())),
            "tributes" to p(turn.tributes), "moves" to p(turn.moves), "budget" to p(budget), "asks" to words(asks.map(::line)),
            expect = words(asks.map { a ->
                runCatching { PuzzleReferee.admit(s, turn, seat, a, PuzzleCards.catalog, budget) }.fold({ v ->
                    when (v) { is PuzzleReferee.Verdict.Refuse -> "no ${held(v.why)}"; is PuzzleReferee.Verdict.Admit -> "yes ${held(line(v.actions))} ${turn(v.turn)} ${v.fx.size}" }
                }, { "thrown" })
            }))
    }

    /**
     * A table no puzzle lays out: whom the player that only attacks attacks and in what order, read off both life points and
     * what still stands, and what each op says that reaches for a card of theirs. A card is its place in the puzzles' own list.
     */
    private fun made(name: String, hand: List<Int>, yours: List<Pair<Int, CardPosition>>, theirs: List<Pair<Int, CardPosition>>, reach: List<String> = emptyList()): ParityCase {
        val codes = PuzzleCards.info.keys.toList()
        fun slots(of: List<Pair<Int, CardPosition>>) = of.mapIndexed { i, (k, pos) -> PuzzleSlot(codes[k], i, pos) }
        val goal = PuzzleGoal.All(listOf(PuzzleGoal.TheirLp(0), PuzzleGoal.YourLp(8000), PuzzleGoal.TheirFieldClear))
        val q = Puzzle("made", name, goal, PuzzleSetup(hand = hand.map { codes[it] }, yours = slots(yours), theirs = slots(theirs)), 12, emptyList(), emptyList(), "")
        fun side(of: List<Pair<Int, CardPosition>>) = of.map { (k, pos) -> listOf("$k", pos.name) }
        return case(name, "made", "hand" to words(hand), "yours" to steps(side(yours)), "theirs" to steps(side(theirs)), "ops" to words(reach),
            expect = words(listOf(heldGrade(PuzzleBaselines.greedy(q))) + reach.map { o -> PuzzleTable(q).play(listOf(o)).map { "${it.ok} ${held(it.line + "\n" + it.said)}" } }))
    }

    private fun puzzles(): List<ParityCase> = buildList {
        for (q in Puzzles.all) {
            val t = PuzzleTable(q)
            t.play(q.wrong)
            val from = PuzzleSolver.solve(q, t.position())
            val whole = PuzzleSolver.solve(q)
            val position = Puzzles.position(q, 9L)
            add(case("the puzzle ${q.id}", "puzzle", "id" to p(q.id), expect = words(listOf(
                held(Puzzles.prompt(q)), held(q.goal.words), Puzzles.goal(q.goal), q.budget, q.solution.size, "${PuzzleGoal.monsters(Puzzles.start(q).state, 0)} ${PuzzleGoal.monsters(Puzzles.start(q).state, 1)}",
                heldGrade(PuzzleBaselines.nothing(q)), heldGrade(PuzzleBaselines.solved(q)), heldGrade(PuzzleBaselines.greedy(q)), heldGrade(PuzzleBaselines.searched(q)), held(t.met().second), "${t.met().first}",
                "${whole.line} ${whole.complete} ${whole.positions}", "${from.line} ${from.complete} ${from.positions}", PuzzleSolver.solve(q, most = 3).let { "${it.line} ${it.complete} ${it.positions}" },
                "${position.version} ${position.id} ${position.seat} ${position.knows} ${position.from} ${position.created}", held(position.title), held(DuelCodec.encode(position.record)), held(DuelCodec.encode(Puzzles.start(q, 77L).record("x"))))) ))
            for ((name, line) in listOf("solution" to q.solution, "tempting line" to q.wrong)) add(case("${q.id}, its $name", "line", "id" to p(q.id), "line" to p(name), expect = words(played(q.id, line)!!)))
        }
        fun play(name: String, id: String, calls: List<String>) { played(id, calls)?.let { add(case(name, "play", "id" to p(id), "ops" to words(calls), expect = words(it))) } }
        val r = SplitMix(67_505)
        // Each op by itself on a table with hands, walls and Tributes in it, then lines of them.
        for (id in listOf("p05", "p08", "p11", "p14")) for ((i, some) in ops.chunked(1).withIndex()) play("$id, ${ops[i].ifEmpty { "nothing" }}", id, some)
        fun line(r: SplitMix) = List(2 + r.below(7)) { ops[r.below(if (r.below(4) == 0) ops.size else 36)] }
        play("past the budget", "p14", listOf("g m1", "g m2", "s h1 m1", "bp", "a m1 om1", "m2", "a h1", "ep"))
        for (op in listOf("lp opp -2000", "lp opp =0", "concede", "ss gy1", "f m1", "token sheep atk 5000", "say hello", "place h1", "s h1 m1; s h1 m1", "m1")) play("p02, $op", "p02", listOf(op))
        for (i in 0 until 90) play("a line made up $i", Puzzles.all[r.below(Puzzles.all.size)].id, line(r))
        ParityStir.made("a line in a puzzle") { i, s -> listOf(i to s) }.forEach { (i, s) -> play("a line drawn $i", Puzzles.all[s.below(Puzzles.all.size)].id, line(s)) }
        for (i in 0 until 120) add(refereed(r, Puzzles.all[r.below(Puzzles.all.size)].id, "the referee asked $i"))
        ParityStir.made("a move put to the referee") { i, s -> listOf(i to s) }.forEach { (i, s) -> add(refereed(s, Puzzles.all[s.below(Puzzles.all.size)].id, "the referee drawn $i")) }
        val calls = listOf("duel_state" to "{}", "duel_moves" to "{}", "duel_moves" to """{"limit":3}""", "mcp__neue__duel_moves" to """{"limit":"11"}""", "duel_moves" to """{"limit":9999}""", "duel_act" to "{}", "duel_act" to """{"ops":[" ",""]}""", "duel_act" to """{"ops":["s h1 m2","bp"]}""", "duel_act" to """{"ops":"a m1 direct\na m2 direct"}""", "duel_act" to """{"ops":["a m1 direct","m2"]}""", "duel_act" to """{"ops":["bp","m1","ep"]}""", "duel_peek" to "{}", "duel_state" to """{"x":1}""", "mcp__neue__duel_state" to "{}")
        for (id in listOf("p03", "p06", "p14")) {
            val t = PuzzleTable(Puzzles.byId(id)!!)
            add(case("$id, by its tools", "tools", "id" to p(id), "calls" to steps(calls.map { it.toList() }), expect = words(calls.map { (n, i) -> t.tool(n, Json.parseToJsonElement(i) as JsonObject).let { (text, bad) -> "$bad ${held(text)}" } })))
        }
        val up = CardPosition.FACE_UP_ATK
        val wall = CardPosition.FACE_UP_DEF
        val down = CardPosition.FACE_DOWN_DEF
        val reach = listOf("p om1", "s om1", "s om1 m3", "e om1", "a om1 m1", "a m1 om1", "g om1", "h om1", "t om1", "b om1", "r om1", "f om1", "flip om1", "target om1", "s oh1", "s oh1 m3", "t oh1", "reveal oh1", "e oh1", "s h1; t om1")
        // Their first is face-down: it cannot be seen, so no move takes it, turns it or puts it on the chain.
        add(made("theirs face-down", listOf(18, 10), listOf(0 to up, 9 to up), listOf(17 to down, 13 to wall), reach))
        add(made("theirs face-up", listOf(18, 10), listOf(0 to up, 9 to up), listOf(17 to up, 13 to wall), reach))
        // The weaker stands first, and only the stronger beats what stands: in the zones' own order the weaker one waits.
        add(made("the weaker one first", emptyList(), listOf(12 to up, 0 to up), listOf(5 to up)))
        add(made("a wall of yours", emptyList(), listOf(0 to wall, 9 to up), listOf(12 to up)))
        add(made("one of yours face-down", emptyList(), listOf(0 to down, 9 to up), listOf(12 to up)))
        val m = SplitMix(67_506)
        fun side(most: Int, of: List<CardPosition>) = List(1 + m.below(most)) { m.below(18) to of[m.below(of.size)] }
        for (i in 0 until 60) add(made("attacks alone $i", emptyList(), side(4, listOf(up, up, up, up, wall, down)), side(3, listOf(up, up, wall, wall, down))))
        val codes = PuzzleCards.info.keys + 5
        add(case("the cards", "cards", expect = words(codes.map { c -> "${held(PuzzleCards.name(c))} ${PuzzleCards.words[c]?.let(::held)} ${PuzzleCards.book.has(c)} ${PuzzleCards.book.hash(c)} ${PuzzleCards.kit.book.has(c)} ${PuzzleCards.facts[c]?.let { "${it.type} ${it.level} ${it.atk} ${it.def}" }} ${PuzzleCards.kit.facts[c]?.let { "${it.type} ${it.level} ${it.atk} ${it.def} ${it.attribute}" }}" } +
            listOf(Puzzles.byId("p99"), Puzzles.DECK, PuzzleTable.TOOLS.toList(), held(PuzzleTable.RULES), PuzzleSolver.MOST_POSITIONS, PuzzleBaselines.searchedCount(), PuzzleBaselines.bounds()))))
    }

    // ---- The decks with a plant --------------------------------------------------------------------------------------

    /** `#n` in a call's input is the case's nth card, as the table lists them. */
    private fun named(c: Optimizations.Case, t: String): JsonObject {
        val names = (c.main + c.binder.map { it.first }).distinct()
        return Json.parseToJsonElement(Regex("#(\\d+)").replace(t) { names[it.groupValues[1].toInt()] }) as JsonObject
    }

    private fun called(id: String, calls: List<List<String>>): List<String> {
        val c = Optimizations.byId(id)!!
        val t = OptimizeTable(c, 5L)
        return calls.map { (n, i) -> t.tool(n, named(c, i)).let { (text, bad) -> "$bad ${held(text)}" } } + listOf(heldGrade(t.grade()), "${t.sources.size} ${t.proposed.map { "${it.id} ${it.deckId} ${it.at} ${it.ops.size} ${it.expect.size} ${held(Proposals.embed(it))}" }} ${t.refused.map(::held)}")
    }

    private fun optimize(): List<ParityCase> = buildList {
        for (c in Optimizations.all) add(case("the deck ${c.id}", "case", "id" to p(c.id), expect = words(listOf(held(Optimizations.prompt(c)), held(c.main.joinToString("\n")), c.main.size, held(c.why), heldGrade(OptimizeBaselines.nothing(c)), heldGrade(OptimizeBaselines.guessed(c)), heldGrade(OptimizeBaselines.solved(c))))))
        add(case("its own words", "own", expect = words(listOf(held(Optimizations.RULES), OptimizeTable.TOOLS.toList(), Optimizations.byId("nothing"), OptimizeBaselines.bounds()))))
        val asks = listOf(
            "{}", """{"group":"Starters"}""", """{"group":" starters ","turn":"first"}""", """{"group":"STARTERS","turn":"second","at_least":2}""", """{"group":"Nobody"}""", """{"condition":"Starters>=1 & \"Hand traps\">=1"}""", """{"condition":"Starters>="}""", """{"condition":"Nobody>=1"}""", """{"condition":" ","group":"Extenders"}""", """{"cards":["#0"," #1 "],"at_least":"2"}""", """{"cards":["nobody"]}""", """{"cards":"#0"}""", """{"cards":[" "]}""",
            """{"group":"Starters","without":["#0"],"with":["#2"]}""", """{"group":"Starters","without":["#0","#0","#0","#0"]}""", """{"group":"Starters","without":["nobody"]}""", """{"group":"Starters","with":["nobody"]}""", """{"group":"Starters","with":["#2","#2"],"turn":"first"}""", """{"group":"Starters","without":"#0"}""", """{"group":"Starters","at_least":0}""", """{"group":"Starters","at_least":9}""", """{"group":"Starters","turn":"bot"}""", """{"condition":"  \"Starters\" >= 1  "}""",
        ).map { listOf("hand_odds", it) }
        val op = """{"op":"remove","card":"#0","count":1},{"op":"add","card":"#1","count":1}"""
        fun offer(ops: String, why: String, expect: String = "[]") = listOf("deck_propose", """{"title":"A change","ops":[$ops],"why":"$why","expect":$expect}""")
        val offers = listOf(
            listOf("deck_propose", "{}"), offer(op, "It is better."), offer(op, "It rises to 99.9%."), offer("""{"op":"remove","card":"nobody"}""", "50%"), offer("""{"op":"remove","card":"nobody"},{"op":"add","card":"another"}""", "50%"), offer(op, "Better.", """[{"metric":"m","before":12.3,"after":45.6}]"""), offer(op, "It is 100% so."), offer(op, "Better.", """[{"metric":"m","low":12.3,"high":45.6,"unit":"points"}]"""), offer(op, "Better.", """[{"metric":"m 12.3%"}]"""), listOf("mcp__neue__deck_propose", """{"ops":{"op":"set","card":"#0","count":2},"why":"no"}"""),
        )
        for (c in Optimizations.all) {
            add(case("${c.id}, asked", "calls", "id" to p(c.id), "calls" to steps(listOf(listOf("get_deck", "{}")) + asks + offers + listOf(listOf("nothing", "{}"))), expect = words(called(c.id, listOf(listOf("get_deck", "{}")) + asks + offers + listOf(listOf("nothing", "{}"))))))
            val names = (c.main + c.binder.map { it.first }).distinct()
            val outs = c.out.map { names.indexOf(it) }
            val into = c.into.map { names.indexOf(it) }
            // A number the table gave, then changes that undo the plant, half undo it, or do not.
            val counted = Regex("[0-9.]+%").findAll(OptimizeTable(c).tool("hand_odds", named(c, asks[2][1])).first).last().value
            val number = counted.dropLast(1)
            for ((k, change) in listOf(
                """{"op":"remove","card":"#${outs[0]}","count":1},{"op":"add","card":"#${into.last()}","count":1}""", """{"op":"set","card":" #${outs.last()} ","count":2},{"op":"set","card":"#${into[0]}","count":3}""", """{"op":"set","card":"#${outs[0]}","count":3},{"op":"add","card":"#${into[0]}"}""", """{"op":"set","card":"#${outs[0]}"},{"op":"add","card":"#${into[0]}"}""", """{"op":"remove","card":"#${outs[0]}","count":1},{"op":"add","card":"#${names.indices.first { it !in into && it !in outs }}","count":1}""", """{"op":"add","card":"#${into[0]}","section":"side"},{"op":"move","card":"#${outs[0]}","to_section":"side"}""", op,
            ).withIndex()) {
                val line = listOf(asks[2], offer(change, "Now $counted.", """[{"metric":"Opens","before":$number,"after":$number,"low":$number,"high":$number,"unit":"of hands"}]""").let { listOf(it[0], it[1].replace("\"why\"", "\"evidence\":[\"a hand\",\"b\"],\"why\"")) }, offer(op, "Then $counted, twice."), offer(change, "Now 1.7%."))
                add(case("${c.id}, a change $k", "calls", "id" to p(c.id), "calls" to steps(line), expect = words(called(c.id, line))))
                add(case("${c.id}, a change $k refused", "calls", "id" to p(c.id), "calls" to steps(line.drop(1)), expect = words(called(c.id, line.drop(1)))))
            }
        }
    }
}
