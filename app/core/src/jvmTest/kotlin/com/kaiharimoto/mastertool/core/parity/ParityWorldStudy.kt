package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.library.LibraryDoc
import com.kaiharimoto.mastertool.core.ai.library.LibraryHit
import com.kaiharimoto.mastertool.core.ai.library.LibraryKind
import com.kaiharimoto.mastertool.core.cards.BanlistHistory
import com.kaiharimoto.mastertool.core.cards.LimitationList
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelFork
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxFinding
import com.kaiharimoto.mastertool.core.duel.effects.FxLevel
import com.kaiharimoto.mastertool.core.duel.effects.FxPlayed
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishHost
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.parity.ParityWorldPages.cut
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.world.FieldKind
import com.kaiharimoto.mastertool.core.world.Goals
import com.kaiharimoto.mastertool.core.world.InstrumentForm
import com.kaiharimoto.mastertool.core.world.Instruments
import com.kaiharimoto.mastertool.core.world.TerminalCommand
import com.kaiharimoto.mastertool.core.world.TerminalHistory
import com.kaiharimoto.mastertool.core.world.WorldApi
import com.kaiharimoto.mastertool.core.world.WorldHost
import com.kaiharimoto.mastertool.core.world.WorldKnowledge
import com.kaiharimoto.mastertool.core.world.WorldPage
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull

/*
 * R7.6a, the World's studies: every instrument, the form each is asked by, the Terminal's lines, and the one door a script
 * asks the app through. All of them ask [host], a made-up library the runner makes the same: the lane world-api reads it
 * whole, so the two cannot part.
 *
 * An answer in which Kotlin names a real card, or quotes a call that does, is held by its digest and length ([masked]).
 * What a posterior's draws decide is held near, and only that.
 */
