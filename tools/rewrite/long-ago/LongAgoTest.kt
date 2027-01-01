package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import java.io.File
import kotlin.test.Test
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject

/**
 * A duel as this release writes it, and as this release reads one. `NEUE_LONG_AGO` names a folder: with `write` in
 * `NEUE_LONG_AGO_DOES` made-up duels are written there by this release's own code, each as `<n>.duel`; and either way every `*.duel`
 * there is read, and what this release makes of it, step by step, goes beside it as `<n>.<NEUE_LONG_AGO_AS>`. With `on` each
 * duel there is first played on by this release, and written again (`there-and-back.py`). Nothing here names
 * what came after 1.0.76: a move is told in JSON, and one this release has no word for is not made.
 */
class LongAgoTest {
    private var seed = 0L
    private fun below(n: Int): Int {
        seed = seed * 6364136223846793005L + 1442695040888963407L
        return ((seed ushr 33) % n).toInt()
    }
    private fun <T> any(all: List<T>): T? = if (all.isEmpty()) null else all[below(all.size)]

    private val catalog = DuelCatalog { code ->
        val kinds = listOf(CardKind.MONSTER, CardKind.MONSTER, CardKind.SPELL, CardKind.MONSTER, CardKind.TRAP, CardKind.FIELD_SPELL, CardKind.MONSTER)
        if (code <= 0) null
        else if (code >= 900000900) DuelCardInfo("Example Boss ${code - 900000900}", CardKind.EXTRA_MONSTER, link = code % 5 == 0)
        else DuelCardInfo("Example Card ${code - 900000000}", kinds[code % 7], pendulum = code % 11 == 0)
    }

    private fun act(text: String): DuelAction? =
        runCatching { DuelCodec.json.decodeFromString(DuelAction.serializer(), text) }.getOrNull()?.takeUnless { it is DuelAction.Unknown }

