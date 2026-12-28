package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Opening
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelView
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.dice.DiceThrow
import com.kaiharimoto.mastertool.core.duel.dice.DieStart
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.Toss
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.mastertool.core.duel.net.Asked
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.HelloGate
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.net.NetReplay
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.net.WireCodec
import com.kaiharimoto.mastertool.core.duel.replay.Past
import com.kaiharimoto.mastertool.core.duel.replay.ReplayUnit
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.3b, a duel's replays and two players over a network (docs/rust/REMAINING.md): a record stepped, cut and written in, a
 * move put into the past, the messages between two apps, and what the host makes of a guest's. Tables and their made-up
 * pool from `ParityTables`, whole logs from `ParityDuelAi`.
 */
internal object ParityDuelNet {
    fun lanes(): List<ParityLane> = listOf(replays(), wire(), host())

    private val T = ParityTables
    private val W = ParityDuelText
    private val A = ParityDuelAi

    fun held(t: String): String = if (t.length <= 600) t else "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    fun sha(t: String): String = ParityJson.sha256(t.encodeToByteArray())
    fun strings(list: List<DuelAction>): JsonArray = T.words(list.map(W::actionText))
    private fun stateText(s: DuelState): String = DuelCodec.json.encodeToString(DuelState.serializer(), s)
    private fun number(n: Int?): JsonElement = n?.let { JsonPrimitive(it) } ?: JsonNull

    // ---- duel-replays -----------------------------------------------------------------------------------------------

