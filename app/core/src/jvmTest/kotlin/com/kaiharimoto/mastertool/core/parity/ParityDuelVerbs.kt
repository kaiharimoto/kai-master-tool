package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.CachedCatalog
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSeats
import com.kaiharimoto.mastertool.core.duel.DuelSelection
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.VerbResult
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import com.kaiharimoto.mastertool.core.model.Attribute as CardAttribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.Ask
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.atTable
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.packed
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.text
import com.kaiharimoto.mastertool.core.parity.ParityTables.uid
import com.kaiharimoto.mastertool.core.parity.ParityTables.zone
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/*
 * R7.3a, what a card can be told to do: every verb of every kind of card wherever it lies, by both seats; several cards at
 * once; and a chain resolved and negated by hand. The tables are `ParityTables`'.
 */
internal object ParityDuelVerbs {
    fun lanes(): List<ParityLane> = listOf(verbs(), selection())

    private val T = ParityTables

    private fun words(list: Collection<String>) = T.words(list)

    // ---- duel-verbs -----------------------------------------------------------------------------------------------

    private val tables = listOf(T.hands, T.scaled, T.scales, T.worked, T.workedChain, T.workedBattle, T.main, T.battle, T.crowd, T.leak, T.leakBattle, T.solo, T.full, T.stranger, T.bare, T.leakTheirs, T.scaled.plus("two arrows at one card", DuelAction.Target(0, null, listOf(uid(1, 6), uid(1, 8))), DuelAction.Target(0, null, listOf(uid(1, 6), uid(1, 9)))))

    fun resultJson(r: VerbResult): JsonElement = buildJsonObject {
        if (r.actions.isNotEmpty()) put("do", T.actions(r.actions))
        r.problem?.let { put("no", it) }
        if (r.needsHost) put("host", true)
        if (r.needsTarget) put("target", true)
        if (r.cancelled) put("cancelled", true)
        if (r.fx.isNotEmpty()) put("fx", r.fx.size)
    }

    /** What marks a card for its verbs: what it is, where it lies, whose it is and what is about it. A card like one before is not asked again. */
    private fun signature(t: ParityTables.Table, seat: Int, uid: Int): String {
        val s = t.state
        val c = s.cards.getValue(uid)
        val p = s.placeOf(uid)
        val i = T.pool[c.code]
        val at = when (p) {
            is Place.Zone -> "zone ${p.kind} ${c.controller == seat}"
            is Place.Pile -> "pile ${p.kind} ${p.seat == seat}"
            is Place.Under -> "under"
            else -> "gone"
        }
        val battle = s.phase.name == "BATTLE"
        val free = ZoneKind.entries.joinToString("") { k -> if (DuelVerbs.nearestFree(s, seat, k) == null) "0" else "1" }
        return listOf(i?.kind, i?.sub, i?.link, i?.pendulum, i?.handCost, at, c.pos, c.token, c.counters.size, c.under.isNotEmpty(), battle && s.active == seat, battle && s.solo, s.chain.any { it.uid == uid }, s.arrows.any { uid in it.to && it.seat == seat && it.from == null }, free).joinToString()
    }

    /** One verb of one card, and what goes with it. */
    private fun told(uid: Int, verb: DuelVerb, zone: Place.Zone? = null, host: Int? = null, direct: Boolean = false): JsonElement = buildJsonObject {
        put("uid", uid); put("verb", verb.name)
        zone?.let { put("zone", ParityDuel.placeWord(it)) }
        host?.let { put("host", it) }
        if (direct) put("direct", true)
    }

    private fun zoneOf(o: JsonObject): Place.Zone? = o["zone"]?.let { w -> allZones.first { ParityDuel.placeWord(it) == w.jsonPrimitive.content } }

    private val allZones: List<Place.Zone> = (0..1).flatMap { seat -> ZoneKind.entries.flatMap { k -> (0 until if (k == ZoneKind.FIELD) 1 else if (k == ZoneKind.EMZ) 2 else 5).map { zone(seat, k, it) } } }

