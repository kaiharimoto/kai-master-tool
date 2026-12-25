package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Opening
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.dice.DieStart
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.Toss
import com.kaiharimoto.mastertool.core.duel.dice.V3
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R4.1, the duel's model and physics (docs/perf/RUST-PLAN.md): the duel file and its actions read and written
 * (`duel-codec`), and the table's physics action by action (`duel-rules`). Every deck is made of made-up passcodes
 * from 900000001, every seat's name made up; seeded walks draw from `DuelRandom.forEntry`, the app's own dice.
 */
internal object ParityDuel {
    fun lanes(): List<ParityLane> = listOf(codec(), rules())

    private val json = DuelCodec.json

    private fun el(text: String): JsonElement = Json.parseToJsonElement(text)

    fun stateJson(s: DuelState): JsonElement = el(json.encodeToString(DuelState.serializer(), s))

    fun actionJson(a: DuelAction): JsonElement = el(json.encodeToString(DuelAction.serializer(), a))

    /**
     * An answer as the fixtures hold it: a number that is not whole as its text behind `#`, since a fixture holds no
     * decimal (`ParityJson.double`). The text is kotlinx's own, so the port is held to the digits it writes.
     */
    fun out(e: JsonElement): JsonElement = when (e) {
        is JsonNull -> e
        is JsonPrimitive -> if (!e.isString && e.content != "true" && e.content != "false" && !whole(e.content)) JsonPrimitive("#" + e.content) else e
        is JsonArray -> JsonArray(e.map(::out))
        is JsonObject -> JsonObject(e.mapValues { out(it.value) })
        else -> e
    }

    private fun whole(text: String): Boolean {
        val digits = text.removePrefix("-")
        return digits.isNotEmpty() && digits.all { it in '0'..'9' } && (digits == "0" || digits[0] != '0') && text != "-0"
    }

    /** What changed from [before] to [after]: each key whose value changed, an object's by its own keys, a key gone as null. */
    fun diff(before: JsonObject, after: JsonObject): JsonObject = buildJsonObject {
        for ((k, v) in after) {
            val b = before[k]
            when {
                b == null -> put(k, v)
                b != v -> put(k, if (b is JsonObject && v is JsonObject) diff(b, v) else v)
            }
        }
        for (k in before.keys) if (k !in after) put(k, JsonNull)
    }

    /** Where a place is, in a word: what `placeOf` answered. */
    fun placeWord(p: Place?): String = when (p) {
        null -> "none"
        is Place.Zone -> "zone ${p.seat} ${p.kind} ${p.index}"
        is Place.Pile -> "pile ${p.seat} ${p.kind} ${p.at}"
        is Place.Under -> "under ${p.host} ${p.index}"
        Place.Void -> "void"
    }

    /** Every card's place, asked of the table in its cards' order. */
    fun places(s: DuelState): JsonObject = buildJsonObject { for (uid in s.cards.keys.toList()) put(uid.toString(), placeWord(s.placeOf(uid))) }

    // ---------------------------------------------------------------------------------------------------------
    // duel-codec
    // ---------------------------------------------------------------------------------------------------------

    private fun readRecord(text: String): JsonElement =
        DuelCodec.decode(text)?.let { el(DuelCodec.encode(it)) } ?: JsonNull

    private fun readAction(text: String): JsonElement =
        runCatching { json.decodeFromString(DuelAction.serializer(), text) }.getOrNull()?.let { actionJson(it) } ?: JsonNull

    private fun readState(text: String): JsonElement =
        runCatching { json.decodeFromString(DuelState.serializer(), text) }.getOrNull()?.let { stateJson(it) } ?: JsonNull

    /**
     * An action as it reads alone (the engine's trace) and as it reads in the log's first entry, where what does not
     * read is kept: `"alone"` when the two are written the same.
     */
    private fun actionCase(name: String, text: String): ParityCase {
        val alone = readAction(text)
        val record = readRecord("""{"header":{},"entries":[{"i":0,"action":$text}]}""")
        val logged = ((record as? JsonObject)?.get("entries") as? JsonArray)?.firstOrNull()?.let { (it as JsonObject)["action"] } ?: JsonNull
        return ParityCase(
            name,
            buildJsonObject { put("doc", "action"); put("text", text) },
            buildJsonObject { put("alone", out(alone)); put("logged", if (logged == alone) JsonPrimitive("alone") else out(logged)) },
        )
    }

    private fun recordCase(name: String, text: String) = ParityCase(
        name,
        buildJsonObject { put("doc", "record"); put("text", text) },
        buildJsonObject { put("read", out(readRecord(text))); DuelCodec.decode(text)?.let { put("print", DuelCodec.print(it)) } },
    )

    private fun stateCase(name: String, text: String) = ParityCase(
        name,
        buildJsonObject { put("doc", "state"); put("text", text) },
        buildJsonObject { put("read", out(readState(text))) },
    )

    private val toss = Toss(DieStart(V3(6.25, 6.0, 1.6), Quat(0.7071, 0.0, -0.7071, 0.0), V3(2.0, -40.0, 3.0), V3(68.0, 3.4, -1.0)), 12.3)

    /** Every kind of action with every field away from its default: the base each variant changes. */
    private val fullActions: List<DuelAction> = listOf(
        DuelAction.Move(7, Place.Zone(1, ZoneKind.MONSTER, 3), CardPosition.FACE_DOWN_DEF, "special", over = true),
        DuelAction.Move(8, Place.Pile(0, PileKind.GY, -1)),
        DuelAction.Move(9, Place.Under(4, 2), CardPosition.FACE_UP_DEF),
        DuelAction.Move(10, Place.Void),
        DuelAction.Draw(1, 3),
        DuelAction.Shuffle(1, PileKind.HAND, -5_000_000_000L),
        DuelAction.Position(5, CardPosition.FACE_DOWN_ATK),
        DuelAction.Counter(5, -2, "Made-up Counter"),
        DuelAction.Token(1, Place.Zone(0, ZoneKind.EMZ, 1), CardPosition.FACE_UP_ATK, 900_000_090, "Made-up Token", 1200, 800, 100_004),
        DuelAction.Lp(1, -300, 2500),
        DuelAction.Phase(DuelPhase.BATTLE),
        DuelAction.EndTurn,
        DuelAction.Propose(1, DuelPhase.MAIN2, end = true),
        DuelAction.Decline(0),
        DuelAction.Lock(1, "Made-up only", "duel", 4),
        DuelAction.Unlock(4),
        DuelAction.ChainAdd(1, 5, "a note", listOf(6, 7)),
        DuelAction.ChainResolve,
        DuelAction.ChainClear,
        DuelAction.Attack(1, 5, 1006),
        DuelAction.Negate(1, 2),
        DuelAction.Keep(5),
        DuelAction.Target(1, 5, listOf(6), on = false),
        DuelAction.Reveal(1, listOf(1, 2), 0),
        DuelAction.Coin(1, heads = false, toss = toss),
        DuelAction.Dice(1, 6, toss.copy(reach = null)),
        DuelAction.Stow(1, coin = false),
        DuelAction.Pick(1, Place.Pile(1, PileKind.DECK, -1), Place.Pile(0, PileKind.HAND, 2), listOf(3, 4), 2, CardPosition.FACE_UP_DEF, "discard", 77L),
        DuelAction.OpeningRoll(1, listOf(6, 2), com.kaiharimoto.mastertool.core.duel.dice.DiceThrow(listOf(toss.start, toss.start.copy(p = V3(9.0, 6.0, 1.6))))),
        DuelAction.GoFirst(1, first = false),
        DuelAction.Chat(1, "hello \u00e9\u4e16"),
        DuelAction.Ping(1, DuelAction.PING_NO, 5, Place.Pile(1, PileKind.GY)),
        DuelAction.Thinking(1, on = false),
        DuelAction.Answer(1, respond = true),
        DuelAction.Note("A made-up note", 1),
        DuelAction.Concede(1),
        DuelAction.Unknown(buildJsonObject { put("t", "made-up"); put("glow", 3) }),
    )

    /** Each kind with only what it requires. */
    private val minimalActions = listOf(
        """{"t":"move","uid":1,"to":{"t":"void"}}""", """{"t":"draw","seat":0}""", """{"t":"shuffle","seat":0}""",
        """{"t":"pos","uid":1,"pos":"FACE_UP_DEF"}""", """{"t":"counter","uid":1,"delta":1}""",
        """{"t":"token","seat":0,"to":{"seat":0,"kind":"MONSTER"}}""", """{"t":"lp","seat":0}""", """{"t":"phase","phase":"END"}""",
        """{"t":"end"}""", """{"t":"propose","seat":0}""", """{"t":"decline","seat":0}""", """{"t":"lock","seat":0,"text":"x"}""",
        """{"t":"unlock","id":1}""", """{"t":"chain","seat":0}""", """{"t":"resolve"}""", """{"t":"clear"}""",
        """{"t":"attack","seat":0,"attacker":1}""", """{"t":"negate","seat":0,"link":1}""", """{"t":"keep","uid":1}""",
        """{"t":"target","seat":0}""", """{"t":"reveal","seat":0,"uids":[]}""", """{"t":"coin","seat":0}""", """{"t":"dice","seat":0}""",
        """{"t":"stow","seat":0}""", """{"t":"pick","seat":0,"to":{"seat":0,"kind":"GY"}}""", """{"t":"opening-roll","seat":0}""",
        """{"t":"go-first","seat":0}""", """{"t":"chat","seat":0,"text":""}""", """{"t":"ping","seat":0}""", """{"t":"thinking","seat":0}""",
        """{"t":"answer","seat":0,"respond":false}""", """{"t":"note","text":""}""", """{"t":"concede","seat":0}""", """{"t":"?"}""",
    )

    /** What each field is changed to, one at a time: away, null, each kind of value, and what lenient reading takes. */
    private val variants: List<Pair<String, JsonElement?>> = listOf(
        "away" to null, "null" to JsonNull, "a word" to JsonPrimitive("x"), "a number" to JsonPrimitive(7),
        "a quoted number" to JsonPrimitive("7"), "True" to JsonPrimitive("True"), "a fraction" to JsonPrimitive(2.5),
        "an object" to JsonObject(emptyMap()), "a list" to JsonArray(listOf(JsonPrimitive(1))), "false" to JsonPrimitive(false),
        "a big number" to JsonPrimitive(3_000_000_000L), "an unquoted word" to JsonPrimitive("MAIN1"),
    )