    /** Moves put into a log, by which seat, some leaving to chance and some that draw. */
    private val added: List<Pair<Int?, List<DuelAction>>> = listOf(
        0 to listOf(DuelAction.Lp(0, -100)),
        1 to listOf(DuelAction.Draw(1), DuelAction.Coin(1), DuelAction.Dice(1, 2)),
        0 to listOf(DuelAction.Shuffle(0), DuelAction.Token(0, T.zone(0, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_DEF, 0, "Sheep", 0, 0, null), DuelAction.Lock(0, "made up")),
        null to listOf(DuelAction.Note("between")),
        0 to listOf(DuelAction.Draw(0)),
        1 to listOf(DuelAction.Pick(1, Place.Pile(0, PileKind.GY), among = (1..9).toList(), n = 1)),
        0 to listOf(DuelAction.Move(1, Place.Pile(0, PileKind.DECK, 0))),
        0 to listOf(DuelAction.Token(0, Place.Zone(5, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, 0, "Nowhere", 0, 0, null)),
        1 to emptyList(),
    )

    /** A record whose chances come after a turn has gone by: draws, picks at random, a shuffle, and moves that do not fit. */
    private val chances: DuelRecord by lazy {
        val hand = Place.Pile(0, PileKind.HAND)
        val gy = Place.Pile(0, PileKind.GY)
        val steps: List<Pair<Int?, List<DuelAction>>> = listOf(
            0 to listOf(DuelAction.Draw(0, 4)), 1 to listOf(DuelAction.Draw(1, 4), DuelAction.Chat(1, "ready")), 0 to listOf(DuelAction.Phase(DuelPhase.STANDBY), DuelAction.Phase(DuelPhase.MAIN1)),
            0 to listOf(DuelAction.Move(T.uid(0, 0), gy, how = "send"), DuelAction.Move(T.uid(0, 1), gy, how = "send")), 0 to listOf(DuelAction.Note("a note", 0)), 0 to listOf(DuelAction.Phase(DuelPhase.BATTLE), DuelAction.Phase(DuelPhase.END)), 0 to listOf(DuelAction.EndTurn),
            1 to listOf(DuelAction.Draw(1)), 1 to listOf(DuelAction.Phase(DuelPhase.MAIN1)), 1 to listOf(DuelAction.Pick(1, Place.Pile(1, PileKind.GY), from = Place.Pile(1, PileKind.HAND), n = 1)), 0 to listOf(DuelAction.Pick(0, hand, among = listOf(T.uid(0, 0), T.uid(0, 1)), n = 1)), 1 to listOf(DuelAction.Token(1, T.zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, 0, "Goat", 0, 0, null), DuelAction.Lock(1, "a lock")),
            1 to listOf(DuelAction.EndTurn), 0 to listOf(DuelAction.Shuffle(0)), 0 to listOf(DuelAction.Draw(0, 2)), 0 to listOf(DuelAction.Dice(0)),
        )
        steps.foldIndexed(DuelGame.of(DuelRecord(T.header()))) { k, g, (seat, a) -> g.act(a, seat, at = 10L + k).also { check(it.ok) { "$a ${it.problem}" } }.game }.record()
    }

    /** The places of a log of [n] asked about, the ends and past them included. */
    private fun places(n: Int): List<Int> = ((listOf(-1, 0, 1, 2, n - 1, n, n + 1, n + 7) + (0..n step maxOf(1, n / 9)))).distinct().sorted()

    private fun replay(name: String, text: String): ParityCase {
        val r = checkNotNull(DuelCodec.decode(text))
        val n = r.entries.size
        val at = places(n)
        fun record(x: DuelRecord): JsonElement = JsonPrimitive(sha(DuelCodec.encode(x)).take(16))
        fun over(ask: (Int) -> JsonElement): JsonElement = JsonArray(at.map { k -> T.or { ask(k) } })
        val turns = r.entries.count { it.action == DuelAction.EndTurn } + 2
        return ParityCase(name, buildJsonObject {
            put("op", "replay"); put("record", text); put("at", T.ints(at)); put("turns", turns)
            put("added", JsonArray(added.map { (seat, a) -> buildJsonObject { put("seat", number(seat)); put("do", strings(a)) } }))
        }, T.or {
            buildJsonObject {
                put("next", JsonArray(ReplayUnit.entries.map { u -> T.ints((0..n + 1).map { Replays.next(r.entries, it, u) }) }))
                put("previous", JsonArray(ReplayUnit.entries.map { u -> T.ints((0..n).map { Replays.previous(r.entries, it, u) }) }))
                put("marks", T.words(Replays.marks(r.entries).map { "${it.at} ${it.kind} ${it.text}" }))
                put("refused", T.ints(Replays.refused(r))); put("table", sha(stateText(Replays.timeline(r).at(n).first)))
                put("deleted", over { record(Replays.delete(r, it)) }); put("cut", over { record(Replays.deleteGroup(r, it)) })
                put("inserted", JsonArray(added.mapIndexed { i, (seat, a) -> over { record(Replays.insert(r, it, a, seat, 90L + i, if (i % 2 == 0) A.ai(seat) else null)) } }))
                put("altered", over { record(Replays.alter(r, it, DuelAction.Lp(1, set = 5))) }); put("noted", over { record(Replays.annotate(r, it, "what if", if (it % 2 == 0) 0 else null)) })
                put("branched", over { k -> Replays.branch(r, k).let { g -> JsonPrimitive("${g.cursor} ${g.floor} ${sha(DuelCodec.encode(g.record())).take(16)} ${sha(stateText(g.state)).take(16)}") } })
                put("past", W.packed((0..turns).flatMap { t -> DuelPhase.entries.map { p -> number(Past.indexOf(r.header, r.entries, t, p)) } }))
                put("stamped", JsonArray(added.map { (_, a) -> over { JsonPrimitive(sha(Past.stamp(r.header, r.entries, it, a).joinToString("\n", transform = W::actionText)).take(16)) } }))
                put("dealt", JsonArray(added.map { (seat, a) -> over { W.text(Past.redeals(r.header, r.entries, it, a, seat)) } }))
            }
        })
    }

    private val asked = listOf(
        "t2 ep", "turn 2 end", "2 bp", "", "ep", "T3", "t3 main", "turn3 main2", "t 4 mp2", "Turn 12 - Standby Phase", "2, dp", "t2 draw", "1 sp", "t1 mp1", "t1 main1", "t1 m1", "2 m2", "t2 battle", "t99999999999", "2147483648 3 ep", "t-1 ep",
        "tt2 ep", "t2ep", "turnturn 2", "2 end draw", "main 1 2", "+2 ep", "2 T5 BP", "t0", "007 ep", "\u0662 ep", "turn two", "  t2\tbp  ", "tURN\u00a02\u00a0BP", "\u0130 2 ep", "t2.bp", "t 2 b p", "2 turnmain", "t2 ep bp",
    )

    private fun replays(): ParityLane = ParityLane(
        "duel-replays",
        "Replays.next, previous, marks, delete, deleteGroup, insert, alter, annotate, branch, refused, timeline; Past.parse, indexOf, stamp, redeals",
        buildList {
            add(replay("a duel with chances in it", DuelCodec.encode(chances)))
            add(replay("an empty log", DuelCodec.encode(DuelRecord(T.header()))))
            add(replay("a replay with a name, its cursor gone back", DuelCodec.encode(chances.copy(cursor = 5, name = "made up"))))
            // One gesture cut in two by what is put in it; groups that come back, as an old file may hold.
            add(replay("groups that come back", DuelCodec.encode(chances.copy(entries = chances.entries.map { it.copy(group = it.group % 4) }))))
            // Moves struck through, one the last of its phase and one the last of its turn.
            fun refused(e: List<com.kaiharimoto.mastertool.core.duel.DuelEntry>, at: Int) = e.take(at) + e[at].copy(action = DuelAction.Draw(0, 99)) + e.drop(at)
            for (at in chances.entries.indices.filter { chances.entries[it].action.let { a -> a is DuelAction.Phase || a == DuelAction.EndTurn } }.flatMap { listOf(it, it + 1) }.distinct()) {
                add(replay("a move struck through at $at", DuelCodec.encode(chances.copy(entries = refused(chances.entries, at).mapIndexed { i, e -> e.copy(i = i) }, cursor = chances.entries.size + 1))))
            }
            // A draw a Deck run out could not make, until a card goes back to it.
            val out = listOf(DuelAction.Draw(0, 3), DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Draw(0), DuelAction.EndTurn).mapIndexed { i, a -> com.kaiharimoto.mastertool.core.duel.DuelEntry(i, 0L, 0, i, a) }
            add(replay("a draw no Deck could make", DuelCodec.encode(DuelRecord(T.header(main = listOf(T.WYRM, T.PLUMS, T.FENS)), out, out.size))))
            for ((label, text) in ParityDuel.oldRecords) add(replay("as $label wrote it", text))
            add(replay("as 1.0.74 kept the duel in play", """{"header":{"id":"d1","seed":7,"seats":[{"name":"North","main":[900000001,900000002,900000003,900000004,900000005,900000006],"extra":[900000009]},{"name":"South"}],"solo":true,"handSize":5},"entries":[{"i":0,"group":0,"action":{"t":"shuffle","seat":0,"salt":11}},{"i":1,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":2,"seat":0,"group":1,"action":{"t":"move","uid":1,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":2},"pos":"FACE_UP_ATK","how":"normal"}},{"i":3,"seat":0,"group":2,"action":{"t":"hologram","glow":3}}],"cursor":4,"version":1}"""))
            for ((name, text) in A.logs) add(replay(name, text))
            for (text in asked + ParityStir.texts("past-parse", asked, listOf("t", "turn", "ep", "bp", "main", "2", "11", " ", "-", "sp", "m1"))) add(
                ParityCase("a moment typed: ${sha(text).take(10)}", buildJsonObject { put("op", "parse"); put("text", text) }, Past.parse(text)?.let { (turn, phase) -> JsonPrimitive("$turn ${phase.name}") } ?: JsonNull),
            )
        }.distinctBy { it.name },
    )

    // ---- duel-wire --------------------------------------------------------------------------------------------------

    private val toss = Toss(DieStart(V3(6.25, 6.0, 1.6), Quat(0.7071, 0.0, -0.7071, 0.0), V3(2.0, -40.0, 3.0), V3(68.0, 3.4, -1.0)), 12.3)
    private val hello = Wire.Hello(name = "South", main = listOf(T.FLUFF, T.MAGE), extra = listOf(T.GATE), deckName = "Made-up", secret = 4660)

    /** Every message of the table's, as Kotlin writes it. */
    val messages: List<Wire> by lazy {
        val g = A.game(T.leak, DuelAction.Chat(1, "words"))
        listOf(
            hello, Wire.Hello(), hello.copy(proto = 2, token = "a-seat", windows = Windows.ALWAYS), hello.copy(windows = "sometimes", secret = -1),
            Wire.Intent(1, listOf(DuelAction.Draw(0), DuelAction.EndTurn)), Wire.Intent(-3, emptyList(), force = true), Wire.Intent(7, listOf(DuelAction.Dice(1, 2, toss), DuelAction.OpeningRoll(1, toss = DiceThrow(listOf(toss.start))), DuelAction.Move(-2_000_003, Place.Under(-7), CardPosition.FACE_DOWN_DEF, "attach"))),
            Wire.TakeBack(), Wire.TakeBack(ask = false), Wire.TakeBack(ask = false, yes = true), Wire.SetWindows(Windows.SUMMONS), Wire.Bye, Wire.Welcome(1, "a-seat"), Wire.Welcome(0, "", "North", 9),
            Wire.Look(true), Wire.Look(false), Wire.Welcome(1, "a-seat", looks = true), Wire.Intent(8, listOf(DuelAction.Draw(1)), seen = 2, deck = listOf(T.MAGE, T.MAGE)),
            DuelHost.update(g, 1, 3, 11L, A.catalog, open = true), DuelHost.update(g, 1, 3, 11L, A.catalog).copy(deck = emptyList()),
            Wire.Refused(4, "No such card"), Wire.Rejected("The code is not this table's."), Wire.Update(0, DuelView.of(DuelState(), null, 0L)), DuelHost.update(g, 1, 3, 11L, A.catalog, takeBackFrom = 0), DuelHost.update(A.game(T.chain), 0, 0, 11L, A.catalog),
        )
    }

    private val odd = listOf(
        "", "null", "{}", "[]", "\"bye\"", """{"t":"bye"}""", """{"t":"bye","more":[1]}""", """{t:bye}""", """{"t":"fold"}""", """{"t":null}""", """{"t":5}""", """{"seq":1,"t":"refused","reason":"late"}""", """{"t":"refused","reason":"none"}""", """{"t":"refused","seq":"4","reason":7}""", """{"t":"refused","seq":4,"reason":null}""",
        """{"t":"hello","proto":null,"name":null,"main":["1",2],"token":null,"windows":null,"later":{"a":1}}""", """{"t":"hello","main":null}""", """{"t":"hello","main":[1.5]}""", """{"t":"hello","main":[2147483648]}""", """{"t":"hello","main":{"a":1}}""", """{t:hello,name:South,main:[1,2]}""", """{"t":"hello"} x""", """{"t":"hello",}""",
        """{"t":"intent","seq":1,"actions":[{"t":"hologram","glow":3},{"t":"draw"},{"t":"draw","seat":0,"n":2},{},7]}""", """{"t":"intent","seq":1,"actions":[{"t":"hologram","glow":3},{"t":"endTurn"},{"t":"draw","seat":"zero"}]}""", """{"t":"intent","seq":1}""", """{"t":"intent","actions":[]}""", """{"t":"intent","seq":1,"actions":[null]}""", """{"t":"intent","seq":1,"actions":[],"force":"true"}""", """{"t":"intent","seq":1,"actions":[],"force":1}""",
        """{"t":"takeback","ask":null}""", """{"t":"windows"}""", """{"t":"windows","windows":"full"}""", """{"t":"welcome","seat":1}""", """{"t":"welcome","seat":1,"token":""}""", """{"t":"update","cursor":1,"view":{}}""", """{"t":"update","cursor":1}""", """{"t":"update","cursor":1,"view":{"seats":[{"name":"S","hand":[{"ref":-4}]}]},"lines":[{"i":1,"text":"x"},{"i":2,"text":"y","seat":null,"chat":true,"turn":3,"at":9}],"waitingFor":1}""",
        """{"t":"update","cursor":1,"view":{"phase":"SOMEDAY"},"lines":[]}""", """{"t":"update","cursor":1,"view":{},"lines":[{"text":"x"}]}""", """{"t":"hello","t":"bye"}""", """{"t":"rejected","reason":"a\u0000b\ud83c\udccf"}""",
    )

    private fun decoded(text: String): JsonElement = W.text(WireCodec.decode(text)?.let { w -> runCatching { WireCodec.encode(w) }.getOrElse { "throws" } }?.let(::held))

    private fun wire(): ParityLane = ParityLane(
        "duel-wire",
        "WireCodec.encode, decode; Wire.PROTO; HelloGate.judge; NetReplay.keepRefusal, reviewRefusal, networked, id; PairCode.encode, decode, qr, fromQr",
        buildList {
            val written = messages.map(WireCodec::encode)
            for ((k, text) in written.withIndex()) add(ParityCase("a message $k: ${messages[k]::class.simpleName}", buildJsonObject { put("op", "message"); put("text", text) }, buildJsonObject { put("again", decoded(text)); put("same", WireCodec.decode(text) == messages[k]) }))
            for (text in odd + ParityStir.documents("duel-wire", written) + ParityStir.texts("duel-wire torn", written, listOf("{", "}", ",", "\"t\"", "null", ":", "[")))
                add(ParityCase("a message read: ${sha(text).take(10)}", buildJsonObject { put("op", "message"); put("text", text) }, buildJsonObject { put("again", decoded(text)); put("same", WireCodec.decode(text)?.let { runCatching { WireCodec.decode(WireCodec.encode(it)) == it }.getOrDefault(false) } ?: false) }))
            add(ParityCase("the version, and the settings offered", buildJsonObject { put("op", "numbers") }, T.words(listOf("${Wire.PROTO}", "${HelloGate.FREE}", "${HelloGate.FIRST_WAIT_MS}", NetReplay.REFUSED, DuelHost.LOOKS) + Windows.ALL)))
            // Codes guessed: four free, then a wait that doubles; an app of another version is told so and guesses nothing.
            val r = SplitMix(5L)
            val tries = listOf(
                (0..12).map { listOf(1, 9, 0, it * 1_000) }, (0..5).map { listOf(1, 9, 0, 0) } + listOf(listOf(1, 7, 0, 59_999), listOf(1, 7, 0, 60_000), listOf(1, 9, 0, 60_001), listOf(1, 9, 0, 60_002)),
                (0..9).map { listOf(2, 9, 0, it) } + listOf(listOf(1, 7, 0, 10)), (0..5).map { listOf(1, 9, it % 2, it) } + (0..5).map { listOf(1, 9, 0, 10 + it) } + listOf(listOf(1, 7, 1, 20), listOf(1, 7, 0, 20)),
                (0..20).map { listOf(1, 9, 0, it * 4_000_000) }, (0..60).fold(emptyList<List<Int>>() to 0) { (xs, now), _ -> (now + listOf(0, 1, 30_000, 61_000, 500_000)[r.below(5)]).let { (xs + listOf(listOf(if (r.below(6) == 0) 2 else 1, if (r.below(4) == 0) 7 else 9, r.below(2), it))) to it } }.first,
            )
            tries.forEachIndexed { k, list ->
                val gate = HelloGate()
                add(ParityCase("codes guessed at a table $k", buildJsonObject { put("op", "gate"); put("tries", JsonArray(list.map { T.ints(it) })) }, W.packed(list.map { (proto, secret, from, now) -> W.text(gate.judge(hello.copy(proto = proto, secret = secret), 7, "192.0.2.$from", now.toLong())) })))
            }
            for ((name, g) in ParityDuelMatch.refereed) add(ParityCase("kept or reviewed while it goes on: $name", buildJsonObject { put("op", "kept"); put("game", ParityDuelMatch.stateOf(g)) }, T.words(listOf(true, false).flatMap { net ->
                listOf(NetReplay.keepRefusal(net, g.state), NetReplay.keepRefusal(net, null), NetReplay.reviewRefusal(net, g, g.header), NetReplay.reviewRefusal(net, g, g.header.copy(id = "another")), NetReplay.reviewRefusal(net, null, g.header)).map { "${it == NetReplay.REFUSED}" }
            })))
            val ids = listOf("n1790000000000", "n1234567890", "n123456789", "n12345678901x", "N1790000000000", "d1790000000000", "n", "", "n\u0661234567890", "remote")
            for ((name, g) in ParityDuelMatch.refereed.take(4)) for (net in listOf(null, false, true)) {
                val was = g.record()
                val entries = was.entries.mapIndexed { k, e -> if (k == was.entries.size / 2) e.copy(by = net?.let { Provenance(by = Provenance.PERSON, net = it) }) else e.copy(by = e.by?.copy(net = false)) }
                val made = ids.map { DuelCodec.encode(was.copy(header = was.header.copy(id = it), entries = entries)) }
                add(ParityCase("played over a network, a move's word $net: $name", buildJsonObject { put("op", "networked"); put("records", T.words(made)) }, T.words(made.map { DuelGame.of(DuelCodec.decode(it)!!) }.map { "${NetReplay.networked(it)} ${NetReplay.keepsLeft(it)} ${NetReplay.keepsLeft(it, it.cursor)}" } + listOf(NetReplay.LEFT, NetReplay.id(1_790_000_000_000L)))))
            }
            val tables = listOf(PairCode.Table("192.0.2.7", 47_380, 4_660), PairCode.Table("0.0.0.0", 1, 0), PairCode.Table("255.255.255.255", 65_535, 65_535), PairCode.Table("192.0.2.7", 0, 1), PairCode.Table("192.0.2.7", 65_536, 1), PairCode.Table("192.0.2", 1, 1), PairCode.Table("192.0.2.256", 1, 1), PairCode.Table("192.0.x.2.7", 80, -1), PairCode.Table("+1.02.3.4", 80, 65_536 + 5), PairCode.Table("", 80, 1), PairCode.Table("1.2.3.4.5", 80, 1)) +
                (1..30).map { PairCode.Table("${r.below(256)}.${r.below(256)}.${r.below(256)}.${r.below(256)}", 1 + r.below(65_535), r.below(65_536)) }
            add(ParityCase("codes made", buildJsonObject { put("op", "paired"); put("tables", JsonArray(tables.map { T.words(listOf(it.host, "${it.port}", "${it.secret}")) })) }, T.words(tables.map { t -> "${PairCode.encode(t)?.let { "$it ${PairCode.decode(it)} ${PairCode.fromQr(PairCode.qr(it))} ${PairCode.qr(it)}" }}" })))
            val codes = tables.take(6).mapNotNull(PairCode::encode)
            val typed = codes + codes.map { it.lowercase() } + codes.map { it.replace("-", " ") } + codes.map { "NMTDUEL:$it" } + codes.map { " NMTDUEL:NMTDUEL:$it\n" } + codes.map { " NMTDUEL:$it\n" } + listOf("", "-", "OOOO-OOOO-OIL0O", "G000-0000-00000", "G000-0000-2000A", "Z000-0000-2000A", "FZZZ-ZZZZ-ZZZZZ", "0000-0000-0000U", "0000-0000-00000", "0000-0000-0001", "0000-0000-000010", "0000-0000-2000AA", "0000-0000-2000", "000-0000-2000A", "0000-0000-2000A", "0ooo-iIlL-2000a", "0000 0000 2000\u0660", "nmtduel:${codes[0]}", "\u00df0000000020000", "\u0131000000020000") +
                ParityStir.texts("pair-code", codes, listOf("-", "O", "I", "l", "U", "z", " ", "NMTDUEL:"))
            add(ParityCase("codes typed", buildJsonObject { put("op", "typed"); put("codes", T.words(typed)) }, T.words(typed.map { "${PairCode.decode(it)} ${PairCode.fromQr(it)}" })))
        }.distinctBy { it.name },
    )

    // ---- duel-host --------------------------------------------------------------------------------------------------

    private fun <X> some(list: List<X>, n: Int): List<X> = if (list.size <= n) list else List(n) { list[it * list.size / n] }

    /** The refs a seat may send of [s]: what its view gave it, what it never did, and what is nobody's. */
    private fun refs(s: DuelState, seat: Int, secret: Long): List<Int> {
        val all = s.cards.keys.sorted()
        val veils = all.map { DuelView.veil(secret, it, s.epoch[it] ?: 0) }
        return all + veils + listOf(DuelMirror.deckRef(0, 0), DuelMirror.deckRef(1, 0), DuelMirror.deckRef(1 - seat, 3), DuelMirror.deckRef(seat, 99), DuelMirror.deckRef(2, 0), 0, -5, 99_999, Int.MIN_VALUE, Int.MAX_VALUE, DuelView.veil(secret, all[0], 9), DuelView.veil(secret + 1, all[0], 0))
    }

    /** Every kind of move that names a card, naming [r]; the other card it may name is [o]. */
    private fun naming(seat: Int, r: Int, o: Int): List<List<DuelAction>> = listOf(
        listOf(DuelAction.Move(r, T.zone(1 - seat, ZoneKind.MONSTER, 4), CardPosition.FACE_UP_ATK, "special")), listOf(DuelAction.Move(r, Place.Pile(seat, PileKind.HAND))), listOf(DuelAction.Move(r, Place.Pile(1 - seat, PileKind.GY), how = "send")), listOf(DuelAction.Move(r, Place.Pile(1 - seat, PileKind.BANISHED), CardPosition.FACE_UP_ATK, "banish")),
        listOf(DuelAction.Move(r, Place.Under(o))), listOf(DuelAction.Move(o, Place.Under(r))), listOf(DuelAction.Position(r, CardPosition.FACE_DOWN_DEF)), listOf(DuelAction.Counter(r, 2, "Lap")), listOf(DuelAction.ChainAdd(1 - seat, r, "x", listOf(o))), listOf(DuelAction.ChainAdd(seat, o, "x", listOf(r, r))),
        listOf(DuelAction.Target(1 - seat, r, listOf(o))), listOf(DuelAction.Target(seat, null, listOf(o, r))), listOf(DuelAction.Reveal(1 - seat, listOf(o, r), seat)), listOf(DuelAction.Attack(1 - seat, r, o)), listOf(DuelAction.Attack(seat, o, r)), listOf(DuelAction.Keep(r)), listOf(DuelAction.Ping(1 - seat, uid = r)),
        listOf(DuelAction.Pick(1 - seat, Place.Pile(seat, PileKind.GY), among = listOf(o, r), n = 1, salt = 9L)), listOf(DuelAction.Move(99_998, Place.Under(r)), DuelAction.Position(r, CardPosition.FACE_UP_ATK)),
    )

    private val long = "a".repeat(499) + "\ud83c\udccf" + "tail"

    /** Moves that name no card, each said for the other seat, or too long, or not a player's to make. */
    private fun plain(seat: Int, held: Int): List<List<DuelAction>> {
        val o = 1 - seat
        val u = T.uid(seat, 5)
        return listOf(
            emptyList(), listOf(DuelAction.Draw(o)), listOf(DuelAction.Shuffle(o, salt = 5L)), listOf(DuelAction.Chat(o, long)), listOf(DuelAction.Chat(o, "a".repeat(500))), listOf(DuelAction.Note(long, o)), listOf(DuelAction.Thinking(o)), listOf(DuelAction.Concede(o)), listOf(DuelAction.Coin(o, true, toss)), listOf(DuelAction.Dice(o, 6)), listOf(DuelAction.Stow(o)),
            listOf(DuelAction.Lp(o, set = 0)), listOf(DuelAction.Lp(seat, set = 0)), listOf(DuelAction.Lp(o, -500)), listOf(DuelAction.Lp(o, 5, set = 0)), listOf(DuelAction.Propose(o, DuelPhase.END)), listOf(DuelAction.Decline(o)), listOf(DuelAction.Negate(o, 1)), listOf(DuelAction.Lock(o, long, long)), listOf(DuelAction.Unlock(1)), listOf(DuelAction.ChainResolve),
            listOf(DuelAction.Phase(DuelPhase.MAIN2)), listOf(DuelAction.EndTurn), listOf(DuelAction.EndTurn, DuelAction.EndTurn), listOf(DuelAction.EndTurn, DuelAction.Phase(DuelPhase.MAIN1)), listOf(DuelAction.Phase(DuelPhase.END), DuelAction.EndTurn), listOf(DuelAction.EndTurn, DuelAction.Lp(o, set = 1)), listOf(DuelAction.Lp(o, set = 1), DuelAction.EndTurn, DuelAction.EndTurn),
            listOf(DuelAction.Answer(o, true)), listOf(DuelAction.OpeningRoll(o, listOf(6, 6), DiceThrow(listOf(toss.start)))), listOf(DuelAction.OpeningRoll(o, listOf(6, 6), DiceThrow(listOf(toss.start, toss.start)))), listOf(DuelAction.OpeningRoll(o, listOf(6, 6), DiceThrow(listOf(toss.start.copy(v = V3(1e9, 0.0, 0.0)))))), listOf(DuelAction.GoFirst(o, true)), listOf(DuelAction.Token(o, T.zone(o, ZoneKind.MONSTER, 4), CardPosition.FACE_UP_ATK, 0, long, 0, 0, null)),
            listOf(DuelAction.Ping(o, kind = long)), listOf(DuelAction.Move(u, Place.Pile(seat, PileKind.GY), how = long)), listOf(DuelAction.Counter(u, 1, long)), listOf(DuelAction.ChainAdd(o, null, long)), listOf(DuelAction.Pick(o, Place.Pile(seat, PileKind.GY), how = long)),
            listOf(DuelAction.Reveal(seat, List(held) { u })), listOf(DuelAction.Reveal(seat, List(held + 1) { u })), listOf(DuelAction.Reveal(seat, List(60) { 99_999 })), listOf(DuelAction.Position(99_999, CardPosition.FACE_UP_ATK), DuelAction.Reveal(seat, List(60) { u })), listOf(DuelAction.Unknown(kotlinx.serialization.json.buildJsonObject { put("t", "hologram") })), List(400) { DuelAction.Ping(seat) }, List(401) { DuelAction.Ping(seat) },
        )
    }

    private fun resolved(name: String, g: DuelGame, seat: Int, asks: List<List<DuelAction>>, deck: List<Int>? = null): ParityCase = ParityCase(name, buildJsonObject {
        deck?.let { put("deck", T.ints(it)) }
        put("op", "resolve"); put("game", ParityDuelMatch.stateOf(g)); put("seat", seat); put("secret", g.header.seed); put("asks", W.packed(asks.map { strings(it) }))
    }, W.packed(asks.map { a ->
        val (made, why) = DuelHost.resolve(g.state, seat, g.header.seed, a, deck)
        if (made != null) JsonPrimitive(held(made.joinToString("\n", transform = W::actionText))) else buildJsonObject { put("no", why) }
    }))

    private fun updates(name: String, g: DuelGame): ParityCase {
        val from = listOf(0, g.cursor / 2, g.cursor, g.cursor + 2)
        return ParityCase(name, buildJsonObject { put("op", "update"); put("game", ParityDuelMatch.stateOf(g)); put("from", T.ints(from)); put("catalog", T.catalogJson(A.rich)) }, JsonArray((0..1).flatMap { seat ->
            from.map { k ->
                val u = DuelHost.update(g, seat, k, g.header.seed, A.catalog, takeBackFrom = if (k == 0) null else 1 - seat)
                JsonPrimitive(sha(WireCodec.encode(u)))
            } + listOf(seat, null, -1).map { v ->
                val view = DuelView.of(g.state, v, g.header.seed)
                val unnamed = view.copy(seats = view.seats.map { it.copy(name = " ") })
                T.words(listOf(sha(stateText(DuelMirror.state(unnamed, listOf("Someone")))), DuelMirror.game(view, g.header).let { m -> "${sha(stateText(m.state))} ${m.cursor} ${m.floor} ${m.entries.size} ${m.header == g.header}" }))
            }
        }))
    }

    /** Moves made at the table as it stood at each entry, the last ones, one past it and one before any. */
    private fun late(name: String, g: DuelGame, seat: Int): ParityCase {
        val asks = listOf(
            listOf(DuelAction.Answer(seat, false)), listOf(DuelAction.ChainResolve), listOf(DuelAction.ChainClear), listOf(DuelAction.Negate(seat, 0)), listOf(DuelAction.Draw(seat)),
            listOf(DuelAction.Chat(seat, "a word"), DuelAction.ChainResolve), listOf(DuelAction.Answer(seat, true), DuelAction.Draw(seat)), emptyList(),
        )
        val seen = (listOf(null, -1, 0, 1, g.cursor + 1) + (maxOf(0, g.cursor - 6)..g.cursor)).distinct()
        return ParityCase(name, buildJsonObject {
            put("op", "late"); put("game", ParityDuelMatch.stateOf(g)); put("seat", seat); put("asks", W.packed(asks.map { strings(it) })); put("seen", JsonArray(seen.map { JsonPrimitive(it) }))
        }, JsonArray(asks.flatMap { a -> seen.map { at -> W.text(DuelHost.late(g, seat, a, at)) } }))
    }

    /** Cards Set, activated and put somewhere, out of each Deck and hand: what a guest sends of a card it does not know. */
    private fun settled(name: String, g: DuelGame, seat: Int): ParityCase {
        val s = g.state
        val cards = (s.seats[seat].deck.distinctBy { s.cards.getValue(it).code }.take(12) + s.seats[1 - seat].deck.take(3) + s.seats[seat].hand.take(3)).distinct()
        // A zone that is taken, and one the table has not got.
        val shut = listOfNotNull((0..4).firstOrNull { s.seats[seat].monsters[it] != null }, 9)
        val asks = cards.flatMap { u -> shut.map { listOf(DuelAction.Move(u, T.zone(seat, ZoneKind.MONSTER, it), CardPosition.FACE_DOWN_DEF, "set")) } } + cards.flatMap { u ->
            listOf(
                listOf(DuelAction.Move(u, T.zone(seat, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF, "set")), listOf(DuelAction.ChainAdd(seat, u)),
                listOf(DuelAction.Move(u, T.zone(seat, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK, "special")), listOf(DuelAction.Move(u, T.zone(seat, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK, "set")),
                listOf(DuelAction.ChainAdd(seat, u), DuelAction.Draw(seat)),
            )
        } + listOf(listOf(DuelAction.ChainAdd(seat, null)), emptyList())
        return ParityCase(name, buildJsonObject {
            put("op", "settle"); put("game", ParityDuelMatch.stateOf(g)); put("seat", seat); put("asks", W.packed(asks.map { strings(it) })); put("catalog", T.catalogJson(A.rich))
        }, W.packed(asks.map { a -> T.or { JsonPrimitive(DuelHost.settle(s, seat, a, A.catalog).joinToString("\n", transform = W::actionText)) } }))
    }

    /** What a guest asks, each step a word: its moves by number, an update (its cursor, what was heard), a refusal, another link. */
    private fun asked(name: String, steps: List<String>): ParityCase {
        val moves = listOf(listOf(DuelAction.Draw(1)), listOf(DuelAction.Chat(1, "a word")), listOf(DuelAction.EndTurn), listOf(DuelAction.Chat(1, "a word"), DuelAction.Draw(1)), emptyList(), listOf(DuelAction.Answer(1, true)), listOf(DuelAction.Answer(1, false)))
        val view = DuelView.of(DuelState(), null, 0L)
        val a = Asked()
        return ParityCase(name, buildJsonObject { put("op", "asked"); put("moves", W.packed(moves.map { strings(it) })); put("steps", T.words(steps)) }, JsonArray(steps.map { step ->
            val p = step.split(" ")
            when (p[0]) {
                "ask" -> W.text(a.intent(moves[p[1].toInt()], force = p.size > 2)?.let(WireCodec::encode))
                "update" -> { a.hears(Wire.Update(p[1].toInt(), view, heard = p.getOrNull(2)?.toInt(), unmade = p.getOrNull(3))); JsonNull }
                "refused" -> { a.hears(Wire.Refused(p[1].toInt(), "No")); JsonNull }
                "again" -> { a.again(); JsonNull }
                "back" -> { a.back(); JsonNull }
                "lost" -> W.text(a.lost())
                "waiting" -> JsonPrimitive("${a.waiting}")
                "takesBack" -> JsonPrimitive("${a.takesBack()}")
                else -> { a.hears(Wire.Bye); JsonNull }
            }
        }))
    }

    /** A Deck laid open: what is told of it, before the roll and after the end too, and the table drawn with it, or with another's. */
    private fun opened(name: String, g: DuelGame, pool: Map<Int, DuelCardInfo> = A.rich): ParityCase {
        val catalog = DuelCatalog { pool[it] }
        val named = DuelHost.deck(g.state, 0, catalog).firstOrNull()?.let { pool[it]?.name } ?: "nothing"
        val typed = listOf("add $named", "$named to hand", "send $named", "add $named; draw", "draw; add $named", "their $named", "draw", "mill 2", "look 1", "lp -500", "hand", "h1", "add h1", "no such card")
        val header = DuelHeader(id = "remote")
        return ParityCase(name, buildJsonObject { put("op", "opened"); put("lines", T.words(typed)); put("game", ParityDuelMatch.stateOf(g)); put("catalog", T.catalogJson(pool)) }, JsonArray((0..1).flatMap { seat ->
            val view = DuelView.of(g.state, seat, g.header.seed)
            val told = DuelHost.deck(g.state, seat, catalog)
            listOf(T.ints(told)) + listOf(g.state.copy(opening = Opening()), g.state.copy(conceded = 1)).map { T.ints(DuelHost.deck(it, seat, catalog)) } +
                listOf(told, told.drop(1), emptyList()).map { JsonPrimitive(sha(stateText(DuelMirror.game(view, header, it).state))) } +
                listOf(told, null).map { deck ->
                    val m = DuelMirror.game(view, header, deck)
                    T.words(typed.map { line -> "${DuelMirror.asksOfDeck(DuelCommand.parse(line, m.state, seat, catalog), seat)}" })
                }
        }))
    }

    /** Cards named out of an open Deck: each way, each twice, one that is not there, and with a card of it known in its middle. */
    private fun named(name: String, g: DuelGame, seat: Int): List<ParityCase> {
        val told = DuelHost.deck(g.state, seat, A.catalog)
        if (told.isEmpty()) return listOf(resolved("a number beside a named card, in a Deck that says nothing: $name, seat $seat", g, seat, numbers(g, seat), g.state.seats[seat].deck.map { g.state.cards.getValue(it).code }.sorted()))
        val refs = told.indices.map { DuelMirror.nameRef(seat, it) }
        val gone = listOf(DuelMirror.nameRef(seat, told.size), DuelMirror.nameRef(1 - seat, 0))
        val hand = Place.Pile(seat, PileKind.HAND)
        val asks = some(refs, 6).flatMap { r -> naming(seat, r, refs.last()) } + (refs + gone).map { listOf(DuelAction.Move(it, hand)) } +
            listOf(refs.map { DuelAction.Move(it, hand) }, listOf(DuelAction.Move(refs[0], hand), DuelAction.Move(refs[0], Place.Pile(seat, PileKind.GY))), listOf(DuelAction.Move(refs[0], hand), DuelAction.Reveal(seat, listOf(refs[0]))))
        val deck = g.state.seats[seat].deck
        val known = listOf(0, deck.size / 2, deck.size - 1).map { at -> g.act(listOf(DuelAction.Reveal(seat, listOf(deck[at]), to = 1 - seat)), seat, at = 1L).also { check(it.ok) { "${it.problem}" } }.game }
        return listOf(resolved("cards named out of an open Deck: $name, seat $seat", g, seat, asks, told), resolved("and of one nobody was told of: $name, seat $seat", g, seat, asks.take(4)), resolved("a number beside a named card: $name, seat $seat", g, seat, numbers(g, seat), told)) +
            known.mapIndexed { k, x -> resolved("a card known in it, $k: $name, seat $seat", x, seat, refs.map { listOf(DuelAction.Move(it, hand)) } + numbers(x, seat), told) }
    }

    /** The first card by name, taken with a card given by its number or its veil, each way round: of the hand, and of the Deck. */
    private fun numbers(g: DuelGame, seat: Int): List<List<DuelAction>> {
        val s = g.state
        val takes = DuelAction.Move(DuelMirror.nameRef(seat, 0), Place.Pile(seat, PileKind.HAND))
        val deck = s.seats[seat].deck
        val some = s.seats[seat].hand.take(2) + s.seats[1 - seat].hand.take(1) + listOf(0, deck.size / 2, deck.size - 1).mapNotNull(deck::getOrNull)
        return some.distinct().flatMap { listOf(it, DuelView.veil(g.header.seed, it, s.epoch[it] ?: 0)) }
            .map { DuelAction.Move(it, Place.Pile(seat, PileKind.GY)) }.flatMap { listOf(listOf(takes, it), listOf(it, takes)) }
    }

    private fun host(): ParityLane = ParityLane(
        "duel-host",
        "DuelHost.resolve, deck, late, settle, update, guestSeat, knows, tooLarge, clip; Asked; DuelMirror.deckRef, deckOf, nameRef, nameOf, state, game",
        buildList {
            val tables = listOf("laid to leak" to A.game(T.leak), "the other seat's turn" to A.game(T.leakTheirs), "a full side" to A.game(T.crowd), "a chain of three" to A.game(T.chain), "one player's" to A.game(T.solo), "a die and a coin thrown" to A.game(T.main, DuelAction.Dice(0, 3, toss), DuelAction.Coin(1, true, toss))) + ParityDuelMatch.refereed.filter { "window" in it.first || "an ask" in it.first || "roll" in it.first }
            for ((name, g) in tables) if (g.state.seats.size == 2) {
                add(opened("a Deck laid open: $name", g))
                add(opened("a Deck of cards with one name: $name", g, A.rich.mapValues { it.value.copy(name = "Twin") }))
                for (seat in 0..1) addAll(named(name, g, seat))
            }
            for ((name, g) in tables) for (seat in 0..1) {
                val all = refs(g.state, seat, g.header.seed)
                val mine = g.state.cards.keys.sorted().firstOrNull { DuelSight.sees(g.state, it, seat) } ?: 1
                val every = all.flatMap { r -> naming(seat, r, mine).filterIndexed { k, _ -> k in listOf(0, 2, 6, 12) } }
                val few = some(all, 16).flatMap { r -> naming(seat, r, mine) }
                add(resolved("a guest's moves: $name, seat $seat", g, seat, (if ("leak" in name || "other" in name) every else emptyList()) + few + plain(seat, g.state.cards.size)))
            }
            val numbered = A.game(T.main)
            for (seat in 0..1) add(resolved("a guest's token and lock that bring numbers, seat $seat", numbered, seat, listOf(listOf(DuelAction.Token(seat, T.zone(seat, ZoneKind.MONSTER, 4), uid = 7), DuelAction.Lock(seat, "x", id = 9)), listOf(DuelAction.Token(seat, T.zone(7, ZoneKind.MONSTER, 4), name = "Made-up")))))
            for ((name, g) in tables) for (seat in 0..1) {
                add(late("a move that comes late: $name, seat $seat", g, seat))
                add(settled("a card its player does not know: $name, seat $seat", g, seat))
            }
            // A link gone since, one more added since, and words said since, which change no chain.
            val since = listOf("a link resolved since" to listOf(DuelAction.ChainResolve), "a link added since" to listOf(DuelAction.ChainAdd(0, null, "x")), "words said since" to listOf(DuelAction.Chat(0, "x")), "a link resolved and another added" to listOf(DuelAction.ChainResolve, DuelAction.ChainAdd(0, null, "x")))
            for ((name, a) in since) for (seat in 0..1) add(late("a move that comes late: $name, seat $seat", A.game(T.chain, *a.toTypedArray()), seat))
            add(asked("asked twice over a slow line", listOf("waiting", "ask 0", "waiting", "ask 0", "update 5 0", "waiting", "ask 0", "ask 0", "ask 1", "ask 1", "update 6 1", "ask 0", "ask 2 force", "ask 2", "refused 0", "ask 2", "refused 7", "waiting", "ask 2", "waiting", "again", "waiting", "ask 2", "ask 2", "update 9 0", "ask 2", "bye", "ask 3", "ask 3", "ask 4", "ask 4")))
            add(asked("a line that came back, the last thing heard and not", listOf("lost", "back", "update 1 0", "lost", "ask 0", "back", "waiting", "update 1 1", "lost", "waiting", "ask 0", "ask 0", "back", "ask 0", "update 2 1", "lost", "lost", "ask 0", "ask 0", "waiting", "refused 4", "back", "refused 4", "lost", "update 2 0", "lost", "ask 0", "back", "update 3", "lost", "ask 0", "ask 0", "back", "again", "update 3 2", "lost")))
            add(asked("a page opened anew counts on", listOf("update 7 5", "waiting", "ask 0", "ask 0", "update 8 6", "ask 0", "back", "update 8 6", "lost", "update 8 2", "ask 0")))
            add(asked("asked again after something else, over a slow line", listOf("update 1 0", "ask 0", "ask 2", "ask 0", "ask 1", "ask 0", "ask 2", "waiting", "update 2 1", "ask 0", "ask 2", "ask 4", "ask 4", "refused 5", "waiting", "ask 2", "ask 0", "back", "update 3 6", "lost", "ask 0", "ask 2")))
            add(asked("a window answered once", listOf("update 1 0", "ask 5", "ask 6", "ask 5", "ask 0", "ask 6", "update 2 1", "ask 6", "ask 5", "update 3 3", "ask 5")))
            add(asked("a move asked back once at a table", listOf("takesBack", "takesBack", "update 5 0", "takesBack", "takesBack", "update 5 0", "takesBack", "update 6 0", "takesBack", "takesBack", "refused 0", "takesBack", "takesBack", "back", "takesBack", "takesBack", "update 6 0", "takesBack", "again", "takesBack", "update 6 0", "takesBack", "takesBack", "update 5 0", "update 6 0", "takesBack", "takesBack")))
            add(asked("a refusal lost with the line, and one that was read", listOf("update 1 0", "ask 0", "back", "update 2 1 No", "lost", "lost", "waiting", "ask 0", "refused 2", "back", "back", "update 3 2 No", "lost", "ask 0", "back", "update 3 2 No", "lost", "ask 0", "back", "update 4 5 No", "lost", "ask 0", "update 5 6 No", "lost", "back", "update 5 6 No", "lost")))
            add(asked("a refusal, and a table sent as it stood before it", listOf("update 5 0", "ask 0", "refused 1", "update 5 0", "waiting", "ask 0", "update 5 1", "ask 0", "refused 1", "ask 0", "refused 2", "ask 0", "update 6", "ask 0", "ask 0")))
            add(asked("a host that does not say", listOf("update 5", "ask 0", "ask 0", "refused 1", "ask 0", "update 6 1", "ask 0", "ask 0")))
            val odd = A.game(T.main)
            add(resolved("a seat the table has not", odd, 2, listOf(listOf(DuelAction.Draw(0)), listOf(DuelAction.Reveal(0, listOf(1))), listOf(DuelAction.EndTurn))))
            for ((name, g) in (tables + ParityDuelMatch.refereed.take(4)).distinctBy { it.first } + A.logs.map { (n, t) -> n to A.read(t) }) add(updates("what each seat is sent: $name", g))
            val places = listOf(0, 1, 59, 99_999, 100_000)
            val numbers = listOf(0, 1, -1, -1_999_999, -2_000_000, -2_099_999, -2_100_000, -2_199_999, -2_200_000, Int.MIN_VALUE, Int.MAX_VALUE)
            add(ParityCase("a deck's card by its place", buildJsonObject { put("op", "refs"); put("places", T.ints(places)); put("refs", T.ints(numbers)) }, buildJsonObject { put("made", T.ints((0..2).flatMap { s -> places.map { DuelMirror.deckRef(s, it) } })); put("read", T.words(numbers.map { "${DuelMirror.deckOf(it)}" })) }))
            val sizes = listOf(listOf(200, 100, 100), listOf(201, 0, 0), listOf(0, 101, 0), listOf(0, 0, 101), listOf(0, 0, 0))
            add(ParityCase("decks too large", buildJsonObject { put("op", "sizes"); put("sizes", JsonArray(sizes.map { T.ints(it) })) }, JsonArray(sizes.map { (m, e, s) -> JsonArray(listOf(W.text(DuelHost.tooLarge(m, e, s)), W.text(DuelHost.tooLarge(m, e)))) })))
            val texts = listOf("", "abc", "ab\ud83c\udccf", "a\ud83c\udccfb", "\ud83c\udccf\ud83c\udccf", "abcdef", long)
            add(ParityCase("words cut", buildJsonObject { put("op", "clip"); put("texts", T.words(texts)) }, T.words(texts.flatMap { t -> listOf(1, 2, 3, 4, 500).map { DuelHost.clip(t, it) } + DuelHost.clip(t) })))
            val hellos = listOf(hello, hello.copy(name = " "), hello.copy(name = "  Someone  ", deckName = " d "), hello.copy(name = "n".repeat(80), deckName = "d".repeat(61)), hello.copy(name = "\u00a0"), hello.copy(name = "n".repeat(59) + "\ud83c\udccf"), hello.copy(proto = 0, secret = 1, main = emptyList()), hello.copy(secret = 1, main = emptyList()), hello.copy(main = emptyList()), hello.copy(main = List(201) { 1 }), hello.copy(extra = List(101) { 1 }), hello.copy(main = List(200) { 1 }, extra = List(100) { 1 }))
            add(ParityCase("who arrives", buildJsonObject { put("op", "hellos"); put("hellos", T.words(hellos.map(WireCodec::encode))) }, JsonArray(hellos.map { h -> JsonArray(listOf(JsonPrimitive(held(DuelCodec.json.encodeToString(SeatSetup.serializer(), DuelHost.guestSeat(h)))), W.text(DuelHost.knows(h, 4660)))) })))
        },
    )
}