    private fun verbs(): ParityLane {
        val seen = HashSet<String>()
        fun fresh(t: ParityTables.Table, seat: Int): List<Int> = t.state.cards.keys.filter { seen.add(signature(t, seat, it)) }
        fun uids(list: List<Int>): List<JsonElement> = list.map { JsonPrimitive(it) }

        /** What a card is offered, in a line: its default, its verbs, the zone each goes to, whether it attacks, its kind. */
        fun offers(seat: Int, list: List<Int>) = Ask("offers", seat, uids(list)) { s, line ->
            val u = line.jsonPrimitive.int
            val c = s.cards[u]
            words(
                listOf(
                    DuelVerbs.default(s, seat, u, T.catalog).name,
                    DuelVerbs.offered(s, seat, u, T.catalog).joinToString(" ") { it.name },
                    DuelVerb.entries.joinToString(" ") { v -> DuelVerbs.zoneKind(s, seat, u, v, T.catalog)?.name ?: "-" },
                    DuelVerbs.canAttack(s, seat, u).toString(),
                    c?.let { DuelVerbs.kindOf(it, T.catalog).name } ?: "none",
                    DuelVerbs.fieldZone(c, T.catalog) ?: "-",
                    listOf(true, false).joinToString(" | ") { shown ->
                        "${DuelVerbs.defaultTo(s, seat, u, T.catalog, shown).name}: " + DuelVerbs.offeredTo(s, seat, u, T.catalog, null, shown).joinToString(" ") { it.name }
                    },
                    DuelVerbs.offeredTo(s, seat, u, T.catalog, null, shown = false, ownDeck = true).joinToString(" ") { it.name },
                ),
            )
        }

        /** Every verb of a card, each answer once. */
        fun every(seat: Int, list: List<Int>) = Ask("every", seat, uids(list)) { s, line ->
            packed(DuelVerb.entries.map { v -> T.or { resultJson(DuelVerbs.actions(s, seat, line.jsonPrimitive.int, v, T.catalog)) } })
        }

        fun one(seat: Int, list: List<JsonElement>) = Ask("act", seat, list) { s, line ->
            val o = line.jsonObject
            resultJson(DuelVerbs.actions(s, seat, o.getValue("uid").jsonPrimitive.int, DuelVerb.valueOf(o.getValue("verb").jsonPrimitive.content), T.catalog, zoneOf(o), o["host"]?.jsonPrimitive?.int, direct = "direct" in o))
        }

        fun chain(seat: Int) = Ask("chain", seat, (listOf(-1, 0) + (1..10)).map { JsonPrimitive(it) }) { s, line ->
            when (val n = line.jsonPrimitive.int) {
                -1 -> buildJsonObject {
                    put("resolve", T.actions(DuelVerbs.resolve(s, T.catalog)))
                    put("keep", T.actions(DuelVerbs.resolve(s, T.catalog, keep = true)))
                    put("all", T.or { T.actions(DuelVerbs.resolveAll(s, T.catalog)) })
                }
                else -> resultJson(DuelVerbs.negate(s, seat, n, T.catalog))
            }
        }

        fun free(seat: Int) = Ask("free", seat, ZoneKind.entries.map { JsonPrimitive(it.name) }) { s, line ->
            val k = ZoneKind.valueOf(line.jsonPrimitive.content)
            words(listOf(false, true).map { e -> ParityDuel.placeWord(DuelVerbs.nearestFree(s, seat, k, e)) })
        }

        /** Verbs told a zone, a host or a straight attack. */
        val zoned = listOf(DuelVerb.DEFAULT, DuelVerb.SUMMON, DuelVerb.SPECIAL, DuelVerb.SET, DuelVerb.ACTIVATE, DuelVerb.PLACE, DuelVerb.MOVE)
        fun told(t: ParityTables.Table, seat: Int, cards: List<Int>, zones: List<Place.Zone>) = one(seat, cards.flatMap { u -> zoned.flatMap { v -> zones.map { z -> told(u, v, z) } } }.filterIndexed { i, _ -> t !== T.worked || i % 2 == 0 })
        val mine = listOf(zone(0, ZoneKind.MONSTER, 1), zone(0, ZoneKind.MONSTER, 3), zone(0, ZoneKind.SPELL, 1), zone(0, ZoneKind.EMZ, 1), zone(0, ZoneKind.FIELD, 0), zone(1, ZoneKind.MONSTER, 2))
        fun attacks(t: ParityTables.Table, seat: Int): Ask {
            val field = t.state.cards.keys.filter { t.state.placeOf(it) is Place.Zone }
            return one(seat, field.flatMap { a -> listOf(told(a, DuelVerb.ATTACK, direct = true), told(a, DuelVerb.ATTACK, host = field.last()), told(a, DuelVerb.DEFAULT, host = field.first(), direct = true)) } + told(field.first(), DuelVerb.ATTACH, host = field.last()) + told(field.first(), DuelVerb.ATTACH, host = field.first()) + told(uid(0, 1), DuelVerb.ATTACH, host = 9_999))
        }

        return ParityLane(
            "duel-verbs",
            "DuelVerbs default, offered, zoneKind, actions, nearestFree, resolve, resolveAll, negate, canAttack, kindOf; DuelCardInfo.of, handCost, leavesOnResolve; DuelCatalog.cached",
            pools() + tables.map { t ->
                val a = fresh(t, 0)
                val b = fresh(t, 1)
                val more = buildList {
                    add(offers(0, a + 9_999)); add(every(0, a + 9_999))
                    if (b.isNotEmpty()) { add(offers(1, b)); add(every(1, b)) }
                    add(free(0)); add(free(1))
                    if (t.state.chain.isNotEmpty()) { add(chain(0)); add(chain(1)) }
                    when (t) {
                        T.hands -> add(told(t, 0, listOf(uid(0, 0), uid(0, 2), uid(0, 3), uid(0, 11), uid(0, 12), uid(0, 13), uid(0, 5)), mine))
                        T.worked -> add(told(t, 0, listOf(uid(0, 0), uid(0, 5), uid(0, 3), uid(0, 11), uid(1, 4)), mine + zone(0, ZoneKind.SPELL, 4)))
                        T.battle, T.workedBattle, T.leakBattle, T.leakTheirs, T.crowd -> { add(attacks(t, 0)); add(attacks(t, 1)) }
                        T.bare -> add(chain(0))
                        T.scaled -> add(one(0, listOf(0, 1, 4).map { told(uid(0, 12), DuelVerb.ACTIVATE, zone(0, ZoneKind.SPELL, it)) } + told(uid(0, 12), DuelVerb.ACTIVATE)))
                        T.scales -> add(one(0, listOf(told(uid(0, 12), DuelVerb.ACTIVATE), told(uid(0, 12), DuelVerb.SPECIAL))))
                        tables.last() -> add(one(0, listOf(told(uid(1, 6), DuelVerb.TARGET), told(uid(1, 9), DuelVerb.TARGET), told(uid(1, 0), DuelVerb.TARGET))))
                    }
                }
                atTable(t.name, t, more)
            } + ParityStir.made("duel-verbs", 8) { i, r ->
                val t = ParityDuelTable.wandering(r, "random table $i")
                val all = t.state.cards.keys.toList()
                listOf(atTable(t.name, t, (0..1).flatMap { listOf(offers(it, all), every(it, all), free(it), chain(it)) }))
            },
        )
    }

