package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryWrite
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.shootout.bench.Reasons
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutTrustWords
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.shootout.store.AiVerdict
import com.kaiharimoto.mastertool.core.shootout.store.PairPick
import com.kaiharimoto.mastertool.core.shootout.store.PlanPrint
import com.kaiharimoto.mastertool.core.shootout.store.PlanPrints
import com.kaiharimoto.mastertool.core.shootout.store.RoleLean
import com.kaiharimoto.mastertool.core.shootout.store.RolePick
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutLog
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriorsCodec
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.shootout.store.TrialNote
import com.kaiharimoto.mastertool.core.shootout.store.TrustSettings
import com.kaiharimoto.mastertool.core.shootout.store.VersusPick
import com.kaiharimoto.mastertool.core.shootout.teach.Agreement
import com.kaiharimoto.mastertool.core.shootout.teach.Apprentice
import com.kaiharimoto.mastertool.core.shootout.teach.ExampleBank
import com.kaiharimoto.mastertool.core.shootout.teach.HandKind
import com.kaiharimoto.mastertool.core.shootout.teach.HandKinds
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeAblation
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeBrief
import com.kaiharimoto.mastertool.core.shootout.teach.JudgedPair
import com.kaiharimoto.mastertool.core.shootout.teach.KindTrust
import com.kaiharimoto.mastertool.core.shootout.teach.PriorsBrief
import com.kaiharimoto.mastertool.core.shootout.teach.Range
import com.kaiharimoto.mastertool.core.shootout.teach.Repeats
import com.kaiharimoto.mastertool.core.shootout.teach.Rubric
import com.kaiharimoto.mastertool.core.shootout.teach.RubricNotes
import com.kaiharimoto.mastertool.core.shootout.teach.Similarity
import com.kaiharimoto.mastertool.core.shootout.teach.Situation
import com.kaiharimoto.mastertool.core.shootout.teach.StepState
import com.kaiharimoto.mastertool.core.shootout.teach.TeachAction
import com.kaiharimoto.mastertool.core.shootout.teach.TeachGate
import com.kaiharimoto.mastertool.core.shootout.teach.TeachModes
import com.kaiharimoto.mastertool.core.shootout.teach.TeachProgress
import com.kaiharimoto.mastertool.core.shootout.teach.TeachSteps
import com.kaiharimoto.mastertool.core.shootout.teach.Trust
import com.kaiharimoto.mastertool.core.shootout.teach.TrustRefresh
import com.kaiharimoto.mastertool.core.shootout.teach.TrustState
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import com.kaiharimoto.mastertool.core.siding.SidePlan
import kotlinx.serialization.SerializationStrategy
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.4a, what Shootout keeps and what Ai learns of it. `shootout-store`: the log of answers, the person's changes to it,
 * Ai's first reading, the paths and the plans' prints, every shape an older build wrote among them. `shootout-teach`:
 * agreement, held-out pairs, the kinds of hand, the example bank, the rubric, the ablation and the four ways to teach.
 * `shootout-trust`: the gate and its audits, read from logs of a person and an Ai of made-up habits.
 *
 * All of it is sums, quotients and square roots, so every double is held exactly but the ablation's exact test. Cards
 * are numbered from 900000001 and every name and word is made up.
 */
