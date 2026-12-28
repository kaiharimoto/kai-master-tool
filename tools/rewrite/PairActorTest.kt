package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.WireCodec
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import java.net.Socket
import kotlin.test.Test
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * This app at one end of a duel for two whose other end is the other app: it does what `tools/rewrite/pair-duel.py` tells it, a
 * line of JSON at a time on the port `NEUE_PAIR` names, and says how its table stands. With no such port it does nothing.
 */
class PairActorTest {
    private var scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private lateinit var h: NeueHolders
    private val d get() = h.duel
    private var mine = SeatSetup("", emptyList())

    @Test
    fun doesAsItIsTold() {
        val port = System.getenv("NEUE_PAIR")?.toIntOrNull() ?: return
        Socket("127.0.0.1", port).use { socket ->
            val out = socket.getOutputStream().bufferedWriter()
            fun says(o: JsonObject) { out.write("$o\n"); out.flush() }
            says(buildJsonObject { put("app", JsonPrimitive("kotlin")) })
            for (line in socket.getInputStream().bufferedReader().lineSequence()) {
                val asked = Json.parseToJsonElement(line).jsonObject
                says(runBlocking { runCatching { does(asked) }.getOrElse { JsonObject(mapOf("threw" to JsonPrimitive(it.stackTraceToString().take(1500)))) } })
            }
        }
        scope.cancel()
    }

    private suspend fun does(o: JsonObject): JsonObject {
        fun text(k: String) = o[k]?.jsonPrimitive?.content.orEmpty()
        fun yes(k: String) = o[k]?.jsonPrimitive?.boolean ?: false
        when (text("do")) {
            "reset" -> {
                scope.cancel()
                scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
                h = TestHolders.make(scope, cards = FxRef.cards)
                while (h.builder.index.size == 0) delay(10)
                val deck = Bench.decks[o["deck"]!!.jsonPrimitive.int]
                mine = SeatSetup(text("name"), deck.main, deck.extra, deckName = deck.name)
                withContext(Dispatchers.Main) {
                    d.useIndex(h.builder.index)
                    d.opener.openingRoll = yes("roll")
                    d.myWindows = text("windows")
                }
                return JsonObject(emptyMap())
            }
            "read" -> {
                val read = WireCodec.decode(text("text"))
                return buildJsonObject { read?.let { put("again", JsonPrimitive(WireCodec.encode(it))) } }
            }
        }
        val ok = withContext(Dispatchers.Main) {
            d.problem = null
            when (text("do")) {
                "host" -> d.host(mine)
                "join" -> d.join(text("code"), mine)
                "line" -> return@withContext d.run(text("text"))
                "say" -> d.say(text("text"))
                "undo" -> d.undo()
                "answer" -> d.answerTakeBack(yes("yes"))
                "respond" -> d.answerWindow(yes("yes"))
                "anyway" -> d.forceNext = true
                "propose" -> return@withContext d.answerProposal(yes("yes"))
                "throw" -> return@withContext d.throwDice(d.mySeat)
                "first" -> return@withContext d.goFirst(d.mySeat, yes("yes"))
                "windows" -> d.myWindows = text("windows")
                "deck" -> { d.closeStrip(); if (yes("yes")) d.openPile(d.mySeat, PileKind.DECK) }
                "leave" -> d.leave()
                "state" -> Unit
                else -> error("no such thing: $o")
            }
            true
        }
        return withContext(Dispatchers.Main) { state(ok) }
    }

    private fun state(ok: Boolean): JsonObject = buildJsonObject {
        fun says(k: String, v: Any?) {
            put(k, when (v) { null -> JsonNull; is Boolean -> JsonPrimitive(v); is Number -> JsonPrimitive(v); else -> JsonPrimitive(v.toString()) })
        }
        says("ok", ok)
        says("problem", d.problem)
        says("role", d.role?.name?.lowercase())
        says("code", d.netCode)
        says("status", d.netStatus)
        says("peer", d.peer)
        says("left", d.network.left)
        says("linked", d.network.linked)
        says("waiting", d.waitingFor)
        says("asked", d.takeBackAsked)
        val g = d.shown
        if (g != null) {
            val host = d.role != Duels.NetRole.GUEST
            says("cursor", if (host) g.cursor else (d.remoteLines.lastOrNull()?.i ?: -1) + 1)
            says("table", table(g.state, host))
            says("active", g.state.active)
            says("turn", g.state.turn)
            says("winner", g.state.opening?.winner)
            says("opening", g.state.beforeTurnOne)
            val lines = if (host) DuelHost.lines(g, 0, 1, d.catalog) else d.remoteLines
            put("lines", JsonArray(lines.map { JsonPrimitive("${it.i} ${it.seat} ${it.turn} ${it.chat} ${it.text}") }))
            if (host) {
                says("seed", g.header.seed)
                put("visible", JsonArray(seen(g).map(::JsonPrimitive)))
            }
        }
    }

    /** The codes of which the guest may see a copy now. */
    private fun seen(g: DuelGame): List<Int> = g.state.cards.values.filter { DuelSight.sees(g.state, it.uid, 1) }.map { it.code }.distinct().sorted()

    /** The table in words both apps spell alike, as the guest may see it: [masked] where this is the host's own. */
    private fun table(s: DuelState, masked: Boolean): String {
        fun plain(x: Any) = x.toString().filter { it.isLetterOrDigit() }.uppercase()
        fun code(c: CardInst) = if (masked && !DuelSight.sees(s, c.uid, 1)) 0 else c.code
        fun hidden(all: List<Int>) = all.map { u -> s.cards[u]?.let(::code) ?: 0 }.sorted().joinToString(",")
        fun card(u: Int?): String {
            val c = u?.let { s.cards[it] } ?: return "-"
            val counters = c.counters.entries.sortedBy { it.key }.joinToString("+") { "${it.key}=${it.value}" }
            val token = if (c.token) "token ${c.name} ${c.atk}/${c.def}" else ""
            return "${code(c)}:${plain(c.pos)}:$counters:${c.controller}:$token:[${c.under.joinToString(",") { x -> card(x) }}]"
        }
        val seats = s.seats.joinToString("\n") { x ->
            "${x.lp} h ${hidden(x.hand)} d ${hidden(x.deck)} x ${hidden(x.extra)} g ${x.gy.joinToString(",") { card(it) }} b ${x.banished.joinToString(",") { card(it) }}" +
                " m ${x.monsters.joinToString("|") { card(it) }} s ${x.spells.joinToString("|") { card(it) }} f ${card(x.field)}"
        }
        val chain = s.chain.joinToString(",") { "${it.seat} ${it.note} ${it.targets.size} ${it.negated}" }
        val locks = s.locks.joinToString(",") { "${it.id} ${it.seat} ${it.text} ${it.until}" }
        val chance = s.chance.joinToString(",") { "${it.seat} ${it.coin} ${it.value}" }
        val opening = s.opening?.let { "${it.dice} ${it.round} ${it.tied} ${it.winner} ${it.first}" }
        return "$seats\nemz ${s.emz.joinToString("|") { card(it) }}\nturn ${s.turn} ${s.active} ${plain(s.phase)}\nchain $chain\narrows ${s.arrows.size}" +
            "\nwindow ${s.window?.opener} ${s.window?.responder}\nthinking ${s.thinking.sorted()}\nconceded ${s.conceded}" +
            "\nproposal ${s.proposal?.let { "${it.seat} ${it.phase?.let(::plain)} ${it.end}" }}\nlocks $locks\nchance $chance\nopening $opening\nattacks ${s.attacks.size}"
    }
}