internal object ParityWorldStudy {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("world-hands", "com.kaiharimoto.mastertool.core.world: HandInstruments, HandMath, Goals, Instruments, Study", asked("hands", hands)),
        ParityLane("world-decks", "com.kaiharimoto.mastertool.core.world: DeckInstruments, CardText, Instruments, Study", asked("decks", decks)),
        ParityLane("world-games", "com.kaiharimoto.mastertool.core.world: MatchupInstrument, MatchMath, Study", asked("games", games)),
        ParityLane("world-goldfish", "com.kaiharimoto.mastertool.core.world.GoldfishInstrument", asked("goldfish", goldfish)),
        ParityLane("world-forms", "com.kaiharimoto.mastertool.core.world: InstrumentForm, Instruments.declared, claims, splitList; Goals.words", forms()),
        ParityLane("world-terminal", "com.kaiharimoto.mastertool.core.world: TerminalCommand, TerminalHistory", terminal()),
        ParityLane("world-api", "com.kaiharimoto.mastertool.core.world.WorldApi", api()),
        ParityLane("world-table", "com.kaiharimoto.mastertool.core.world.WorldApi: the duel tables a script opens", tables()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")
    private fun json(t: String) = Json.parseToJsonElement(t) as JsonObject

    /** The names Kotlin's own words quote. */
    private val real = listOf("Ash Blossom", "Ash line", "Snake-Eye", "Called by the Grave", "Droll", "Light and Darkness", "Infinite Impermanence", "Tenpai")
    internal fun masked(t: String): String = if (real.none { it in t }) t else "sha ${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"

    // ---- The library every study asks --------------------------------------------------------------------------------

    private val named = ParityWorldPages.cards.associateBy { it.name }
    private val pool: List<Card> = ParityWorldPages.cards.map { c ->
        when (c.name) {
            "Pond Newt" -> c.copy(alternateIds = listOf(c.id, CardId(900001101)))
            "Pond Call" -> c.copy(tcgBanStatus = BanStatus.LIMITED, ocgBanStatus = BanStatus.FORBIDDEN)
            "Quiet Bell" -> c.copy(tcgBanStatus = BanStatus.SEMI_LIMITED)
            "Pond Gate" -> c.copy(linkValue = 2, linkMarkers = listOf("Left", "Right"))
            "Reed Dancer" -> c.copy(pendulumScale = 4)
            else -> c
        }
    } + FxRef.cards

    private fun copies(vararg xs: Pair<String, Int>) = xs.flatMap { (n, k) -> List(k) { named.getValue(n).id } }
    private val pond = DeckEntry("d1", "Pond Study", Deck(
        main = copies("Pond Newt" to 2) + CardId(900001101) + copies("Pond Heron" to 3, "Pond Warden" to 2, "Reed Otter" to 3, "Pond Call" to 1, "Quiet Bell" to 2, "Marsh Tuner" to 3, "Marsh Lantern" to 3, "Reed Dancer" to 2, "Pond Snare" to 3, "Quiet Wall" to 3, "Bell & Candle, the Quiet Pair" to 3, "7 Reed Fish" to 3, "Reed Field" to 3, "Marsh Draw" to 3),
        extra = copies("Reed Knight" to 1, "Pond Twins" to 2, "Pond Gate" to 2, "Marsh Colossus" to 1),
        side = copies("Marsh Rite" to 2, "Quiet Bell" to 1, "7 Reed Fish" to 2) + CardId(900009999),
    ), 0, 0)
    private val marsh = DeckEntry("d2", "Marsh List", Deck(main = copies("Marsh Lantern" to 19, "Marsh Tuner" to 21) + List(3) { CardId(900009999) } + copies("Marsh Lantern" to 1, "Pond Gate" to 1), extra = copies("Marsh Colossus" to 3)), 0, 0)
    private val bare = DeckEntry("d3", "Nothing Yet", Deck(), 0, 0)
    private val example = DeckEntry("d4", "Example Deck", Deck(main = FxRef.cards.filter { !it.isExtraDeck }.map { it.id }.take(20).flatMap { listOf(it, it) }, extra = FxRef.cards.filter { it.isExtraDeck }.map { it.id }.take(6)), 0, 0)

    private val played = List(64) { i ->
        val r = SplitMix(9_100L + i)
        val foe = listOf("w1" to "Moor Stags", "w2" to "Tide Bells", "Fen Owls" to "Fen Owls", "w3" to "Dune Foxes", "w4" to "Glass Moths", "w5" to "Never Won")[r.below(6)]
        val result = if (foe.first == "w5") TestGame.LOSS else listOf(TestGame.WIN, TestGame.WIN, TestGame.LOSS, TestGame.LOSS, TestGame.DRAW, TestGame.WIN, TestGame.WIN)[r.below(7)]
        TestGame("g$i", i.toLong(), listOf("d1", "d1", "d1", "d2", null)[r.below(5)], foe.first, foe.second, listOf("FIRST", "SECOND")[r.below(2)], 1 + r.below(3), result, if (result == TestGame.LOSS) listOf("BRICK", "TIME", null)[r.below(3)] else null)
    } + List(21) { i ->
        // One opponent always beaten, and one only ever drawn with.
        TestGame("s$i", 100L + i, if (i < 20) "d1" else "d4", if (i < 20) "w6" else "w7", if (i < 20) "Tame Hares" else "Even Herons", listOf("FIRST", "SECOND")[i % 2], 1, if (i < 20) TestGame.WIN else TestGame.DRAW)
    }

    private val lines = listOf(
        LimitationList(Format.TCG, "April 2030 Lists (TCG)", "2030-04-01", "2030-06-30", linkedMapOf("Pond Call" to BanStatus.LIMITED, "Nobody's Card" to BanStatus.FORBIDDEN, "quiet bell" to BanStatus.SEMI_LIMITED)),
        LimitationList(Format.TCG, "July 2030 Lists (TCG)", "2030-07-01", null, linkedMapOf("Pond Newt" to BanStatus.FORBIDDEN, "Quiet Bell" to BanStatus.UNLIMITED, "Reed Otter" to BanStatus.LIMITED)),
    )
    private val history = BanlistHistory(Format.TCG, lines)
    private val files = mapOf("lib/odds.js" to "var lib = 1;", "notes/plan.md" to List(4000) { "line $it of the plan, and a few words more to fill it out" }.joinToString("\n"))
    private val docs = LibraryKind.entries.mapIndexed { i, k -> LibraryDoc("ai/doc-$i.md", k, listOf("deck:d1", "web:w1", "ai")[i % 3], "Document $i", 100L * i, 7L * i) }
    private val known = object : WorldKnowledge {
        override fun list(scope: String?) = docs.filter { scope == null || it.scope == scope }
        override fun read(path: String, from: Int) = docs.firstOrNull { it.path == path }?.let { it to WorldPage.of("The words of ${it.title}. ".repeat(12), from, 200) }
        override fun search(q: String, scope: String?, limit: Int) = list(scope).filter { q in it.title }.take(maxOf(0, limit)).map { LibraryHit(it, it.bytes, "a line of ${it.title}", emptyList()) }
    }
    private val byId = pool.flatMap { c -> (listOf(c.id) + c.alternateIds).map { it.value to c } }.toMap()
    private val targets = listOf(
        """{"name":"Two Examples","all":[{"t":"controls","where":{"t":"name-has","word":"Example"},"n":2}]}""", """{"name":"A set card","all":[{"t":"set","n":1}]}""",
    ).mapIndexed { i, t -> json(t).let { GoldfishCodec.target("t$i", "${(it["name"] as JsonPrimitive).content}", "d4", it["all"], EndBoard.PERSON) } }
    private val trust = run {
        fun entry(c: Int): FxEntry {
            val script = runCatching { FxRef.script(c) }.getOrNull() ?: return FxEntry(c)
            val findings = if (c == FxRef.LAMP) listOf(FxFinding(FxLevel.WARNING, "lint-cost", "a warning", "e1")) else emptyList()
            return FxEntry(c, "h", FxRead.Script(script), report = FxReport(c, findings))
        }
        // Some of the deck's cards have no effect written, so are played as inert.
        FxTrust(FxRef.cards.map { it.id.value }.filter { it != FxRef.COLOSSUS && it != FxRef.TINKER }.associateWith(::entry), FxPlayed()) { code -> byId[code]?.id?.value ?: code }
    }

    internal fun live(): DuelFork.Source {
        val seats = listOf(pond, marsh).mapIndexed { i, d -> SeatSetup("Seat $i", d.deck.main.map { it.value }, d.deck.extra.map { it.value }, d.id, d.name) }
        var g = DuelGame.start(DuelHeader(id = "live-1", seed = 99, seats = seats))
        g = g.act(DuelAction.Draw(0, 1), 0).game
        g = g.act(DuelAction.EndTurn, 0).game
        return DuelFork.source(g, 1, DuelBrief.SELF)
    }

    internal val host: WorldHost = object : WorldHost {
        override fun cardById(id: Int) = byId[id]
        override fun cardNamed(name: String) = pool.firstOrNull { it.name.equals(name.trim(), ignoreCase = true) }
        override fun search(query: String, limit: Int) = pool.filter { query.lowercase() in it.name.lowercase() }.take(limit)
        override fun deck(id: String?) = decks().firstOrNull { it.id == (id ?: "d1") }
        override fun decks() = listOf(pond, marsh, bare, example)
        override fun groups(deckId: String) = if (deckId != "d1") emptyMap() else linkedMapOf(
            "Starters" to copies("Pond Newt" to 1, "Pond Call" to 1).map { it.value } + 900001101, "Hand traps" to copies("Quiet Bell" to 1).map { it.value },
            "Extenders" to copies("Pond Heron" to 1, "Reed Otter" to 1, "Marsh Colossus" to 1).map { it.value }, "Bricks" to copies("Pond Warden" to 1, "Marsh Rite" to 1).map { it.value } + 900009999, "Rest" to copies("Reed Field" to 1).map { it.value },
        )
        override fun games() = played
        override fun combos(deckId: String) = when (deckId) {
            "d1" -> listOf(Combo("c1", "Newt line", "d1", listOf("Pond Newt", "Pond Heron"), listOf("s h1 m1"), "a note"), Combo("c2", "Two starters", "d1", listOf("Starters", "Starters")), Combo("c3", "Any reed", "d1", listOf("any(Reed Otter, Reed Dancer)", "Extenders")))
            "d4" -> listOf(Combo("e1", "Scout alone", "d4", listOf("Example Scout"), listOf("summon Example Scout to m1")))
            else -> emptyList()
        }
        override fun field(deckId: String?) = if (deckId == "d1") linkedMapOf("w1" to 30, "w2" to 25, "Fen Owls" to 20, "w9" to 10) else emptyMap()
        override fun file(path: String) = files[path]
        override fun banlists(region: Format) = if (region == Format.TCG) history else null
        override fun today() = "2030-08-02"
        override fun now() = 1_000L
        override fun liveDuel() = live()
        override fun knowledge() = known
        override fun goldfish(): GoldfishHost = object : GoldfishHost {
            override val trust = ParityWorldStudy.trust
            override fun doc(deckId: String) = GoldfishDoc(deck = deckId, targets = if (deckId == "d4") targets else emptyList())
            override val defaultHands = 7
        }
    }

    // ---- The instruments ---------------------------------------------------------------------------------------------

    private val near = setOf("bo3", "low", "high", "point")
    private val clock = Regex("; \\d+ ms$")

    /** An instrument's lines, its boards and its answer; what is held near taken out of the answer and put beside it. */
    private fun ran(name: String, args: JsonObject): JsonElement {
        val r = try { Instruments.run(name, args, host) } catch (e: IllegalArgumentException) { return p("refused: ${masked(cut(e.message))}") } catch (e: IllegalStateException) { return p("refused: ${e.message}") }
        val beside = mutableListOf<JsonElement>()
        fun held(e: JsonElement): JsonElement = when (e) {
            is JsonObject -> JsonObject(e.mapValues { (k, v) -> if (name == "matchups" && k in near && v is JsonPrimitive) p("near").also { beside += ParityWorldPages.near(v.doubleOrNull!!) } else held(v) })
            is JsonArray -> JsonArray(e.map(::held))
            else -> e
        }
        val kept = held(r.answer)
        val answer = "$kept"
        val said = r.lines.map { masked(it.replace(clock, "; a while")) } + r.boards.flatMap { b -> listOf("${b.id} ${b.kind} ${b.title}", masked(b.payload), b.note) } + masked(answer) + Instruments.claims(kept)
        return if (beside.isEmpty()) words(said) else JsonObject(mapOf("said" to words(said), "near" to JsonArray(beside)))
    }

    private val hands = listOf(
        "openings" to "{}", "openings" to """{"trials":0}""", "openings" to """{"trials":2000,"seed":7,"goal":2,"samples":6}""", "openings" to """{"trials":300,"goal":5,"samples":0}""", "Openings " to """{"deck":"Marsh List","conditions":"Marsh Lantern>=2","trials":500}""", "opening" to """{"deck":"d2"}""", "openings" to """{"deck":"d3"}""", "openings" to """{"deck":"nobody"}""",
        "openings" to """{"trials":-5,"conditions":["Starters>=1 & Hand traps>=1 | Extenders>=2","Pond Newt=0","any(Reed Otter, \"Bell & Candle, the Quiet Pair\")>=1"]}""", "openings" to """{"trials":1000001,"conditions":["Starters>=1"],"samples":1}""", "openings" to """{"trials":100,"conditions":["reach(Pond Newt)>=1 and Bricks<=1","Starters<1","Pond Newt=3"]}""",
        "openings" to """{"trials":20,"samples":9}""", "openings" to """{"trials":20,"conditions":["any(${(1..63).joinToString { "x" }})>=1"]}""", "openings" to """{"trials":10,"conditions":["${pool.take(20).joinToString(" & ") { "\\\"${it.name}\\\"<=3" }} & ${FxRef.cards.joinToString(" & ") { "\\\"${it.name}\\\"<=3" }}"]}""",
        "openings" to """{"trials":20,"groups":{"A":["Pond Newt"],"B":["Reed Otter"],"C":["Quiet Bell"],"D":["Pond Call"],"E":["Reed Field"],"F":["Marsh Tuner"],"G":["Quiet Wall"]}}""", "openings" to """{"trials":20,"groups":{"Starters (all)":["Pond Newt","Pond Call"]}}""", "openings" to """{"trials":20,"groups":{"A":[900000001,"Pond Newt"]}}""", "openings" to """{"trials":20,"conditions":["ANY(Pond Newt, Reed Otter)>=1 & Reach(Pond Newt)>=1"]}""",
        "openings" to """{"conditions":["Qxiet Wxlx>=1"]}""", "openings" to """{"conditions":["Qxixt Wxlx>=1"]}""", "openings" to """{"trials":10,"conditions":[${pool.take(12).joinToString { "\"\\\"${it.name}\\\">=1\"" }}]}""",
        "openings" to """{"deck":"d2","conditions":["Marsh Lantern>1"],"out":["Marsh Lantern"],"trials":200,"seed":3}""", "openings" to """{"conditions":[]}""", "openings" to """{"conditions":["Startrs>=1"]}""", "openings" to """{"conditions":["pond newtt>=1"]}""", "openings" to """{"conditions":["Starters"]}""", "openings" to """{"conditions":[${List(13) { "\"Starters>=1\"" }.joinToString()}]}""", "openings" to """{"condition":"Marsh Rite>=1","trials":50}""",
        "openings" to """{"groups":{"A":["Pond Newt",900001002,"reed otter"],"B":"Quiet Bell","C":[]},"trials":100}""", "openings" to """{"groups":{"A":[900000999]}}""", "openings" to """{"groups":{"A":["Pond Newtt"]}}""", "openings" to """{"groups":{"A":{"x":1}}}""", "openings" to """{"groups":7}""", "openings" to """{"groups":null,"trials":10,"samples":0}""", "openings" to """{"groups":{},"trials":10}""", "openings" to """{"groups":{"A, B":["Pond Newt"],"My starters":["Pond Newt"],"C":["Marsh Rite",[1]]},"trials":10}""",
        "openings" to """{"out":["Pond Call"],"in":"Marsh Rite","trials":100}""", "openings" to """{"out":["Marsh Rite"]}""", "openings" to """{"out":["Pond Gate"],"in":["Reed Knight","900001003"],"trials":0}""", "openings" to """{"out":["Nobody"]}""", "openings" to """{"deck":"OPEN","trials":20,"seed":-3}""",
        "openings" to """{"trials":0,"conditions":["any(${listOf("Pond Newt", "Pond Heron", "Pond Warden", "Reed Otter").joinToString()})>=2 | Quiet Bell>=1 & Marsh Tuner>=1 & Marsh Lantern>=1 & Reed Dancer>=1 & Pond Snare>=1 & Quiet Wall>=1 & Reed Field>=1 & 7 Reed Fish>=1"]}""",
        "ratios" to """{"condition":"Starters>=1","card":"Pond Newt"}""", "ratios" to """{"condition":"Starters>=1","card":"Pond Call","also":"Bricks=0"}""", "ratios" to """{"condition":"Starters>=1","card":"quiet bell","keep_size":false}""", "ratios" to """{"conditions":["Starters>=1 & Hand traps>=1"],"card":"Reed Otter","cut":"Reed Field","from":1,"to":2}""", "ratios" to """{"condition":"Starters>=1","card":"Pond Gate"}""", "ratios" to """{"condition":"Starters>=1","card":"Pond Newtt"}""",
        "ratios" to """{"condition":"Starters>=1","group":"starters"}""", "ratios" to """{"condition":"Hand traps>=1","group":"Hand traps"}""", "ratios" to """{"condition":"Starters>=1","group":"Starters","from":2,"to":6,"cut":"Rest"}""", "ratios" to """{"condition":"Starters>=1 & Pond Newt>=1","group":"Starters","from":3,"keep_size":"false"}""", "ratios" to """{"condition":"Starters>=1","group":"Extenders","from":45}""", "ratios" to """{"condition":"Starters>=1","group":"Nobody"}""",
        "ratios" to """{"condition":"Starters>=1","card":"Quiet Bell","cut":"Reed Field"}""", "ratios" to """{"condition":"Starters>=1","card":"Quiet Bell","cut":"Rest"}""", "ratios" to """{"condition":"Starters>=1 & Reed Otter>=1","card":"Pond Newt","cut":"Reed Otter"}""", "ratios" to """{"condition":"Starters>=1"}""", "ratios" to """{"condition":"Starters>=1","grow":"3"}""", "ratios" to """{"condition":"Starters>=1","grow":99,"keep_size":null}""", "ratio" to "{}", "ratios" to """{"condition":"Starters>=1","cut":"Nobody"}""", "ratios" to """{"condition":"Starters>=1","cut":"Pondd Newt","card":"Pond Newt"}""", "ratios" to """{"deck":"d2","condition":"Marsh Lantern>=1 & Marsh Tuner>=1","card":"Reed Otter","to":3}""", "ratios" to """{"deck":"d2","condition":"Marsh Lantern>=1 & Marsh Tuner>=1 & #900009999=0","card":"Reed Otter"}""",
        "optimize" to """{"roles":{"Starters":[8,12],"Hand traps":[9,12],"Bricks":2},"goal":"Starters>=1 & Hand traps>=1"}""", "optimize" to """{"roles":{"A":[3,9],"B":[3,9]},"goal":"A>=1 & B>=1","versus":"B>=2","size":[40,42],"turn":"first","top":4}""", "optimise" to """{"roles":{"Starters":[1,6],"Bricks":[0,4]},"goal":"any(Starters, bricks)>=2 | Starters>=1","versus":"Bricks=0","turn":"Second","deck":"d1"}""", "optimizer" to """{"roles":{"A":60},"goal":"A>=5","size":60}""",
        "optimize" to """{"roles":{"A":[0,9],"B":[0,9]},"goal":"A>=1 & B>=1 & any(A, B)>=2 & B<=4 & A<=4","versus":"A>=1 & B>=1 & any(A, B)>=3 & B<=3 & A<=3","top":99}""", "optimize" to """{"roles":{"A":[0,2],"B":1},"goal":"A>=1","top":0,"size":[40,60]}""", "optimize" to """{"roles":{${"ABCDEFGH".map { "\"$it\":1" }.joinToString()}},"goal":"A>=1"}""", "optimize" to """{"roles":{${"ABCDEFGHI".map { "\"$it\":1" }.joinToString()}},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":45},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":-99999999999},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":2147483647,"B":2147483647},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":[-3,2],"B":-2000000000,"C":-2000000000},"goal":"A>=1 & B>=0"}""", "optimize" to "{}", "optimize" to """{"roles":{},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":[5,2]},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":"x"},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":{}},"goal":"A>=1"}""", "optimize" to """{"roles":{"A":1},"goal":"B>=1"}""", "optimize" to """{"roles":{"A":1}}""", "optimize" to """{"roles":{"A":1},"goal":"A>=1","size":39}""", "optimize" to """{"roles":{"A":1},"goal":"A>=1","size":[40,61]}""", "optimize" to """{"roles":{"A":1},"goal":"A>=1","size":{}}""", "optimize" to """{"roles":{"A":1},"goal":"A>=1","turn":"third"}""", "optimize" to """{"roles":{"A":[0,60],"B":[0,60],"C":[0,99]},"goal":"A>=1"}""",
        "draws" to """{"target":"Pond Newt","turns":25}""", "draws" to "{}", "draws" to """{"target":"Pond Newt","turns":3}""", "draws" to """{"target":"Starters","turns":20,"extra":[1,"2",null,-1]}""", "draw-into" to """{"conditions":["Starters>=1","Bricks=0"],"extra":2}""", "draw" to """{"extra":{}}""", "draws" to """{"target":"Nobody"}""", "draws" to """{"turns":0,"extra":"x"}""", "draws" to """{"target":"Starters","extra":60}""",
        "combos" to "{}", "combo" to """{"deck":"d2"}""", "combo_odds" to """{"combos":[{"name":"One","needs":["Pond Newt"]},{"needs":["Starters","Hand traps"]},{"name":"None","needs":[]}]}""", "combos" to """{"combos":[{"name":"x"}]}""", "combos" to """{"combos":[{"needs":7}]}""", "combos" to """{"combos":[7]}""", "combos" to """{"combos":[]}""", "combos" to """{"combos":[{"needs":["Nobody"]}]}""", "combos" to """{"combos":[{"needs":["Starters","Starters","any(Pond Newt, Reed Otter)","Extenders"]}]}""",
        "combos" to """{"combos":[{"name":"wide","needs":["any(Pond Newt, Reed Otter)","any(Pond Newt, Quiet Bell)","any(Pond Newt, Pond Heron)","any(Pond Newt, Marsh Tuner)","any(Pond Newt, Reed Field)","any(Pond Newt, Pond Snare)"]}]}""", "combos" to """{"combos":[${List(13) { """{"needs":["Pond Newt"]}""" }.joinToString()}]}""",
        "siding" to """{"out":["2 Quiet Bell"],"in":["2 Marsh Rite"]}""", "siding" to """{"out":["Quiet Bell"],"in":["Marsh Rite"]}""", "side" to """{"out":{"Quiet Bell":2},"in":{"marsh rite":2}}""", "side_plan" to """{"out":{"Pond Warden":2,"Pond Heron":"1"},"in":{"7 Reed Fish":2,"Quiet Bell":1,"Reed Otter":1},"conditions":["Hand traps>=1","Bricks=0"]}""", "siding" to """{"out":{"Reed Field":1},"in":{"Marsh Rite":0,"7 Reed Fish":1}}""", "siding" to """{"out":{"Reed Field":2},"in":{"Marsh Lantern":2}}""", "siding" to """{"out":{"Quiet Bell":9}}""", "siding" to "{}", "siding" to """{"in":{"Marsh Rite":-2}}""", "siding" to """{"in":7}""", "siding" to """{"in":{"Nobody":1}}""", "siding" to """{"out":{"Reed Field":{}},"in":[]}""", "siding" to """{"in":["7 Reed Fish",null]}""", "siding" to """{"out":["Reed Field"],"in":{"Marsh Rite":1}}""",
        "guide" to "{}", "list" to "{}", "hologram" to "{}", "" to "{}",
    )
    private val decks = listOf(
        "card_web" to "{}", "web" to """{"deck":"d2"}""", "card-web" to """{"include":["Main","side"]}""", "card_web" to """{"include":[]}""", "card_web" to """{"include":"main"}""", "card_web" to """{"groups":{"Reeds":["Reed Otter","Reed Knight"]},"include":["main","extra","side"]}""", "card_web" to """{"deck":"d4"}""", "card_web" to """{"deck":"d3"}""",
        "composition" to "{}", "composition" to """{"deck":"d2"}""", "composition" to """{"deck":"d4"}""", "composition" to """{"deck":"d1","out":["Reed Knight","Pond Twins","Pond Twins","Pond Gate","Pond Gate","Marsh Colossus"]}""",
    )
    private val games = listOf(
        "matchups" to "{}", "matchups" to """{"deck":"all"}""", "matchup" to """{"deck":" ALL ","shares":{"moor stags":40,"w2":"35","Nobody":5,"Moor Stags":10}}""", "matchups" to """{"deck":"Marsh List"}""", "matchups" to """{"deck":"d3"}""", "matchups" to """{"deck":"d4"}""", "matchups" to """{"deck":"x"}""", "matchups" to """{"deck":"open","shares":{}}""", "matchups" to """{"shares":{"w5":100,"w1":0,"w3":-4,"w4":[1]}}""", "matchups" to """{"deck":"all","shares":7}""",
    )
    private val goldfish = listOf(
        "goldfish" to """{"deck":"d4","target":"Two Examples","hands":2}""", "goldfish" to """{"deck":"d4","target":"t1","going":"second","hands":14,"seed":5,"budget":300}""", "goldfish" to """{"deck":"d4","target":"two examples","hands":20,"budget":150}""", "goldfish" to """{"deck":"d4","target":"t0","combo":"scout","hands":60}""", "goldfish" to """{"deck":"d4","target":"t0","combo":"nobody"}""", "goldfish" to """{"target":"t0","combo":"x"}""",
        "goldfish" to """{"deck":"d4","target":"t0","hands":1,"first":"second","budget":100}""", "goldfish" to """{"deck":"d4"}""", "goldfish" to "{}", "goldfish" to """{"deck":"d4","target":"three"}""", "goldfish" to """{"deck":"d4","target":null}""", "goldfish" to """{"deck":"d4","target":[1]}""", "goldfish" to """{"deck":"d4","target":{"all":[{"t":"controls","where":{"t":"name-has","word":"Example Sc"},"n":1}]},"hands":9,"budget":200}""", "goldfish" to """{"deck":"d4","target":{"name":"x","all":[{"t":"later"}]}}""", "goldfish" to """{"deck":"d4","target":{"name":"x"}}""",
        "goldfish" to """{"deck":"d4","target":"t0","hands":0}""", "goldfish" to """{"deck":"d4","target":"t0","hands":20001}""", "goldfish" to """{"deck":"d4","target":"t0","budget":99}""", "goldfish" to """{"deck":"d4","target":"t0","going":"third"}""", "goldfish" to """{"deck":"d4","target":"t0","first":false,"budget":120}""", "goldfish" to """{"deck":"d4","target":"t0","first":"yes","budget":120}""", "goldfish" to """{"deck":"d4","target":{"name":"Big","all":[{"t":"controls","where":{"t":"name","card":${FxRef.COLOSSUS}}}]}}""",
    )

    /** Whether a made-up question may be asked at all: not one that would be answered for minutes. */
    private fun light(args: JsonObject): Boolean {
        fun n(k: String) = (args[k] as? JsonPrimitive)?.doubleOrNull ?: 0.0
        val wide = (args["roles"] as? JsonObject)?.values?.fold(1.0) { a, v -> a * ((v as? JsonArray)?.let { xs -> xs.mapNotNull { (it as? JsonPrimitive)?.doubleOrNull }.let { if (it.size == 2) (it[1] - it[0] + 1).coerceAtLeast(1.0) else 1.0 } } ?: 1.0) } ?: 1.0
        val many = listOf("out", "in").any { k -> (args[k] as? JsonObject)?.values.orEmpty().any { v -> ((v as? JsonPrimitive)?.doubleOrNull ?: 0.0) > 60 } }
        return n("trials") <= 3000 && ("trials" in args || "openings" !in "$args") && n("hands") <= 60 && n("budget") <= 300 && ("combos" in "$args" || "target" !in args || "budget" in args || "combo" in args) && wide <= 1500 && !many
    }

    private fun asked(lane: String, all: List<Pair<String, String>>): List<ParityCase> = buildList {
        for ((name, t) in all) add(case("$name ${masked(t)}", "run", "name" to p(name), "args" to p(t), expect = ran(if (name == "matchup") "matchups" else name, json(t))))
        for ((name, seeds) in all.groupBy({ it.first }, { it.second })) {
            if (name in setOf("guide", "list", "", "hologram") || seeds.size < 2) continue
            ParityStir.documents("$lane $name", seeds.map { if (name == "openings" && "trials" !in it) it.replaceFirst("{", if (it == "{}") "{\"trials\":40" else "{\"trials\":40,") else it }).forEach { t ->
                val args = runCatching { json(t) }.getOrNull() ?: return@forEach
                if (!light(args) || (name == "openings" && "trials" !in args)) return@forEach
                val got = runCatching { ran(name, args) }.getOrNull() ?: return@forEach
                add(case("shaken $name $t", "run", "name" to p(name), "args" to p(t), expect = got))
            }
        }
    }

    // ---- The forms ---------------------------------------------------------------------------------------------------

    private fun forms(): List<ParityCase> = buildList {
        InstrumentForm.ALL.forEach { f -> add(case("the form of ${f.instrument}", "form", "name" to p(f.instrument), expect = words(listOf(f.question) + f.fields.map { masked("$it") }))) }
        add(case("no such form", "form", "name" to p("hologram"), expect = p(InstrumentForm.of("hologram"))))
        add(case("what each instrument declares", "declared", expect = words(Instruments.ALL.map { "${it.name} ${InstrumentForm.declared(it)}" })))
        val typed = listOf("", "  ", "7", "-1", "0", "40-42", "40 \u2013 42", "1, 1, 2", "1.9", "x", "true", "Yes", "on", "off", "1", "{\"a\":1}", "[1,2]", "{", "\"a\"", "a\nb\n\n c ", "main, extra,", "99999999999", "99999999999999999999", "99999999999999999999-1", "Pond Newt", "1e3", "NaN", "50001", "+5", " 5 ", "x40-42", "40-", "-42")
        val r = SplitMix(211)
        for (f in InstrumentForm.ALL) {
            val each = f.fields.flatMap { field -> typed.map { listOf(it, field) } }
            add(case("typed into ${f.instrument}", "typed", "name" to p(f.instrument), "words" to words(typed), expect = words(each.map { (t, field) ->
                val key = (field as com.kaiharimoto.mastertool.core.world.FormField).name
                f.args(mapOf(key to "$t")).fold({ "$it" }, { masked("refused: ${it.message}") })
            })))
            // Each number at its least and its most, and one past them.
            val ends = f.fields.filter { it.kind == FieldKind.NUMBER }.flatMap { listOf(it.min - 1L, it.min, it.max, it.max + 1L) }.map { "$it" }.distinct()
            add(case("the ends of ${f.instrument}'s numbers", "typed", "name" to p(f.instrument), "words" to words(ends), expect = words(f.fields.flatMap { field -> ends.map { t -> f.args(mapOf(field.name to t)).fold({ "$it" }, { masked("refused: ${it.message}") }) } })))
            repeat(3) { i ->
                val values = f.fields.map { listOf(it.name, if (r.below(3) == 0) typed[r.below(typed.size)] else it.default) } + listOf(listOf("nobody", "7"))
                add(case("the whole of ${f.instrument} $i", "whole", "name" to p(f.instrument), "values" to steps(values), expect = p(f.args(values.associate { it[0] to it[1] }).fold({ "$it" }, { masked("refused: ${it.message}") }))))
            }
        }
        val conditions = listOf("Starters>=1 & Hand traps >= 1|Extenders>2", "\"Bell & Candle\"=0", "a<=3 b<1 c==2", "  ", "\"\"", "any(a, b)>=1", "\u201cPond\u201d>=1\n&  x>=2", "no sign")
        val all = conditions + ParityStir.texts("a condition", conditions, listOf(">=", "<=", "==", "=", "<", ">", "&", "|", " and ", " or ", "\"", "1", "12", "(", ")", "any(", "Pond Newt"))
        all.chunked(10).forEachIndexed { i, some -> add(case("conditions as words $i", "words", "texts" to words(some), expect = words(some.flatMap { listOf(Goals.words(it), try { "${Goals.parse(it)} ${Goals.parse(it).words}" } catch (e: IllegalArgumentException) { masked("refused: ${e.message}") }) }))) }
        val lists = listOf("\"a(b\", c", "\"a)b\", c", "a, b, \"c, d\"", "any(a, b), c", "", ",,", "\"a", "a)b,c", " x ,(y,z ,\")\"")
        (lists + ParityStir.texts("a list of names", lists, listOf(",", "\"", "(", ")", " "))).chunked(10).forEachIndexed { i, some -> add(case("lists of names $i", "split", "texts" to words(some), expect = words(some.map { Instruments.splitList(it) }))) }
        val answers = listOf("""{"rows":[{"condition":"Starters>=1","p":0.63219,"n":40,"ok":true},{"x":1.5}],"any":[1,2.004,-0.5]}""", "3", "\"x\"", "null", """{"a":{"b":{"c":0.999999}},"z":[]}""", """{"a":NaN,"b":[NaN,-0.0,Infinity]}""", """{"name":"${"long ".repeat(20)}","p":0.05}""", "{\"list\":[${List(30) { "$it" }.joinToString()}]}")
        (answers + ParityStir.documents("an answer", answers.filter { it.startsWith("{") })).forEach { t -> add(case("claims of $t", "claims", "text" to p(t), expect = words(Instruments.claims(Json.parseToJsonElement(t)) + "|" + Instruments.claims(Json.parseToJsonElement(t), 3)))) }
        val odd = listOf(0.0, 1.0, 0.63219, 0.0005, 0.0015, Double.NaN, -0.032, -0.00004, 0.12345, 1e-9)
        add(case("a chance and a change in words", "percent", "of" to words(odd), expect = words(odd.flatMap { listOf(Instruments.pct(it), Instruments.points(it)) })))
    }

    // ---- The Terminal ------------------------------------------------------------------------------------------------

    private fun terminal(): List<ParityCase> = buildList {
        val lines = listOf(
            "", "  ", "run openings.js", "run", "run notes/plan.md", "run ../x.js", "RUN  lib/odds.js ", "js 1 - 1", "node  x", "js", "py print(1)", "python3 x", "py", "tool", "tool openings", "tool openings {\"deck\":\"open\"}", "tool openings{\"deck\":\"d1\"}", "tool openings [1]", "tool openings {", "tool hologram", "tool guide", "instrument list {}", "tool  ratios {\"a\" : [1, null, 2.50]}",
            "open", "open world://home", "open world://boards/b3", "open nowhere", "open world://files/notes/plan.md", "open world://runs/zz", "ls", "ls lib", "ls ..", "dir notes/", "cat", "cat notes/plan.md", "type /etc", "clear", "node", "python", "python3", "python x", "dir", "type", "cls now", "help", "?", "sudo x", "ls\tlib", "tool \"openings\" {}",
        )
        val all = lines + ParityStir.texts("a line at the Terminal", lines, listOf("run", "js", "tool", "openings", "{", "}", "world://", "home", "..", "/", ".js", "ls", "cat", "\"", ":"))
        all.distinct().chunked(8).forEachIndexed { i, some -> add(case("lines $i", "lines", "lines" to words(some), expect = words(some.map { masked("${TerminalCommand.parse(it)}") }))) }
        add(case("the help", "help", expect = words(TerminalCommand.HELP.map { "$it" })))
        val names = listOf("odds.js", "openings.js", "out/plot.png", "notes/plan.md", "notes/plans.md", "a.py", "\u00e9t\u00e9.js", "\ud83c\udccf.js", "\ud83c\udcd0.js")
        val typed = listOf("", "r", "c", "ru", "run ", "run o", "run op", "run notes", "cat notes/p", "cat  notes/plan.", "ls z", "tool ", "tool c", "tool co", "tool card_w", "TOOL dr", "open ", "open world://f", "open world://files/o", "js 1", "  he", "x", "run \ud83c", "cat out/", "clear ")
        add(case("Tab", "complete", "typed" to words(typed.filter { t -> t.none { it.isSurrogate() } }), "files" to words(names), expect = words(typed.filter { t -> t.none { it.isSurrogate() } }.map { "${TerminalCommand.complete(it, names)}" })))
        add(case("Tab with instruments of its own", "complete-own", "typed" to words(listOf("tool a", "tool ab")), "own" to words(listOf("abc", "abd", "b")), expect = words(listOf("tool a", "tool ab").map { "${TerminalCommand.complete(it, emptyList(), listOf("abc", "abd", "b"))}" })))
        val r = SplitMix(307)
        for ((name, start) in listOf("none" to 0, "a few" to 3, "past the most" to 230)) {
            val h = TerminalHistory(List(start) { "old $it" })
            val made = List(80) { when (r.below(6)) { 0, 1 -> listOf("push", listOf("ls", " ls ", "", "run a.js", "new $it")[r.below(5)]); 2, 3, 4 -> listOf("up"); else -> listOf("down") } }
            add(case("lines typed before, $name", "history", "start" to p(start), "steps" to steps(made), expect = words(made.map { s -> when (s[0]) { "push" -> { h.push(s[1]); "${h.all.size} ${h.all.lastOrNull()}" }; "up" -> h.up(); else -> h.down() } } + h.all.take(3))))
        }
    }

    // ---- The door ----------------------------------------------------------------------------------------------------

    private fun called(api: WorldApi, name: String, args: JsonObject): String = masked(
        try { "${api.call(name, args)}" } catch (e: IllegalArgumentException) { "refused: ${cut(e.message)}" } catch (e: IllegalStateException) { "refused: ${e.message}" } catch (e: Exception) { "threw" },
    )

    private val plain = listOf(
        "card" to """{"q":"Pond Newt"}""", "card" to """{"name":"900001101"}""", "card" to """{"id":900001009}""", "card" to "{}", "card" to """{"q":"nobody"}""", "card" to """{"q":" 900001012 "}""", "card" to """{"q":"Marsh Draw"}""", "search" to """{"q":"reed"}""", "search" to """{"q":"a","limit":3}""", "search" to """{"limit":0}""", "search" to """{"q":"example","limit":9999}""",
        "decks" to "{}", "deck" to "{}", "deck" to """{"id":"d2"}""", "deck" to """{"id":"d3"}""", "deck" to """{"id":"x"}""", "banlist" to "{}", "banlist" to """{"date":"2030-05-01"}""", "banlist" to """{"date":"2029-01-01"}""", "banlist" to """{"date":"soon"}""", "banlist" to """{"region":" TCG ","date":" "}""", "banlist" to """{"region":"ocg"}""", "banlist" to """{"region":"mars"}""",
        "banStatus" to """{"title":"July 2030 Lists (TCG)","name":"Pond Newt"}""", "banStatus" to """{"title":"July 2030 Lists (TCG)","name":"900001101"}""", "banStatus" to """{"title":"July 2030 Lists (TCG)","name":"nobody's card"}""", "banStatus" to """{"title":"April 2030 Lists (TCG)","name":"Nobody's Card"}""", "banStatus" to """{"name":"x"}""", "banStatus" to """{"title":"x","name":"y"}""", "banStatus" to """{"title":"July 2030 Lists (TCG)"}""",
        "legal" to "{}", "legal" to """{"id":"d2","date":"2030-05-02"}""", "legal" to """{"id":"x"}""", "legal" to """{"date":"2020-01-01"}""", "legal" to """{"id":"d3"}""",
        "comb" to """{"n":40,"k":5}""", "comb" to """{"n":5,"k":40}""", "comb" to """{"n":100001,"k":1}""", "comb" to """{"n":2.5,"k":1}""", "comb" to """{"k":1}""", "comb" to """{"n":"NaN","k":1}""", "comb" to """{"n":-1,"k":1}""", "comb" to """{"n":100000,"k":50000}""", "hypergeo" to """{"N":40,"K":3,"n":5,"k":1}""", "atLeast" to """{"N":40,"K":"9","n":5,"k":1}""", "atMost" to """{"N":40,"K":9,"n":5,"k":1}""", "atLeast" to """{"N":40,"K":41,"n":5,"k":1}""", "atMost" to """{"N":10001,"K":1,"n":1,"k":1}""",
        "handOdds" to """{"groups":{"S":9,"H":12},"need":[{"group":"S","min":1},{"group":"H","min":1,"max":2}],"deck":40}""", "handOdds" to """{"groups":{"S":9},"need":[{"group":"S","min":2,"max":1},{"group":"none"}],"deck":40,"hand":6}""", "handOdds" to """{"need":[]}""", "handOdds" to """{"groups":{"S":"x"},"need":[]}""", "handOdds" to """{"groups":{"S":10001},"need":[]}""", "handOdds" to """{"groups":{}}""", "handOdds" to """{"groups":{},"need":[7]}""", "handOdds" to """{"groups":{},"need":[{}]}""", "handOdds" to """{"groups":{},"need":[],"deck":40}""", "handOdds" to """{"groups":{},"need":[]}""", "handOdds" to """{"groups":{"S":3},"need":[{"group":"S"}],"deck":40,"hand":61}""",
        "handOdds" to """{"groups":{${(1..17).joinToString { "\"g$it\":1" }}},"need":[],"deck":40}""", "handOdds" to """{"groups":{${(1..5).joinToString { "\"g$it\":60" }}},"need":[${(1..5).joinToString { "{\"group\":\"g$it\"}" }}],"deck":300,"hand":60}""",
        "stats" to """{"f":"mean","xs":[1,2,"4"]}""", "stats" to """{"f":"sd","xs":[1,2,4]}""", "stats" to """{"f":"variance","xs":[1]}""", "stats" to """{"f":"median","xs":[]}""", "stats" to """{"f":"quantile","xs":[3,1,2],"q":0.25}""", "stats" to """{"f":"quantile","xs":[1]}""", "stats" to """{"f":"correlation","xs":[1,2,3],"ys":[2,4,7]}""", "stats" to """{"f":"histogram","xs":[1,2,9]}""", "stats" to """{"f":"histogram","xs":[1,2,9],"bins":0}""", "stats" to """{"f":"histogram","xs":[],"bins":3}""", "stats" to """{"f":"histogram","xs":[1],"bins":1001}""", "stats" to """{"f":"wilson","k":3,"n":10}""", "stats" to """{"f":"wilson","k":3,"n":10,"z":1}""", "stats" to """{"f":"wilson","k":3}""", "stats" to """{"f":"chiSquare","xs":[1]}""", "stats" to """{"f":"chiSquare","xs":[5,5],"ys":[5,5]}""", "stats" to """{"f":"binomCdf","n":5,"k":2,"p":0}""", "stats" to """{"f":"binomCdf","n":5,"k":2,"p":1}""", "stats" to """{"f":"binomCdf","n":5}""", "stats" to """{"f":"normalCdf","z":60}""", "stats" to """{"f":"normalCdf","z":-60}""", "stats" to """{"f":"normalCdf"}""", "stats" to """{"f":"mode"}""", "stats" to "{}", "stats" to """{"f":"mean","xs":["x"]}""", "stats" to """{"f":"mean","ys":[null]}""", "stats" to """{"f":"binomPmf","n":3,"k":4,"p":0.5}""", "stats" to """{"f":"binomPmf","n":3,"k":1}""",
        "guide" to "{}", "file" to """{"path":"lib/odds.js"}""", "file" to """{"path":"../x"}""", "file" to "{}", "file" to """{"path":"lib/none.js"}""", "read" to """{"path":"notes/plan.md","from":-4}""", "read" to """{"path":"notes/plan.md","from":200000}""", "read" to """{"path":"notes/none.md"}""", "read" to "{}", "combos" to "{}", "combos" to """{"id":"d2"}""", "combos" to """{"id":"x"}""",
        "knowledgeList" to "{}", "knowledgeList" to """{"scope":"web:w1"}""", "knowledgeRead" to """{"path":"ai/doc-1.md"}""", "knowledgeRead" to """{"path":"ai/doc-1.md","from":150}""", "knowledgeRead" to """{"path":"x"}""", "knowledgeRead" to "{}", "knowledgeSearch" to """{"q":"1"}""", "knowledgeSearch" to """{"q":"Doc","scope":"ai","limit":2}""", "knowledgeSearch" to "{}", "tools" to "{}", "hologram" to "{}",
    )

    private fun api(): List<ParityCase> = buildList {
        val quiet = setOf("duelNew", "duelDo", "duelBrief", "duelState", "duelMoves", "duelResult", "show", "tool")
        fun one(name: String, t: String) = add(case("$name $t", "call", "name" to p(name), "args" to p(t), expect = p(called(WorldApi(host), name, json(t)))))
        plain.forEach { (n, t) -> one(n, t) }
        plain.groupBy({ it.first }, { it.second }).filterKeys { it !in quiet && it !in setOf("guide", "decks", "tools", "hologram", "stats") }.forEach { (n, seeds) ->
            ParityStir.documents("asked $n", seeds).filter { it.startsWith("{") }.distinct().minus(seeds.toSet()).forEach { one(n, it) }
        }
        // What only adds and divides of the statistics; the rest is world-stats's.
        ParityStir.documents("asked stats", plain.filter { it.first == "stats" && "binom" !in it.second }.map { it.second }).filter { t -> t.startsWith("{") && listOf("binom", "normal", "chi").none { it in t } }.forEach { one("stats", it) }
        // One run's boards: shown, refused, an instrument's own, and no more than it may show.
        val shown = listOf(
            "show" to """{"kind":"stat","body":{"value":"63 %","label":"Opens one"},"id":"a b!c-d_e","note":"exact"}""", "show" to """{"kind":"stat","body":{"value":"7"}}""", "show" to """{"kind":"chart","body":"{\"type\":\"bar\",\"title\":\"By turn\",\"labels\":[\"a\"],\"series\":[{\"name\":\"s\",\"values\":[1]}]}","title":"${"T".repeat(130)}"}""",
            "show" to """{"kind":"md","body":7,"id":"!!","note":"${"n".repeat(410)}"}""", "show" to """{"body":"x"}""", "show" to """{"kind":"md"}""", "show" to """{"kind":"md","body":null}""", "show" to """{"kind":"chart","body":"x"}""", "show" to """{"kind":"hologram","body":"x"}""", "show" to """{"kind":"table","body":{"title":"Cards","rows":[[1]]}}""", "show" to """{"kind":"cards","body":"3 Pond Newt","id":"${"i".repeat(60)}"}""",
            "tool" to """{"name":"draws","args":{"target":"Pond Newt","turns":2}}""", "tool" to """{"name":"composition","args":7}""", "tool" to "{}", "tool" to """{"name":"none"}""", "tool" to """{"name":"ratios","args":{}}""",
        ) + List(14) { "show" to """{"kind":"md","body":"board $it"}""" } + listOf("tool" to """{"name":"draws","args":{"target":"Pond Newt","turns":1}}""")
        fun run(name: String, limits: WorldApi.Limits, calls: List<Pair<String, String>>) {
            val api = WorldApi(host, limits)
            val printed = mutableListOf<String>()
            api.print = { printed += it }
            val said = calls.map { (n, t) -> called(api, n, json(t)) }
            add(case(name, "calls", "limits" to words(listOf(limits.shows, limits.duels, limits.search)), "calls" to steps(calls.map { listOf(it.first, it.second) }), expect = words(said + printed.map(::masked) + api.shown.map { masked("$it") })))
        }
        run("a run's boards", WorldApi.Limits(), shown)
        run("a run with little room", WorldApi.Limits(shows = 3, search = 2), shown.take(12) + ("search" to """{"q":"o","limit":50}"""))
        val some = plain.filter { it.first == "stats" || it.first == "banStatus" }
        run("one door asked again and again", WorldApi.Limits(), some)
        add(case("what a Python run reads", "python", "most" to words(listOf(40, 2, 0)), expect = words(listOf(40, 2, 0).map { WorldApi(host).pythonData(it) })))
    }

    // ---- A script's duel tables --------------------------------------------------------------------------------------

    private fun tables(): List<ParityCase> = buildList {
        fun run(name: String, calls: List<Pair<String, String>>) {
            val api = WorldApi(host, WorldApi.Limits(duels = 3))
            add(case(name, "calls", "limits" to words(listOf(24, 3, 200)), "calls" to steps(calls.map { listOf(it.first, it.second) }), expect = words(calls.map { (n, t) -> called(api, n, json(t)) })))
        }
        run("a table from its deal to its end", listOf(
            "duelNew" to """{"a":"d1","b":"d2","seed":11}""", "duelState" to """{"h":0}""", "duelBrief" to """{"h":0}""", "duelBrief" to """{"h":0,"seat":1}""", "duelMoves" to """{"h":0}""", "duelResult" to """{"h":0}""", "duelDo" to """{"h":0,"line":"m1"}""", "duelDo" to """{"h":0,"line":"?hand"}""", "duelDo" to """{"h":0,"line":"summon nobody"}""", "duelDo" to """{"h":0,"line":"end"}""", "duelDo" to """{"h":0,"line":"draw","seat":1}""",
            "duelMoves" to """{"h":0,"seat":1}""", "duelState" to """{"h":"0"}""", "duelDo" to """{"h":0,"line":"concede","seat":1}""", "duelResult" to """{"h":0}""", "duelDo" to """{"h":0,"line":"draw"}""", "duelBrief" to """{"h":0,"seat":7}""",
        ))
        run("tables refused", listOf(
            "duelDo" to "{}", "duelState" to """{"h":4}""", "duelMoves" to """{"h":[1]}""", "duelNew" to """{"a":"x","seed":1}""", "duelNew" to """{"a":"d1","b":"x","seed":1}""", "duelNew" to """{"b":"d2","first":2,"seed":1}""", "duelNew" to """{"first":1,"seed":1}""", "duelNew" to """{"hand":61,"seed":1}""", "duelNew" to """{"seed":3,"hand":2}""",
            "duelDo" to """{"h":0}""", "duelDo" to """{"h":0,"line":"draw","seat":2}""", "duelMoves" to """{"h":0,"seat":-1}""", "duelDo" to """{"h":0,"line":"draw 2"}""", "duelResult" to """{"h":0}""", "duelDo" to """{"h":0,"line":"concede"}""", "duelState" to """{"h":0}""", "duelNew" to """{"a":"open","b":"open","solo":"true","seed":"4"}""", "duelNew" to """{"a":"d2","b":"d1","solo":false,"seed":5,"first":1,"hand":6}""", "duelState" to """{"h":2}""", "duelNew" to """{"seed":6}""",
        ))
        run("what a table's seed decides", listOf("duelNew" to """{"a":"d1","b":"d2","seed":21}""") + listOf("roll", "flip", "flip", "roll", "shuffle", "shuffle hand", "m1; draw", "draw; draw").map { "duelDo" to """{"h":0,"line":"$it"}""" } + ("duelState" to """{"h":0}"""))
        run("a table of one player", listOf("duelNew" to """{"a":"d1","b":"d1","solo":true,"seed":8}""", "duelDo" to """{"h":0,"line":"concede"}""", "duelResult" to """{"h":0}""", "duelState" to """{"h":0}"""))
        run("a fork of the duel in play", listOf("duelNew" to """{"fork":true,"seed":3}""", "duelState" to """{"h":0}""", "duelBrief" to """{"h":0,"seat":1}""", "duelMoves" to """{"h":0,"seat":1}""", "duelDo" to """{"h":0,"line":"draw","seat":1}""", "duelDo" to """{"h":0,"line":"concede","seat":0}"""))
        val r = SplitMix(401)
        repeat(8) { i ->
            val api = WorldApi(host)
            val calls = mutableListOf("duelNew" to """{"a":"${listOf("d1", "d2", "d4")[i % 3]}","b":"${listOf("d2", "d1")[i % 2]}","seed":${50 + i},"first":${i % 2}}""")
            val said = mutableListOf(called(api, calls[0].first, json(calls[0].second)))
            // Its moves are picked from the menu it gives, so most of them are made.
            repeat(14) {
                val seat = r.below(2)
                val menu = called(api, "duelMoves", json("""{"h":0,"seat":$seat}"""))
                val lines = Regex("\"line\":\"((?:[^\"\\\\]|\\\\.)*)\"").findAll(menu).map { it.groupValues[1] }.toList()
                val next = if (lines.isEmpty()) "duelState" to """{"h":0}""" else "duelDo" to """{"h":0,"seat":$seat,"line":"${lines[r.below(lines.size)]}"}"""
                calls += next
                said += called(api, next.first, json(next.second))
            }
            calls += "duelState" to """{"h":0}"""
            said += called(api, "duelState", json("""{"h":0}"""))
            add(case("a table played on $i", "calls", "limits" to words(listOf(24, 8, 200)), "calls" to steps(calls.map { listOf(it.first, it.second) }), expect = words(said)))
        }
    }
}