    private fun raw(s: DuelState): String {
        val seat = below(2)
        val uid = any(s.cards.keys.sorted()) ?: 1
        val other = any(s.cards.keys.sorted()) ?: 1
        val hand = any(s.seats[seat].hand) ?: uid
        val field = any(s.onField()) ?: uid
        val phases = listOf("DRAW", "STANDBY", "MAIN1", "BATTLE", "MAIN2", "END")
        val zone = """{"t":"zone","seat":$seat,"kind":"${any(listOf("MONSTER", "SPELL", "MONSTER", "FIELD", "EMZ"))}","index":${below(5)}}"""
        val pile = """{"t":"pile","seat":$seat,"kind":"${any(listOf("HAND", "DECK", "EXTRA", "GY", "BANISHED"))}","at":${any(listOf("null", "0", "-1", "2"))}}"""
        val pos = any(listOf("FACE_UP_ATK", "FACE_UP_DEF", "FACE_DOWN_DEF", "FACE_DOWN_ATK"))
        val mine = any(s.onField().filter { s.card(it)?.controller == s.active }) ?: field
        val theirs = any(s.onField().filter { s.card(it)?.controller != s.active })
        return when (below(62)) {
            0, 1, 2 -> """{"t":"phase","phase":"${any(phases)}"}"""
            3, 4 -> """{"t":"end"}"""
            5, 6 -> """{"t":"draw","seat":$seat,"n":${1 + below(2)}}"""
            7 -> """{"t":"shuffle","seat":$seat,"pile":"${any(listOf("DECK", "HAND", "EXTRA"))}"}"""
            8, 9 -> """{"t":"move","uid":$uid,"to":$zone,"pos":"$pos"}"""
            10 -> """{"t":"move","uid":$uid,"to":$pile}"""
            11 -> """{"t":"move","uid":$uid,"to":{"t":"under","host":$field}}"""
            12 -> """{"t":"move","uid":$hand,"to":$zone,"pos":"FACE_UP_ATK","how":"special","over":true}"""
            13, 14 -> """{"t":"token","seat":$seat,"to":$zone,"name":"Example Token","atk":${below(9) * 100},"def":500}"""
            15 -> """{"t":"counter","uid":$field,"delta":${below(5) - 2},"kind":"${any(listOf("", "Spell"))}"}"""
            16 -> """{"t":"lp","seat":$seat,"delta":-${100 * below(9)}}"""
            17 -> """{"t":"lp","seat":$seat,"set":${100 * below(80)}}"""
            18, 19 -> """{"t":"chain","seat":$seat,"uid":$field,"note":"a line","targets":[$uid]}"""
            20, 21 -> """{"t":"resolve"}"""
            22 -> """{"t":"target","seat":$seat,"from":$field,"to":[$uid,$other]}"""
            23 -> """{"t":"reveal","seat":$seat,"uids":[$hand]${any(listOf("", ",\"to\":$seat", ",\"to\":${1 - seat}"))}}"""
            24 -> """{"t":"coin","seat":$seat}"""
            25 -> """{"t":"dice","seat":$seat}"""
            26 -> """{"t":"chat","seat":$seat,"text":"é “well” 日本 ${below(99)}"}"""
            27 -> """{"t":"ping","seat":$seat,"kind":"look","uid":$field}"""
            28 -> """{"t":"thinking","seat":$seat}"""
            29 -> """{"t":"note","text":"a note"${any(listOf("", ",\"seat\":0"))}}"""
            30 -> """{"t":"propose","seat":${1 - s.active},"phase":"${any(phases)}"}"""
            31 -> """{"t":"decline","seat":$seat}"""
            32 -> """{"t":"lock","seat":$seat,"text":"Example Bosses only","until":"${any(listOf("turn", "chain", "duel"))}"}"""
            33 -> """{"t":"unlock","id":${1 + below(3)}}"""
            34, 35 -> """{"t":"attack","seat":${s.active},"attacker":$field,"target":${any(listOf("null", "$other"))}}"""
            36 -> """{"t":"negate","seat":$seat,"link":${1 + below(2)}}"""
            37 -> """{"t":"keep","uid":$field}"""
            38 -> """{"t":"pick","seat":$seat,"to":{"t":"pile","seat":$seat,"kind":"GY"},"from":{"t":"pile","seat":$seat,"kind":"HAND"},"n":1}"""
            39 -> """{"t":"stow","seat":$seat}"""
            40 -> """{"t":"clear"}"""
            41 -> """{"t":"answer","seat":$seat,"respond":${below(2) == 0}}"""
            42 -> """{"t":"move","uid":$field,"to":{"t":"void"}}"""
            43 -> if (below(12) == 0) """{"t":"concede","seat":$seat}""" else """{"t":"draw","seat":$seat,"n":1}"""
            // An attack by whoever's turn it is, and the Battle Phase where it is another.
            in 48..52 -> if (s.phase.name != "BATTLE") """{"t":"phase","phase":"BATTLE"}"""
            else """{"t":"attack","seat":${s.active},"attacker":$mine,"target":$theirs}"""
            53 -> """{"t":"ping","seat":$seat,"kind":"think","place":$zone}"""
            54 -> """{"t":"stow","seat":$seat,"coin":${below(2) == 0}}"""
            55 -> """{"t":"pick","seat":$seat,"to":{"t":"pile","seat":$seat,"kind":"BANISHED"},"among":[$uid,$other,$hand],"n":2,"pos":"FACE_DOWN_DEF","how":"banish"}"""
            56 -> """{"t":"propose","seat":${1 - s.active},"end":true}"""
            57 -> """{"t":"thinking","seat":$seat,"on":false}"""
            58 -> """{"t":"token","seat":$seat,"to":$zone,"pos":"FACE_UP_ATK","code":900000099}"""
            59 -> """{"t":"target","seat":$seat,"from":$field,"to":[$uid],"on":false}"""
            60 -> """{"t":"chain","seat":$seat}"""
            else -> {
                val how = any(listOf("tribute", "ritual", "fusion", "synchro", "xyz", "link", "search", "detach", "material", "pendulum"))
                """{"t":"move","uid":${any(listOf(uid, hand, field))},"to":${any(listOf(zone, zone, pile))},"pos":"$pos","how":"$how"}"""
            }
        }
    }

    private fun verb(s: DuelState, seat: Int): List<DuelAction> {
        val hand = s.seats[seat].hand
        val uid = any(hand + hand + s.onField() + s.seats[seat].gy + s.seats[seat].extra) ?: return emptyList()
        val verbs = DuelVerb.entries.filter { it.name != "SHORTCUT" }
        val host = any(s.onField())
        return runCatching { DuelVerbs.actions(s, seat, uid, any(verbs)!!, catalog, null, host).actions }.getOrDefault(emptyList())
    }