    /** The variants a larger document's fields are each given. */
    private val fewer = variants.filter { it.first in setOf("away", "null", "a word", "a quoted number", "a fraction", "an object") }

    private fun with(o: JsonObject, key: String, value: JsonElement?): JsonObject =
        JsonObject(if (value == null) o - key else o + (key to value))

    private fun codec(): ParityLane = ParityLane(
        "duel-codec",
        "DuelCodec.decode and encode (DuelRecord, DuelEntry, LenientAction), DuelAction.serializer() and DuelState.serializer() under DuelCodec.json",
        buildList {
            fullActions.forEachIndexed { k, a ->
                val base = actionJson(a) as JsonObject
                add(actionCase("full $k ${base["t"]}", base.toString()))
                for (key in base.keys) for ((label, value) in variants) {
                    add(actionCase("full $k ${base["t"]} $key $label", with(base, key, value).toString()))
                }
                // A place's own fields, one at a time.
                for (field in listOf("to", "from", "place")) {
                    val inner = base[field] as? JsonObject ?: continue
                    for (key in inner.keys + "t") for ((label, value) in variants) {
                        add(actionCase("full $k ${base["t"]} $field.$key $label", with(base, field, with(inner, key, value)).toString()))
                    }
                }
                // A throw's numbers.
                val thrown = base["toss"] as? JsonObject
                if (thrown != null) for ((label, value) in variants) {
                    add(actionCase("full $k ${base["t"]} toss.reach $label", with(base, "toss", with(thrown, "reach", value)).toString()))
                    val start = thrown["start"] as? JsonObject ?: continue
                    add(actionCase("full $k ${base["t"]} toss.start $label", with(base, "toss", with(thrown, "start", value ?: JsonNull)).toString()))
                    val p = start["p"] as? JsonObject ?: continue
                    add(actionCase("full $k ${base["t"]} toss.start.p.x $label", with(base, "toss", with(thrown, "start", with(start, "p", with(p, "x", value)))).toString()))
                }
            }
            minimalActions.forEachIndexed { k, text -> add(actionCase("minimal $k", text)) }
            ParityStir.documents("actions", fullActions.map { actionJson(it).toString() } + minimalActions).forEachIndexed { k, text -> add(actionCase("shaken action $k", text)) }
            // How a kind is named: first or later, twice, as a word, not at all, or one no build knows.
            for ((label, text) in listOf(
                "kind last" to """{"seat":0,"n":2,"t":"draw"}""",
                "kind twice" to """{"t":"draw","seat":0,"t":"chat","text":"x"}""",
                "kind twice, later wins" to """{"t":"chat","seat":0,"text":"x","t":"draw"}""",
                "a key twice" to """{"t":"draw","seat":0,"n":2,"n":3}""",
                "a bad key, then a good one" to """{"t":"draw","seat":0,"n":"x","n":3}""",
                "kind unquoted" to """{t:draw,seat:0,n:2}""",
                "no kind" to """{"seat":0,"n":2}""",
                "kind null" to """{"t":null,"seat":0}""",
                "kind a number" to """{"t":5}""",
                "kind an object" to """{"t":{}}""",
                "kind of a newer build" to """{"t":"hologram","glow":3,"list":[1,2.50,1e2,true,null,"s"]}""",
                "kind of a newer build, a key twice" to """{"t":"hologram","glow":3,"dim":1,"glow":4}""",
                "unknown with raw" to """{"t":"?","raw":{"t":"later","a":1}}""",
                "unknown with null raw" to """{"t":"?","raw":null}""",
                "unknown with a list raw" to """{"t":"?","raw":[1]}""",
                "not an object" to """5""",
                "a list" to """[1,2]""",
                "a string" to """"move"""",
                "null" to """null""",
                "an empty object" to """{}""",
                "a token's zone with a kind" to """{"t":"token","seat":0,"to":{"t":"pile","seat":1,"kind":"SPELL","index":4}}""",
                "a place with no kind" to """{"t":"move","uid":1,"to":{"seat":0,"kind":"MONSTER"}}""",
                "a void place with keys" to """{"t":"move","uid":1,"to":{"t":"void","seat":1}}""",
                "a place of a newer build" to """{"t":"move","uid":1,"to":{"t":"orbit"}}""",
                "numbers as text" to """{"t":"draw","seat":"1","n":"2"}""",
                "an exponent" to """{"t":"draw","seat":0,"n":2e0}""",
                "a leading zero" to """{"t":"draw","seat":0,"n":02}""",
                "a big salt" to """{"t":"shuffle","seat":0,"salt":9223372036854775807}""",
                "a salt past a Long" to """{"t":"shuffle","seat":0,"salt":9223372036854775808}""",
                "a negative zero reach" to """{"t":"dice","seat":0,"toss":{"start":{},"reach":-0.0}}""",
                "a throw's empty start" to """{"t":"coin","seat":0,"toss":{"start":{}}}""",
                // A kind that is not the first key is read from a tree, where a number may stand between spaces and a name
                // needs no quotes; a log always reads its actions from one.
                "kind first, a number between spaces" to """{"t":"draw","seat":0,"n":" 2 "}""",
                "kind last, a number between spaces" to """{"seat":0,"n":" 2 ","t":"draw"}""",
                "kind first, a name unquoted" to """{"t":"shuffle","seat":0,"pile":HAND}""",
                "kind last, a name unquoted" to """{"seat":0,"pile":HAND,"t":"shuffle"}""",
                "kind last, a key given twice inside" to """{"uid":1,"to":{"t":"pile","seat":"x","seat":1,"kind":"GY"},"t":"move"}""",
                "kind first, a key given twice inside" to """{"t":"move","uid":1,"to":{"t":"pile","seat":"x","seat":1,"kind":"GY"}}""",
                "a throw of numbers as text" to """{"t":"coin","seat":0,"toss":{"start":{"p":{"x":"1.5"}}}}""",
                "a throw with an exponent" to """{"t":"coin","seat":0,"toss":{"start":{"p":{"x":1.5e1,"y":1E-7,"z":123456789.25}}}}""",
                "booleans in words" to """{"t":"answer","seat":0,"respond":"true"}""",
                "booleans capitalised" to """{"t":"answer","seat":0,"respond":TRUE}""",
                "an unknown position" to """{"t":"move","uid":1,"to":{"t":"void"},"pos":"SIDEWAYS"}""",
                "an unknown pile" to """{"t":"shuffle","seat":0,"pile":"VAULT"}""",
                "an unknown phase" to """{"t":"phase","phase":"MAIN3"}""",
                "an unknown phase asked" to """{"t":"propose","seat":0,"phase":"MAIN3"}""",
                "a position in lower case" to """{"t":"pos","uid":1,"pos":"face_up_atk"}""",
                "text with escapes" to """{"t":"chat","seat":0,"text":"a\"b\\c\nd\u0001\u2028\ud83d\ude00"}""",
                "opening values of every kind" to """{"t":"opening-roll","seat":0,"values":[1,"2",3.0]}""",
                "a pick with a full place" to """{"t":"pick","seat":0,"to":{"t":"pile","seat":0,"kind":"BANISHED","at":0}}""",
                "a material's place at the top" to """{"t":"move","uid":1,"to":{"t":"under","host":2,"index":0}}""",
                "a material's place at the bottom, said" to """{"t":"move","uid":1,"to":{"t":"under","host":2,"index":-1}}""",
                "a token's position as its default" to """{"t":"token","seat":0,"to":{"seat":0,"kind":"MONSTER"},"pos":"FACE_UP_DEF"}""",
            )) add(actionCase("action $label", text))

            // The duel file: as each build wrote it, with every name made up.
            for ((label, text) in oldRecords) add(recordCase("as $label wrote it", text))
            val full = fullRecord()
            add(recordCase("a full record", full.toString()))
            // Each field changed with its siblings left at their defaults, so a case is the field's reading and little else.
            val one = JsonObject(emptyMap())
            for (key in full.keys) for ((label, value) in fewer) add(recordCase("record $key $label", with(one, key, value).toString()))
            val header = full["header"] as JsonObject
            for (key in header.keys) for ((label, value) in fewer) {
                add(recordCase("header $key $label", with(one, "header", with(one, key, value)).toString()))
            }
            val entries = full["entries"] as JsonArray
            val entry = entries[1] as JsonObject
            val bare = buildJsonObject { put("i", 0); put("action", buildJsonObject { put("t", "end") }) }
            for (key in entry.keys) for ((label, value) in fewer) {
                add(recordCase("entry $key $label", with(one, "entries", JsonArray(listOf(with(bare, key, value)))).toString()))
            }
            for (part in listOf("by", "fx")) {
                val inner = entry[part] as JsonObject
                val least = if (part == "fx") buildJsonObject { put("uid", 1); put("effect", "e1"); put("part", "rule") } else one
                for (key in inner.keys + "later") for ((label, value) in fewer) {
                    add(recordCase("entry $part.$key $label", with(one, "entries", JsonArray(listOf(with(bare, part, with(least, key, value))))).toString()))
                }
            }
            for ((label, text) in listOf(
                "not JSON" to "{", "an empty text" to "", "a list" to "[]", "null" to "null", "an empty object" to "{}",
                "trailing text" to """{"header":{}} x""", "unquoted keys" to """{header:{id:d},entries:[],cursor:0}""",
                "a cursor past the end" to """{"entries":[{"i":0,"action":{"t":"end"}}],"cursor":9}""",
                "a cursor at the end" to """{"entries":[{"i":0,"action":{"t":"end"}}],"cursor":1}""",
                "a cursor before the end" to """{"entries":[{"i":0,"action":{"t":"end"}},{"i":1,"action":{"t":"end"}}],"cursor":1}""",
                "an entry with no action" to """{"entries":[{"i":0}]}""",
                "an entry with no index" to """{"entries":[{"action":{"t":"end"}}]}""",
                "an entry twice keyed" to """{"entries":[{"i":0,"action":{"t":"end"},"action":{"t":"draw","seat":1}}]}""",
                "a later version" to """{"version":3,"somethingNew":{"a":1}}""",
                "a memo with a later key" to """{"entries":[{"i":0,"action":{"t":"end"},"fx":{"uid":1,"effect":"e1","part":"resolve","memo":{"batch":2,"bound":{"targets":[1,2]},"later":1}}}]}""",
                "a memo that is a list" to """{"entries":[{"i":0,"action":{"t":"end"},"fx":{"uid":1,"effect":"e1","part":"resolve","memo":[1]}}]}""",
            )) add(recordCase("record $label", text))

            // The engine's memo on an entry: every field, then each changed alone. Its filters are as Kotlin writes them.
            val memo = fullMemo()
            val tagged = { m: Any -> """{"entries":[{"i":0,"action":{"t":"end"},"fx":{"uid":1,"effect":"e1","part":"rule","memo":$m}}]}""" }
            add(recordCase("memo whole", tagged(memo)))
            ParityStir.documents("duel records", oldRecords.map { it.second } + full.toString() + tagged(memo)).forEachIndexed { k, text -> add(recordCase("shaken record $k", text)) }
            for (key in memo.keys) for ((label, value) in fewer) add(recordCase("memo $key $label", tagged(with(JsonObject(emptyMap()), key, value))))
            for (key in listOf("level", "restriction", "token", "negated")) {
                val inner = memo[key] as JsonObject
                for (k in inner.keys + "later") for ((label, value) in fewer) {
                    add(recordCase("memo $key.$k $label", tagged(with(memo, key, with(inner, k, value)))))
                }
            }
            for ((label, m) in listOf(
                "declared of every kind" to """{"declared":{"a":{"kind":"NAME","value":3},"b":{"kind":"TYPE","word":"w"},"c":{"kind":"ATTRIBUTE"},"d":{"kind":"LEVEL","value":4},"e":{"kind":"OTHER"}}}""",
                "a token of every attribute" to """{"token":{"attribute":"LIGHT"}}""",
                "a token of an attribute no build knows" to """{"token":{"attribute":"VOID","level":3}}""",
                "every summon" to """{"summon":"XYZ","batch":null}""",
                "a summon no build knows" to """{"summon":"MAXIMUM"}""",
                "bound keyed twice" to """{"bound":{"a":[1],"a":[2,3]}}""",
                "a filter of a newer build" to """{"grant":{"t":"future-kind","x":1,"x":2}}""",
                "a filter kept unread" to """{"grant":{"t":"?","raw":{"a":1,"a":2}}}""",
                "a filter kept unread with nothing" to """{"grant":{"t":"?"},"restriction":{"ban":"ACTIVATE","except":{"t":"?","raw":null}}}""",
                "a filter kept unread of a number" to """{"grant":{"t":"?","raw":5}}""",
                "a filter that is a list" to """{"grant":[1,{"t":"self"}]}""",
                "a filter missing its card" to """{"grant":{"t":"name"}}""",
                "a filter unquoted" to """{"grant":{t:"self"}}""",
                "a restriction with no ban" to """{"restriction":{"seat":"THEM"}}""",
            )) add(recordCase("memo $label", tagged(m)))

            // A table read alone, as a fork's header holds it.
            val table = fullState()
            add(stateCase("a full table", table.toString()))
            ParityStir.documents("tables", listOf(table.toString())).forEachIndexed { k, text -> add(stateCase("shaken table $k", text)) }
            val none = JsonObject(emptyMap())
            for (key in table.keys) for ((label, value) in fewer) add(stateCase("table $key $label", with(none, key, value).toString()))
            val card = (table["cards"] as JsonObject)["5"] as JsonObject
            val least = buildJsonObject { put("uid", 5); put("code", 9); put("owner", 1) }
            for (key in card.keys + "later") for ((label, value) in fewer) {
                add(stateCase("card $key $label", with(none, "cards", buildJsonObject { put("5", with(least, key, value)) }).toString()))
            }
            val seat = (table["seats"] as JsonArray)[0] as JsonObject
            for (key in seat.keys) for ((label, value) in fewer) {
                add(stateCase("seat $key $label", with(none, "seats", JsonArray(listOf(with(none, key, value), none))).toString()))
            }
            for ((label, text) in listOf(
                "a card keyed by another number" to """{"cards":{"7":{"uid":8,"code":1,"owner":0}}}""",
                "a card keyed twice" to """{"cards":{"7":{"uid":7,"code":1,"owner":0},"8":{"uid":8,"code":2,"owner":1},"07":{"uid":7,"code":3,"owner":1}}}""",
                "a card keyed by a word" to """{"cards":{"x":{"uid":7,"code":1,"owner":0}}}""",
                // The controller's default is the owner, so a file saying so is written without it, and one saying
                // seat 0 for a card seat 1 owns keeps it.
                "a card controlled by its owner, said" to """{"cards":{"5":{"uid":5,"code":9,"owner":1,"controller":1}}}""",
                "a card seat 1 owns controlled by seat 0" to """{"cards":{"5":{"uid":5,"code":9,"owner":1,"controller":0}}}""",
                "a seen set with a seat twice" to """{"seen":{"3":[1,1,0]},"thinking":[1,0,1]}""",
                "an epoch keyed twice" to """{"epoch":{"3":1,"03":4}}""",
                "one seat" to """{"seats":[{"name":"Made-up"}]}""",
                "two empty Extra Monster Zones, said" to """{"emz":[null,null],"nextUid":100000,"turn":1}""",
                "three seats" to """{"seats":[{},{},{"lp":5}]}""",
                "an opening half thrown" to """{"opening":{"dice":[[3,4],[]],"throws":[{"dice":[{}]},null],"round":2}}""",
            )) add(stateCase("table $label", text))
        },
    )