internal object ParityShootoutTeach {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("shootout-store", "com.kaiharimoto.mastertool.core.shootout.store", reading() + editing() + joining() + files()),
        ParityLane("shootout-teach", "com.kaiharimoto.mastertool.core.shootout.teach", kinds() + situations() + agreement() + ablation() + rubrics() + gates()),
        ParityLane("shootout-trust", "com.kaiharimoto.mastertool.core.shootout.teach.Trust", trusts()),
    )

    private const val BASE = 900_000_000
    private const val DOT = "\u00b7"
    private val json = ShootoutCodec.json

    private fun bits(x: Double): JsonObject = ParityJson.double(x)
    private fun near(x: Double): JsonObject = buildJsonObject { put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0')) }
    private fun bitsOrNull(x: Double?): JsonElement = x?.let(::bits) ?: JsonNull
    private fun strings(xs: Collection<String?>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun ints(xs: Collection<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun case(name: String, op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement): ParityCase =
        ParityCase(name, buildJsonObject { put("op", op); input() }, expect)
    private fun words(text: String?): JsonObject = buildJsonObject { put("text", text) }

    private fun c(n: Int) = BASE + n
    private fun cs(vararg n: Int) = n.map(::c)
    private fun name(card: Int) = "Made-up ${card - BASE}"
    /** A document as the app's own words write it, since a fixture holds no bare fraction. */
    private fun <T> doc(serializer: SerializationStrategy<T>, value: T): JsonElement = JsonPrimitive(json.encodeToString(serializer, value))
    private fun logJson(l: ShootoutLog): JsonElement = doc(ShootoutLog.serializer(), l)
    private fun trialJson(t: StoredTrial): JsonElement = doc(StoredTrial.serializer(), t)
    private fun verdictJson(v: AiVerdict): JsonElement = doc(AiVerdict.serializer(), v)

    // ---- the store --------------------------------------------------------------------------------------------------

    /** What the builds before this one wrote (`OldDataTest`), with made-up cards, and what is broken in ways of its own. */
    private val TEXTS = listOf(
        "1.1.4" to """{"version":1,"deck":"d","trials":[{"id":"s-1","stratum":"G1_FIRST","hand":[1,2,3,4,5],"opponent":[6,7,8,9,10,11],"answer":"LEAN_WIN"}]}""",
        "before the sixth" to """{"version":1,"deck":"d","trials":[{"id":"s-1","stratum":"G1_SECOND","hand":[1,2,3,4,5,6],"opponent":[6,7,8,9,10],"answer":"LEAN_WIN","turnDraw":4},{"id":"s-2","stratum":"G1_SECOND","kind":"compare","left":[1,2,3,4,5,6],"right":[1,2,3,4,5,7],"opponent":[6,7,8,9,10],"prefer":"left"}]}""",
        "1.1.2" to """{"version":1,"deck":"d-1","opponent":"o-2","opponentName":"Made-up Two","trials":[
            {"id":"s1-0","at":1760000000000,"stratum":"G1_FIRST","hand":[900000014,1,2,3,4],"opponent":[5,6,7,8,9,10],"answer":"LEAN_WIN","reason":"plain","ms":4100,"session":"s1"},
            {"id":"s1-1","at":1760000004000,"stratum":"G1_SECOND","kind":"compare","left":[1,2,3,4,5,6],"right":[1,2,3,4,5,7],"opponent":[5,6,7,8,9],"prefer":"right","session":"s1"},
            {"id":"s1-2","at":1760000009000,"stratum":"SIDED_FIRST","hand":[1,2,3,4,5],"opponent":[5,6,7,8,9,10],"answer":"CLEAR_LOSS","plans":{"mine":"-3 +11","theirs":"="},"ai":{"answer":"LEAN_LOSS","sure":0.6},"tags":["interrupted"],"decisive":3},
            {"id":"s2-0","stratum":"G1_FIRST","kind":"triple","hands":[[1],[2],[3]],"glow":2}
        ],"fit":{"cached":true}}""",
        "teaching" to """{"version":1,"deck":"d-1","opponent":"o-2","opponentName":"Made-up Two","trials":[
            {"id":"s1-0","at":1760000000000,"stratum":"G1_FIRST","hand":[1,2,3,4,5],"opponent":[5,6,7,8,9,10],"answer":"LEAN_WIN","mode":"apprentice","session":"s1"},
            {"id":"s1-0a","at":1760000000500,"stratum":"G1_FIRST","hand":[1,2,3,4,5],"opponent":[5,6,7,8,9,10],"answer":"CLEAR_WIN","judge":"ai","of":"s1-0","mode":"apprentice",
             "ai":{"answer":"CLEAR_WIN","sure":0.85,"why":"a starter into one trap","model":"m","examples":["s0-3","s0-9"],"rubric":"a1b2c3d4e5f6","predicted":0.66,"kind":"first\u00b7starter\u00b7interaction","print":"0123456789ab","asked":1759999999000,"question":"Does it stop the search?","glow":1}},
            {"id":"s1-1","at":1760000004000,"stratum":"G1_SECOND","hand":[1,2,3,4,5,6],"opponent":[5,6,7,8,9],"answer":"LEAN_LOSS","sawAi":true,"mode":"supervised"},
            {"id":"s1-2","at":1760000009000,"stratum":"G1_SECOND","hand":[1,2,3,4,5,6],"opponent":[5,6,7,8,9],"answer":"COIN_FLIP","judge":"ai","mode":"solo","ai":{"answer":"COIN_FLIP","sure":0.92,"rubricAt":4}}
        ],"notes":[{"trial":"s1-0","text":"only when they have none","at":1760000001000,"question":"Does it stop the search?","mood":"x"},{"broken":true}],
        "trust":{"bar":0.85,"sure":0.75,"solo":true,"later":"yes"}}""",
        "all of it" to """{"version":1,"deck":"d","trials":[{"id":"q","at":5,"stratum":"SIDED_SECOND","hand":[1,2],"answer":"COIN_FLIP","judge":"person","sawAi":true,"turnDraw":1,"theirTurnDraw":2,"drew":[3,4],"theyDrew":[5],"sixth":2,"leftSixth":3,"rightSixth":4,"adjusted":99,"first":"LEAN_WIN","deckPrint":"p","surprised":0.04,"note":"n","of":"z","ms":12}],"versus":{"card":900000001,"substitute":900000002},"trust":{}}""",
        "newer" to """{"version":7,"deck":"d","trials":[],"later":[1,2]}""",
        "no version" to """{"deck":"d"}""", "version in words" to """{"version":"3","deck":"d"}""", "version no number" to """{"version":"x","deck":"d"}""", "version a part" to """{"version":1.5,"deck":"d"}""",
        "deck a number" to """{"version":1,"deck":4}""", "no deck" to """{"version":1}""", "deck null" to """{"deck":null}""",
        "opponent a number" to """{"deck":"d","opponent":4,"opponentName":true}""", "opponent null" to """{"deck":"d","opponent":null,"opponentName":null}""",
        "both answers" to """{"deck":"d","trials":[{"id":"a","stratum":"G1_FIRST","kind":"compare","left":[1],"right":[2],"answer":"LEAN_WIN","prefer":"left"},{"id":"b","stratum":"G1_FIRST","kind":"compare","left":[1],"right":[2],"answer":"LEAN_WIN"},{"id":"c","stratum":"G1_FIRST","hand":[1],"prefer":"right"}]}""",
        "numbers in words" to """{"deck":"d","trials":[{"id":"a","at":" 5 ","stratum":"G1_FIRST","hand":[" 1","2 ","\t3"],"answer":"LEAN_WIN","ms":"\n7"},{"id":"b","stratum":"G1_FIRST","hand":["1 2"]}],"notes":[{"trial":"a","text":"n","at":" 9"}],"trust":{"bar":" 0.85 "},"versus":{"card":" 1 ","substitute":"2"}}""",
        "trials no list" to """{"deck":"d","trials":{"a":1},"notes":"none","trust":[],"versus":{"card":1}}""",
        "broken trials" to """{"deck":"d","trials":[1,null,"x",{},{"id":"a"},{"id":"b","stratum":"G1_FIRST","hand":"no"},{"id":"c","stratum":"NEVER","answer":"MAYBE"},{"id":"d","stratum":"G1_FIRST","kind":null,"hand":null,"judge":null},{"id":7,"stratum":8,"at":"12"},{"id":"e","stratum":"G1_FIRST","at":1.5},{"id":"f","stratum":"G1_FIRST","ai":{"sure":"0.5"}}]}""",
        // A log's entries are read off the tree, which reads a number in quotes with a space about it as the text does not.
        "a number between spaces" to """{"deck":"d","trials":[{"id":"a","stratum":"G1_FIRST","at":" 12 ","hand":[" 1",2],"answer":"LEAN_WIN"}],"notes":[{"trial":"a","text":"n","at":" 5"}],"trust":{"bar":" 0.7 "}}""",
        "trust half" to """{"deck":"d","trust":{"bar":"0.8","solo":null}}""", "trust broken" to """{"deck":"d","trust":{"bar":"high"}}""",
        "lenient" to """{deck: d, trials: []}""", "lenient quoted" to """{"deck": "d", trials: [{id: a, stratum: G1_FIRST, answer: LEAN_WIN}]}""",
        "list" to "[]", "words" to "\"d\"", "cut" to """{"deck":"d","trials":[""", "blank" to " \n ", "empty" to "", "twice" to """{"deck":"a","deck":"b"}""", "after" to """{"deck":"d"} x""",
    )

    /** The documents among [texts] shaken, for a stirred run; none in an ordinary one. */
    private fun stirred(group: String, texts: List<Pair<String, String?>>): List<Pair<String, String>> =
        ParityStir.documents(group, texts.mapNotNull { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }

    private fun reading(): List<ParityCase> = buildList {
        val retold = ParityStir.drawn("logs retold") { r -> ParityStir.loosened(r, TEXTS[r.below(TEXTS.size)].second, setOf("version", "stratum", "kind")) }.mapIndexed { i, t -> "retold ${i + 1}" to t }
        for ((name, t) in TEXTS + ("none" to null) + stirred("shootout logs", TEXTS) + retold) add(case("read/$name", "read", { put("text", t) }, buildJsonObject {
            val log = ShootoutCodec.decode(t)
            put("written", log?.let(ShootoutCodec::encode))
            if (log != null) {
                put("again", ShootoutCodec.decode(ShootoutCodec.encode(log)) == log)
                put("trusted", doc(TrustSettings.serializer(), log.trusted))
                put("trials", buildJsonArray { log.trials.forEach { t -> add(buildJsonObject {
                    put("hands", buildJsonArray { t.hands.forEach { add(ints(it)) } }); put("given", t.given); put("blind", t.blind)
                    put("holds", buildJsonArray { listOf(1, 3, 7).forEach { add(t.holds(it)) } })
                    put("both", buildJsonArray { listOf(1 to 2, 1 to 7, 6 to 7).forEach { (a, b) -> add(t.holdsBoth(a, b)) } })
                    put("notes", strings(log.notesOn(t.id).map { it.text }))
                }) } })
            }
        }))
        val priors = listOf(
            "full" to """{"version":1,"roles":[{"card":900000001,"role":"Starters"},{"card":900000002,"role":"Bricks"}],"leans":[{"role":"Starters","step":2,"why":"they start"},{"role":"Bricks","step":-1,"on":false},{"role":"Rest","step":0}],"pairs":[{"a":900000001,"b":900000002,"why":"a line"},{"a":1,"b":2,"on":false}],"by":"person","model":"m","at":12,"deckPrint":"p","summary":"wins by \"lines\""}""",
            "bare" to "{}", "newer" to """{"version":3,"glow":1,"by":null,"at":null}""", "broken" to """{"roles":[{"card":1}]}""", "list" to "[]", "blank" to "  ", "none" to null, "lenient" to "{by: me, at: 3}",
            "one lean" to """{"leans":[{"role":"R","step":-2}]}""", "one pair" to """{"pairs":[{"a":1,"b":2}]}""", "one role" to """{"roles":[{"card":1,"role":"R"}]}""",
        )
        val blank = """{"summary":" ","roles":[{"card":900000001,"role":"R"},{"card":900000002,"role":"R"},{"card":900000003,"role":"S"}],"leans":[{"role":"R","step":1,"why":" "}],"pairs":[{"a":900000001,"b":900000002,"why":" \\n"}]}"""
        for ((name, t) in priors + ("blank words" to blank) + stirred("shootout priors", priors)) add(case("priors/$name", "read-priors", { put("text", t) }, buildJsonObject {
            val p = ShootoutPriorsCodec.decode(t)
            put("written", p?.let(ShootoutPriorsCodec::encode)); put("empty", p?.isEmpty); put("inUse", p?.inUse)
            put("words", PriorsBrief.describe(p, ::name))
        }))
        val ablations = listOf(
            "full" to """{"version":1,"deck":"d","opponent":"o","runs":[{"id":"r","at":5,"model":"m","connection":"c","hands":["a","b"],"said":[{"trial":"a","variant":"FULL","answer":"LEAN_WIN","sure":0.8,"agrees":true},{"trial":"b","variant":"LATER","prefer":"left"}],"failed":2,"deckPrint":"p","glow":0}]}""",
            "bare" to "{}", "broken run" to """{"runs":[{"id":"r"}]}""", "blank" to "", "none" to null, "lenient" to "{deck: d}", "not one" to "7",
        )
        for ((name, t) in ablations + stirred("ablations", ablations)) add(case("ablation/$name", "read-ablation", { put("text", t) }, words(JudgeAblation.decode(t)?.let(JudgeAblation::encode))))
        (-4..4).forEach { add(case("step/$it", "step", { put("step", it) }, words(ShootoutPriors.stepWords(it)))) }
        add(case("fixed", "fixed", {}, buildJsonObject {
            put("lean", bits(ShootoutPriors.STEP)); put("version", ShootoutPriors.VERSION); put("log", ShootoutLog.VERSION)
            put("ablation", ints(listOf(JudgeAblation.HANDS, JudgeAblation.BEFORE, JudgeAblation.TOKENS_EACH)))
        }))
    }

    private fun rated(id: String, at: Long, answer: String? = "LEAN_WIN", hand: List<Int> = cs(1, 2, 3, 4, 5), opponent: List<Int>? = cs(21, 22, 23, 24, 25, 26), stratum: Stratum = Stratum.G1_FIRST) =
        StoredTrial(id, at, stratum.name, hand = hand, opponent = opponent, answer = answer)

    private fun compared(id: String, at: Long, prefer: String? = "left", left: List<Int> = cs(1, 2, 3, 4, 5), right: List<Int> = cs(1, 2, 3, 4, 6), opponent: List<Int>? = cs(21, 22, 23, 24, 25, 26), stratum: Stratum = Stratum.G1_FIRST) =
        StoredTrial(id, at, stratum.name, kind = StoredTrial.COMPARE, left = left, right = right, opponent = opponent, prefer = prefer)

    private fun editing(): List<ParityCase> = buildList {
        val log = ShootoutLog(
            deck = "d", trials = listOf(
                rated("a", 10), rated("b", 20).copy(ai = AiVerdict("LEAN_LOSS")), rated("c", 30, "COIN_FLIP").copy(adjusted = 31, first = "CLEAR_WIN", tags = listOf("interrupted")),
                rated("a-ai", 11, "CLEAR_WIN").copy(judge = "ai", of = "a"), compared("d", 40), compared("e", 50, "right").copy(sawAi = true), rated("e", 51, null), rated("d-ai", 41).copy(judge = "ai", of = "d"),
            ),
            notes = listOf(TrialNote("a", "one", 1), TrialNote("d", "two", 2), TrialNote("a-ai", "three", 3), TrialNote("gone", "four", 4), TrialNote("a", "five", 5)),
        )
        fun edit(name: String, op: String, input: JsonObjectBuilder.() -> Unit, to: ShootoutLog?) = add(case(name, op, { put("log", logJson(log)); input() }, buildJsonObject { put("log", to?.let(::logJson) ?: JsonNull) }))
        for (id in listOf("a", "b", "c", "a-ai", "d", "e", "none")) {
            for (to in listOf("LEAN_WIN", "CLEAR_LOSS", "left", "right", "MAYBE")) edit("adjust/$id/$to", "adjust", { put("id", id); put("to", to); put("at", 777) }, log.adjusted(id, to, 777))
            val tags = listOf(Reasons.THEY_BRICKED, "tired", Reasons.INTERRUPTED)
            for (card in listOf(null, c(1), c(6), c(9))) edit("mark/$id/${card?.minus(BASE)}", "mark", { put("id", id); put("tags", strings(tags)); put("decisive", card) }, log.marked(id, tags, card))
            edit("mark/$id/same", "mark", { put("id", id); put("tags", strings(listOf(Reasons.INTERRUPTED))); put("decisive", JsonNull) }, log.marked(id, listOf(Reasons.INTERRUPTED), null))
        }
        edit("plus", "plus", { put("trial", trialJson(rated("z", 1))) }, log.plus(rated("z", 1)))
        for (ids in listOf(emptyList(), listOf("a"), listOf("d", "c"), listOf("e"), listOf("a-ai"), listOf("none", "b"), log.trials.map { it.id })) {
            val e = log.erased(ids.toSet())
            val changed = e.log.plus(rated("a", 90)).copy(notes = e.log.notes + TrialNote("d", "two", 2))
            add(case("erase/${ids.joinToString("+")}", "erase", { put("log", logJson(log)); put("ids", strings(ids)); put("onto", logJson(changed)) }, buildJsonObject {
                put("log", logJson(e.log)); put("hands", e.hands); put("places", ints(e.trials.map { it.first })); put("notes", strings(e.notes.map { it.text }))
                put("back", logJson(e.log.restored(e))); put("changed", logJson(changed.restored(e)))
                put("short", logJson(e.log.copy(trials = e.log.trials.take(1)).restored(e)))
            }))
        }
        val tags = listOf(emptyList(), listOf("bricked"), listOf("opponent-bricked", "bricked", "bricked"), listOf("tired"), listOf("out-resourced", "interrupted", "Bricked"))
        tags.forEachIndexed { i, t -> add(case("tags/$i", "tags", { put("tags", strings(t)) }, buildJsonObject {
            put("clean", strings(Reasons.clean(t))); put("toggled", buildJsonArray { (Reasons.TAGS + "tired").forEach { add(strings(Reasons.toggled(t, it))) } }); put("words", strings(t.map(Reasons::words)))
            put("for", buildJsonArray { add(strings(Reasons.tagsFor(true))); add(strings(Reasons.tagsFor(false))) })
        })) }
    }

    /** Two devices' logs made one (B681): the same hands left, answered again, marked, erased and noted on each side, and texts. */
    private fun joining(): List<ParityCase> = buildList {
        fun joined(name: String, base: ShootoutLog?, mine: ShootoutLog, theirs: ShootoutLog) = add(case("join/$name", "join", { put("base", base?.let(::logJson) ?: JsonNull); put("mine", logJson(mine)); put("theirs", logJson(theirs)) }, buildJsonObject {
            put("synced", logJson(mine.joined(base, theirs))); put("back", logJson(theirs.joined(base, mine))); put("kept", logJson(mine.joined(base, theirs, erased = false)))
        }))
        val stock = (0..9).map { i -> if (i % 4 == 3) compared("t$i", 10L + i / 2) else rated("t$i", 10L + i / 2) } + listOf(rated("t0-ai", 11, "CLEAR_WIN").copy(judge = "ai", of = "t0"), rated("t4-ai", 12).copy(judge = "ai", of = "t4"), rated("x-ai", 13).copy(judge = "ai", of = "x"))
        val answers = listOf("LEAN_WIN", "CLEAR_LOSS", "COIN_FLIP", "left", "right")
        fun edited(r: SplitMix, from: ShootoutLog): ShootoutLog {
            var log = from
            repeat(1 + r.below(6)) {
                val t = stock[r.below(stock.size)]
                log = when (r.below(8)) {
                    0, 1 -> if (log.trials.any { it.id == t.id }) log else log.plus(t)
                    2, 3 -> log.adjusted(t.id, answers[r.below(answers.size)], 100L + r.below(3)) ?: log
                    4 -> log.marked(t.id, listOf(Reasons.TAGS[r.below(Reasons.TAGS.size)]), null) ?: log
                    5 -> log.erased(setOf(t.id)).log
                    6 -> log.copy(notes = log.notes + TrialNote(t.id, listOf("one", "two", "\ud83d\ude00", "\uff5e")[r.below(4)], r.below(3).toLong()))
                    else -> when (r.below(4)) {
                        0 -> log.copy(opponentName = listOf("Made-up One", "Made-up \ud83d\ude00", "Made-up \uff5e", null)[r.below(4)])
                        1 -> log.copy(trust = TrustSettings(bar = listOf(0.8, 0.85, 0.95)[r.below(3)], solo = r.below(2) == 0))
                        2 -> log.copy(trust = null)
                        else -> log.copy(version = 1 + r.below(3))
                    }
                }
            }
            return log
        }
        val r = SplitMix(681)
        for (n in 1..60) {
            val base = edited(r, ShootoutLog(deck = "d", opponent = "o", trials = stock.filter { r.below(2) == 0 }))
            joined("$n", base.takeIf { n % 5 > 0 }, edited(r, base), edited(r, base))
        }
        val texts = listOf(TEXTS.first { it.first == "1.1.2" }.second, TEXTS.first { it.first == "teaching" }.second, "x", "", """{"deck":"d-1"}""")
        for ((i, b) in (texts + null).withIndex()) for ((j, m) in texts.withIndex()) for ((k, t) in texts.withIndex()) add(case("merge/$i/$j/$k", "merge", { put("base", b); put("mine", m); put("theirs", t) }, words(SyncMerges.shootout(b?.encodeToByteArray(), m.encodeToByteArray(), t.encodeToByteArray())?.decodeToString())))
    }

    private fun files(): List<ParityCase> = buildList {
        val ids = listOf("d-1", "alone", "~alone", "", "a/b", "../x", "D\u00e9ck 1", "\ud83d\ude00", "a.b_c", "ALONE", "[]", "\u0000")
        for (d in ids) add(case("path/${ids.indexOf(d)}", "path", { put("deck", d); put("others", strings(ids)) }, buildJsonArray {
            for (o in ids + null) add(strings(listOf(ShootoutPaths.file(d, o), ShootoutPaths.rubric(d, o), ShootoutPaths.priors(d, o), ShootoutPaths.ablation(d, o), ShootoutPaths.versus(d, o, c(1), c(2)))))
            add(strings(listOf(ShootoutPaths.folder(d), ShootoutPaths.versusFolder(d), ShootoutPaths.safe(d))))
        }))
        for (n in listOf("a.json", "alone.json", "a.priors.json", "a.ablation.json", "a.rubric.md", "a.JSON", "json", ".json", "a.json.bak", ".priors.json", "priors.json")) add(case("log/$n", "is-log", { put("name", n) }, buildJsonObject { put("log", ShootoutPaths.isLog(n)) }))
        val canon = mapOf(c(7) to c(1))
        val plans = listOf(SidePlan(), SidePlan(cs(3, 1, 3).map(::CardId), cs(9, 8, 9, 9).map(::CardId)), SidePlan(cs(7, 1).map(::CardId), emptyList()), SidePlan(emptyList(), cs(2, 7).map(::CardId), "why"))
        plans.forEachIndexed { i, p -> add(case("print/$i", "print", { put("out", ints(p.out.map { it.value })); put("into", ints(p.into.map { it.value })); put("from", c(7)); put("to", c(1)) }, buildJsonObject {
            put("own", PlanPrint.of(p)); put("canonical", PlanPrint.of(p) { CardId(canon[it.value] ?: it.value) })
        })) }
        (ParityStir.texts("plan prints", listOf("-3x2 +11x3 -3", "="), listOf("+", "-", "x", " ", "x2", "+4", "-7x3", "=", "99999999999", "\u2212", "\u0663")) + listOf("=", "", "-3 +11", "-3x2 +11x3 -3", "-x2", "+4x", "+4x2x3", "+4xx2", "-", "+ 5", "3 -4", "-5 +5", "+99999999999", "-7x-2", "++5", "-3  +4", "\u22123 +1")).forEachIndexed { i, p ->
            add(case("delta/$i $p", "delta", { put("print", p) }, buildJsonArray { PlanPrint.delta(p).toSortedMap().forEach { (k, v) -> add(ints(listOf(k, v))) } }))
        }
    }

    // ---- what Ai is taught with -------------------------------------------------------------------------------------

    private val STARTERS = cs(1, 2, 3).toSet()
    private val INTERACTION = cs(21, 22).toSet()
    private val HANDS = HandKinds(STARTERS, INTERACTION)

    private fun card(n: Int, type: String, frame: String, text: String, race: String? = null) = Card(CardId(c(n)), name(c(n)), type, frame, text, race)

    private fun kinds(): List<ParityCase> = buildList {
        for (alone in listOf(true, false)) add(case("kinds/$alone", "kinds", { put("alone", alone) }, buildJsonArray { HandKind.all(alone).forEach { add(strings(listOf(it.key, it.words))) } }))
        val keys = listOf(null, "", "first", "first${DOT}starter", "second${DOT}none${DOT}clear", "first${DOT}none${DOT}interaction", "First${DOT}starter", "first${DOT}starters", "first${DOT}starter${DOT}yes", "first${DOT}starter${DOT}clear${DOT}x", "first.starter", "first${DOT}starter${DOT}")
        (keys + ParityStir.texts("kinds", keys.filterNotNull(), listOf(DOT, "first", "second", "none", "starter", "interaction", "clear"))).forEachIndexed { i, k -> add(case("parse/$i", "parse-kind", { put("key", k) }, words(HandKind.parse(k)?.let { "${it.key} | ${it.words}" }))) }
        val hands = listOf(cs(1, 4, 5, 6, 7), cs(4, 5, 6, 7, 8), cs(3), emptyList())
        val theirs = listOf(null, cs(21, 23, 24, 25, 26, 27), cs(23, 24, 25, 26, 27, 22), cs(21, 23, 24, 25, 26), cs(21, 21, 23, 24, 25, 26), cs(23, 24, 25, 26, 27))
        for (s in Stratum.entries) hands.forEachIndexed { i, h -> theirs.forEachIndexed { j, o -> for (d in listOf(null, c(21), c(22))) {
            if (i > 1 && (j > 1 || d != null)) continue
            add(case("kind/$s/$i/$j/${d?.minus(BASE)}", "kind-of", { put("stratum", s.name); put("hand", ints(h)); put("opponent", o?.let(::ints) ?: JsonNull); put("draw", d) }, words(HANDS.of(s, h, o, d).key)))
        } } }
        val pool = listOf(
            card(1, "Effect Monster", "effect", "When this card is Normal Summoned: You can add 1 \"Made-up\" monster from your Deck to your hand."),
            card(2, "Effect Monster", "effect", "(Quick Effect): You can discard this card; negate that effect."),
            card(3, "Trap Card", "trap", "Negate the activation, and if you do, destroy it.", "Counter"), card(4, "Trap Card", "trap", "Gain 1000 Life Points.", "Normal"),
            card(5, "Trap Card", "trap", "Banish 1 card on the field.", "Normal"), card(6, "Trap Card", "trap", "Target 1 card on the field; destroy it.", "Normal"),
            card(7, "Spell Card", "spell", "Target 1 face-up monster; negate its effects.", "Quick-Play"), card(8, "Spell Card", "spell", "Target 1 face-up monster; negate its effects.", "Normal"),
            card(9, "Spell Card", "spell", "Destroy 1 card on the field.", "Quick-Play"), card(10, "Spell Card", "spell", "Add 1 \"Made-up\" monster from your Deck to your hand.", "Normal"),
            card(11, "Normal Monster", "normal", "A made-up sentence."),
        )
        val main = (1..12).flatMap { n -> List(1 + n % 3) { c(n) } }
        val roles = listOf(emptyMap(), mapOf(c(4) to "Starters", c(5) to "one-card START", c(6) to "Extenders"), mapOf(c(1) to "Bricks"))
        roles.forEachIndexed { i, r -> add(case("read-kinds/$i", "read-kinds", {
            put("main", ints(main)); put("roles", buildJsonArray { r.forEach { (k, v) -> add(buildJsonArray { add(k); add(v) }) } })
            put("cards", buildJsonArray { pool.forEach { p -> add(buildJsonObject { put("id", p.id.value); put("name", p.name); put("type", p.type); put("frame", p.frameType); put("text", p.description); put("race", p.race) }) } })
        }, buildJsonObject {
            val find = { id: Int -> pool.firstOrNull { it.id.value == id } }
            put("starters", ints(HandKinds.starters(main, { r[it] }, find).sorted())); put("interaction", ints(HandKinds.interaction(main, find).sorted()))
        })) }
    }

    private fun role(card: Int): String? = when (card - BASE) { in 1..3 -> "Starters"; in 4..6 -> "Extenders"; 7 -> "Bricks"; else -> null }

    private fun situations(): List<ParityCase> = buildList {
        val hands = listOf(
            rated("a", 1), rated("b", 2, hand = cs(5, 4, 3, 2, 1)), rated("c", 3, stratum = Stratum.G1_SECOND, hand = cs(1, 2, 3, 4, 5, 6), opponent = cs(21, 22, 23, 24, 25)).copy(sixth = c(6)),
            rated("d", 4, stratum = Stratum.G1_SECOND, hand = cs(1, 2, 3, 4, 6, 5), opponent = cs(25, 24, 23, 22, 21)).copy(sixth = c(5)), rated("e", 5, stratum = Stratum.G1_SECOND, hand = cs(1, 2, 3, 4, 6, 5), opponent = cs(25, 24, 23, 22, 21)),
            rated("f", 6, stratum = Stratum.SIDED_FIRST, hand = cs(1, 1, 7, 8, 9), opponent = cs(23, 24, 25, 26, 27, 28)), rated("g", 7, stratum = Stratum.ALONE_FIRST, opponent = null), rated("h", 8, stratum = Stratum.ALONE_SECOND, hand = emptyList(), opponent = null),
            compared("i", 9), compared("j", 10, left = cs(6, 1, 2, 3, 4), right = cs(1, 2, 3, 4, 5)), compared("k", 11, left = cs(1, 2, 3, 4, 5), right = cs(1, 2, 3, 4, 5)),
            compared("l", 12, stratum = Stratum.G1_SECOND, left = cs(1, 2, 3), right = cs(4, 5, 6), opponent = emptyList()).copy(leftSixth = c(3), rightSixth = c(4)),
            compared("m", 13, stratum = Stratum.G1_SECOND, left = cs(6, 5, 4), right = cs(3, 2, 1), opponent = emptyList()).copy(leftSixth = c(4), rightSixth = c(2)),
            compared("n", 14, stratum = Stratum.G1_SECOND, left = cs(6, 5, 4), right = cs(3, 2, 1), opponent = emptyList()).copy(leftSixth = c(4), rightSixth = c(3)),
            rated("o", 15).copy(stratum = "NEVER"), rated("p", 16, hand = cs(1, 2, 3), opponent = emptyList()),
        )
        val similar = Similarity(::role, INTERACTION)
        for (a in hands) add(case("alike/${a.id}", "alike", { put("trial", trialJson(a)); put("others", buildJsonArray { hands.forEach { add(trialJson(it)) } }) }, buildJsonArray {
            for (b in hands) {
                val x = Situation.of(a)
                val y = Situation.of(b)
                add(if (x == null || y == null) JsonNull else buildJsonObject { put("same", x.same(y)); put("like", bits(similar.of(x, y))); put("cards", bits(Similarity.jaccard(x.hand, y.hand))); put("turn", bits(Similarity.turn(x.stratum, y.stratum))) })
            }
        }))
        val mix = SplitMix(0x7E11L)
        repeat(10) { i ->
            val log = logOf(mix, 14 + 6 * i, i % 3 == 0, 0.6)
            val target = Situation.of(log.trials[mix.below(log.trials.size)])!!
            val asOf = if (i % 2 == 0) Long.MAX_VALUE else log.trials[log.trials.size * 2 / 3].at
            val exclude = if (i % 4 == 1) log.trials.take(5).map { it.id }.toSet() else emptySet()
            val k = if (i == 7) 60 else ExampleBank.K
            add(case("nearest/$i", "nearest", {
                put("log", logJson(log)); put("target", trialJson(StoredTrial("t", stratum = target.stratum.name, kind = if (target.other != null) "compare" else "rate", hand = if (target.other == null) target.hand else emptyList(), left = if (target.other != null) target.hand else emptyList(), right = target.other.orEmpty(), opponent = target.opponent, sixth = if (target.other == null) target.draw else null, leftSixth = if (target.other != null) target.draw else null, rightSixth = target.otherDraw)))
                put("asOf", asOf); put("exclude", strings(exclude)); put("k", k)
            }, buildJsonArray { ExampleBank.nearest(target, log.trials, similar, log.notes, k, asOf, exclude).forEach { e -> add(buildJsonObject { put("id", e.trial.id); put("like", bits(e.similarity)); put("notes", strings(e.notes.map { it.text })) }) } }))
            add(case("repeats/$i", "repeats", { put("log", logJson(log)) }, strings(Repeats.of(log.trials).sorted())))
        }
        // Notes written before the hand, at its very moment and after it.
        val noted = listOf(rated("a", 10), rated("b", 20, hand = cs(1, 2, 3, 4, 7)))
        val written = listOf(TrialNote("a", "before", 11), TrialNote("b", "just before", 29), TrialNote("a", "at", 30), TrialNote("a", "after", 31))
        val asked = rated("t", 0, null, hand = cs(1, 2, 3, 4, 8))
        add(case("nearest/notes", "nearest", {
            put("log", logJson(ShootoutLog(deck = "d", trials = noted, notes = written))); put("target", trialJson(asked)); put("asOf", 30L); put("exclude", strings(emptyList())); put("k", 6)
        }, buildJsonArray { ExampleBank.nearest(Situation.of(asked)!!, noted, similar, written, 6, 30L, emptySet()).forEach { e -> add(buildJsonObject { put("id", e.trial.id); put("like", bits(e.similarity)); put("notes", strings(e.notes.map { it.text })) }) } }))
        val twice = listOf(rated("a", 10), rated("b", 10), rated("c", 10, hand = cs(1, 2, 3, 4, 7)), rated("d", 11, hand = cs(7, 4, 3, 2, 1)))
        add(case("repeats/one moment", "repeats", { put("log", logJson(ShootoutLog(deck = "d", trials = twice))) }, strings(Repeats.of(twice).sorted())))
        val backwards = listOf(rated("late", 30), rated("early", 10), rated("middle", 20))
        add(case("repeats/backwards", "repeats", { put("log", logJson(ShootoutLog(deck = "d", trials = backwards))) }, strings(Repeats.of(backwards).sorted())))
        for (raw in ParityStir.texts("answers", listOf("Clear win", "coin flip", "LEAN_LOSS", "Plays through"), listOf("_", "-", " ", "1", "5", "win", "loss", "+")).map { "$it " } + listOf(null, "", "1", " 5 ", "0", "6", "Clear win", "lean-win", "COIN_FLIP", "coin flip", "Plays through", "bricks", "Likely Not", "clear", "+2", "-1", "\u0663", "Lean loss.")) add(case("answer/$raw", "parse-answer", { put("raw", raw) }, words(JudgeBrief.parseAnswer(raw)?.name)))
        for (h in listOf(emptyList(), cs(1), cs(2, 1, 2, 3, 1, 2))) add(case("names/${h.size}", "names", { put("ids", ints(h)) }, words(JudgeBrief.names(h, ::name))))
    }

    private fun range(r: Range): JsonArray = buildJsonArray { add(bits(r.lower)); add(bits(r.upper)) }

    private fun agreement(): List<ParityCase> = buildList {
        val answers = Answer.entries.map { it.name } + listOf(null, "MAYBE")
        add(case("agrees", "agrees", {}, buildJsonArray { for (a in Answer.entries) for (b in Answer.entries) add(Agreement.agrees(a, b)) }))
        for (p in listOf(rated("a", 1), rated("a", 1, "CLEAR_LOSS"), rated("a", 1, null), rated("a", 1, "MAYBE"), compared("a", 1), compared("a", 1, null)))
            add(case("agrees-with/${p.kind}/${p.given}", "agrees-with", { put("trial", trialJson(p)); put("answers", strings(answers)) }, buildJsonArray { for (a in answers) for (q in listOf(null, "left", "right")) add(Agreement.agrees(p, a, q)) }))
        for ((k, n) in listOf(0.0 to 0.0, 0.0 to 1.0, 1.0 to 1.0, 9.0 to 10.0, 10.0 to 10.0, 13.5 to 15.0, 20.0 to 20.0, 3.0 to 2.0, -1.0 to 4.0, 45.0 to 90.0, 0.5 to 0.5, 1.0 to -1.0))
            add(case("wilson/$k/$n", "wilson", { put("k", bits(k)); put("n", bits(n)) }, buildJsonArray { add(range(Agreement.wilson(k, n))); add(range(Agreement.wilson(k, n, 1.96))) }))
        val base = AiVerdict("LEAN_WIN", sure = 0.8, asked = 5, question = "Is it?")
        val verdicts = listOf(
            base, base.copy(asked = null), base.copy(examples = listOf("b")), base.copy(examples = listOf("z")), base.copy(examples = listOf("early")), base.copy(examples = listOf("early", "late")), base.copy(examples = listOf("gone")), base.copy(examples = listOf("other")),
            base.copy(rubric = "r", rubricAt = 99), base.copy(rubric = "r", rubricAt = 100), base.copy(rubric = "r"), base.copy(rubricAt = 200), base.copy(rubric = "r", rubricAt = 101), base.copy(examples = listOf("level")), base.copy(examples = listOf("never")), base.copy(kind = "own"),
        )
        val around = listOf(rated("early", 50), rated("other", 60, hand = cs(1, 2, 3, 4, 7)), rated("level", 100, hand = cs(1, 2, 3, 4, 8)), rated("late", 200, hand = cs(1, 2, 3, 4, 9)), rated("never", 10, hand = cs(9)).copy(stratum = "NEVER"))
        verdicts.forEachIndexed { i, v ->
            for (p in listOf(rated("b", 100), rated("b", 100, "CLEAR_LOSS").copy(sawAi = true), rated("b", 100).copy(stratum = "NEVER"))) {
                val log = around + p + rated("b-ai", 101, "COIN_FLIP").copy(judge = "ai", of = "b", ai = v) + rated("lone", 102).copy(judge = "ai", ai = v) + rated("lost", 103).copy(judge = "ai", of = "gone", ai = v) + rated("of-ai", 104).copy(judge = "ai", of = "b-ai", ai = v)
                add(pairsCase("pairs/$i/${p.given}/${p.stratum}", log))
            }
        }
        add(pairsCase("pairs/bare", listOf(rated("a", 9), rated("a-ai", 10).copy(judge = "ai", of = "a"), rated("c", 7).copy(ai = AiVerdict("CLEAR_WIN", asked = 1)), rated("d", 6).copy(ai = AiVerdict()), compared("e", 9).copy(ai = AiVerdict(prefer = "right", sure = 0.4)), compared("f", 3), compared("f-ai", 4, "left").copy(judge = "ai", of = "f"), rated("f", 5))))
        // Ai's trial and the verdict on it say two things: the trial's own answer is the one read.
        add(pairsCase("pairs/two answers", listOf(
            rated("a", 1), rated("a-ai", 2, "LEAN_WIN").copy(judge = "ai", of = "a", ai = AiVerdict("CLEAR_LOSS")), rated("b", 3, "CLEAR_LOSS"), rated("b-ai", 4, "LEAN_WIN").copy(judge = "ai", of = "b", ai = AiVerdict("CLEAR_LOSS")),
            compared("c", 5), compared("c-ai", 6, "left").copy(judge = "ai", of = "c", ai = AiVerdict(prefer = "right")),
        )))
        for (p in listOf(rated("a", 1), rated("a", 1, "CLEAR_LOSS"), rated("a", 1, null), compared("a", 1))) for (q in listOf(null, " ", "Is it?")) for (sure in listOf(null, 0.59, 0.6)) for (since in listOf(null, 3, 4)) {
            val v = AiVerdict("LEAN_WIN", "left", sure, question = q)
            add(case("asks/${p.kind}/${p.given}/$q/$sure/$since", "asks", { put("trial", trialJson(p)); put("verdict", verdictJson(v)); put("since", since) }, buildJsonObject { put("asks", Apprentice.asks(v, p, since)) }))
        }
    }

    private fun pairsCase(name: String, trials: List<StoredTrial>): ParityCase = case(name, "pairs", { put("log", logJson(ShootoutLog(deck = "d", trials = trials))) }, buildJsonObject {
        val pairs = JudgedPair.all(trials, ::kindOf)
        Trust.drift(pairs).let { d -> put("drift", buildJsonArray { add(d.seen); add(bitsOrNull(d.sameSeen)); add(d.blind); add(bitsOrNull(d.sameBlind)) }) }
        put("pairs", buildJsonArray { pairs.forEach { p -> add(buildJsonObject {
            put("person", p.person.id); put("ai", p.aiTrial?.id); put("agrees", p.agrees); put("heldOut", p.heldOut); put("kind", p.kind); put("seen", p.seen); put("sure", bitsOrNull(p.sure)); put("at", p.at); put("counts", p.counts); put("same", p.same)
        }) } })
    })

    private fun ablation(): List<ParityCase> = buildList {
        val mix = SplitMix(0xAB1AL)
        for (n in listOf(0, 1, 29, 30, 31, 40, 50, 51, 60, 75)) {
            val trials = List(n) { i ->
                val hand = cs(1 + mix.below(9), 1 + mix.below(9), 1 + mix.below(9))
                val t = if (mix.below(4) == 0) compared("t$i", 1000L - (i % 7) * 10 + i * 20, if (mix.below(9) == 0) null else "left", left = hand, right = cs(1, 2, 3)) else rated("t$i", 1000L - (i % 7) * 10 + i * 20, if (mix.below(9) == 0) null else "LEAN_WIN", hand = hand)
                when (mix.below(12)) { 0 -> t.copy(sawAi = true); 1 -> t.copy(judge = "ai"); else -> t }
            }
            for (k in listOf(0, 1, 5, 20)) add(case("pick/$n/$k", "pick", { put("log", logJson(ShootoutLog(deck = "d", trials = trials))); put("n", k) }, buildJsonObject {
                put("blind", JudgeAblation.blind(trials).size); put("pick", JudgeAblation.pick(trials, k)?.let { l -> strings(l.map { it.id }) } ?: JsonNull); put("short", JudgeAblation.short(trials, k))
            }))
        }
        val people = List(24) { i -> if (i % 5 == 4) compared("p$i", i.toLong()) else rated("p$i", i.toLong(), Answer.entries[i % 5].name) }
        repeat(7) { r ->
            val said = JudgeAblation.Variant.entries.filter { r != 3 || it != JudgeAblation.Variant.NO_RUBRIC }.flatMap { v ->
                people.filter { mix.below(10) > 0 }.map { p -> JudgeAblation.said(p, v, if (p.kind == "rate") Answer.entries[mix.below(if (r % 2 == 0) 5 else 3)].name else null, if (p.kind == "compare") listOf("left", "right")[mix.below(2)] else null, if (mix.below(5) == 0 || r == 5) null else mix.below(101) / 100.0) }
            } + (if (r == 6) listOf(JudgeAblation.Said("p0", "FULL", agrees = true), JudgeAblation.Said("p0", "FULL", agrees = false), JudgeAblation.Said("p1", "LATER")) else emptyList())
            // One against six is a chance of an eighth, half a hundredth over twelve: its word would turn on a last digit.
            val clear = said.filterNot { r == 0 && it.variant == "NO_EXAMPLES" && it.trial == "p0" }
            val run = JudgeAblation.Run("r$r", 5, hands = people.map { it.id }, said = if (r == 4) clear.filter { it.variant == "FULL" } else clear)
            add(case("score/$r", "score", { put("log", JsonPrimitive(JudgeAblation.encode(JudgeAblation.Log(runs = listOf(run))))) }, buildJsonArray {
                JudgeAblation.score(run).forEach { s -> add(buildJsonObject {
                    put("variant", s.variant.name); put("agreed", s.agreed); put("of", s.of); put("range", range(s.range)); put("brier", bitsOrNull(s.brier)); put("lost", s.lost); put("gained", s.gained); put("p", near(s.p)); put("share", bits(s.share)); put("words", JudgeAblation.words(s))
                }) }
            }))
        }
        for (p in people.take(5) + rated("n", 1, null)) for (v in JudgeAblation.Variant.entries) add(case("said/${p.id}/$v", "said", { put("trial", trialJson(p)); put("variant", v.name) }, JsonPrimitive(JudgeAblation.encode(JudgeAblation.Log(runs = listOf(JudgeAblation.Run("r", 1, said = listOf(JudgeAblation.said(p, v, "LEAN_WIN", "left", 0.25)))))))))
        add(case("score/none", "score", { put("log", JsonPrimitive(JudgeAblation.encode(JudgeAblation.Log(runs = listOf(JudgeAblation.Run("r", 1)))))) }, JsonArray(emptyList())))
    }

    private fun writeJson(w: MemoryWrite): JsonElement = when (w) {
        is MemoryWrite.Done -> buildJsonObject { put("doc", w.doc.render()); put("said", w.message) }
        is MemoryWrite.Refused -> buildJsonObject { put("refused", w.message) }
    }

    private fun rubrics(): List<ParityCase> = buildList {
        val texts = listOf(null, "", "  \n", "# Rubric: d\n\n- One rule.\n- Two rules\n  go on.\n", "- Only this", "No entries here", "- a\n- a\n", "- \u00e9\u4e00 \ud83d\ude00")
        (texts + ParityStir.texts("rubrics", texts.filterNotNull(), listOf("\n- ", "- ", "\n", "# ", "  ", "Two", "Only", "\n\n", "\u00a7"))).forEachIndexed { i, t -> add(case("rubric/$i", "rubric", { put("text", t) }, buildJsonObject {
            put("alone", Rubric.read(t, "Made-up Deck", null).render()); put("against", Rubric.read(t, "Made-up Deck", "Made-up Two").render()); put("hash", Rubric.hash(t)); put("prompt", Rubric.forPrompt(t))
            val doc: MemoryDoc = Rubric.read(t, "d", null)
            put("add", writeJson(Rubric.add(doc, "A new rule."))); put("long", writeJson(Rubric.add(doc, "x".repeat(601)))); put("most", writeJson(Rubric.add(doc, "x".repeat(600))))
            put("replace", writeJson(Rubric.replace(doc, "Only", "Another"))); put("remove", writeJson(Rubric.remove(doc, "Two")))
            put("full", writeJson(Rubric.add(MemoryDoc(emptyList(), List(11) { n -> "$n" + "y".repeat(539) }), "z".repeat(80))))
        })) }
        for ((r, a) in listOf(null to 5L, 4L to 5L, 5L to 5L, 6L to 5L)) add(case("before/$r/$a", "before", { put("rubric", r); put("answered", a) }, buildJsonObject { put("before", Rubric.before(r, a)) }))
        for (m in listOf(-1L, 0, 1, 1_760_000_000_000)) add(case("file-time/$m", "file-time", { put("at", m) }, buildJsonObject { put("at", Rubric.fileTime(m)) }))
        val said = listOf("Only wins when the starter resolves", "The starter is stopped; loses", "starter, starter, STARTER!", "Extender without a starter", "no extender here", "extender plus made-up line", "Caf\u00e9 lines go long", "caf\u00e9 again and the line", "line4 line", "because they have first turn")
        fun themes(name: String, notes: List<TrialNote>, min: Int, max: Int) = add(case("themes/$name", "themes", { put("log", logJson(ShootoutLog(deck = "d", notes = notes))); put("min", min); put("max", max) }, buildJsonArray { RubricNotes.recurring(notes, min, max).forEach { t -> add(buildJsonObject { put("word", t.word); put("notes", strings(t.notes.map { it.text })) }) } }))
        val notes = said.mapIndexed { i, s -> TrialNote("t$i", s, i.toLong()) }
        themes("three", notes, 3, 5); themes("two", notes, 2, 5); themes("one", notes, 1, 4); themes("one trial", notes.map { it.copy(trial = "t") }, 1, 5); themes("none", emptyList(), 1, 5)
        themes("twice on one", notes + notes.map { it.copy(text = it.text + " resolves") }, 2, 9)
        val apart = listOf("alpha", "bravo", "cobalt", "delta").mapIndexed { i, s -> TrialNote("t$i", s, i.toLong()) }
        for (max in listOf(1, 2, 3, 4, 5)) themes("apart $max", apart, 1, max)
        ParityStir.texts("note words", said, said + listOf("'", "-", "\u2019", "when", "they")).forEachIndexed { i, t ->
            add(case("words/shaken ${i + 1}", "note-words", { put("text", t) }, strings(RubricNotes.words(t))))
            themes("shaken ${i + 1}", notes.take(4) + TrialNote("t", t, 9) + TrialNote("u", t.lowercase(), 9), 1 + i % 3, 5)
        }
        for (t in said + listOf("", "\u4e00\u4e8c\u4e09\u56db \u0661\u0662\u0663\u0664", "don't can't abcd", "\u0130stanbul")) add(case("words/${(said + "").indexOf(t)}/${t.length}", "note-words", { put("text", t) }, strings(RubricNotes.words(t))))
    }

    private fun gates(): List<ParityCase> = buildList {
        // The numbers and words themselves, some of which only a screen reads.
        add(case("constants", "constants", {}, buildJsonObject {
            put("shootout_log.RATE", StoredTrial.RATE)
            put("shootout_log.COMPARE", StoredTrial.COMPARE)
            put("shootout_log.LEFT", StoredTrial.LEFT)
            put("shootout_log.RIGHT", StoredTrial.RIGHT)
            put("shootout_log.PERSON", StoredTrial.PERSON)
            put("shootout_log.AI", StoredTrial.AI)
            put("shootout_paths.FOLDER", ShootoutPaths.FOLDER)
            put("shootout_paths.ALONE", ShootoutPaths.ALONE)
            put("shootout_paths.RUBRIC", ShootoutPaths.RUBRIC)
            put("shootout_paths.PRIORS", ShootoutPaths.PRIORS)
            put("shootout_paths.ABLATION", ShootoutPaths.ABLATION)
            put("shootout_paths.VERSUS", ShootoutPaths.VERSUS)
            put("shootout_priors.BY_AI", ShootoutPriors.BY_AI)
            put("shootout_priors.BY_PERSON", ShootoutPriors.BY_PERSON)
            put("shootout_priors.MOST_STEPS", ShootoutPriors.STEPS.last)
            put("agreement.CALIBRATION", TeachModes.CALIBRATION)
            put("agreement.EXAM", TeachModes.EXAM)
            put("agreement.APPRENTICE", TeachModes.APPRENTICE)
            put("agreement.SUPERVISED", TeachModes.SUPERVISED)
            put("agreement.SOLO", TeachModes.SOLO)
            put("agreement.AUDIT", TeachModes.AUDIT)
            put("apprentice.EVERY", Apprentice.EVERY)
            put("apprentice.UNSURE", bits(Apprentice.UNSURE))
            put("example_bank.CARDS", bits(Similarity.CARDS))
            put("example_bank.ROLES", bits(Similarity.ROLES))
            put("example_bank.TURN", bits(Similarity.TURN))
            put("example_bank.OPPONENT", bits(Similarity.OPPONENT))
            put("example_bank.K", ExampleBank.K)
            put("rubric.LIMIT", Rubric.LIMIT)
            put("rubric.ENTRY", Rubric.ENTRY)
            put("rubric.FILE_SLACK_MS", Rubric.FILE_SLACK_MS)
            put("teach_steps.HANDS", TeachGate.HANDS)
            put("teach_steps.APPRENTICE_HANDS", TeachSteps.APPRENTICE_HANDS)
            put("teach_steps.SUPERVISED_HANDS", TeachSteps.SUPERVISED_HANDS)
            put("trust.STALE", bits(Trust.STALE))
            put("trust.EARLY_RATE", bits(Trust.EARLY_RATE))
            put("trust.CALIBRATION_ECE", bits(Trust.CALIBRATION_ECE))
            put("trust.AUDIT_RATE", bits(Trust.RATE))
            put("trust.RECHECK", Trust.RECHECK)
            put("trust.MIN_SURE", Trust.MIN_SURE)
            put("trust.EARLY", Trust.EARLY)
            put("trust.CALIBRATION_MIN", Trust.CALIBRATION_MIN)
            put("trust.REFRESH_EVERY", TrustRefresh.EVERY)
        }))
        val logs = listOf(
            ShootoutLog(deck = "d"), ShootoutLog(deck = "d", trust = TrustSettings()), ShootoutLog(deck = "d", trials = listOf(rated("a", 1))), ShootoutLog(deck = "d", trials = listOf(rated("a", 1), rated("b", 1).copy(judge = "ai"))),
            ShootoutLog(deck = "d", trials = listOf(rated("a", 1).copy(mode = "exam"))), ShootoutLog(deck = "d", trials = listOf(rated("a", 1).copy(ai = AiVerdict()))), ShootoutLog(deck = "d", trials = List(29) { rated("a$it", 1) }), ShootoutLog(deck = "d", trials = List(30) { rated("a$it", 1) }), ShootoutLog(deck = "d", trials = List(31) { rated("a$it", 1) }),
        )
        logs.forEachIndexed { i, l -> add(case("gate/$i", "gate", { put("log", logJson(l)) }, buildJsonObject {
            val t = TeachGate.tally(l)
            put("hands", t.hands); put("taught", t.taught); put("shown", TeachGate.shown(t)); put("rubric", TeachGate.shown(t, true)); put("toGo", TeachGate.toGo(t)); put("line", TeachGate.line(t, "Ai"))
            put("sum", buildJsonArray { listOf(false, true).forEach { taught -> val sum = t + TeachGate.Tally(2, taught); add(buildJsonArray { add(sum.hands); add(sum.taught) }) } })
        })) }
        for (audit in listOf(true, false)) for (n in listOf(0, 9, 10, 11)) add(case("refresh/$audit/$n", "refresh", { put("audit", audit); put("since", n) }, buildJsonObject { put("due", TrustRefresh.due(audit, n)) }))
        for (n in listOf(0, 19, 20, 21)) add(case("audit-rate/$n", "audit-rate", { put("solo", n) }, buildJsonObject { put("rate", bits(Trust.auditRate(n))) }))
        for (a in TeachAction.entries) add(case("label/$a", "label", { put("action", a.name) }, buildJsonObject {
            put("bare", TeachSteps.label(a, "Ai")); put("begun", TeachSteps.label(a, "Ai", TeachSteps.CalibrationRun("s", 3, 1, 1, 5, null))); put("waiting", TeachSteps.label(a, "Ai", TeachSteps.CalibrationRun("s", 3, 0, 0, 5, null)))
        }))
        val name = "Ai"
        add(case("help", "help", { put("name", name) }, strings(listOf(ShootoutTrustWords.barHelp(name), ShootoutTrustWords.sureHelp(name), ShootoutTrustWords.kindHelp(name)) + StepState.entries.map(TeachSteps::status))))
        for (l in listOf(-12.0, -1.5, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 2.5, 3.5)) add(case("lean/$l", "lean", { put("points", bits(l)) }, words(ShootoutTrustWords.lean(l))))
        for (s in listOf(0.5, 0.85, 0.9, 1.0)) for (n in listOf(1, 2, 12)) for (bar in listOf(0.8, 0.9)) add(case("ceiling/$s/$n/$bar", "ceiling", { put("self", bits(s)); put("repeats", n); put("bar", bits(bar)) }, words(ShootoutTrustWords.ceiling(s, n, bar))))
        add(case("bars", "bars", {}, buildJsonArray { Trust.BARS.forEach { add(bits(it)) } }))
    }

    // ---- the gate ---------------------------------------------------------------------------------------------------

    private fun kindOf(t: StoredTrial): String? = Stratum.entries.firstOrNull { it.name == t.stratum }?.let { HANDS.of(it, if (t.kind == StoredTrial.COMPARE) t.left else t.hand, t.opponent).key }

    /**
     * A log of [n] hands a person judged, most answered by Ai too, by every way the app has: held out or shown, seen or
     * blind, on today's decks or older ones, some repeated, audited or judged alone. [agree] is how often Ai follows.
     */
    private fun logOf(mix: SplitMix, n: Int, alone: Boolean, agree: Double, narrow: Boolean = false, settings: TrustSettings? = null, auditMiss: Int = 4): ShootoutLog {
        val strata = Stratum.entries.filter { it.alone == alone }.let { if (narrow) it.take(1) else it }
        val out = ArrayList<StoredTrial>()
        val notes = ArrayList<TrialNote>()
        for (i in 0 until n) {
            val at = 10_000L + i * 100L - (if (mix.below(9) == 0) 100 else 0)
            val again = out.filter { it.judge == "person" && it.kind == "rate" }.takeIf { it.isNotEmpty() && mix.below(8) == 0 }?.let { it[mix.below(it.size)] }
            val st = strata[mix.below(strata.size)]
            fun hand(size: Int) = List(size) { c(if (narrow && it == 0) 1 else 1 + mix.below(9)) }
            val theirs = if (alone) null else List(st.opponentHandSize) { c(if (narrow && it == 0) 21 else 21 + mix.below(9)) }
            val answer = mix.below(5)
            var person = when {
                again != null -> again.copy(id = "p$i", at = at, answer = Answer.entries[(again.answer?.let { a -> Answer.entries.indexOfFirst { it.name == a } } ?: 2).let { (it + mix.below(3)).coerceAtMost(4) }].name, reason = "repeat", ai = null, sawAi = false, mode = null)
                mix.below(6) == 0 -> compared("p$i", at, listOf("left", "right")[mix.below(2)], hand(st.handSize), hand(st.handSize), theirs, st)
                else -> rated("p$i", at, Answer.entries[answer].name, hand(st.handSize), theirs, st)
            }
            val mode = listOf("apprentice", "apprentice", "supervised", "audit", "audit", "calibration", "solo", null)[mix.below(8)]
            person = person.copy(mode = mode.takeIf { it != "solo" }, session = "s${i / 25}", sawAi = mode == "supervised" || mix.below(12) == 0)
            val follows = mix.below(1000) < agree * 1000 && !(mode == "audit" && mix.below(auditMiss) == 0)
            val given = person.answer?.let { a -> Answer.entries.indexOfFirst { it.name == a } }
            val said = given?.let { g -> if (follows) (g + mix.below(3) - 1).coerceIn(0, 4) else (g + 3) % 5 }?.let { Answer.entries[it].name }
            val prefer = person.prefer?.let { if (follows) it else if (it == "left") "right" else "left" }
            val verdict = AiVerdict(
                said, prefer, sure = if (mix.below(10) == 0) null else listOf(0.55, 0.7, 0.8, 0.85, 0.9, 0.95, 1.0)[mix.below(7)], print = listOf("now", "now", "now", "now", "then", null)[mix.below(6)],
                asked = if (mix.below(15) == 0) null else at - 50, kind = if (mix.below(3) == 0) kindOf(person) else null, examples = if (out.isNotEmpty() && mix.below(4) == 0) listOf(out[mix.below(out.size)].id) else emptyList(),
                rubric = if (mix.below(3) == 0) "r" else null, rubricAt = if (mix.below(3) == 0) at - 90 + mix.below(100) else null,
            )
            when {
                mode == "solo" -> out += person.copy(judge = "ai", answer = said, prefer = prefer, mode = "solo", ai = verdict, sawAi = false)
                mix.below(7) == 0 -> out += person.copy(ai = verdict)
                mix.below(9) == 0 -> out += person
                else -> { out += person; out += person.copy(id = "a$i", judge = "ai", of = person.id, answer = said, prefer = prefer, at = at + 5, ai = verdict, sawAi = false, mode = if (mode == "calibration") (if (i % 25 > 3 || i / 25 == 0) "exam" else "calibration") else mode) }
            }
            if (mix.below(6) == 0) notes += TrialNote("p$i", "made-up note $i", at + mix.below(300), if (mix.below(2) == 0) "Is it?" else null)
        }
        return ShootoutLog(deck = "d", opponent = if (alone) null else "o", trials = out, notes = notes, trust = settings)
    }

    private fun kindTrust(k: KindTrust, bar: Double): JsonObject = buildJsonObject {
        put("kind", k.kind.key); put("agree", bits(k.agree)); put("pairs", bits(k.pairs)); put("range", range(k.range)); put("sureAgree", bits(k.sureAgree)); put("surePairs", bits(k.surePairs)); put("sureRange", range(k.sureRange))
        put("current", k.current); put("stale", k.stale); put("open", k.open); put("why", k.why); put("audits", k.audits); put("misses", k.misses); put("closedAt", k.closedAt); put("solo", k.solo); put("share", bitsOrNull(k.share))
        put("words", ShootoutTrustWords.kind(k)); put("status", ShootoutTrustWords.status(k)); put("needed", ShootoutTrustWords.sureNeeded(k)); put("reason", ShootoutTrustWords.reason(k, bar))
    }

    private fun steps(p: TeachProgress): JsonElement = buildJsonObject {
        put("next", p.next?.number); put("steps", buildJsonArray { p.steps.forEach { add(strings(listOf("${it.number}", it.name, it.state.name, it.status, it.words, it.action.name, it.label))) } })
    }

    private fun state(s: TrustState): JsonObject = buildJsonObject {
        put("kinds", buildJsonArray { s.kinds.forEach { add(kindTrust(it, s.settings.bar)) } })
        put("ordered", strings(ShootoutTrustWords.ordered(s.kinds).map { it.kind.key })); put("open", strings(s.open.map { it.kind.key }))
        put("n", s.calibration.n); put("brier", bits(s.calibration.brier)); put("ece", bits(s.calibration.ece)); put("calibrated", s.calibration.calibrated); put("certainty", ShootoutTrustWords.certainty(s.calibration))
        put("bins", buildJsonArray { s.calibration.bins.forEach { b -> add(buildJsonObject { put("from", bits(b.from)); put("to", bits(b.to)); put("n", b.n); put("said", bits(b.said)); put("agreed", bits(b.agreed)); put("words", ShootoutTrustWords.certaintyBin(b)) }) } })
        put("audits", buildJsonArray { s.audits.forEach { a -> add(strings(listOf(a.kind, "${a.at}", "${a.agrees}", a.person.id, a.ai?.id))) } })
        put("seen", s.seen.seen); put("sameSeen", bitsOrNull(s.seen.sameSeen)); put("blind", s.seen.blind); put("sameBlind", bitsOrNull(s.seen.sameBlind)); put("drift", bitsOrNull(s.seen.drift))
        put("pairs", s.pairs); put("counted", s.counted); put("solo", s.solo); put("answers", s.aiAnswers); put("self", bitsOrNull(s.selfAgree)); put("repeats", s.repeats); put("headline", ShootoutTrustWords.headline(s, "Ai"))
    }

    private fun trusts(): List<ParityCase> = buildList {
        fun trust(name: String, log: ShootoutLog, alone: Boolean, print: String?) = add(case("trust/$name", "trust", { put("log", logJson(log)); put("alone", alone); put("print", print) }, buildJsonObject {
            val s = Trust.read(log.trials, log.trusted, alone, print, ::kindOf)
            put("state", state(s)); put("steps", steps(TeachSteps.read(log, s, print, "Ai")))
            put("runs", buildJsonArray { TeachSteps.calibrationRuns(log.trials).forEach { r -> add(strings(listOf(r.session, "${r.judged}", "${r.examined}", "${r.agreed}", "${r.at}", r.print, "${r.examinedWhole}"))) } })
        }))
        trust("empty", ShootoutLog(deck = "d"), false, null)
        trust("empty alone", ShootoutLog(deck = "d", trust = TrustSettings(solo = true)), true, "now")
        val mix = SplitMix(0x6A7EL)
        val bars = listOf(TrustSettings(0.8, 0.8), TrustSettings(0.8, 0.8, true), TrustSettings(0.5, 0.7, true), null, TrustSettings(0.9, 0.55), TrustSettings(0.75, 0.9, true))
        for (i in 0 until 26) {
            val narrow = i % 4 != 0
            val n = listOf(5, 12, 24, 40, 60, 90)[i % 6]
            trust("$i", logOf(mix, n, i % 5 == 1, listOf(1.0, 0.95, 0.8, 0.5)[i % 4], narrow, bars[(i / 2) % 6], if (i % 3 == 0) 100 else 3), i % 5 == 1, if (i % 7 == 6) null else "now")
        }
        ParityStir.made("trusts") { i, r ->
            val alone = r.below(5) == 0
            val settings = if (r.below(5) == 0) null else TrustSettings(0.5 + r.below(10) * 0.05, 0.5 + r.below(10) * 0.05, r.below(3) > 0)
            trust("random $i", logOf(r, r.below(70), alone, 0.5 + r.below(6) * 0.1, r.below(4) > 0, settings, if (r.below(3) == 0) 100 else 2 + r.below(5)), alone, listOf("now", "now", "then", null)[r.below(4)])
            emptyList<ParityCase>()
        }
        // One kind of hand, answer by answer: open at the tenth it is sure of, closed by its second miss, earned again.
        fun pair(i: Int, agrees: Boolean, mode: String, print: String? = "now", sure: Double = 0.9) = listOf(
            rated("p$i", 1000L + 10 * i, "COIN_FLIP").copy(mode = mode), rated("a$i", 1001L + 10 * i, if (agrees) "COIN_FLIP" else "CLEAR_LOSS").copy(judge = "ai", of = "p$i", mode = mode, ai = AiVerdict(if (agrees) "COIN_FLIP" else "CLEAR_LOSS", sure = sure, asked = 1, print = print)),
        )
        fun solo(i: Int) = rated("s$i", 1000L + 10 * i + 5).copy(judge = "ai", mode = "solo", ai = AiVerdict("LEAN_WIN", sure = 0.9))
        val eighty = TrustSettings(0.8, 0.8, true)
        for (n in listOf(8, 9, 10, 11)) trust("sure $n", ShootoutLog(deck = "d", trials = (0 until n).flatMap { pair(it, true, "apprentice") } + solo(n), trust = eighty), false, "now")
        val earned = (0 until 20).flatMap { pair(it, true, "apprentice") }
        for (misses in 0..3) trust("audits missed $misses", ShootoutLog(deck = "d", trials = earned + (20 until 26).flatMap { pair(it, it >= 20 + misses, "audit") + solo(it) }, trust = eighty), false, "now")
        trust("audits missed late", ShootoutLog(deck = "d", trials = earned + (20 until 50).flatMap { pair(it, it < 48, "audit") }, trust = eighty), false, "now")
        for (again in listOf(5, 12)) trust("earned again $again", ShootoutLog(deck = "d", trials = earned + (20 until 22).flatMap { pair(it, false, "audit") + solo(it) } + (22 until 22 + again).flatMap { pair(it, true, "apprentice") + solo(it) }, trust = eighty), false, "now")
        for (n in listOf(0, 1, 2, 3, 4)) for (k in listOf(0, 1)) trust("older decks, $n on today's, $k missed", ShootoutLog(deck = "d", trials = (0 until 24).flatMap { pair(it, true, "calibration", "then") } + (24 until 24 + n).flatMap { pair(it, it >= 24 + k, "apprentice") }, trust = eighty), false, "now")
        // Six sure answers that name no deck beside twenty on older decks: only one hand is on today's.
        trust("no print named", ShootoutLog(deck = "d", trials = (0 until 20).flatMap { pair(it, true, "calibration", "then") } + (20 until 26).flatMap { pair(it, true, "apprentice", null) } + pair(26, true, "apprentice"), trust = eighty), false, "now")
        // The same hand met again by chance is no repeat; one shown again is.
        for (reason in listOf("plain", "chosen", "repeat")) trust("met again, $reason", ShootoutLog(deck = "d", trials = listOf(rated("a", 1), rated("b", 2).copy(reason = reason), rated("c", 3, "CLEAR_LOSS").copy(reason = reason))), false, null)
        trust("neither answered", ShootoutLog(deck = "d", trials = listOf(rated("p", 1, null).copy(mode = "supervised"), rated("a", 2, null).copy(judge = "ai", of = "p"), rated("q", 3).copy(mode = "supervised"), rated("b", 4).copy(judge = "ai", of = "q"))), false, null)
        // A log not in order, hands on today's decks it was not sure of, and a miss that leaves enough.
        for (i in 0..2) logOf(SplitMix(0x0DDL + i), 60, false, 0.9, true, eighty, 4).let { trust("backwards $i", it.copy(trials = it.trials.reversed()), false, "now") }
        trust("older decks, unsure on today's", ShootoutLog(deck = "d", trials = (0 until 24).flatMap { pair(it, true, "calibration", "then") } + (24 until 30).flatMap { pair(it, true, "apprentice", "now", if (it < 26) 0.9 else 0.5) }, trust = eighty), false, "now")
        trust("older decks, one of twelve missed", ShootoutLog(deck = "d", trials = (0 until 24).flatMap { pair(it, true, "calibration", "then") } + (24 until 36).flatMap { pair(it, it > 24, "apprentice") }, trust = eighty), false, "now")
        trust("half a hand", ShootoutLog(deck = "d", trials = (0 until 5).flatMap { pair(it, true, "apprentice", "then") } + pair(9, true, "apprentice"), trust = eighty), false, "now")
        trust("one half", ShootoutLog(deck = "d", trials = pair(1, true, "apprentice", "then") + pair(2, false, "apprentice", "then"), trust = eighty), false, "now")
        for (whole in listOf(true, false)) for (print in listOf("now", "then", null)) trust("exam $whole $print", ShootoutLog(deck = "d", trials = (0 until 4).flatMap { i -> pair(i, i > 0, "calibration", print).map { t -> if (t.judge == "ai") t.copy(mode = "exam") else t.copy(session = "x") } }.let { if (whole) it else it.dropLast(1) }), false, "now")
        for ((h, q) in listOf(39 to 0, 40 to 1, 41 to 2)) trust("apprentice $h", ShootoutLog(deck = "d", trials = List(h) { rated("p$it", it.toLong()).copy(mode = "apprentice") } + rated("saw", 99).copy(mode = "apprentice", sawAi = true), notes = List(q) { TrialNote("p0", "n", 1, "Is it?") } + TrialNote("p1", "n", 1)), false, "now")
        for (h in listOf(1, 19, 20)) trust("supervised $h", ShootoutLog(deck = "d", trials = (0 until h).flatMap { listOf(if (it % 6 == 5) compared("p$it", 10L * it).copy(mode = "supervised", sawAi = true) else rated("p$it", 10L * it).copy(mode = "supervised", sawAi = true), if (it % 6 == 5) compared("a$it", 10L * it + 1, listOf("left", "right", null)[it % 3]).copy(judge = "ai", of = "p$it", ai = AiVerdict(prefer = "left")) else rated("a$it", 10L * it + 1, listOf("LEAN_WIN", "CLEAR_WIN", null)[it % 3]).copy(judge = "ai", of = "p$it", ai = AiVerdict("LEAN_WIN"))) }), false, null)
    }
}