    /** What a later release's page writes of who made each move, and of an effect that did: read here, and written again as far as it is known. */
    private fun signed(r: DuelRecord): DuelRecord {
        val whole = DuelCodec.json.parseToJsonElement(DuelCodec.encode(r)).jsonObject
        val uids = r.entries.mapNotNull { (it.action as? DuelAction.Move)?.uid }
        val made = whole["entries"]!!.jsonArray.map { e ->
            val by = when (below(6)) {
                0 -> """{"by":"ai","aiSeat":1,"aiKnows":"self","eyes":"seat","view":"0123456789abcdef","peeks":2}"""
                1 -> """{"by":"ai","aiSeat":1,"aiKnows":"self","engine":"search-v0","view":"0123456789abcdef"}"""
                2 -> """{"by":"guest","net":true}"""
                3 -> """{"by":"person","aiSeat":1,"aiKnows":"auto","eyes":"all","via":"operator"}"""
                4 -> """{"by":"table"}"""
                else -> """{"eyes":"all"}"""
            }
            val fx = any(uids)?.takeIf { below(5) == 0 }?.let { """{"uid":$it,"effect":"${any(listOf("e1", "proc", "rule"))}","part":"${any(listOf("cost", "activate", "resolve", "proc"))}","verified":${below(2) == 0}}""" }
            val more = mutableMapOf<String, JsonElement>("by" to DuelCodec.json.parseToJsonElement(by))
            if (fx != null) more["fx"] = DuelCodec.json.parseToJsonElement(fx)
            // A move of a version still to come, which changes nothing here and is kept as it is.
            val later = DuelCodec.json.parseToJsonElement("""{"t":"from-later","seat":1,"what":[1,{"é":null}]}""")
            val kind = (e.jsonObject["action"]!!.jsonObject["t"] as JsonPrimitive).content
            if (kind == "note" && below(2) == 0 && runCatching { DuelCodec.json.decodeFromString(DuelEntry.serializer(), JsonObject(e.jsonObject + ("action" to later)).toString()) }.isSuccess) more["action"] = later
            JsonObject(e.jsonObject + more)
        }
        return DuelCodec.json.decodeFromString(DuelRecord.serializer(), JsonObject(whole + ("entries" to JsonArray(made))).toString())
    }

    private fun on(from: DuelGame, steps: Int): DuelGame {
        var g = from
        for (step in 0 until steps) {
            val seat = if (below(5) == 0) 1 - g.state.active else g.state.active
            if (below(12) == 0) { g = if (below(3) > 0) g.undo() else g.undo().undo().redo(); continue }
            val moves = if (below(5) < 3) verb(g.state, seat) else listOfNotNull(act(raw(g.state)))
            if (moves.isNotEmpty()) g = g.act(moves, seat, 1000L * step).game
        }
        return g
    }

    /** A duel another version left in play, gone on with and left again, and a note put in its past. */
    private fun goesOn(n: Int, text: String): String {
        seed = n * 104_729L + 3
        val r = DuelCodec.decode(text) ?: error("$n is not read")
        val g = on(DuelGame.of(r), 45)
        return DuelCodec.encode(Replays.annotate(g.record(r.name, parent = r.parent, parentAt = r.parentAt, saved = r.saved + 1), 14 + below(20), "later", 1))
    }

    private fun play(n: Int): DuelRecord {
        seed = n * 7_919L + 11
        fun deck(from: Int, size: Int) = List(size) { from + below(25) }
        val seats = (0..1).joinToString(",") { """{"name":"${listOf("Aster", "Birch")[it]}","main":${deck(900000001, 40)},"extra":${deck(900000901, 15)},"deckId":"d$it","deckName":"Deck $it"}""" }
        val header = DuelCodec.json.decodeFromString(
            DuelHeader.serializer(),
            """{"id":"d$n","seed":${n * 1_000_003L},"seats":[$seats],"first":${n % 2},"solo":${n % 7 == 0},"created":17$n,"openingRoll":${n % 3 == 0}${if (n % 4 == 1) ",\"startLp\":4000,\"handSize\":4" else ""}}""",
        )
        var g = DuelGame.start(header, 5)
        if (n % 3 == 0) for (round in 0 until 8) {
            for (seat in 0..1) act("""{"t":"opening-roll","seat":$seat}""")?.let { a -> g = g.act(listOf(a), seat, 6).game }
            for (seat in 0..1) act("""{"t":"go-first","seat":$seat,"first":${below(2) == 0}}""")?.let { a -> g = g.act(listOf(a), seat, 6).game }
        }
        g = on(g, 150)
        if (below(3) == 0) g = g.undo().undo()
        var r = g.record("Example duel $n", parent = if (n % 5 == 0) "r9" else null, parentAt = if (n % 5 == 0) 12 else null, saved = 17L * n)
        if (n % 4 == 0) {
            // A replay's own edits: a step cut, moves put into the past, a note, and what no longer fits left struck through.
            repeat(3) { r = Replays.delete(r, 14 + below(r.entries.size - 20)) }
            act(raw(g.state))?.let { a -> r = Replays.insert(r, 14 + below(30), listOf(a), below(2)) }
            r = Replays.annotate(r, 14 + below(30), "what I should have done", 0)
        }
        r = signed(r)
        if (n % 9 == 0) {
            // A fork: the table it starts from in its header, where a release keeps one.
            val at = 20 + below(30)
            val s = DuelCodec.json.encodeToString(DuelState.serializer(), DuelSetup.fold(r.header, r.entries.subList(0, at)).first)
            val head = DuelCodec.json.parseToJsonElement(DuelCodec.json.encodeToString(DuelHeader.serializer(), r.header)).jsonObject
            val h = DuelCodec.json.decodeFromString(DuelHeader.serializer(), JsonObject(head + ("start" to DuelCodec.json.parseToJsonElement(s))).toString())
            if ("\"start\"" in DuelCodec.json.encodeToString(DuelHeader.serializer(), h)) {
                r = DuelCodec.decode(DuelCodec.encode(DuelRecord(h, r.entries.drop(at).mapIndexed { i, e -> e.copy(i = i) }, r.entries.size - at)))!!
            }
        }
        return r
    }