    /** The duel file as each build wrote it (OldDataTest's shapes, with every card's and person's name made up). */
    val oldRecords = listOf(
        "1.0.74" to """{"header":{"id":"d1","seed":7,"seats":[{"name":"North","main":[1,2,3,4,5,6],"extra":[9]},{"name":"South"}],"solo":true,"handSize":5},"entries":[{"i":0,"group":0,"action":{"t":"shuffle","seat":0,"salt":11}},{"i":1,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":2,"seat":0,"group":1,"action":{"t":"move","uid":1,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":2},"pos":"FACE_UP_ATK","how":"normal"}},{"i":3,"seat":0,"group":2,"action":{"t":"hologram","glow":3}}],"cursor":4,"version":1}""",
        "1.0.75" to """{"header":{"id":"d2","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"note","text":"A made-up note?","seat":0}}],"cursor":2,"name":"Made-up R3","parent":"r1","parentAt":12,"saved":1760000000000}""",
        "1.0.77" to """{"header":{"id":"d3","seed":5,"seats":[{"name":"You","main":[1,2,3,4,5,6]},{"name":"Opponent","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"token","seat":0,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":2},"name":"Made-up"}},{"i":2,"seat":0,"group":2,"action":{"t":"phase","phase":"MAIN1"}}],"cursor":3}""",
        "1.0.95" to """{"header":{"id":"d5","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"dice","seat":0,"value":4}},{"i":2,"seat":1,"group":2,"action":{"t":"coin","seat":1,"heads":false}}],"cursor":3}""",
        "1.0.96" to """{"header":{"id":"d6","seed":5,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"dice","seat":0,"value":5,"toss":{"start":{"p":{"x":6.0,"y":6.0,"z":1.6},"q":{"w":1.0},"v":{"x":2.0,"y":-40.0,"z":3.0},"w":{"x":68.0,"y":3.4,"z":-1.0}}}}}],"cursor":2}""",
        "1.1.9" to """{"header":{"id":"d6","seed":5,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"dice","seat":0,"value":2,"toss":{"start":{"p":{"x":6.0,"y":6.0,"z":1.6}},"reach":12.3}}},{"i":2,"seat":0,"group":2,"action":{"t":"stow","seat":0,"coin":false}}],"cursor":3}""",
        "1.0.85" to """{"header":{"id":"d4","seed":9,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"phase","phase":"MAIN1"}},{"i":2,"seat":0,"group":2,"action":{"t":"lock","seat":0,"text":"Made-up Monsters only","until":"duel"}},{"i":3,"seat":0,"group":3,"action":{"t":"token","seat":0,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":0},"name":"Made-up"}},{"i":4,"seat":0,"group":4,"action":{"t":"pos","uid":100000,"pos":"FACE_UP_ATK"}},{"i":5,"seat":0,"group":5,"action":{"t":"unlock","id":1}}],"cursor":6}""",
        "1.0.86" to """{"header":{"id":"d5","seed":4,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"phase","phase":"MAIN1"}}],"cursor":2}""",
        "1.0.87" to """{"header":{"id":"d6","seed":4,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}],"openingRoll":true},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"opening-roll","seat":0,"values":[6,5],"toss":{"dice":[{"p":{"x":9.4,"y":6.6,"z":1.6},"q":{"w":0.7,"x":0.1,"y":-0.3,"z":0.6},"v":{"x":6.1,"y":-13.6,"z":3.0},"w":{"x":21.7,"y":9.7}},{"p":{"x":9.4,"y":6.6,"z":1.6},"q":{"w":0.7,"x":0.1,"y":-0.3,"z":0.6},"v":{"x":6.1,"y":-13.6,"z":3.0},"w":{"x":21.7,"y":9.7}}]}}},{"i":2,"seat":1,"group":2,"action":{"t":"opening-roll","seat":1,"values":[2,3],"toss":{"dice":[{"p":{"x":9.4,"y":6.6,"z":1.6}},{"p":{"x":9.4,"y":6.6,"z":1.6}}]}}},{"i":3,"seat":0,"group":3,"action":{"t":"go-first","seat":0,"first":false}}],"cursor":4}""",
        "1.1.1" to """{"header":{"id":"d7","seed":5,"seats":[{"name":"North","main":[1,2,3,4,5,6],"deckId":"k"},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":1,"group":1,"action":{"t":"lp","seat":0,"delta":-8000}}],"cursor":2,"name":"Made-up game","saved":1760000000000}""",
        "1.1.2" to """{"header":{"id":"d8","seed":5,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":1,"group":1,"action":{"t":"lp","seat":0,"delta":-100},"by":{"by":"ai","aiSeat":1,"aiKnows":"auto","eyes":"seat","view":"0123456789abcdef","peeks":1}},{"i":2,"seat":0,"group":2,"action":{"t":"chat","seat":0,"text":"hi"},"by":{"aiSeat":1,"aiKnows":"auto","eyes":"seat","later":true}}],"cursor":3}""",
        "a build before effect tags" to """{"header":{"id":"d10","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"move","uid":1,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":0},"pos":"FACE_UP_ATK","how":"normal"},"by":{"by":"person"}}],"cursor":2}""",
        "1.2.0" to """{"header":{"id":"d10","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"move","uid":1,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":0},"pos":"FACE_UP_ATK","how":"normal"},"by":{"by":"person"},"fx":{"uid":1,"effect":"rule","part":"rule","script":"0123456789ab","verified":true,"later":7}}],"cursor":2}""",
        "E.3" to """{"header":{"id":"d11","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"phase","phase":"MAIN1"},"by":{"by":"ai","aiSeat":0,"aiKnows":"self","engine":"search-v0","later":1}}],"cursor":2}""",
        "K.2" to """{"header":{"id":"d12","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South","main":[7,8,9,10,11,12]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"phase","phase":"MAIN1"},"by":{"by":"person","via":"operator"}}],"cursor":2}""",
        "a build before E.2" to """{"header":{"id":"d","seed":3,"seats":[{"name":"North","main":[1,2,3,4,5,6]},{"name":"South"}],"solo":true},"entries":[],"cursor":0}""",
        "E.2" to """{"header":{"id":"f","seed":3,"seats":[{"name":"North"},{"name":"South"}],"start":{"cards":{"7":{"uid":7,"code":1,"owner":0,"pos":"FACE_UP_ATK"}},"seats":[{"name":"North","lp":4000,"monsters":[7,null,null,null,null]},{"name":"South"}],"turn":3,"phase":"MAIN1","later":1}},"entries":[],"cursor":0}""",
    )