    // ---- what the pool says of a card -------------------------------------------------------------------------------

    /** Cards of every frame, whole and with something missing. */
    private val pool: List<Card> = run {
        fun card(n: Int, type: String, frame: String, race: String? = null, attr: CardAttribute = CardAttribute.UNKNOWN, atk: Int? = null, def: Int? = null, level: Int? = null, link: Int? = null, scale: Int? = null, words: String = "") =
            Card(CardId(900_002_000 + n), "Made Card $n", type, frame, description = words, race = race, attribute = attr, atk = atk, def = def, level = level, linkValue = link, pendulumScale = scale)
        val away = "Discard this card; draw 1 card."
        listOf(
            card(1, "Effect Monster", "effect", "Fiend", CardAttribute.DARK, 1500, 1200, 4, words = away),
            card(2, "Normal Monster", "normal", " ", CardAttribute.LIGHT, 0, 0, 1, scale = 3),
            card(3, "Pendulum Effect Monster", "Effect_Pendulum", "Wyrm", CardAttribute.WIND, 100, 200, 3, scale = 8, words = "Banish this card from your hand."),
            card(4, "Fusion Monster", "fusion", "Aqua", CardAttribute.WATER, 2500, 2000, 8, words = away),
            card(5, "XYZ Monster", "xyz", "Rock", CardAttribute.EARTH, 2000, 0, 4), card(6, "Link Monster", "link", "Cyberse", CardAttribute.FIRE, 1600, null, 7, link = 2),
            card(7, "Link Monster", "link", "Cyberse", CardAttribute.FIRE, 1600, null, 7), card(8, "Odd Monster", "effect", "Beast", CardAttribute.EARTH, 10, 10, 5, link = 1),
            card(9, "Token", "token", "Plant", CardAttribute.EARTH, 0, 0, 1, words = away), card(10, "", "effect"),
        ) + listOf("Normal", "Quick-Play", "Continuous", "Equip", "Field", "FIELD", "Ritual", null, "").mapIndexed { i, r -> card(20 + i, "Spell Card", if (i == 3) "SPELL" else "spell", r, words = away) } +
            listOf("Normal", "counter", "Continuous", "Field").mapIndexed { i, r -> card(30 + i, "Trap Card", "trap", r, CardAttribute.DARK, level = 2, link = 1, scale = 1) }
    }