    private fun maker(r: DuelRecord, from: Int): Int? = r.entries.getOrNull(from)?.seat

    private fun told(text: String): String = buildString {
        val r = DuelCodec.decode(text) ?: return "unread\n"
        val line = DuelTimeline(r.header, r.entries)
        fun table(s: DuelState) = DuelCodec.json.encodeToString(DuelState.serializer(), s)
        appendLine(DuelCodec.encode(r))
        appendLine(table(DuelGame.of(r).state))
        var (before, _) = line.at(0)
        appendLine("0\t\t${table(before)}")
        r.entries.forEachIndexed { i, e ->
            val (after, refused) = line.at(i + 1)
            val says = listOf(null, 0, 1).joinToString("\t") { v -> DuelWords.say(before, after, e, v, catalog).replace('\n', ' ') }
            appendLine("${i + 1}\t${if (i in refused) "refused" else ""}\t${table(after)}\t$says")
            before = after
        }
        // A line of this duel kept as a combo, and played on the table it began at.
        val from = r.entries.indexOfFirst { it.seat != null }.coerceAtLeast(0)
        val (start, _) = line.at(from)
        val steps = runCatching { ComboRecorder.steps(start, r.entries.drop(from).filter { it.seat == maker(r, from) }.take(25), catalog) }.getOrElse { listOf("threw ${it::class.simpleName}") }
        appendLine("combo\t" + JsonArray(steps.map(::JsonPrimitive)))
    }

    /** A combo kept long ago, its words in `<n>.combo`, played on its duel's opening. */
    private fun plays(text: String, steps: List<String>): String {
        val r = DuelCodec.decode(text) ?: return "unread\n"
        val from = r.entries.indexOfFirst { it.seat != null }.coerceAtLeast(0)
        val start = DuelTimeline(r.header, r.entries).at(from).first
        val run = ComboRunner.plan(start, maker(r, from) ?: 0, steps, catalog)
        val made = run.steps.map { (words, actions) -> words + "\t" + actions.joinToString(";") { DuelCodec.json.encodeToString(DuelAction.serializer(), it) } }
        return (made + "stopped ${run.stoppedAt} ${run.problem}").joinToString("\n") + "\n"
    }

    private fun number(name: String, or: Int): Int = System.getenv("NEUE_LONG_AGO_$name")?.toInt() ?: or

    @Test
    fun writesAndReads() {
        val folder = File(System.getenv("NEUE_LONG_AGO") ?: return)
        val name = System.getenv("NEUE_LONG_AGO_AS")
        if (System.getenv("NEUE_LONG_AGO_DOES") == "write") for (n in number("FROM", 1).let { it until it + number("N", 40) }) {
            val text = DuelCodec.encode(play(n))
            File(folder, "$n.duel").writeText(text)
            val steps = told(text).lineSequence().last { it.startsWith("combo\t") }.removePrefix("combo\t")
            File(folder, "$n.combo").writeText(steps)
        }
        if (System.getenv("NEUE_LONG_AGO_DOES") == "on") for (f in folder.listFiles()!!.filter { it.extension == "duel" }) {
            val text = goesOn(f.nameWithoutExtension.toInt(), f.readText())
            f.writeText(text)
            File(folder, "kept/duel/replays/d${f.nameWithoutExtension}.json").writeText(text)
        }
        for (f in folder.listFiles()!!.filter { it.extension == "duel" }) {
            val out = runCatching { told(f.readText()) }.getOrElse { "threw ${it.stackTraceToString()}" }
            File(folder, f.nameWithoutExtension + "." + name).writeText(out)
            val steps = DuelCodec.json.parseToJsonElement(File(folder, f.nameWithoutExtension + ".combo").readText()).jsonArray.map { (it as JsonPrimitive).content }
            File(folder, f.nameWithoutExtension + ".plays-" + name).writeText(runCatching { plays(f.readText(), steps) }.getOrElse { "threw ${it.stackTraceToString()}" })
        }
    }
}