    private fun fullState(): JsonObject {
        val s = DuelState(
            cards = linkedMapOf(
                5 to CardInst(5, 900_000_005, 0, 1, CardPosition.FACE_UP_DEF, mapOf("Made-up" to 2, "" to 1), token = false, name = "n", under = listOf(6), atk = 100, def = 200, extraDeck = true),
                6 to CardInst(6, 900_000_006, 1),
                100_000 to CardInst(100_000, 0, 1, pos = CardPosition.FACE_UP_ATK, token = true, name = "Made-up Token"),
            ),
            seats = listOf(
                com.kaiharimoto.mastertool.core.duel.SeatState("Made-up One", 7000, listOf(1), listOf(2, 3), listOf(4), listOf(8), listOf(9), listOf(5, null, null, null, null), listOf(null, null, 10, null, null), 11),
                com.kaiharimoto.mastertool.core.duel.SeatState("Made-up Two"),
            ),
            emz = listOf(null, 100_000),
            turn = 4, active = 1, phase = DuelPhase.MAIN2,
            chain = listOf(com.kaiharimoto.mastertool.core.duel.ChainLink(0, 5, "note", listOf(6), negated = true)),
            arrows = listOf(com.kaiharimoto.mastertool.core.duel.Arrow(1, 5, listOf(6))),
            seen = mapOf(6 to setOf(1, 0)), epoch = mapOf(1 to 2),
            window = com.kaiharimoto.mastertool.core.duel.ResponseWindow(0, 1, 9, "summon"),
            thinking = setOf(1), conceded = 0, solo = false, nextUid = 100_001, lastLock = 3,
            proposal = com.kaiharimoto.mastertool.core.duel.Proposal(1, DuelPhase.END, end = true),
            locks = listOf(com.kaiharimoto.mastertool.core.duel.Lock(3, 1, "Made-up only", "chain")),
            resolved = listOf(5), attacks = listOf(com.kaiharimoto.mastertool.core.duel.Attack(1, 5, 6)),
            opening = com.kaiharimoto.mastertool.core.duel.Opening(listOf(listOf(3, 4), listOf(2, 2)), listOf(null, null), 2, tied = true, winner = null, first = 1),
            chance = listOf(com.kaiharimoto.mastertool.core.duel.Chance(0, true, 1, toss)),
        )
        return stateJson(s) as JsonObject
    }

    private fun fullMemo(): JsonObject {
        val memo = com.kaiharimoto.mastertool.core.duel.effects.FxMemo(
            batch = 3,
            bound = mapOf("targets" to listOf(4, 5), "cost" to emptyList()),
            declared = mapOf("named" to com.kaiharimoto.mastertool.core.duel.effects.Declared(com.kaiharimoto.mastertool.core.duel.effects.DeclareKind.LEVEL, 4, "w")),
            level = com.kaiharimoto.mastertool.core.duel.effects.LevelChange(5, 2, 6, -1, "chain"),
            grant = com.kaiharimoto.mastertool.core.duel.effects.Filter.Name(900_000_001),
            restriction = com.kaiharimoto.mastertool.core.duel.effects.Restriction(
                com.kaiharimoto.mastertool.core.duel.effects.Ban.ACTIVATE, com.kaiharimoto.mastertool.core.duel.effects.Filter.NotSelf,
                com.kaiharimoto.mastertool.core.duel.effects.Rel.THEM, "duel",
            ),
            effectOnly = true,
            token = com.kaiharimoto.mastertool.core.duel.effects.FxToken(4, com.kaiharimoto.mastertool.core.model.Attribute.DARK, "Made-up"),
            summon = com.kaiharimoto.mastertool.core.duel.effects.ProcKind.SYNCHRO,
            negated = com.kaiharimoto.mastertool.core.duel.effects.Negation(6, 1, "chain"),
        )
        return el(json.encodeToString(com.kaiharimoto.mastertool.core.duel.effects.FxMemo.serializer(), memo)) as JsonObject
    }

    private fun fullRecord(): JsonObject {
        val header = DuelHeader(
            id = "made-up", seed = -42, seats = listOf(SeatSetup("Made-up One", listOf(1, 2, 3), listOf(9), "deck-1", "Made-up Deck"), SeatSetup("Made-up Two", listOf(4, 5))),
            first = 1, solo = false, startLp = 4000, handSize = 2, created = 1_760_000_000_000L, openingRoll = true,
            start = DuelState(turn = 2, cards = mapOf(1 to CardInst(1, 900_000_001, 0))),
        )
        val entries = listOf(
            com.kaiharimoto.mastertool.core.duel.DuelEntry(0, 5L, null, 0, DuelAction.Draw(0, 2)),
            com.kaiharimoto.mastertool.core.duel.DuelEntry(
                1, 6L, 1, 1, DuelAction.Phase(DuelPhase.MAIN1),
                com.kaiharimoto.mastertool.core.duel.Provenance("ai", 1, "auto", "seat", "0123456789abcdef", 2, peek = true, net = true, engine = "search-v0", via = "operator"),
                com.kaiharimoto.mastertool.core.duel.effects.FxTag(1, "e1", "resolve", 2, "0123456789ab", verified = true),
            ),
        )
        val record = DuelRecord(header, entries, cursor = 1, name = "Made-up", version = 2, parent = "p", parentAt = 3, saved = 9L)
        return el(DuelCodec.encode(record)) as JsonObject
    }

    // ---------------------------------------------------------------------------------------------------------
    // duel-rules
    // ---------------------------------------------------------------------------------------------------------

    /**
     * Where a case begins: a header dealt and actions made on it (each case says so in a few words), or a table as a
     * file holds it, for one the rules would never make.
     */
    class Start(val header: DuelHeader?, val setup: List<DuelAction>, val table: DuelState?) {
        val state: DuelState
            get() = table ?: setup.fold(DuelSetup.initial(header!!)) { t, a -> (DuelRules.apply(t, a, null) as Outcome.Ok).state }

        fun input(): JsonObject = buildJsonObject {
            if (table != null) put("table", json.encodeToString(DuelState.serializer(), table))
            else {
                put("header", json.encodeToString(DuelHeader.serializer(), header!!))
                put("setup", buildJsonArray { setup.forEach { add(actionJson(it).toString()) } })
            }
        }

        companion object {
            fun of(table: DuelState) = Start(null, emptyList(), table)
        }
    }

    /** A small dealt table: each seat's six made-up Main Deck cards and two Extra Deck ones, laid out in order. */
    fun dealt(solo: Boolean = false, opening: Boolean = false, names: Pair<String, String> = "North" to "South"): Start =
        Start(
            DuelHeader(
                id = "t", seed = 1,
                seats = listOf(
                    SeatSetup(names.first, (1..6).map { 900_000_000 + it }, listOf(900_000_020, 900_000_021)),
                    SeatSetup(names.second, (7..12).map { 900_000_000 + it }, listOf(900_000_022, 900_000_023)),
                ),
                solo = solo, openingRoll = opening,
            ),
            emptyList(), null,
        )

    /** [s] with [actions] made on it: a table to start a case from. */
    fun after(s: Start, vararg actions: DuelAction): Start = Start(s.header, s.setup + actions, null)