    private fun infoJson(i: DuelCardInfo): JsonElement = buildJsonObject {
        put("name", i.name); put("kind", i.kind.name); put("pendulum", i.pendulum); put("link", i.link); put("sub", i.sub); put("atk", i.atk); put("def", i.def)
        put("cost", i.handCost?.name); put("level", i.level); put("xyz", i.xyz); put("rating", i.linkRating); put("attribute", i.attribute); put("race", i.race)
        put("type", i.typeLine); put("scale", i.scale); put("leaves", i.leavesOnResolve)
    }

    private fun pools(): List<ParityCase> {
        val words = listOf(
            "Discard this card; draw 1 card.", "You can DISCARD THIS CARD to the GY.", "discard this\ncard", "discard this cards", "undiscard this card", "Send this card from your hand to the GY.", "send this card from your hand to the Graveyard,",
            "Send this card from your hand to the gyre", "Send this card to the GY", "(Quick Effect): You can banish this card from your hand;", "banish this card from your GY", "banish this card from your handful", "banish this card from your hand, then discard this card", "",
        )
        val asked = listOf(3, 3, 9, 9, 1, 3, 0, 9, 1)
        val known = listOf("Made Card One", "Made Card Two", "Made Card Three")
        val cached = CachedCatalog { c -> known.getOrNull(c - 1)?.let { DuelCardInfo(it, CardKind.MONSTER) } }
        return listOf(
            ParityCase("what the pool says of a card", buildJsonObject { put("pool", JsonArray(pool.map { c -> JsonObject(ParityEffects.cardInput(c) + ("text" to JsonPrimitive(c.description))) })) }, JsonArray(pool.map { infoJson(DuelCardInfo.of(it)) })),
            ParityCase("where a card's own words send it from the hand", buildJsonObject { put("words", words(words)) }, words(words.map { DuelCardInfo.handCost(it)?.name ?: "-" })),
            ParityCase("a pool asked once a passcode, a miss too", buildJsonObject { put("known", words(known)); put("asked", T.ints(asked)) }, JsonArray(asked.map { c -> cached.info(c).let { i -> JsonArray(listOf(text(i?.name), JsonPrimitive(cached.asked))) } })),
        )
    }

    // ---- duel-selection -------------------------------------------------------------------------------------------

    private fun planJson(p: DuelSelection.Plan): JsonElement = buildJsonObject {
        if (p.actions.isNotEmpty()) put("do", T.actions(p.actions))
        if (p.skipped.isNotEmpty()) put("skipped", JsonArray(p.skipped.map { (u, why) -> JsonArray(listOf(JsonPrimitive(u), JsonPrimitive(why))) }))
        if (p.needsHost) put("host", true)
        put("ok", p.ok)
    }

    private fun uidsOf(line: JsonElement, key: String = "cards"): List<Int> = line.jsonObject.getValue(key).jsonArray.map { it.jsonPrimitive.int }

    private fun chosen(cards: List<Int>, more: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {}): JsonElement = buildJsonObject { put("cards", T.ints(cards)); more() }