    /** A table in play: both hands drawn, Main Phase 1, monsters, a Spell Set, a material, a counter. */
    fun inPlay(): Start = after(
        dealt(),
        DuelAction.Draw(0, 4), DuelAction.Draw(1, 4), DuelAction.Phase(DuelPhase.MAIN1),
        DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0)),
        DuelAction.Move(2, Place.Zone(0, ZoneKind.SPELL, 1), CardPosition.FACE_DOWN_ATK),
        DuelAction.Move(1001, Place.Zone(1, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF),
        DuelAction.Move(7, Place.Zone(0, ZoneKind.EMZ, 0)),
        DuelAction.Move(3, Place.Under(7)),
        DuelAction.Counter(1, 2, "Made-up"),
    )

    private fun stepsJson(steps: List<Pair<DuelAction, Int?>>): JsonArray = buildJsonArray {
        for ((a, by) in steps) add(buildJsonObject { put("a", actionJson(a).toString()); put("by", by?.let { JsonPrimitive(it) } ?: JsonNull) })
    }

    /** A case: [start], then [steps] made in turn, each answered: the table's change, every card's place, or why not. */
    private fun rulesCase(name: String, start: Start, steps: List<Pair<DuelAction, Int?>>): ParityCase {
        // A table a file holds is read as the port reads it, from its text.
        var s = start.table?.let { json.decodeFromString(DuelState.serializer(), json.encodeToString(DuelState.serializer(), it)) } ?: start.state
        val written = json.encodeToString(DuelState.serializer(), s)
        var was = stateJson(s) as JsonObject
        var placed = places(s)
        val answers = buildJsonArray {
            for ((a, by) in steps) {
                val o = try {
                    DuelRules.apply(s, a, by)
                } catch (e: Exception) {
                    add(buildJsonObject { put("throws", true) })
                    break
                }
                when (o) {
                    is Outcome.Refused -> add(buildJsonObject { put("refused", o.reason) })
                    is Outcome.Ok -> {
                        s = o.state
                        val now = stateJson(s) as JsonObject
                        val where = places(s)
                        add(buildJsonObject { put("ok", out(diff(was, now))); put("places", diff(placed, where)) })
                        was = now
                        placed = where
                    }
                }
            }
        }
        return ParityCase(
            name,
            JsonObject(start.input() + ("steps" to stepsJson(steps))),
            buildJsonObject { put("start", ParityJson.sha256(written.encodeToByteArray())); put("answers", answers) },
        )
    }

    private fun one(name: String, start: Start, vararg actions: DuelAction, by: Int? = null) =
        rulesCase(name, start, actions.map { it to by })

    private fun rules(): ParityLane = ParityLane(
        "duel-rules",
        "DuelRules.apply, applyAll, picked, positionFor, zoneCount, hidesOnSet; DuelRandom.riffle; DuelState.placeOf, at, onField; Opening.roll, choose, waits; DuelSight.knowers",
        buildList {
            addAll(handCases())
            addAll(walks())
            addAll(helperCases())
        },
    )

    private fun handCases(): List<ParityCase> = buildList {
        val d = dealt()
        val p = inPlay()
        // Moves, every kind of place, and each refusal.
        add(one("move to a monster zone", d, DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0))))
        add(one("move a card that is not there", d, DuelAction.Move(99, Place.Zone(0, ZoneKind.MONSTER, 0))))
        add(one("move to a zone of seat 2", d, DuelAction.Move(1, Place.Zone(2, ZoneKind.MONSTER, 0))))
        add(one("move to zone 5", d, DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 5))))
        add(one("move to EMZ 2", d, DuelAction.Move(1, Place.Zone(0, ZoneKind.EMZ, 2))))
        add(one("move to field 1", d, DuelAction.Move(1, Place.Zone(0, ZoneKind.FIELD, 1))))
        add(one("move to field", d, DuelAction.Move(1, Place.Zone(1, ZoneKind.FIELD, 0))))
        add(one("move onto a taken zone", p, DuelAction.Move(4, Place.Zone(0, ZoneKind.MONSTER, 0))))
        add(one("move over a monster", p, DuelAction.Move(4, Place.Zone(0, ZoneKind.MONSTER, 0), over = true)))
        add(one("move over an EMZ monster and its material", p, DuelAction.Move(4, Place.Zone(1, ZoneKind.EMZ, 0), over = true)))
        add(one("move over a spell", p, DuelAction.Move(4, Place.Zone(0, ZoneKind.SPELL, 1), over = true)))
        add(one("a material over its own card", p, DuelAction.Move(3, Place.Zone(0, ZoneKind.EMZ, 0), over = true)))
        add(one("move to where it is", p, DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0))))
        add(one("move to where it is, turned", p, DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_DEF)))
        add(one("move along the zones", p, DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 4))))
        add(one("move to the other side", p, DuelAction.Move(1, Place.Zone(1, ZoneKind.MONSTER, 4))))
        add(one("move a material out", p, DuelAction.Move(3, Place.Pile(1, PileKind.HAND))))
        add(one("move a host with materials to the GY", p, DuelAction.Move(7, Place.Pile(1, PileKind.GY))))
        add(one("move a host with materials into a deck", p, DuelAction.Move(7, Place.Pile(0, PileKind.DECK, 2))))
        add(one("move a host with materials under another", p, DuelAction.Move(7, Place.Under(1))))
        add(one("move under a card in a hand", p, DuelAction.Move(4, Place.Under(5))))
        add(one("move under a card not there", p, DuelAction.Move(4, Place.Under(99))))
        add(one("move under itself", p, DuelAction.Move(1, Place.Under(1))))
        add(one("move under twice", p, DuelAction.Move(3, Place.Under(7))))
        add(one("move under at an index", p, DuelAction.Move(4, Place.Under(7, 0))))
        add(one("move under past the end", p, DuelAction.Move(4, Place.Under(7, 9))))
        add(one("a material moved within its host", p, DuelAction.Move(3, Place.Under(7, 0))))
        add(one("move to the void", p, DuelAction.Move(1, Place.Void)))
        add(one("move a set card from the hand", p, DuelAction.Move(4, Place.Zone(0, ZoneKind.SPELL, 3), CardPosition.FACE_DOWN_ATK)))
        add(one("move from hand to hand", p, DuelAction.Move(4, Place.Pile(1, PileKind.HAND, 0))))
        add(one("move from hand to the other's hand, its owner's", p, DuelAction.Move(1002, Place.Pile(0, PileKind.HAND))))
        add(one("move to the deck's bottom", p, DuelAction.Move(4, Place.Pile(0, PileKind.DECK, -1))))
        add(one("move to the deck at 99", p, DuelAction.Move(4, Place.Pile(0, PileKind.DECK, 99))))
        add(one("move to the hand at 1", p, DuelAction.Move(1, Place.Pile(0, PileKind.HAND, 1))))
        add(one("a Main Deck card face-down to the Extra Deck", p, DuelAction.Move(4, Place.Pile(0, PileKind.EXTRA))))
        add(one("a Main Deck card face-up to the Extra Deck", p, DuelAction.Move(4, Place.Pile(0, PileKind.EXTRA), CardPosition.FACE_UP_ATK)))
        add(one("an Extra Deck card back", p, DuelAction.Move(7, Place.Pile(0, PileKind.EXTRA))))
        add(one("banished face-down", p, DuelAction.Move(4, Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_DOWN_ATK)))
        add(one("banished", p, DuelAction.Move(4, Place.Pile(0, PileKind.BANISHED))))
        add(one("a set monster flipped by a move", p, DuelAction.Move(1001, Place.Zone(1, ZoneKind.MONSTER, 3))))
        add(one("a set spell moved", p, DuelAction.Move(2, Place.Zone(0, ZoneKind.SPELL, 4))))
        add(one("a face-down attack monster moved", after(p, DuelAction.Position(1, CardPosition.FACE_DOWN_ATK)), DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 3))))
        // Tokens, their uids and where they go.
        val t = after(p, DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1), name = "Made-up Token", atk = 0, def = 0))
        add(one("a token made", p, DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1))))
        add(one("a token in a spell zone", p, DuelAction.Token(0, Place.Zone(0, ZoneKind.SPELL, 0))))
        add(one("a token in the field zone", p, DuelAction.Token(0, Place.Zone(0, ZoneKind.FIELD, 0))))
        add(one("a token in zone 7", p, DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 7))))
        add(one("a token on a taken zone", p, DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0))))
        add(one("a token stamped", p, DuelAction.Token(1, Place.Zone(0, ZoneKind.EMZ, 1), code = 7, uid = 100_009)))
        add(one("a token stamped twice", t, DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 0), uid = 100_000)))
        add(one("a token of no seat", p, DuelAction.Token(4, Place.Zone(0, ZoneKind.MONSTER, 1))))
        add(one("a token on a seat's zone the table has not", p, DuelAction.Token(0, Place.Zone(5, ZoneKind.MONSTER, 1))))
        add(one("a token on a seat's EMZ the table has not", p, DuelAction.Token(0, Place.Zone(5, ZoneKind.EMZ, 1))))
        add(one("a token at the last uid", Start.of(DuelState(nextUid = Int.MAX_VALUE)), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0)), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1))))
        for (seat in listOf(-1, 2)) for (kind in listOf(ZoneKind.MONSTER, ZoneKind.SPELL, ZoneKind.EMZ)) add(one("a token on seat $seat's $kind", p, DuelAction.Token(0, Place.Zone(seat, kind, 1))))
        // Numbers a file may write, and past them.
        for (uid in listOf(-5, 1_000_000_000, 1_000_000_001, Int.MAX_VALUE - 1, Int.MAX_VALUE)) add(one("a token numbered $uid", p, DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1), uid = uid), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 2)), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 3))))
        for (id in listOf(-5, 1_000_000_000, 1_000_000_001, Int.MAX_VALUE - 1, Int.MAX_VALUE)) add(one("a lock numbered $id", p, DuelAction.Lock(0, "x", id = id), DuelAction.Lock(0, "y"), DuelAction.Lock(0, "z")))
        add(one("a lock past the last a file writes, the next one", Start.of(DuelState(lastLock = 1_000_000_004)), DuelAction.Lock(0, "x", id = 1_000_000_006), DuelAction.Lock(0, "x", id = 1_000_000_005)))
        add(one("a token past the last a file writes, the next one", Start.of(DuelState(nextUid = 1_000_000_004)), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0), uid = 1_000_000_005), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0), uid = 1_000_000_004)))
        add(one("a token leaves for the GY", t, DuelAction.Move(100_000, Place.Pile(0, PileKind.GY))))
        add(one("a token leaves for the void", t, DuelAction.Move(100_000, Place.Void)))
        add(one("a card to the void", t, DuelAction.Move(1, Place.Void)))
        add(one("a token as a material", t, DuelAction.Move(100_000, Place.Under(1)), DuelAction.Move(1, Place.Pile(0, PileKind.GY))))
        add(one("a token over a token", t, DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 3)), DuelAction.Move(100_001, Place.Zone(0, ZoneKind.MONSTER, 1), over = true)))
        // Draws, shuffles, picks.
        add(one("draw", d, DuelAction.Draw(0, 2)))
        add(one("draw none", d, DuelAction.Draw(0, 0)))
        add(one("draw too many", d, DuelAction.Draw(1, 7)))
        add(one("draw from an empty deck", after(d, DuelAction.Draw(0, 6)), DuelAction.Draw(0)))
        add(one("draw for no seat", d, DuelAction.Draw(2)))
        add(one("draw a revealed card", after(d, DuelAction.Reveal(0, listOf(1))), DuelAction.Draw(0)))
        add(one("shuffle", d, DuelAction.Shuffle(0, salt = 12345L)))
        add(one("shuffle the hand", p, DuelAction.Shuffle(0, PileKind.HAND, -7L)))
        add(one("shuffle the extra", p, DuelAction.Shuffle(1, PileKind.EXTRA, Long.MIN_VALUE)))
        add(one("shuffle the GY", p, DuelAction.Shuffle(0, PileKind.GY)))
        add(one("shuffle the banished", p, DuelAction.Shuffle(0, PileKind.BANISHED)))
        add(one("shuffle an empty deck", after(d, DuelAction.Draw(0, 6)), DuelAction.Shuffle(0, salt = 3L)))
        add(one("shuffle a revealed deck", after(d, DuelAction.Reveal(0, listOf(1, 2), 1)), DuelAction.Shuffle(0, salt = 99L)))
        for (salt in listOf(0L, 1L, -1L, 42L, 1L shl 40, Long.MAX_VALUE)) add(one("pick from the deck, salt $salt", d, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.DECK), n = 3, salt = salt)))
        add(one("pick among", p, DuelAction.Pick(0, Place.Pile(0, PileKind.DECK, -1), among = listOf(4, 5, 6, 4), n = 3, salt = 8L)))
        add(one("pick from nowhere", p, DuelAction.Pick(0, Place.Pile(0, PileKind.GY))))
        add(one("pick a card not there", p, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), among = listOf(4, 99))))
        add(one("pick from an empty pile", p, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.GY))))
        add(one("pick none", p, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.HAND), n = 0)))
        add(one("pick too many of one", p, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), among = listOf(4), n = 2)))
        add(one("pick too many", p, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.HAND), n = 9)))
        add(one("pick from the other seat's hand to banished face-down", p, DuelAction.Pick(0, Place.Pile(0, PileKind.BANISHED), Place.Pile(1, PileKind.HAND), n = 2, pos = CardPosition.FACE_DOWN_DEF, salt = 5L)))
        add(one("pick a token", t, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), among = listOf(100_000, 1), n = 2, salt = 1L)))
        add(one("pick into the extra face-down", p, DuelAction.Pick(0, Place.Pile(0, PileKind.EXTRA), among = listOf(4), n = 1)))
        add(one("pick for no seat", p, DuelAction.Pick(3, Place.Pile(0, PileKind.GY), among = listOf(4))))
        // Positions and counters.
        add(one("turn a monster", p, DuelAction.Position(1, CardPosition.FACE_UP_DEF)))
        add(one("turn a monster as it is", p, DuelAction.Position(1, CardPosition.FACE_UP_ATK)))
        add(one("flip a set monster", p, DuelAction.Position(1001, CardPosition.FACE_UP_ATK)))
        add(one("turn a spell", p, DuelAction.Position(2, CardPosition.FACE_UP_DEF)))
        add(one("turn a set spell set", p, DuelAction.Position(2, CardPosition.FACE_DOWN_DEF)))
        add(one("turn a card in a hand", p, DuelAction.Position(4, CardPosition.FACE_UP_DEF)))
        add(one("turn a card not there", p, DuelAction.Position(99, CardPosition.FACE_UP_DEF)))
        add(one("counters", p, DuelAction.Counter(1, 3), DuelAction.Counter(1, -1, "Made-up"), DuelAction.Counter(1, -1, "Made-up"), DuelAction.Counter(1, -1, "Made-up"), DuelAction.Counter(1, -4)))
        add(one("counters on a hand card", p, DuelAction.Counter(4, 1)))
        add(one("counters on no card", p, DuelAction.Counter(99, 1)))
        add(one("counters past the top", p, DuelAction.Counter(1, Int.MAX_VALUE), DuelAction.Counter(1, 1), DuelAction.Counter(1, Int.MIN_VALUE)))
        add(one("counters kept as it moves along", p, DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 2)), DuelAction.Move(1, Place.Pile(0, PileKind.HAND))))
        // Life points, phases, turns.
        add(one("life points", p, DuelAction.Lp(0, -1000), DuelAction.Lp(1, 500), DuelAction.Lp(0, set = 3), DuelAction.Lp(0, -10), DuelAction.Lp(0, Int.MAX_VALUE), DuelAction.Lp(0, Int.MAX_VALUE), DuelAction.Lp(1, set = -5), DuelAction.Lp(1, Int.MIN_VALUE)))
        add(one("life points of no seat", p, DuelAction.Lp(2, 5)))
        add(one("phases", p, DuelAction.Phase(DuelPhase.BATTLE), DuelAction.Phase(DuelPhase.DRAW), DuelAction.Phase(DuelPhase.END)))
        add(one("end the turn", p, DuelAction.EndTurn, DuelAction.EndTurn))
        add(one("end the turn alone", dealt(solo = true), DuelAction.EndTurn))
        add(one("end the last turn", Start.of(DuelState(turn = Int.MAX_VALUE, active = 7)), DuelAction.EndTurn))
        add(one("asks", p, DuelAction.Propose(1, DuelPhase.BATTLE), DuelAction.Decline(1), DuelAction.Decline(1), DuelAction.Propose(1), DuelAction.Propose(1, end = true), DuelAction.Phase(DuelPhase.MAIN2), DuelAction.Propose(5, end = true)))
        // Locks.
        add(one("locks", p, DuelAction.Lock(0, "  Made-up only  "), DuelAction.Lock(1, "x", "chain"), DuelAction.Lock(0, "y", "duel", 7), DuelAction.Lock(0, "z", "duel", 7), DuelAction.Lock(0, "w"), DuelAction.Unlock(2), DuelAction.Unlock(2), DuelAction.Lock(0, "\t"), DuelAction.Lock(9, "v"), DuelAction.EndTurn))
        add(one("a lock at the last id", Start.of(DuelState(locks = listOf(com.kaiharimoto.mastertool.core.duel.Lock(Int.MAX_VALUE, 0, "x")))), DuelAction.Lock(0, "y")))
        add(one("chain locks end with the chain", p, DuelAction.Lock(0, "x", "chain"), DuelAction.ChainAdd(0, 1), DuelAction.ChainResolve, DuelAction.Lock(0, "y", "chain"), DuelAction.ChainAdd(0, 1), DuelAction.ChainClear))
        // The chain.
        add(one("a chain", p, DuelAction.ChainAdd(0, 2, "first", listOf(1001)), DuelAction.ChainAdd(1, null, "second"), DuelAction.ChainAdd(0, 1, targets = listOf(1001, 7)), DuelAction.Negate(1, 2), DuelAction.Negate(1, 2), DuelAction.Negate(0, 0), DuelAction.Negate(0, 4), DuelAction.ChainResolve, DuelAction.ChainResolve, DuelAction.Keep(2), DuelAction.ChainResolve, DuelAction.ChainResolve))
        add(one("a chain from the hand", p, DuelAction.ChainAdd(0, 4, targets = listOf(1004)), DuelAction.Target(1, 1004, listOf(4)), DuelAction.ChainAdd(1, 1004), DuelAction.ChainResolve, DuelAction.ChainResolve))
        add(one("a chain cleared from the hand", p, DuelAction.ChainAdd(0, 4, targets = listOf(5)), DuelAction.ChainAdd(0, 5), DuelAction.Target(0, 5, listOf(4, 5)), DuelAction.ChainClear))
        add(one("a chain link of no card", p, DuelAction.ChainAdd(0, 99)))
        add(one("a chain of no seat", p, DuelAction.ChainAdd(3, 1)))
        add(one("negate no chain", p, DuelAction.Negate(0, 1)))
        add(one("negate for no seat", p, DuelAction.Negate(2, 1)))
        add(one("resolve no chain", p, DuelAction.ChainResolve))
        add(one("keep a card twice resolved", p, DuelAction.ChainAdd(0, 1), DuelAction.ChainAdd(0, 1), DuelAction.ChainResolve, DuelAction.ChainResolve, DuelAction.Keep(1), DuelAction.Keep(1)))
        add(one("a resolved card leaves", p, DuelAction.ChainAdd(0, 2), DuelAction.ChainAdd(0, 1), DuelAction.ChainResolve, DuelAction.Move(1, Place.Pile(0, PileKind.GY)), DuelAction.ChainResolve))
        // Arrows.
        add(one("arrows", p, DuelAction.Target(0, 1, listOf(1001, 7)), DuelAction.Target(1, null, listOf(1)), DuelAction.Target(0, 1, listOf(7)), DuelAction.Target(0, 1, listOf(7), on = false), DuelAction.Target(0, 1, on = false), DuelAction.Target(1, on = false)))
        add(one("arrows at nothing", p, DuelAction.Target(0, 1), DuelAction.Target(0, 1, listOf(99)), DuelAction.Target(4, 1, listOf(1))))
        add(one("arrows follow a card away", p, DuelAction.Target(0, 1, listOf(1001, 1001, 7)), DuelAction.Target(1, 1001, listOf(1)), DuelAction.Move(1001, Place.Pile(1, PileKind.GY))))
        add(one("arrows at a hand card", p, DuelAction.Target(0, 1, listOf(4)), DuelAction.Move(4, Place.Zone(0, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK)))
        // Attacks.
        val bp = after(p, DuelAction.Position(1001, CardPosition.FACE_UP_ATK), DuelAction.Phase(DuelPhase.BATTLE))
        add(one("attacks", bp, DuelAction.Attack(0, 1, 1001), DuelAction.Attack(0, 1), DuelAction.Attack(0, 7, 1001), DuelAction.Attack(1, 1001, 1), DuelAction.Attack(0, 1001), DuelAction.Attack(0, 1, 7), DuelAction.Attack(0, 2), DuelAction.Attack(0, 4), DuelAction.Attack(0, 99), DuelAction.Attack(0, 1, 99), DuelAction.Attack(0, 1, 4), DuelAction.Attack(5, 1)))
        add(one("attacks outside the battle phase", p, DuelAction.Attack(0, 1)))
        add(one("an attacker in defense", after(bp, DuelAction.Position(1, CardPosition.FACE_UP_DEF)), DuelAction.Attack(0, 1)))
        add(one("an attacker leaves", bp, DuelAction.Attack(0, 1, 1001), DuelAction.Move(1001, Place.Pile(1, PileKind.GY)), DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 4)), DuelAction.Move(1, Place.Pile(0, PileKind.GY))))
        add(one("an attacker covered", bp, DuelAction.Attack(0, 1), DuelAction.Move(4, Place.Zone(0, ZoneKind.MONSTER, 0), over = true)))
        add(one("attacks alone", after(dealt(solo = true), DuelAction.Draw(0, 2), DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0)), DuelAction.Phase(DuelPhase.BATTLE)), DuelAction.Attack(0, 1), DuelAction.Attack(1, 1)))
        // Knowing a card.
        add(one("reveals", p, DuelAction.Reveal(0, listOf(4, 2, 1001)), DuelAction.Reveal(1, listOf(1001), 0), DuelAction.Reveal(0, listOf(4), 1), DuelAction.Reveal(0, emptyList()), DuelAction.Reveal(0, listOf(99)), DuelAction.Reveal(4, listOf(1)), DuelAction.Reveal(0, listOf(5), 3)))
        add(one("a revealed card set, then returned", p, DuelAction.Reveal(1, listOf(1001)), DuelAction.Move(1001, Place.Pile(1, PileKind.HAND)), DuelAction.Move(1001, Place.Zone(1, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF)))
        add(one("a card seen leaves the field face-down", p, DuelAction.Move(1, Place.Pile(0, PileKind.DECK, 0)), DuelAction.Move(1, Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_DOWN_ATK)))
        // Chance on the table.
        add(one("a die and a coin", p, DuelAction.Dice(0, 4, toss), DuelAction.Coin(0, false, toss), DuelAction.Dice(0, 2, toss), DuelAction.Coin(1, true, toss), DuelAction.Chat(0, "x"), DuelAction.Thinking(0), DuelAction.Answer(0, false), DuelAction.Stow(0, coin = true), DuelAction.Stow(0, coin = true), DuelAction.Stow(1), DuelAction.Stow(0), DuelAction.Stow(0, false), DuelAction.Stow(5)))
        add(one("a die put back by a move", p, DuelAction.Dice(1, 3, toss), DuelAction.Lock(0, "x"), DuelAction.Propose(1, DuelPhase.BATTLE), DuelAction.Draw(0)))
        add(one("a die with no throw", p, DuelAction.Dice(0, 3), DuelAction.Coin(0, true)))
        add(one("a die of no seat", p, DuelAction.Dice(4, 3, toss), DuelAction.Coin(-1, true, toss)))
        // Talk, thinking, windows, conceding.
        add(rulesCase("thinking", p, listOf(DuelAction.Thinking(0) to null, DuelAction.Thinking(1) to 1, DuelAction.Chat(1, "x") to 1, DuelAction.Draw(1) to 1, DuelAction.Draw(0) to 1, DuelAction.Thinking(0, false) to null, DuelAction.Thinking(0, false) to 0, DuelAction.Thinking(1) to null, DuelAction.Lock(1, "l") to 1, DuelAction.Answer(1, true) to 1)))
        add(one("talk", p, DuelAction.Chat(0, "hello"), DuelAction.Ping(0, uid = 1), DuelAction.Note("x"), DuelAction.Unknown(buildJsonObject { put("t", "later") })))
        add(one("a window answered", Start.of(DuelState(window = com.kaiharimoto.mastertool.core.duel.ResponseWindow(0, 1, 3))), DuelAction.Answer(1, false)))
        add(one("concede", p, DuelAction.Concede(1), DuelAction.Concede(4)))
        // The opening roll.
        val o = dealt(opening = true)
        add(one("the opening roll", o, DuelAction.Phase(DuelPhase.MAIN1), DuelAction.EndTurn, DuelAction.Propose(1, end = true), DuelAction.GoFirst(0), DuelAction.OpeningRoll(0, listOf(3, 3)), DuelAction.OpeningRoll(0, listOf(1, 1)), DuelAction.OpeningRoll(1, listOf(2, 4)), DuelAction.OpeningRoll(0, listOf(5, 5)), DuelAction.OpeningRoll(1, listOf(1, 2)), DuelAction.Attack(0, 1), DuelAction.GoFirst(1), DuelAction.GoFirst(0, first = false), DuelAction.GoFirst(1), DuelAction.OpeningRoll(0, listOf(1, 1)), DuelAction.Phase(DuelPhase.STANDBY)))
        // An opening from a file with fewer places than seats, or more.
        for (d in listOf(emptyList(), listOf(listOf(3, 4)), List(3) { emptyList<Int>() })) add(one("the opening roll with ${d.size} places for its dice", Start.of(DuelState(opening = Opening(dice = d, throws = List(d.size) { null }))), DuelAction.OpeningRoll(1, listOf(2, 2)), DuelAction.OpeningRoll(0, listOf(6, 5)), DuelAction.OpeningRoll(1, listOf(1, 1)), DuelAction.GoFirst(0), DuelAction.GoFirst(1)))
        add(one("the opening roll's refusals", o, DuelAction.OpeningRoll(2, listOf(1, 1)), DuelAction.OpeningRoll(0, listOf(7, 1)), DuelAction.OpeningRoll(0, listOf(1)), DuelAction.OpeningRoll(0), DuelAction.OpeningRoll(1, listOf(0, 9)), DuelAction.OpeningRoll(1, listOf(6, 6)), DuelAction.GoFirst(1, first = true)))
        // A damaged duel's: fewer places for the dice than seats.
        for ((places, dice) in listOf("none" to emptyList(), "one" to listOf(emptyList<Int>()), "one thrown" to listOf(listOf(3, 3)))) {
            add(one("an opening roll with places for $places", Start.of(DuelState(opening = com.kaiharimoto.mastertool.core.duel.Opening(dice = dice, throws = emptyList()))), DuelAction.OpeningRoll(0, listOf(3, 3)), DuelAction.OpeningRoll(1, listOf(2, 5)), DuelAction.GoFirst(1)))
        }
        add(one("no opening roll", d, DuelAction.OpeningRoll(0, listOf(1, 1)), DuelAction.GoFirst(0)))
        add(one("the opening roll named", dealt(opening = true, names = "You" to " Made-up "), DuelAction.OpeningRoll(0, listOf(2, 2)), DuelAction.OpeningRoll(0, listOf(2, 2)), DuelAction.OpeningRoll(1, listOf(6, 6)), DuelAction.Phase(DuelPhase.MAIN1), DuelAction.GoFirst(0)))
        add(one("the opening roll blank named", dealt(opening = true, names = "" to "opponent"), DuelAction.OpeningRoll(1, listOf(2, 2)), DuelAction.OpeningRoll(1, listOf(2, 2)), DuelAction.OpeningRoll(0, listOf(6, 6)), DuelAction.EndTurn, DuelAction.GoFirst(1)))
        add(one("hands hidden before the roll", o, DuelAction.Draw(0, 2), DuelAction.Reveal(0, listOf(1, 3))))
        // What the wrong ports showed the cases above did not ask.
        add(one("an arrow at a hand card goes with its chain", p, DuelAction.ChainAdd(0, 4), DuelAction.Target(1, null, listOf(4, 1001)), DuelAction.Target(0, 1, listOf(4)), DuelAction.ChainAdd(0, 5, targets = listOf(4)), DuelAction.ChainResolve, DuelAction.ChainResolve))
        add(one("an arrow at a hand card outlives a cleared chain", p, DuelAction.ChainAdd(0, 4), DuelAction.Target(1, null, listOf(4)), DuelAction.ChainAdd(1, 1002, targets = listOf(4)), DuelAction.ChainClear))
        add(one("a chain's lock at the turn's end", p, DuelAction.Lock(0, "x", "chain"), DuelAction.Lock(0, "y"), DuelAction.Lock(0, "z", "duel"), DuelAction.EndTurn))
        add(one("two materials to the GY", p, DuelAction.Move(4, Place.Under(7)), DuelAction.Move(7, Place.Pile(0, PileKind.GY))))
        add(one("a token stamped below the next", p, DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 0), uid = 100_009), DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 1), uid = 100_002), DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 3))))
        add(one("an EMZ monster of the second seat moved where it is", after(d, DuelAction.Draw(1, 2), DuelAction.Move(1001, Place.Zone(1, ZoneKind.EMZ, 1))), DuelAction.Move(1001, Place.Zone(1, ZoneKind.EMZ, 1)), DuelAction.Move(1001, Place.Zone(1, ZoneKind.EMZ, 1), CardPosition.FACE_UP_DEF), DuelAction.Move(1001, Place.Zone(0, ZoneKind.EMZ, 0))))
        // Tables a file made, that the rules never would.
        val dd = d.state
        add(one("a card in two places", Start.of(after(d, DuelAction.Draw(0, 2)).state.let { it.copy(seats = it.seats.mapIndexed { i, s -> if (i == 0) s.copy(gy = listOf(1)) else s }) }), DuelAction.Move(2, Place.Pile(0, PileKind.GY)), DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0)), DuelAction.Draw(0)))
        add(one("a uid with no card in a deck", Start.of(dd.copy(seats = dd.seats.mapIndexed { i, s -> if (i == 0) s.copy(deck = listOf(77) + s.deck) else s })), DuelAction.Draw(0)))
        add(one("a uid with no card in a zone", Start.of(dd.copy(seats = dd.seats.mapIndexed { i, s -> if (i == 0) s.copy(monsters = listOf(77, null, null, null, null)) else s })), DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0), over = true)))
        add(one("a material with no card", Start.of(dd.copy(cards = dd.cards + (1 to dd.cards.getValue(1).copy(under = listOf(78)))).let { it.copy(seats = it.seats.mapIndexed { i, s -> if (i == 0) s.copy(deck = s.deck.drop(1), monsters = listOf(1, null, null, null, null)) else s }) }), DuelAction.Move(1, Place.Pile(0, PileKind.GY))))
        add(one("an owner of no seat", Start.of(dd.copy(cards = dd.cards + (1 to dd.cards.getValue(1).copy(owner = 5)))), DuelAction.Move(1, Place.Pile(1, PileKind.GY)), DuelAction.Move(2, Place.Pile(0, PileKind.HAND))))
        add(one("one seat", Start.of(dd.copy(seats = dd.seats.take(1))), DuelAction.Move(1, Place.Zone(1, ZoneKind.MONSTER, 0))))
        add(one("one seat, a token", Start.of(dd.copy(seats = dd.seats.take(1))), DuelAction.Token(0, Place.Zone(1, ZoneKind.SPELL, 0))))
        add(one("three seats", Start.of(dd.copy(seats = dd.seats + com.kaiharimoto.mastertool.core.duel.SeatState("Made-up Three", deck = listOf(1)))), DuelAction.Draw(2), DuelAction.Lp(2, -5), DuelAction.EndTurn))
    }

    /** Seeded walks: each step's action drawn from the table as it stands, by the duel's own dice. */
    private fun walks(): List<ParityCase> = buildList {
        val starts = listOf("dealt" to dealt(), "in play" to inPlay(), "alone" to dealt(solo = true), "rolling" to dealt(opening = true))
        for (seed in 1L..24L) {
            val (label, start) = starts[(seed % starts.size).toInt()]
            add(rulesCase("walk $seed from $label", start, walk(start.state, seed, 40)))
        }
        addAll(ParityStir.made("duel-rules-walk", 4) { i, _ ->
            val (label, start) = starts[i / 4 % starts.size]
            listOf(rulesCase("a long walk by a stir $i from $label", start, walk(start.state, 10_000L + i, 160)))
        })
    }

    fun walk(start: DuelState, seed: Long, n: Int): List<Pair<DuelAction, Int?>> {
        var s = start
        val out = ArrayList<Pair<DuelAction, Int?>>()
        for (i in 0 until n) {
            val r = DuelRandom.forEntry(seed, i)
            val a = draw(s, r)
            val by = when (r.nextInt(4)) { 0 -> null; 1 -> 0; 2 -> 1; else -> s.active }
            out += a to by
            s = (runCatching { DuelRules.apply(s, a, by) }.getOrNull() as? Outcome.Ok)?.state ?: s
        }
        return out
    }

    private fun <T> kotlin.random.Random.of(list: List<T>): T = list[nextInt(list.size)]

    /** One action for the table [s], most of them ones a player would make. */
    private fun draw(s: DuelState, r: kotlin.random.Random): DuelAction {
        val uids = s.cards.keys.toList()
        fun uid(): Int = if (uids.isEmpty() || r.nextInt(20) == 0) 99 else {
            // A card in a hand or on the field more often than one in a deck.
            val hot = s.seats.flatMap { it.hand + it.monsters.filterNotNull() + it.spells.filterNotNull() } + s.emz.filterNotNull()
            if (hot.isNotEmpty() && r.nextBoolean()) r.of(hot) else r.of(uids)
        }
        fun seat(): Int = if (r.nextInt(25) == 0) 2 else r.nextInt(2)
        fun pos(): CardPosition? = if (r.nextInt(3) == 0) null else r.of(CardPosition.entries)
        fun zone(): Place.Zone = Place.Zone(seat(), r.of(ZoneKind.entries), if (r.nextInt(12) == 0) 5 else r.nextInt(5))
        fun pile(): Place.Pile = Place.Pile(seat(), r.of(PileKind.entries), r.of(listOf(null, null, 0, -1, 1, 3)))
        fun place(): Place = when (r.nextInt(10)) {
            in 0..3 -> zone()
            in 4..7 -> pile()
            8 -> Place.Under(uid(), r.of(listOf(-1, 0, 1, 4)))
            else -> Place.Void
        }
        fun some(): List<Int> = List(r.nextInt(3)) { uid() }
        val stamped = DuelRandom.stamp(DuelAction.Dice(0), r) as DuelAction.Dice
        return when (r.nextInt(48)) {
            in 0..13 -> DuelAction.Move(uid(), place(), pos(), null, over = r.nextInt(6) == 0)
            in 14..15 -> DuelAction.Draw(seat(), r.of(listOf(1, 1, 2, 0)))
            16 -> DuelAction.Shuffle(seat(), r.of(PileKind.entries), r.nextLong())
            17 -> DuelAction.Pick(seat(), pile(), if (r.nextBoolean()) pile() else null, if (r.nextBoolean()) some() else emptyList(), r.of(listOf(1, 2, 0)), pos(), null, r.nextLong())
            in 18..19 -> DuelAction.Position(uid(), r.of(CardPosition.entries))
            20 -> DuelAction.Counter(uid(), r.of(listOf(1, 2, -1, -3)), r.of(listOf("", "Made-up")))
            21 -> DuelAction.Token(seat(), zone(), r.of(CardPosition.entries), 0, "Made-up Token", null, null, if (r.nextBoolean()) null else 100_000 + r.nextInt(4))
            22 -> DuelAction.Lp(seat(), r.of(listOf(-1000, 500, -9000)), if (r.nextInt(5) == 0) 100 else null)
            in 23..25 -> DuelAction.Phase(r.of(DuelPhase.entries))
            26 -> DuelAction.EndTurn
            27 -> DuelAction.Propose(seat(), if (r.nextBoolean()) r.of(DuelPhase.entries) else null, r.nextBoolean())
            28 -> DuelAction.Decline(seat())
            29 -> DuelAction.Lock(seat(), r.of(listOf("Made-up", " ", " pad ")), r.of(listOf("turn", "chain", "duel")), if (r.nextBoolean()) null else r.nextInt(4))
            30 -> DuelAction.Unlock(r.nextInt(5))
            in 31..33 -> DuelAction.ChainAdd(seat(), if (r.nextInt(4) == 0) null else uid(), "", some())
            34 -> DuelAction.ChainResolve
            35 -> DuelAction.ChainClear
            36 -> DuelAction.Negate(seat(), r.nextInt(4))
            37 -> DuelAction.Keep(uid())
            38 -> DuelAction.Target(seat(), if (r.nextBoolean()) uid() else null, some(), r.nextInt(3) != 0)
            39 -> DuelAction.Attack(seat(), uid(), if (r.nextBoolean()) uid() else null)
            40 -> DuelAction.Reveal(seat(), some(), if (r.nextBoolean()) seat() else null)
            41 -> DuelAction.Coin(seat(), r.nextBoolean(), if (r.nextBoolean()) stamped.toss else null)
            42 -> DuelAction.Dice(seat(), stamped.value, if (r.nextBoolean()) stamped.toss else null)
            43 -> DuelAction.Stow(seat(), r.of(listOf(null, true, false)))
            44 -> DuelAction.OpeningRoll(seat(), listOf(1 + r.nextInt(6), 1 + r.nextInt(6)))
            45 -> DuelAction.GoFirst(seat(), r.nextBoolean())
            46 -> r.of(listOf(DuelAction.Chat(seat(), "x"), DuelAction.Thinking(seat(), r.nextBoolean()), DuelAction.Answer(seat(), r.nextBoolean()), DuelAction.Note("n")))
            else -> DuelAction.Concede(seat())
        }
    }

    private fun helperCases(): List<ParityCase> = buildList {
        val positions = listOf<CardPosition?>(null) + CardPosition.entries
        val places = ZoneKind.entries.map { Place.Zone(0, it, 0) } + PileKind.entries.map { Place.Pile(0, it) } + listOf(Place.Under(1), Place.Void)
        add(
            ParityCase(
                "positionFor", buildJsonObject { put("op", "positionFor") },
                buildJsonArray {
                    for (to in places) for (wanted in positions) for (held in positions) for (fromField in listOf(false, true)) {
                        val card = held?.let { CardInst(1, 1, 0, pos = it) }
                        add(DuelRules.positionFor(to, wanted, card, fromField).name)
                    }
                },
            ),
        )
        add(ParityCase("zoneCount", buildJsonObject { put("op", "zoneCount") }, buildJsonArray { ZoneKind.entries.forEach { add(DuelRules.zoneCount(it)) } }))
        add(
            ParityCase(
                "hidesOnSet", buildJsonObject { put("op", "hidesOnSet") },
                buildJsonArray {
                    for (from in listOf<Place?>(null) + places) for (to in places) for (pos in CardPosition.entries) add(DuelRules.hidesOnSet(from, to, pos))
                },
            ),
        )
        for (n in listOf(0, 1, 2, 3, 7, 16, 33)) for (seed in listOf(0L, 1L, -1L, 7L, 1L shl 33, Long.MIN_VALUE)) {
            add(ParityCase("riffle $n by $seed", buildJsonObject { put("op", "riffle"); put("n", n); put("seed", seed) }, buildJsonArray { DuelRandom.riffle((1..n).toList(), seed).forEach { add(it) } }))
        }
        val p = inPlay().state
        val picks = listOf(
            DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.HAND), n = 2, salt = 3L),
            DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(1, PileKind.DECK), n = 1, salt = -3L),
            DuelAction.Pick(0, Place.Pile(0, PileKind.GY), among = listOf(5, 4, 5, 99), n = 3, salt = 11L),
            DuelAction.Pick(0, Place.Pile(0, PileKind.GY), among = listOf(5, 4), n = 3),
            DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(4, PileKind.DECK), n = 1),
            DuelAction.Pick(0, Place.Pile(0, PileKind.GY), n = 0),
        )
        picks.forEachIndexed { k, a ->
            add(ParityCase("picked $k", buildJsonObject { put("op", "picked"); put("table", stateJson(p).toString()); put("pick", actionJson(a).toString()) }, buildJsonArray { DuelRules.picked(p, a).forEach { add(it) } }))
        }
        val all = listOf(
            listOf(DuelAction.Draw(0), DuelAction.Phase(DuelPhase.MAIN1)),
            listOf(DuelAction.Draw(0), DuelAction.Draw(0, 9)),
            listOf(DuelAction.Draw(0, 9)),
            emptyList(),
        )
        all.forEachIndexed { k, actions ->
            val (state, problem) = DuelRules.applyAll(p, actions, 0)
            add(
                ParityCase(
                    "applyAll $k", buildJsonObject { put("op", "applyAll"); put("table", stateJson(p).toString()); put("actions", buildJsonArray { actions.forEach { add(actionJson(it).toString()) } }) },
                    buildJsonObject { put("ok", state?.let { out(diff(stateJson(p) as JsonObject, stateJson(it) as JsonObject)) } ?: JsonNull); put("problem", problem?.let { JsonPrimitive(it) } ?: JsonNull) },
                ),
            )
        }
        for ((label, s) in listOf("dealt" to dealt().state, "in play" to inPlay().state, "alone" to dealt(solo = true).state)) {
            add(
                ParityCase(
                    "the table's own questions, $label", buildJsonObject { put("op", "table"); put("table", stateJson(s).toString()) },
                    buildJsonObject {
                        put("onField", buildJsonArray { s.onField().forEach { add(it) } })
                        put("at", buildJsonArray { for (seat in 0..1) for (kind in ZoneKind.entries) for (i in -1..5) add(runCatching { s.at(Place.Zone(seat, kind, i)) }.getOrNull()?.let { JsonPrimitive(it) } ?: JsonNull) })
                        put("knowers", buildJsonObject { for (u in s.cards.keys) put(u.toString(), buildJsonArray { com.kaiharimoto.mastertool.core.duel.DuelSight.knowers(s, u).forEach { add(it) } }) })
                        put("beforeTurnOne", s.beforeTurnOne)
                    },
                ),
            )
        }
    }
}