    private fun selection(): ParityLane {
        /** The verbs a selection is offered: every card acted on by [seat], by its own player, pointed at, or not seen. */
        fun offered(seat: Int, picks: List<List<Int>>) = Ask("verbs", seat, picks.map { chosen(it) }) { s, line ->
            val u = uidsOf(line)
            fun own(c: Int) = s.cards[c]?.controller ?: 0
            packed(
                listOf(
                    DuelSelection.verbs(s, u, T.catalog, { seat }),
                    DuelSelection.verbs(s, u, T.catalog, ::own),
                    DuelSelection.verbs(s, u, T.catalog, { seat }, plays = { own(it) == seat }, sees = { DuelSight.sees(s, it, seat) }),
                    DuelSelection.verbs(s, u, T.catalog, { seat }, sees = { DuelSight.sees(s, it, seat) }),
                    DuelSelection.verbs(s, u, T.catalog, { seat }, sees = { false }),
                ).map { vs -> words(vs.map { it.name }) },
            )
        }

        /** Every verb on a selection, by one seat and by each card's own, seen and not. */
        fun every(seat: Int, picks: List<List<Int>>, host: Int?) = Ask("actions", seat, picks.map { p -> chosen(p) { host?.let { put("host", it) } } }) { s, line ->
            val u = uidsOf(line)
            val h = line.jsonObject["host"]?.jsonPrimitive?.int
            packed(
                (DuelSelection.MANY + DuelVerb.ATTACK + DuelVerb.MOVE + DuelVerb.DEFAULT + DuelVerb.COUNTER_DOWN).flatMap { v ->
                    listOf(
                        T.or { planJson(DuelSelection.actions(s, u, v, T.catalog, seat, host = h)) },
                        T.or { planJson(DuelSelection.actions(s, u, v, T.catalog, seat, seatFor = { s.cards.getValue(it).controller }, sees = { DuelSight.sees(s, it, seat) })) },
                    )
                },
            )
        }

        /** The Deck's own door: the order kept, shuffled in, chance's order, and who stays out. */
        fun deck(seat: Int, picks: List<List<Int>>) = Ask("deck", seat, picks.map { chosen(it) }) { s, line ->
            val u = uidsOf(line)
            buildJsonObject {
                put("top", T.actions(DuelSelection.toDeck(s, u, bottom = false)))
                put("bottom", T.actions(DuelSelection.toDeck(s, u, bottom = true)))
                put("shuffled", T.actions(DuelSelection.shuffledIn(s, u)))
                put("random", T.actions(listOf(DuelSelection.randomToDeck(s, seat, u, bottom = false), DuelSelection.randomToDeck(s, 1 - seat, u, bottom = true))))
                for ((name, sees) in listOf<Pair<String, (Int) -> Boolean>>("sees" to { true }, "sight" to { DuelSight.sees(s, it, seat) }, "blind" to { false })) {
                    val (fit, not) = DuelSelection.deckable(s, u, T.catalog, sees)
                    put(name, JsonArray(listOf(T.ints(fit), T.ints(not))))
                }
            }
        }

        /** Each card's words, its verbs when it is not seen, and the row it stands in. */
        fun each(seat: Int, cards: List<Int>, secret: Long) = Ask("card", seat, cards.map { JsonPrimitive(it) }) { s, line ->
            val u = line.jsonPrimitive.int
            JsonArray(
                listOf(true, false).map { sees ->
                    val l = DuelSelection.label(s, u, sees, T.catalog, seat, secret)
                    JsonArray(listOf(JsonPrimitive(l.name), text(l.coord), JsonPrimitive(l.named), JsonPrimitive(l.toString())))
                } + listOf(
                    words(DuelVerb.entries.filter { it in DuelSelection.blindVerbs(s, u) }.map { it.name }),
                    DuelSelection.rowOf(s, u)?.let { T.ints(it) } ?: JsonNull,
                    DuelSelection.rowOf(s, u) { DuelNotation.handOrder(s, it, seat, secret) }?.let { T.ints(it) } ?: JsonNull,
                    // Whether its face is shown: through no eyes in particular, each seat's and both, with one pile open or none.
                    JsonPrimitive(
                        (listOf(null) + (0..1).flatMap { side -> PileKind.entries.map { side to it } }).joinToString(" ") { strip ->
                            listOf(emptySet(), setOf(0), setOf(1), setOf(0, 1)).joinToString("") { if (DuelSeats.shown(s, u, it, strip)) "1" else "0" }
                        },
                    ),
                    JsonPrimitive(listOf(emptySet(), setOf(0), setOf(1), setOf(0, 1)).joinToString("") { if (DuelSeats.ownDeck(s, u, it)) "1" else "0" }),
                ),
            )
        }

        fun ranges(seat: Int, lines: List<JsonElement>, secret: Long) = Ask("range", seat, lines) { s, line ->
            val o = line.jsonObject
            val was = uidsOf(line)
            val anchor = o["anchor"]?.jsonPrimitive?.int
            val to = o.getValue("to").jsonPrimitive.int
            JsonArray(listOf(T.ints(DuelSelection.toggle(was, to)), T.ints(DuelSelection.range(s, was, anchor, to)), T.ints(DuelSelection.range(s, was, anchor, to) { DuelNotation.handOrder(s, it, seat, secret) })))
        }

        fun pick(cards: List<Int>, anchor: Int?, to: Int) = chosen(cards) { anchor?.let { put("anchor", it) }; put("to", to) }

        val orders = listOf(emptyList(), listOf(7), listOf(1, 2, 3, 4), listOf(5, 5, 6))
        val moves = listOf(0 to 0, 0 to 3, 3 to 0, 1 to 2, 2 to 1, -4 to 9, 9 to -4, 1 to 1, 0 to 9)

        fun every(t: ParityTables.Table): ParityCase {
            val s = t.state
            val field = s.cards.keys.filter { s.placeOf(it) is Place.Zone }
            fun pile(seat: Int, k: PileKind) = s.seats[seat].pile(k)
            val hand = pile(0, PileKind.HAND)
            val under = s.cards.keys.filter { s.placeOf(it) is Place.Under }
            val mixed = hand.take(1) + hand.take(1) + field.take(2)
            val picks = listOf(
                emptyList(), field.take(1), field.take(3), field.takeLast(3), field, hand, pile(0, PileKind.GY) + hand.take(2), pile(1, PileKind.HAND).take(3),
                pile(0, PileKind.DECK).take(3), pile(0, PileKind.EXTRA) + pile(1, PileKind.EXTRA), pile(0, PileKind.BANISHED) + pile(1, PileKind.BANISHED) + pile(1, PileKind.GY),
                under, under + field.take(1), listOf(9_999, 9_998), hand.take(1) + 9_999, mixed,
                field.filter { s.cards.getValue(it).token }, field.filter { !s.cards.getValue(it).faceUp }, field.filter { s.cards.getValue(it).controller == 1 } + hand.take(1),
            ).distinct()
            val lines = buildList {
                val rows = listOf(hand, pile(1, PileKind.HAND), pile(0, PileKind.DECK).take(5), s.seats[0].monsters.filterNotNull(), s.seats[1].spells.filterNotNull(), pile(0, PileKind.GY)).filter { it.size > 1 }
                for (r in rows) { add(pick(emptyList(), r.first(), r.last())); add(pick(listOf(r[1]), r.last(), r.first())); add(pick(listOf(r.first(), 77), r[1], r[1])) }
                add(pick(hand.take(2), null, hand.firstOrNull() ?: 1)); add(pick(listOf(3), null, 4))
                if (field.isNotEmpty()) { add(pick(field.take(1), field.first(), hand.firstOrNull() ?: 2)); add(pick(field.take(2), field.last(), field.last())); add(pick(emptyList(), 9_999, field.first())) }
            }
            // Few selections are asked every verb: the answers are long.
            val told = listOf(field.take(3), field.takeLast(3), pile(0, PileKind.GY) + hand.take(2), mixed, field.filter { s.cards.getValue(it).token || s.cards.getValue(it).controller == 1 }.take(4), (pile(0, PileKind.EXTRA) + pile(1, PileKind.EXTRA)).take(4), hand.takeLast(5)).filter { it.isNotEmpty() }.distinct() + if (t === T.main) listOf(emptyList(), listOf(9_999)) else emptyList()
            return atTable(
                t.name, t,
                listOf(offered(0, picks), offered(1, picks), every(0, told, field.lastOrNull()), every(1, told.take(2), null), deck(0, picks), deck(1, picks.takeLast(3)), each(0, s.cards.keys.toList() + 9_999, t.secret), each(1, s.cards.keys.toList(), t.secret), ranges(0, lines, t.secret), ranges(1, lines, t.secret)),
            )
        }

        return ParityLane(
            "duel-selection",
            "DuelSelection MANY, ORDERED, blindVerbs, verbs, actions, deckable, toDeck, randomToDeck, shuffledIn, reorder, toggle, rowOf, range, label, orderHead; Plan.ok, Label.toString",
            listOf(
                ParityCase(
                    "the words, and an order moved about",
                    buildJsonObject {
                        put("op", "orders"); put("orders", JsonArray(orders.map { T.ints(it) })); put("moves", JsonArray(moves.map { (a, b) -> T.ints(listOf(a, b)) }))
                    },
                    buildJsonObject {
                        put("many", words(DuelSelection.MANY.map { it.name }))
                        put("ordered", words(DuelVerb.entries.filter { it in DuelSelection.ORDERED }.map { it.name }))
                        put("heads", words(listOf(DuelSelection.orderHead(true), DuelSelection.orderHead(false))))
                        put("moved", JsonArray(orders.map { o -> JsonArray(moves.map { (a, b) -> T.ints(DuelSelection.reorder(o, a, b)) }) }))
                    },
                ),
            ) + listOf(T.main, T.leak, T.crowd, T.worked, T.full, T.hands, T.leakTheirs).map { every(it) },
        )
    }
}
