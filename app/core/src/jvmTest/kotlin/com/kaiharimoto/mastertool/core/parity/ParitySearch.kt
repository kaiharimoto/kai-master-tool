package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.BanSource
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.search.CardLikeness
import com.kaiharimoto.mastertool.core.search.CardProperties
import com.kaiharimoto.mastertool.core.search.CardSort
import com.kaiharimoto.mastertool.core.search.EffectKind
import com.kaiharimoto.mastertool.core.search.EffectKinds
import com.kaiharimoto.mastertool.core.search.EffectMatching
import com.kaiharimoto.mastertool.core.search.LINK_ARROWS
import com.kaiharimoto.mastertool.core.search.MonsterAbility
import com.kaiharimoto.mastertool.core.search.MonsterFrame
import com.kaiharimoto.mastertool.core.search.SearchOutcome
import com.kaiharimoto.mastertool.core.search.SearchQuery
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.mastertool.core.search.TextMatching
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * The builder's card search and filters (R3, `docs/rust/R3.md`): what the pool finds for what someone typed, and which
 * cards a filter lets through. `TextMatching`'s fuzzy half joins the `text-matching` lane ([fuzzyCases]); the rest are
 * lanes of their own: `search-query`, `effect-matching`, `effect-kinds`, `card-filter`, `card-index` and
 * `card-likeness`.
 *
 * **Every card is made up.** The pool is one JSON text ([POOL]) that the Rust runner carries a copy of, so a case names
 * the pool and not its cards; the `pool` case of `card-filter` holds the two copies to each other, card by card. A
 * filter, a room or a query is written as the JSON a case gives, and read here into Kotlin's own values, so the input
 * and what Kotlin was asked are one text.
 */
internal object ParitySearch {
    fun lanes(): List<ParityLane> = listOf(searchQuery(), effectMatching(), effectKinds(), cardFilter(), cardIndex(), cardLikeness())

    // ---------------------------------------------------------------------------------------------------------
    // The pool: made-up cards, each a shape the search, the filters or the likeness reads.
    // ---------------------------------------------------------------------------------------------------------

    /**
     * The made-up pool, as JSON. Keys left out are the card's defaults. The Rust runner (`neue-lanes/src/search.rs`)
     * holds the same text, and the `pool` case compares what each side reads from it.
     */
    private const val POOL = """[
{"id":10001,"name":"Ember Petal Wisp","type":"Tuner Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":0,"def":1800,"level":3,"archetype":"Ember Petal","tcgBan":"LIMITED","tcg":"2020-03-01","ocg":"2019-12-01","formats":["TCG","OCG"],"points":10,"text":"(Quick Effect): When your opponent would add a card from their Deck to their hand, you can discard this card to negate that effect. You can use this effect of \"Ember Petal Wisp\" once per turn."},
{"id":10002,"name":"Ember Petal Lantern","type":"Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":1200,"def":1000,"level":4,"archetype":"Ember Petal","tcg":"2021-05-01","ocg":"2021-01-15","formats":["TCG","OCG"],"points":0,"text":"If this card is Normal Summoned: You can add 1 \"Ember Petal\" monster from your Deck to your hand. You can only use this effect of \"Ember Petal Lantern\" once per turn."},
{"id":10003,"name":"Gloam Sentinel","type":"Effect Monster","frame":"effect","race":"Rock","attr":"EARTH","atk":2000,"def":2500,"level":6,"tcgBan":"FORBIDDEN","ocgBan":"SEMI_LIMITED","tcg":"2018-01-01","ocg":"2017-06-01","formats":["TCG","OCG"],"points":100,"text":"Cannot be destroyed by battle. Neither player can Special Summon monsters from the Extra Deck while you control this face-up card."},
{"id":10004,"name":"Orvek Bow Sovereign","type":"Link Effect Monster","frame":"link","race":"Fairy","attr":"LIGHT","atk":2400,"link":3,"arrows":["Top","Bottom-Left","Bottom-Right"],"tcg":"2019-04-01","ocg":"2019-01-01","formats":["TCG","OCG"],"points":30,"text":"2+ Effect Monsters\n(Quick Effect): Once per Chain, you can negate the activation of a monster effect your opponent activates."},
{"id":10005,"name":"Pale Conjurer","type":"Pendulum Effect Monster","frame":"effect_pendulum","race":"Spellcaster","attr":"DARK","atk":1500,"def":800,"level":4,"scale":8,"tcg":"2016-01-01","ocg":"2015-10-01","formats":["TCG","OCG"],"points":5,"text":"[ Pendulum Effect ]\nYou can destroy this card, and if you do, add 1 Spell from your Deck to your hand.\n[ Monster Effect ]\nIf this card is Special Summoned: You can draw 1 card."},
{"id":10006,"name":"Q/Q/Q Tide Lord","type":"XYZ Effect Monster","frame":"xyz","race":"Sea Serpent","attr":"WATER","atk":2500,"def":2000,"level":4,"alts":[10006,10106],"tcg":"2017-01-01","ocg":"2016-08-01","formats":["TCG","OCG"],"text":"2 Level 4 monsters\nOnce per turn: You can detach 1 material from this card; return 1 card your opponent controls to the hand."},
{"id":10007,"name":"Skyfold Wyrm","type":"Synchro Tuner Effect Monster","frame":"synchro","race":"Dragon","attr":"WIND","atk":3000,"def":2500,"level":8,"tcg":"2027-02-01","ocg":"2026-09-01","formats":["TCG","OCG"],"points":40,"text":"1 Tuner + 1+ non-Tuner monsters\nWhen this card is Synchro Summoned: You can banish 1 card on the field."},
{"id":10008,"name":"Amalgam Orchard","type":"Pendulum Effect Fusion Monster","frame":"fusion_pendulum","race":"Plant","attr":"EARTH","atk":2800,"def":2000,"level":8,"scale":1,"tcg":"2019-09-01","ocg":"2019-06-01","formats":["TCG","OCG"],"text":"2 Plant monsters\nCannot be targeted by card effects. Gain 1000 LP each time a Plant monster is destroyed."},
{"id":10009,"name":"Rite of the Hollow Moon","type":"Ritual Effect Monster","frame":"ritual","race":"Fiend","attr":"DARK","atk":2700,"def":1500,"level":7,"archetype":"Hollow Moon Rite","tcg":"2015-01-01","ocg":"2014-11-01","formats":["TCG","OCG"],"text":"You can Ritual Summon this card with \"Dawn and Dusk Rite\". Inflict 800 damage to your opponent."},
{"id":10010,"name":"Hillstone Herald","type":"Normal Monster","frame":"normal","race":"Warrior","attr":"EARTH","atk":1900,"def":1200,"level":4,"tcg":"2002-01-01","ocg":"2001-01-01","formats":["TCG","OCG"],"points":0,"text":"A herald carved from the first hill."},
{"id":10011,"name":"Mirrormote Moth","type":"Pendulum Normal Monster","frame":"normal_pendulum","race":"Insect","attr":"LIGHT","atk":1000,"def":1000,"level":4,"scale":2,"tcg":"2014-01-01","ocg":"2013-01-01","formats":["TCG","OCG"],"text":"Its wings show the hill as it was."},
{"id":10012,"name":"Flickermote Imp","type":"Flip Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":300,"def":500,"level":2,"tcg":"2003-01-01","ocg":"2002-01-01","formats":["TCG","OCG"],"text":"FLIP: Destroy 1 monster on the field."},
{"id":10013,"name":"Driftshade Wanderer","type":"\u017fpirit Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1700,"def":0,"level":4,"tcg":"2004-01-01","ocg":"2003-01-01","formats":["TCG","OCG"],"text":"Cannot be Special Summoned. During the End Phase of the turn this card is Normal Summoned: Return it to the hand."},
{"id":10014,"name":"Twin Echo Knight","type":"Gem\u0131ni Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1800,"def":1000,"level":4,"tcg":"2008-01-01","ocg":"2007-01-01","formats":["TCG","OCG"],"text":"This card is treated as a Normal Monster while face-up on the field or in the GY."},
{"id":10015,"name":"Inkblot Tooner","type":"TOON Effect Monster","frame":"effect","race":"Spellcaster","attr":"DARK","atk":1300,"level":4,"tcg":"2005-01-01","ocg":"2004-01-01","formats":["TCG","OCG"],"text":"Cannot attack the turn it is Normal Summoned."},
{"id":10016,"name":"Coupler Drone","type":"Union Effect Monster","frame":"effect","race":"Machine","attr":"EARTH","atk":1000,"def":1000,"level":3,"tcg":"2006-01-01","ocg":"2005-01-01","formats":["TCG","OCG"],"text":"Once per turn: You can equip this card to a Machine monster you control. It gains 500 ATK."},
{"id":10017,"name":"Lumen Archer","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1000,"level":4,"tcg":"2010-01-01","ocg":"2009-01-01","formats":["TCG","OCG"],"points":0,"text":"When this card destroys a monster by battle: Draw 1 card."},
{"id":10018,"name":"Lumen Archer Girl","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1200,"level":4,"tcg":"2011-01-01","ocg":"2010-01-01","formats":["TCG","OCG"],"text":"Gains 300 ATK for each Lumen Archer you control."},
{"id":10019,"name":"Lumen-Archer","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":900,"level":3,"tcg":"2012-01-01","ocg":"2011-01-01","formats":["TCG","OCG"],"text":"A second archer with the same name."},
{"id":10020,"name":"Runeward Speaker","type":"Link Effect Monster","frame":"link","race":"Cyberse","attr":"DARK","atk":2300,"link":4,"arrows":["Top","Bottom-Left","Bottom","Bottom-Right"],"alts":[10020,10120],"tcg":"2018-06-01","ocg":"2018-03-01","formats":["TCG","OCG"],"points":20,"text":"2+ Effect Monsters\nGains 500 ATK for each Link Material used for its Link Summon. Cannot be targeted by your opponent's card effects."},
{"id":10021,"name":"Dawn and Dusk Rite","type":"Spell Card","frame":"spell","race":"Ritual","tcg":"2015-01-01","ocg":"2014-11-01","formats":["TCG","OCG"],"text":"This card is used to Ritual Summon \"Rite of the Hollow Moon\". You must also Tribute monsters from your hand or field whose total Levels equal 7 or more."},
{"id":10022,"name":"Dawnmote Herald","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1700,"def":1000,"level":4,"tcg":"2015-02-01","ocg":"2014-12-01","formats":["TCG","OCG"],"text":"You can add 1 \"Dawn and Dusk Rite\" from your Deck to your hand."},
{"id":10023,"name":"Dusk Courier","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1000,"def":1000,"level":3,"tcg":"2015-03-01","ocg":"2015-01-01","formats":["TCG","OCG"],"text":"Send 1 card to the GY; add \"Dawn and Dusk Rite\" from your Deck."},
{"id":10024,"name":"Twilight Scribe","type":"Effect Monster","frame":"effect","race":"Spellcaster","attr":"LIGHT","atk":1200,"def":1200,"level":4,"tcg":"2015-04-01","ocg":"2015-02-01","formats":["TCG","OCG"],"text":"While this card is in the GY: you can banish 1 DAWN and 1 DUSK monster. The Hollow Moon Rite answers."},
{"id":10025,"name":"Pot of Quiet","type":"Spell Card","frame":"spell","race":"Normal","tcg":"2020-01-01","ocg":"2019-09-01","formats":["TCG","OCG"],"points":20,"text":"Draw 2 cards, then banish 3 cards from the top of your Deck."},
{"id":10026,"name":"Recall of the Tide","type":"Spell Card","frame":"spell","race":"Quick-Play","tcg":"2019-01-01","ocg":"2018-10-01","formats":["TCG","OCG"],"text":"Banish 1 monster from your opponent's GY; negate the effects of monsters with its name."},
{"id":10027,"name":"Sealed Gate of Quiet","type":"Trap Card","frame":"trap","race":"Continuous","tcg":"2009-01-01","ocg":"2008-01-01","formats":["TCG","OCG"],"text":"Neither player can activate Spell Cards."},
{"id":10028,"name":"Severance Seal","type":"Trap Card","frame":"trap","race":"Counter","tcg":"2009-02-01","ocg":"2008-02-01","formats":["TCG","OCG"],"text":"When a monster would be Special Summoned by your opponent: negate that Summon, then destroy it."},
{"id":10029,"name":"Quiet Impulse","type":"Trap Card","frame":"trap","race":"Normal","tcg":"2020-06-01","ocg":"2020-02-01","formats":["TCG","OCG"],"text":"Negate the effects of 1 face-up monster your opponent controls. While your field is empty, you can activate this card from your hand."},
{"id":10030,"name":"Verdmoss Field","type":"Spell Card","frame":"spell","race":"Field","tcg":"2007-01-01","ocg":"2006-01-01","formats":["TCG","OCG"],"text":"All Plant monsters gain 300 ATK."},
{"id":10031,"name":"Ironmote Gauntlet","type":"Spell Card","frame":"spell","race":"Equip","tcg":"2007-02-01","ocg":"2006-02-01","formats":["TCG","OCG"],"text":"The equipped monster gains 700 ATK."},
{"id":10032,"name":"Hollow Token","type":"Token","frame":"token","race":"Fiend","attr":"DARK","atk":0,"def":0,"level":1,"text":"This card can be used as a Hollow Token."},
{"id":10033,"name":"Ash-Fall Cinder","type":"Effect Monster","frame":"effect","race":"Pyro","attr":"FIRE","atk":1400,"def":600,"level":4,"alts":[10033,10150],"tcg":"2013-01-01","ocg":"2012-01-01","formats":["TCG","OCG"],"text":"If this card is sent to the GY: inflict 500 damage to your opponent."},
{"id":10034,"name":"Ash Fall Cinder","type":"Effect Monster","frame":"effect","race":"Pyro","attr":"FIRE","atk":1400,"def":600,"level":4,"alts":[10034,10150],"tcg":"2013-02-01","ocg":"2012-02-01","formats":["TCG","OCG"],"text":"If this card is sent to the GY: gain 500 LP."},
{"id":10035,"name":"Bright Vital \u00c9lan","type":"Effect Monster","frame":"effect","race":"Dragon","attr":"LIGHT","atk":2100,"def":1700,"level":6,"alts":[10035,10034],"tcg":"2022-01-01","ocg":"2021-09-01","formats":["TCG","OCG"],"text":"You can Special Summon this card from your hand."},
{"id":10036,"name":"Star\ud83d\ude00Gazer","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"],"text":"Neither player can target this card with card effects."},
{"id":10037,"name":"Coming Tide","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1500,"level":4,"ocg":"2026-08-01","formats":["OCG"],"absent":["TCG"],"points":0,"text":"Your opponent cannot activate cards or effects in response to this card's activation."},
{"id":10038,"name":"Nearly Here","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1400,"level":4,"tcg":"2026-12-20","ocg":"2026-06-01","formats":["TCG","OCG"],"text":"Your opponent cannot Special Summon monsters."},
{"id":10039,"name":"Uncharted Relic","type":"Spell Card","frame":"spell","race":"Normal","text":"Draw 1 card."},
{"id":10040,"name":"Abyssal Outlier","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1,"def":1,"level":-2147483648,"text":"Destroy this card."},
{"id":10041,"name":"Zero Wisp","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1,"def":1,"level":0,"text":"Destroy this card."},
{"id":10042,"name":"Ramshorn Beast","type":"Effect Monster","frame":"\ua7cbeffect","race":"Beast","attr":"EARTH","atk":1000,"def":1000,"level":4,"text":"Gains 100 ATK."},
{"id":10043,"name":"Ramshorn Echo","type":"Effect Monster","frame":"\u0264effect","race":"Beast","attr":"EARTH","atk":1000,"def":1000,"level":4,"text":"Gains 100 ATK."},
{"id":10044,"name":"Crooked Link","type":"Link Effect Monster","frame":"L\u0130NK","race":"Cyberse","attr":"DARK","atk":1000,"link":1,"arrows":["Bottom"],"text":"1 monster"},
{"id":10045,"name":"Cold Vital Engine","type":"Effect Monster","frame":"effect","race":"Machine","attr":"EARTH","atk":2100,"def":1700,"level":5,"archetype":"  ","tcg":"2022-02-01","ocg":"2021-10-01","formats":["TCG","OCG"],"text":"\u0130nk the Engine."},
{"id":10046,"name":"Star\uff21\uff21Gazer","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"],"text":"Neither player can target this card with card effects."}
]"""

    private val strict = Json

    private fun JsonObject.int(key: String): Int? = this[key]?.takeUnless { it is JsonNull }?.jsonPrimitive?.int
    private fun JsonObject.text(key: String): String? = this[key]?.takeUnless { it is JsonNull }?.jsonPrimitive?.content
    private fun JsonObject.texts(key: String): List<String> = this[key]?.jsonArray?.map { it.jsonPrimitive.content } ?: emptyList()
    private fun JsonObject.ints(key: String): List<Int> = this[key]?.jsonArray?.map { it.jsonPrimitive.int } ?: emptyList()
    private fun JsonObject.flag(key: String): Boolean? = this[key]?.takeUnless { it is JsonNull }?.jsonPrimitive?.boolean

    private fun cardOf(o: JsonObject) = Card(
        id = CardId(o.int("id")!!), name = o.text("name")!!, type = o.text("type")!!, frameType = o.text("frame")!!,
        description = o.text("text") ?: "", race = o.text("race"), attribute = o.text("attr")?.let(Attribute::valueOf) ?: Attribute.UNKNOWN,
        atk = o.int("atk"), def = o.int("def"), level = o.int("level"), linkValue = o.int("link"), linkMarkers = o.texts("arrows"),
        pendulumScale = o.int("scale"), archetype = o.text("archetype"),
        tcgBanStatus = o.text("tcgBan")?.let(BanStatus::valueOf) ?: BanStatus.UNLIMITED,
        ocgBanStatus = o.text("ocgBan")?.let(BanStatus::valueOf) ?: BanStatus.UNLIMITED,
        alternateIds = o.ints("alts").map(::CardId), tcgDate = o.text("tcg"), ocgDate = o.text("ocg"), formats = o.texts("formats"),
        genesysPoints = o.int("points"), absentFrom = o.texts("absent").toSet(),
    )

    private val main: List<Card> by lazy { strict.parseToJsonElement(POOL).jsonArray.map { cardOf(it.jsonObject) } }

    /** Three hundred plain cards, for the limit, the count beyond it and the question asked every 256 cards. */
    private val many: List<Card> by lazy { (1..300).map { Card(CardId(it), "Test Card $it", "Effect Monster", "effect") } }

    private fun pool(name: String): List<Card> = when (name) {
        "main" -> main
        "many" -> many
        else -> error("no pool $name")
    }

    private fun ids(cards: Iterable<Card>): JsonArray = buildJsonArray { cards.forEach { add(it.id.value) } }

    /** One line a card: every field Kotlin read from the pool's text, so the runner's copy can be held to it. */
    private fun cardLine(c: Card): String = listOf(
        c.id.value, c.name, c.type, c.frameType, c.description, c.race, c.attribute.name, c.atk, c.def, c.level, c.linkValue,
        c.linkMarkers.joinToString(","), c.pendulumScale, c.archetype, c.tcgBanStatus.name, c.ocgBanStatus.name,
        c.alternateIds.joinToString(",") { it.value.toString() }, c.tcgDate, c.ocgDate, c.formats.joinToString(","), c.genesysPoints,
        c.absentFrom.joinToString(","),
    ).joinToString("\t") { it?.toString() ?: "~" }

    // ---------------------------------------------------------------------------------------------------------
    // Rules and lists by name, as the filters and the rooms name them.
    // ---------------------------------------------------------------------------------------------------------

    /** A made-up dated list: the first card Forbidden, the Pot Limited, the rest Unlimited. */
    private val listed = object : BanSource {
        override fun statusOf(card: Card): BanStatus = when (card.id.value) { 10001 -> BanStatus.FORBIDDEN; 10025 -> BanStatus.LIMITED; else -> BanStatus.UNLIMITED }
        override val label: String = "Made-up Lists (TCG)"
    }

    private fun banSource(name: String): BanSource = when (name) {
        "listed" -> listed
        "none" -> BanSource.NONE
        "current OCG" -> BanSource.current(Format.OCG)
        else -> error("no list $name")
    }

    private fun rules(name: String): DeckRules = when (name) {
        "TCG" -> DeckRules()
        "OCG" -> DeckRules(format = Format.OCG)
        "TCG then" -> DeckRules(asOf = "2019-06-01")
        "listed" -> DeckRules(asOf = "2021-01-01", limits = listed, listName = "Made-up Lists (TCG)")
        "Genesys" -> DeckRules(genesysCap = 100)
        "Genesys OCG" -> DeckRules(format = Format.OCG, genesysCap = 100)
        else -> error("no rules $name")
    }

    private fun range(o: JsonObject, key: String): IntRange? = o[key]?.takeUnless { it is JsonNull }?.jsonArray?.let { it[0].jsonPrimitive.int..it[1].jsonPrimitive.int }

    /** A filter as a case writes it: only what is set, the rest the data class's defaults. */
    private fun filterOf(o: JsonObject) = CardFilter(
        categories = o.texts("categories").map(CardCategory::valueOf).toSet(),
        attributes = o.texts("attributes").map(Attribute::valueOf).toSet(),
        races = o.texts("races").toSet(),
        levels = o.ints("levels").toSet(),
        archetypes = o.texts("archetypes").toSet(),
        banStatuses = o.texts("banStatuses").map(BanStatus::valueOf).toSet(),
        atkRange = range(o, "atkRange"),
        defRange = range(o, "defRange"),
        extraDeckOnly = o.flag("extraDeckOnly"),
        format = o.text("format")?.let(Format::valueOf) ?: Format.TCG,
        frames = o.texts("frames").map(MonsterFrame::valueOf).toSet(),
        abilities = o.texts("abilities").map(MonsterAbility::valueOf).toSet(),
        properties = o.texts("properties").toSet(),
        linkRatings = o.ints("linkRatings").toSet(),
        scales = o.ints("scales").toSet(),
        linkArrows = o.texts("linkArrows").toSet(),
        effects = o.texts("effects").map(EffectKind::valueOf).toSet(),
        sort = o.text("sort")?.let(CardSort::valueOf) ?: CardSort.RELEVANCE,
        reverse = o.flag("reverse") ?: false,
        onlyIds = o["onlyIds"]?.takeUnless { it is JsonNull }?.let { o.ints("onlyIds").toSet() },
        banSource = o.text("banSource")?.let(::banSource),
        rules = o.text("rules")?.let(::rules),
        today = o.text("today") ?: "",
        legalOnly = o.flag("legalOnly") ?: false,
        points = range(o, "points"),
        releasedAfter = o.text("releasedAfter"),
        notYetInTcg = o.flag("notYetInTcg") ?: false,
        ranked = o["ranked"]?.takeUnless { it is JsonNull }?.let { o.ints("ranked") },
    )

    private fun obj(text: String): JsonObject = strict.parseToJsonElement(text).jsonObject

    private fun nullable(value: String?): JsonElement = value?.let(::JsonPrimitive) ?: JsonNull
    private fun nullable(value: Int?): JsonElement = value?.let(::JsonPrimitive) ?: JsonNull

    // ---------------------------------------------------------------------------------------------------------
    // TextMatching's fuzzy half (core/search/TextMatching.kt), joined to the `text-matching` lane.
    // ---------------------------------------------------------------------------------------------------------

    /** Words for the distance: ASCII, a letter of one unit and two bytes, and characters of two units. */
    private val distanceWords = listOf(
        "", "a", "ab", "abc", "orvek", "orvak", "speaker", "speakr", "runeward", "runeward speaker", "runeward speakr", "kitten", "sitting",
        "abcdef", "abdcef", "zzzzzz", "\u00e9lan", "elan", "e\u0301lan", "\ud83d\ude00", "\ud83d\ude01", "x", "\ud83d\ude00x", "x\ud83d\ude00",
        "lumen archer", "lumen archer girl", "pot of quiet", "pot of quietude",
    )

    /** Pairs asked one at a time: each a rule of the band, the bound or the units. */
    private val distances = listOf(
        Triple("abc", "abc", 2), Triple("orvek", "orvak", 2), Triple("speaker", "speakr", 2), Triple("speakr", "speaker", 2),
        Triple("runeward speaker", "runeward speakr", 2), Triple("kitten", "kitte", 2), Triple("abcdef", "abdcef", 2), Triple("abcdef", "zzzzzz", 2),
        Triple("short", "muchlongerstring", 2), Triple("", "abc", 5), Triple("abc", "", 5), Triple("", "", 2), Triple("", "abc", 2),
        Triple("abc", "xyz", -1), Triple("abc", "abc", -1), Triple("", "", -7), Triple("abc", "abd", 0), Triple("abc", "abc", 0),
        Triple("ab", "ba", 1), Triple("ab", "ba", 2), Triple("abcd", "dcba", 3), Triple("abcd", "dcba", 4), Triple("kitten", "sitting", 3),
        Triple("kitten", "sitting", 2), Triple("\ud83d\ude00", "x", 1), Triple("\ud83d\ude00", "x", 2), Triple("\ud83d\ude00", "\ud83d\ude01", 1),
        Triple("\u00e9", "e", 1), Triple("e\u0301", "\u00e9", 2), Triple("\u00e9lan", "elan", 1), Triple("abcdefgh", "abcdefgh", 1000),
        Triple("abcdefgh", "hgfedcba", 1000), Triple("abc", "xyz", 2147483647), Triple("abc", "abc", 2147483647), Triple("", "abc", 2147483647),
        Triple("abc", "abd", 2147483646), Triple("a", "b", 2147483646),
    )

    private class Scored(val name: String, val query: String, val tokens: List<String>)

    /** Names already normalised, each against a query in its words: every tier, and both lengths that decide the typo budget. */
    private val scored = listOf(
        Scored("anything", "", emptyList()), Scored("", "", emptyList()), Scored("", "abcd", listOf("abcd")),
        Scored("lumen archer", "lumen archer", listOf("lumen", "archer")), Scored("lumen archer girl", "lumen archer", listOf("lumen", "archer")),
        Scored("orvek bow sovereign", "bow", listOf("bow")), Scored("orvek bow sovereign", "vek bow", listOf("vek", "bow")),
        Scored("orvek bow sovereign", "sov orv", listOf("sov", "orv")), Scored("orvek bow sovereign", "sov xyz", listOf("sov", "xyz")),
        Scored("orvek bow sovereign", "xyz", listOf("xyz")), Scored("orvek bow sovereign", "orvak", listOf("orvak")),
        Scored("orvek bow sovereign", "sovreign", listOf("sovreign")), Scored("orvek bow sovereign", "sovrein", listOf("sovrein")),
        Scored("orvek bow sovereign", "suvreign", listOf("suvreign")), Scored("orve stone", "orvek", listOf("orvek")),
        Scored("orve stone", "orvekk", listOf("orvekk")), Scored("runeward speaker", "runeward speakr", listOf("runeward", "speakr")),
        Scored("runeward speaker", "runeward spekr", listOf("runeward", "spekr")), Scored("runeward bow speaker", "runewar speakr", listOf("runewar", "speakr")),
        Scored("runeward bow speaker", "runewarx bo", listOf("runewarx", "bo")), Scored("runeward bow speaker", "runewarx bx", listOf("runewarx", "bx")),
        Scored("runeward bow speaker", "rnuewarx speakr", listOf("rnuewarx", "speakr")), Scored("lumen archer", "lumen archr", listOf("lumen", "archr")),
        Scored("lumen archer", "lumon archr", listOf("lumon", "archr")), Scored("abcd", "abce", listOf("abce")), Scored("abc", "abd", listOf("abd")),
        Scored("abcdefgh", "abcdefxy", listOf("abcdefxy")), Scored("abcdefg", "abcdexy", listOf("abcdexy")), Scored("\u00e9\u00e9x", "\u00e9\u00e9l", listOf("\u00e9\u00e9l")),
        Scored("\u00e9lanvxx", "\u00e9lanvit", listOf("\u00e9lanvit")), Scored("\u00e9lanvixx", "\u00e9lanvita", listOf("\u00e9lanvita")),
        Scored("x\ud83d\ude00", "x\ud83d\ude01", listOf("x\ud83d\ude01")), Scored("abcd efgh", "abcd efgx", emptyList()),
        Scored("abcd efgh", "efgx", listOf("efgx", "abcd")), Scored("tide lord", "tid lord", listOf("tid", "lord")), Scored("tide lord", "tde lrd", listOf("tde", "lrd")),
        Scored("a b c", "a b c d", listOf("a", "b", "c", "d")), Scored("wisp", "wisps", listOf("wisps")), Scored("wisp ember", "wisp emb", listOf("wisp", "emb")),
    )

    /** Names and queries for the sweep, every pair scored and the answers digested. */
    private val sweepNames = listOf(
        "ember petal wisp", "ember petal lantern", "orvek bow sovereign", "q q q tide lord", "lumen archer", "lumen archer girl", "runeward speaker",
        "bright vital \u00e9lan", "cold vital engine", "dawn and dusk rite", "pot of quiet", "star gazer", "ash fall cinder", "",
    )
    private val sweepQueries = listOf(
        "", "e", "em", "emb", "embe", "ember", "petal wisp", "wisp petal", "wsip", "embr petal", "lumen", "lumen archer", "lumen archr", "archer lumen",
        "orvak", "sovreign", "runeward speakr", "runewad speakr", "q q", "tide", "tid lord", "vital", "vitl", "elan", "\u00e9lan", "dusk rite", "dawn dsk",
        "pot of quite", "zzzz", "star gazr", "ash fall", "ashfall", "cinder ash",
    )

    private fun distanceAnswer(a: String, b: String, max: Int): JsonObject = ParityJson.outcome { JsonPrimitive(TextMatching.editDistanceAtMost(a, b, max)) }

    private fun tokensOf(query: String): List<String> = query.split(' ').filter { it.isNotEmpty() }

    /** The cases the `text-matching` lane gains for the fuzzy half: the distance and the score. */
    fun fuzzyCases(): List<ParityCase> = buildList {
        distances.forEachIndexed { i, (a, b, max) ->
            add(ParityCase("distance ${i + 1}", buildJsonObject { put("op", "distance"); put("a", a); put("b", b); put("max", max) }, distanceAnswer(a, b, max)))
        }
        listOf(-1, 0, 1, 2, 3, 5).forEach { max ->
            val lines = StringBuilder()
            var total = 0L
            distanceWords.forEach { a -> distanceWords.forEach { b -> val d = TextMatching.editDistanceAtMost(a, b, max); total += d; lines.append(d).append('\n') } }
            add(ParityCase("distance sweep $max", buildJsonObject {
                put("op", "distanceSweep"); put("max", max); put("words", buildJsonArray { distanceWords.forEach { add(it) } })
            }, buildJsonObject { put("total", total); put("sha256", ParityJson.sha256(lines.toString().encodeToByteArray())) }))
        }
        scored.forEachIndexed { i, s ->
            add(ParityCase("score ${i + 1}", buildJsonObject {
                put("op", "score"); put("name", s.name); put("query", s.query); put("tokens", buildJsonArray { s.tokens.forEach { add(it) } })
            }, buildJsonObject { put("score", nullable(TextMatching.score(s.name, s.query, s.tokens))) }))
        }
        val lines = StringBuilder()
        var hits = 0
        sweepNames.forEach { name ->
            sweepQueries.forEach { query ->
                val score = TextMatching.score(name, query, tokensOf(query))
                if (score != null) hits++
                lines.append(score ?: "-").append('\n')
            }
        }
        add(ParityCase("score sweep", buildJsonObject {
            put("op", "scoreSweep"); put("names", buildJsonArray { sweepNames.forEach { add(it) } }); put("queries", buildJsonArray { sweepQueries.forEach { add(it) } })
        }, buildJsonObject { put("hits", hits); put("sha256", ParityJson.sha256(lines.toString().encodeToByteArray())) }))
    }

    // ---------------------------------------------------------------------------------------------------------
    // SearchQuery (core/search/SearchQuery.kt): what was typed, taken apart once.
    // ---------------------------------------------------------------------------------------------------------

    private val queries = listOf(
        "", "   ", "light and dark", "light and dark ", "dragon \"light and darkness\" ", "\"light and dark", "dragon \"light and darkness\" rit",
        "text:ritual summon ", "effect:ritual summon ", "e:ritual", "t:ritual", "name:ash", "n:ash", "TEXT:Ritual", "Effect:x", "NAME:x", "N:x", "E:x", "T:x",
        "  text:  ritual", "summon text:thing", "text:", "e:", "name:", "eff:x", "effect :x", "\ttext:x", "\u001ctext:x", "\u0085text:x", "\u00a0text:x",
        "\u3000name:x", "name:name:x", "t:effect:x", "a \"b\" c \"d e\"", "\"\"", "\"", "\"abc\"def", "abc\"", "\"abc\" def", "word.", "word!", "word\ud83d\ude00",
        "word\u00b2", "word\u0130", "x\u0660", "long longer longest a", "bb aa cc dd ", "\u00e9 ab ", "ab \u00e9 ", "\u03a3\u0391\u03a3 test", "text:\"quoted phrase\"",
        "!!!", "a!!!b", "\"a\" \"b\" \"c\"", "one two three four", "Q/Q/Q", "a-b-c", "it's", "  \"  spaced  out  \"  x", "x\"y\"z", "\ud835\udc00bc", "bc\ud835\udc00",
    )

    private fun queryJson(q: SearchQuery) = buildJsonObject {
        put("normalized", q.normalized)
        put("tokens", buildJsonArray { q.tokens.forEach { add(it) } })
        put("phrases", buildJsonArray { q.phrases.forEach { add(it) } })
        put("words", buildJsonArray { q.words.forEach { add(it) } })
        put("partial", nullable(q.partial))
        put("scope", nullable(q.scope?.name))
        put("isEmpty", q.isEmpty)
        put("termCount", q.termCount)
    }

    private fun searchQuery() = ParityLane(
        "search-query", "com.kaiharimoto.mastertool.core.search.SearchQuery: parse, isEmpty, termCount; SearchScope",
        buildList {
            add(ParityCase("scopes", buildJsonObject { put("op", "scopes") }, buildJsonObject { put("names", buildJsonArray { SearchScope.entries.forEach { add(it.name) } }) }))
            (queries + ParityStir.texts("queries", queries, listOf("\"", "text:", "effect:", "name:", " ", ":", "-", "\u201c", "\u201d", "ritual"))).forEachIndexed { i, raw -> add(ParityCase("parse ${i + 1}", buildJsonObject { put("op", "parse"); put("raw", raw) }, queryJson(SearchQuery.parse(raw)))) }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // EffectMatching (core/search/EffectMatching.kt): the printed text, read without an index.
    // ---------------------------------------------------------------------------------------------------------

    private class Run(val text: String, val needle: String, val prefix: Boolean)

    private val runs = listOf(
        Run("Ritual Summon", "ritual", false), Run("Rituals Summon", "ritual", false), Run("Rituals Summon", "ritual", true),
        Run("add \"Dawn and Dusk Rite\" from", "dawn and dusk rite", false), Run("DAWN \u2014 AND", "dawn and", false), Run("dawnand dusk", "dawn and", false),
        Run("Duskness", "ness", false), Run("Duskness and dawn", "and", false), Run("", "x", false), Run("abc", "", false), Run("abc", "", true),
        Run("abc", " abc", false), Run("a  b", "a b", false), Run("a b", "a  b", false), Run("a b", "a b ", false), Run("a b!", "a b ", false),
        Run("a b!c", "a b ", false), Run("a b!c", "a b ", true), Run("ABC", "ABC", false), Run("ABC", "abc", false), Run("\u0130stanbul", "istanbul", false),
        Run("\u0130stanbul", "i\u0307stanbul", false), Run("\u212aey", "key", false), Run("\u00b2x", "x", false), Run("\ud835\udc00bc", "bc", false),
        Run("abc\ud835\udc00", "abc", false), Run("x\u0301y", "y", false), Run("x\u0345y", "y", false), Run("x\u0345y", "x", false),
        Run("\u03a3\u0391\u03a3", "\u03c3\u03b1\u03c3", false), Run("\u03a3\u0391\u03a3", "\u03c3\u03b1\u03c2", false), Run("ab-cd", "ab cd", false),
        Run("ab_cd", "ab cd", false), Run("x1y", "1y", false), Run("x 1y", "1y", false), Run("\uff21\uff22", "\uff41\uff42", false),
        Run("dawn and dusk rite", "dawn and du", true), Run("dawn and dusk rite", "dawn and du", false), Run("abc abd", "abd", false),
        Run("ababc", "abc", false), Run("ab abc", "abc", false), Run("abab abc", "ab abc", false), Run("one, two", "one two", false),
        Run("one,", "one ", true), Run("one ", "one", false), Run("\u00e9t\u00e9", "\u00e9t\u00e9", false), Run("\u00c9T\u00c9", "\u00e9t\u00e9", false),
        Run("a\ud83d\ude00b", "a b", false), Run("caf\u00e9s", "caf\u00e9", true), Run("x", "x", false), Run("xy", "x", false), Run("yx", "x", false),
    )

    private class Asked(val text: String, val query: String)

    private val asked = listOf(
        Asked("Draw 2 cards.", "dr"), Asked("Draw 2 cards.", "dra"), Asked("Draw 2 cards.", "dra "), Asked("", "anything"),
        Asked("You can add 1 \"Dawn and Dusk Rite\" from your Deck", "dawn and dusk rite"), Asked("You can add 1 \"Dawn and Dusk Rite\" from your Deck", "dawn and dusk ri"),
        Asked("you can banish 1 DAWN and 1 DUSK monster", "dawn and dusk "), Asked("you can banish 1 DAWN and 1 DUSK monster", "\"dawn and dusk\""),
        Asked("you can banish 1 DAWN and 1 DUSK monster", "\"dawn and\" dusk"), Asked("you can banish 1 DAWN and 1 DUSK monster", "\"dawn and\" dus"),
        Asked("you can banish 1 DAWN and 1 DUSK monster", "dusk dawn"), Asked("you can banish 1 DAWN and 1 DUSK monster", "dusk daw"),
        Asked("Ritual Summon", "rit"), Asked("Ritual Summon", "rit "), Asked("abc", "ab"), Asked("\u00c9bx", "\u00e9b"), Asked("\u00c9bc", "\u00e9bc"),
        Asked("one two three", "three one"), Asked("one two three", "three tw"), Asked("one two three", "three tw "), Asked("one two three", "\"two one\" three"),
        Asked("one two three", "\"two three\" one"), Asked("one two three", "\"two three\" four"), Asked("one two three", "tw thr"), Asked("one two three", "one tw xx"),
        Asked("one two three", "text:one three"), Asked("one two three", "  "), Asked("one two three", "!!"), Asked("one two three", "a!b"),
        Asked("one two three", "\"one two"), Asked("ab cd", "ab c"), Asked("ab cd", "a cd"),
    )

    private fun effectMatching() = ParityLane(
        "effect-matching", "com.kaiharimoto.mastertool.core.search.EffectMatching: containsRun, score, PHRASE, TERMS, MIN_LENGTH",
        buildList {
            add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                put("PHRASE", EffectMatching.PHRASE); put("TERMS", EffectMatching.TERMS); put("MIN_LENGTH", EffectMatching.MIN_LENGTH)
            }))
            val needles = ParityStir.texts("needles", runs.map { it.needle } + runs.map { it.text }, listOf(" ", "-", "\u0130", "a", "b", "ab", "\u00e9", "s", "\""))
            (runs + needles.mapIndexed { i, n -> Run(runs[i % runs.size].text + " " + n.uppercase(), n.lowercase(), i % 2 == 0) }).forEachIndexed { i, r ->
                add(ParityCase("run ${i + 1}", buildJsonObject { put("op", "run"); put("text", r.text); put("needle", r.needle); put("prefix", r.prefix) },
                    buildJsonObject { put("contains", EffectMatching.containsRun(r.text, r.needle, r.prefix)) }))
            }
            asked.forEachIndexed { i, a ->
                add(ParityCase("score ${i + 1}", buildJsonObject { put("op", "score"); put("text", a.text); put("query", a.query) },
                    buildJsonObject { put("score", nullable(EffectMatching.score(a.text, SearchQuery.parse(a.query)))) }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // EffectKinds (core/search/EffectKinds.kt): what a card does, read off its text by java.util.regex.
    // ---------------------------------------------------------------------------------------------------------

    private const val MONSTER = "Effect Monster"
    private const val TRAP = "Trap Card"
    private const val SPELL = "Spell Card"

    private val ascii140 = " ".repeat(140)
    private val astral = "\ud83d\ude00"

    /** Texts and the kind of card they are printed on: every pattern's edges, and the JDK's word boundary. */
    private val kindTexts: List<Pair<String, String>> = listOf(
        MONSTER to "Add 1 card from your Deck to your hand.",
        MONSTER to "Adds 1 card from your Deck to your hand.",
        MONSTER to "add 1 card from your deck or GY to your hand",
        MONSTER to "add 1 card from your Deck or banishment to your hand",
        MONSTER to "add 1 card from your Deck and/or GY to your hand",
        MONSTER to "add 1 card from your Decks to your hand",
        MONSTER to "add 1 card. from your Deck to your hand",
        MONSTER to "add\n1 card from your\nDeck to your hand",
        MONSTER to "add\n1 card\rfrom your Deck\u2028to your hand",
        MONSTER to "add$ascii140" + "from your Deck to your hand",
        MONSTER to "add$ascii140 " + "from your Deck to your hand",
        MONSTER to "add " + astral.repeat(69) + " from your Deck to your hand",
        MONSTER to "add " + astral.repeat(70) + " from your Deck to your hand",
        MONSTER to "add " + "\u0130".repeat(69) + " from your Deck to your hand",
        MONSTER to "add " + "\u0130".repeat(70) + " from your Deck to your hand",
        MONSTER to "add 1 card from your Deck" + " ".repeat(40) + "to your hand",
        MONSTER to "add 1 card from your Deck" + " ".repeat(41) + "to your hand",
        MONSTER to "\u00e9add 1 card from your Deck to your hand",
        MONSTER to "xadd 1 card from your Deck to your hand",
        MONSTER to "add\u0301 1 card from your Deck to your hand",
        MONSTER to "x\u0301add 1 card from your Deck to your hand",
        MONSTER to " \u0301add 1 card from your Deck to your hand",
        MONSTER to "\u0301add 1 card from your Deck to your hand",
        MONSTER to "\u00e9\u0301add 1 card from your Deck to your hand",
        MONSTER to "$astral\u0301add 1 card from your Deck to your hand",
        MONSTER to "\ud835\udc00\u0301add 1 card from your Deck to your hand",
        MONSTER to "\ud834\udd67add 1 card from your Deck to your hand",
        MONSTER to "x\ud834\udd67add 1 card from your Deck to your hand",
        MONSTER to "\u00e9\ud834\udd67add 1 card from your Deck to your hand",
        MONSTER to "\u0130add 1 card from your Deck to your hand",
        MONSTER to "add_ 1 card from your Deck to your hand",
        MONSTER to "add 1 card from your Deck to your hand\u0301",
        MONSTER to "Draw 2 cards.", MONSTER to "draws a card", MONSTER to "draw cards", MONSTER to "draw one", MONSTER to "Draw three",
        MONSTER to "draw \uff15", MONSTER to "draw \u0665", MONSTER to "draw\u00a0one", MONSTER to "withdraw 1", MONSTER to "draw  2", MONSTER to "drawn 2", MONSTER to "draws 2",
        MONSTER to "Send this card to the GY.", MONSTER to "sent to the GY", MONSTER to "send it to the gyre", MONSTER to "sends 1 card to the GY",
        MONSTER to "send" + " ".repeat(120) + "to the GY", MONSTER to "send" + " ".repeat(121) + "to the GY",
        MONSTER to "Return it to the hand.", MONSTER to "return it to the hands", MONSTER to "return it to the handsome", MONSTER to "return it to the owner's hand",
        MONSTER to "return them to the owners' hands", MONSTER to "returned to the hand", MONSTER to "return it to the deck",
        MONSTER to "Set 1 Spell/Trap directly from your Deck.", MONSTER to "set a trap from your GY", MONSTER to "reset 1 card from your hand",
        MONSTER to "set one " + "x".repeat(60) + "spell from your Deck", MONSTER to "set one " + "x".repeat(61) + "spell from your Deck",
        MONSTER to "set 7 " + "x".repeat(60) + "trap from your GY", MONSTER to "set \u0663 " + "x".repeat(59) + "card from your hand",
        MONSTER to "set \u0663 " + "x".repeat(58) + "card from your hand", MONSTER to "set 1 card xfrom your Deck", MONSTER to "set 1 card" + " ".repeat(60) + "from your Deck",
        MONSTER to "set 1 card" + " ".repeat(61) + "from your Deck", MONSTER to "set 1 card from your field",
        MONSTER to "Gain 1000 LP.", MONSTER to "gains LP", MONSTER to "regain 500 LP", MONSTER to "gain 500 LPs", MONSTER to "gain 500 aLP",
        MONSTER to "gain" + " ".repeat(31) + "LP", MONSTER to "gain" + " ".repeat(32) + "LP",
        MONSTER to "Inflict 500 damage to your opponent.", MONSTER to "inflicts damage to each player", MONSTER to "inflict damage to both players", MONSTER to "inflict damage to you",
        MONSTER to "Cannot be destroyed by battle.", MONSTER to "cannot be targeted", MONSTER to "Unaffected by other cards' effects.", MONSTER to "cannot be Tributed",
        MONSTER to "cannot be banished", MONSTER to "cannot be destroyed, destroy 1 card", MONSTER to "cannot be banished; banish 1 card",
        MONSTER to "Neither player can Special Summon.", MONSTER to "neither player can target this card", MONSTER to "neither player can targets",
        MONSTER to "Your opponent cannot activate cards or effects in response to this effect's activation.", MONSTER to "your opponent cannot activate cards. in response",
        MONSTER to "neither player can", MONSTER to "neither player cannot", MONSTER to "both players cannot attack", MONSTER to "your opponent cannot\ttarget",
        MONSTER to "neither player can\u00a0target", MONSTER to "neither player can  target", MONSTER to "neither player can\ntarget it",
        MONSTER to "your opponent cannot activate" + " ".repeat(80) + "in response", MONSTER to "your opponent cannot activate" + " ".repeat(81) + "in response",
        MONSTER to "This card's summon cannot be negated.", MONSTER to "can't be negated", MONSTER to "can not be negated", MONSTER to "cannot be negated, negate the effect",
        MONSTER to "nega cannot be negatedte", MONSTER to "negated",
        MONSTER to "Must be Special Summoned by its own effect.", MONSTER to "must first be special summoned", MONSTER to "can only be special summoned once",
        MONSTER to "can be special summoned", MONSTER to "Cannot be Special Summoned.", MONSTER to "cannot special summoned", MONSTER to "Special Summoned",
        MONSTER to "special cannot be special summoned summon", MONSTER to "must be special summoned. Special Summon 1 monster",
        MONSTER to "Create 1 Token.", MONSTER to "Destroy all cards.",
        MONSTER to "(Quick Effect): You can discard this card; negate it.", MONSTER to "Quick Effect: send this card from your hand to the GY",
        MONSTER to "Quick Effect: banish this card from your hand", MONSTER to "Quick Effect: reveal this card in your hand",
        MONSTER to "Quick Effect: special summon this card from your hand", MONSTER to "Quick Effect: discard 1 card", MONSTER to "discard this card",
        TRAP to "While your field is empty, you can activate this card from your hand.", TRAP to "(Quick Effect): You can discard this card",
        SPELL to "You can activate this card from your hand.", SPELL to "(Quick Effect): You can discard this card", "Token" to "(Quick Effect): You can discard this card",
        MONSTER to "\u0391\u03a3 add 1 card from your Deck to your hand", MONSTER to "ADD 1 CARD FROM YOUR DECK TO YOUR HAND", MONSTER to "\u212aill the Token",
        MONSTER to "Your opponent cannot target; neither player can activate", SPELL to "",
    )

    private fun effectKinds() = ParityLane(
        "effect-kinds", "com.kaiharimoto.mastertool.core.search.EffectKinds: of, hasAll; EffectKind",
        buildList {
            add(ParityCase("kinds", buildJsonObject { put("op", "kinds") }, buildJsonObject {
                put("kinds", buildJsonArray { EffectKind.entries.forEach { add(buildJsonArray { add(it.name); add(it.label) }) } })
            }))
            (kindTexts + ParityStir.texts("effects", kindTexts.map { it.second }, listOf("add 1 ", "from your Deck to your hand", "Special Summon", "destroy", "banish", "draw 2 cards", "negate", "(Quick Effect)", "GY", "opponent", "cannot be", ". ", ": ", "; ", "gain ", "ATK", "return it to the hand", "discard", "send ", "Set 1 ", "once per turn", "target")).mapIndexed { i, t -> kindTexts[i % kindTexts.size].first to t }).forEachIndexed { i, (type, text) ->
                val card = Card(CardId(i + 1), "Made-up ${i + 1}", type, "effect", text)
                add(ParityCase("text ${i + 1}", buildJsonObject { put("op", "of"); put("type", type); put("text", text) },
                    buildJsonObject { put("kinds", buildJsonArray { EffectKinds.of(card).forEach { add(it.name) } }) }))
            }
            listOf(
                Triple(MONSTER, "", emptyList()), Triple(MONSTER, "Draw 1 card.", emptyList()), Triple(MONSTER, "", listOf(EffectKind.DRAW)),
                Triple(MONSTER, "Draw 1 card. Destroy 1 card.", listOf(EffectKind.DRAW, EffectKind.DESTROY)),
                Triple(MONSTER, "Draw 1 card. Destroy 1 card.", listOf(EffectKind.DRAW, EffectKind.BANISH)),
                Triple(TRAP, "You can activate this card from your hand. Negate it.", listOf(EffectKind.HAND_TRAP, EffectKind.NEGATE)),
                Triple(MONSTER, "You can activate this card from your hand. Negate it.", listOf(EffectKind.HAND_TRAP, EffectKind.NEGATE)),
                Triple(MONSTER, "Neither player can target this card.", listOf(EffectKind.PROTECTION)),
                Triple(MONSTER, "Neither player can target this card.", listOf(EffectKind.FLOODGATE, EffectKind.PROTECTION)),
            ).forEachIndexed { i, (type, text, kinds) ->
                val card = Card(CardId(i + 1), "Made-up ${i + 1}", type, "effect", text)
                add(ParityCase("hasAll ${i + 1}", buildJsonObject {
                    put("op", "hasAll"); put("type", type); put("text", text); put("kinds", buildJsonArray { kinds.forEach { add(it.name) } })
                }, buildJsonObject { put("hasAll", EffectKinds.hasAll(card, kinds.toSet())) }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // CardFilter (core/search/CardFilter.kt): which cards a filter lets through, and in what order.
    // ---------------------------------------------------------------------------------------------------------

    private val filters = listOf(
        """{}""", """{"categories":["MONSTER"]}""", """{"categories":["SPELL","TRAP"]}""", """{"categories":["OTHER"]}""",
        """{"attributes":["DARK","LIGHT"]}""", """{"attributes":["UNKNOWN"]}""", """{"races":["Zombie"]}""", """{"races":["Normal"]}""",
        """{"properties":["Quick-Play"]}""", """{"properties":["Normal"]}""", """{"races":["Rock"],"properties":["Quick-Play"]}""",
        """{"races":["Fiend"],"properties":["Fiend"]}""", """{"properties":["Fiend"]}""", """{"levels":[4]}""", """{"levels":[3,8]}""", """{"levels":[0,-2147483648]}""",
        """{"archetypes":["Ember Petal"]}""", """{"archetypes":["ember petal"]}""", """{"archetypes":["  "]}""",
        """{"banStatuses":["LIMITED"]}""", """{"banStatuses":["FORBIDDEN","SEMI_LIMITED"],"format":"OCG"}""", """{"banStatuses":["UNLIMITED"],"banSource":"listed"}""",
        """{"banStatuses":["FORBIDDEN"],"banSource":"listed"}""", """{"banStatuses":["FORBIDDEN"],"banSource":"none"}""",
        """{"banStatuses":["SEMI_LIMITED"],"banSource":"current OCG"}""", """{"banStatuses":["FORBIDDEN"],"rules":"listed"}""",
        """{"atkRange":[0,1500]}""", """{"atkRange":[2400,2400]}""", """{"atkRange":[5,1]}""", """{"defRange":[0,1000]}""",
        """{"defRange":[-2147483648,2147483647]}""", """{"atkRange":[1000,2000],"defRange":[1000,1000]}""",
        """{"extraDeckOnly":true}""", """{"extraDeckOnly":false}""",
        """{"frames":["NORMAL"]}""", """{"frames":["EFFECT"]}""", """{"frames":["RITUAL"]}""", """{"frames":["FUSION"]}""", """{"frames":["SYNCHRO"]}""",
        """{"frames":["XYZ"]}""", """{"frames":["PENDULUM"]}""", """{"frames":["LINK"]}""", """{"frames":["LINK","RITUAL"]}""",
        """{"abilities":["TUNER"]}""", """{"abilities":["FLIP"]}""", """{"abilities":["GEMINI"]}""", """{"abilities":["SPIRIT"]}""", """{"abilities":["TOON"]}""",
        """{"abilities":["UNION"]}""", """{"abilities":["TUNER","FLIP"]}""",
        """{"linkRatings":[3]}""", """{"linkRatings":[3,4]}""", """{"scales":[8]}""", """{"scales":[1,2]}""",
        """{"linkArrows":["Top","Bottom-Left"]}""", """{"linkArrows":["Bottom"]}""", """{"linkArrows":["Left"]}""", """{"linkArrows":["top"]}""",
        """{"effects":["DRAW"]}""", """{"effects":["DRAW","SPECIAL_SUMMON"]}""", """{"effects":["NEGATE"]}""", """{"effects":["HAND_TRAP"]}""",
        """{"effects":["FLOODGATE"]}""", """{"effects":["PROTECTION","SEARCH"]}""", """{"effects":["SEARCH"]}""",
        """{"onlyIds":[10001,10025,99999]}""", """{"onlyIds":[]}""", """{"onlyIds":[10106]}""",
        """{"points":[0,20]}""", """{"points":[100,100]}""", """{"points":[1,0]}""",
        """{"notYetInTcg":true,"today":"2026-12-15"}""", """{"notYetInTcg":true}""", """{"notYetInTcg":true,"today":"2026-12-20"}""", """{"notYetInTcg":true,"today":"2026-12-19"}""",
        """{"releasedAfter":"2021-05-01"}""", """{"releasedAfter":"2021-05-02"}""", """{"releasedAfter":"2020-01-01","format":"OCG"}""",
        """{"releasedAfter":"2020-01-01","format":"OCG","rules":"Genesys OCG"}""", """{"releasedAfter":"2020-01-01","format":"OCG","rules":"OCG"}""",
        """{"releasedAfter":""}""",
        """{"legalOnly":true,"rules":"TCG","today":"2026-12-15"}""", """{"legalOnly":true}""", """{"legalOnly":true,"format":"OCG"}""",
        """{"legalOnly":true,"rules":"Genesys","today":"2026-12-15"}""", """{"legalOnly":true,"rules":"TCG then","today":"2026-12-15"}""",
        """{"legalOnly":true,"rules":"listed","today":"2026-12-15"}""", """{"legalOnly":true,"format":"OCG","today":"2026-08-01"}""",
        """{"legalOnly":true,"format":"OCG","today":"2026-07-31"}""",
        """{"categories":["MONSTER"],"attributes":["DARK"],"levels":[4]}""", """{"categories":["MONSTER"],"extraDeckOnly":false,"atkRange":[1500,3000],"effects":["DESTROY"]}""",
        """{"sort":"ATK","reverse":true,"ranked":[10002,10001]}""", """{"legalOnly":false,"notYetInTcg":false,"onlyIds":null,"extraDeckOnly":null}""",
    )

    private fun facetsJson(f: CardFilter) = buildJsonObject { put("activeFacetCount", f.activeFacetCount); put("isActive", f.isActive) }

    private fun clearedJson(f: CardFilter) = buildJsonObject {
        put("activeFacetCount", f.activeFacetCount); put("format", f.format.name); put("sort", f.sort.name); put("reverse", f.reverse)
        put("onlyIds", f.onlyIds?.let { s -> buildJsonArray { s.sorted().forEach { add(it) } } } ?: JsonNull)
        put("today", f.today); put("ranked", f.ranked?.let { r -> buildJsonArray { r.forEach { add(it) } } } ?: JsonNull)
        put("banSource", f.banSource != null); put("rules", f.rules != null)
        put("matches", ids(main.filter(f::matches)))
    }

    private val orders: List<List<Int>> = listOf(
        main.map { it.id.value },
        main.map { it.id.value }.reversed(),
        listOf(10017, 10019, 10018, 10010, 10014, 10022, 10035, 10045, 10021, 10037, 10038, 10007, 10039, 10044, 10040, 10041, 10004, 10020),
    )

    private fun cardFilter() = ParityLane(
        "card-filter", "com.kaiharimoto.mastertool.core.search.CardFilter: matches, activeFacetCount, isActive, cleared, releaseDate, newest, ofType; " +
            "MonsterFrame, MonsterAbility, CardSort.apply, CardProperties, LINK_ARROWS",
        buildList {
            add(ParityCase("pool main", buildJsonObject { put("op", "pool"); put("pool", "main") }, buildJsonObject {
                put("cards", main.size); put("sha256", ParityJson.sha256(main.joinToString("\n", transform = ::cardLine).encodeToByteArray()))
            }))
            add(ParityCase("pool many", buildJsonObject { put("op", "pool"); put("pool", "many") }, buildJsonObject {
                put("cards", many.size); put("sha256", ParityJson.sha256(many.joinToString("\n", transform = ::cardLine).encodeToByteArray()))
            }))
            add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                put("frames", buildJsonArray { MonsterFrame.entries.forEach { add(buildJsonArray { add(it.name); add(it.label) }) } })
                put("abilities", buildJsonArray { MonsterAbility.entries.forEach { add(buildJsonArray { add(it.name); add(it.label) }) } })
                put("sorts", buildJsonArray { CardSort.entries.forEach { add(buildJsonArray { add(it.name); add(it.label) }) } })
                put("spell", buildJsonArray { CardProperties.SPELL.forEach { add(it) } }); put("trap", buildJsonArray { CardProperties.TRAP.forEach { add(it) } })
                put("all", buildJsonArray { CardProperties.ALL.forEach { add(it) } }); put("linkArrows", buildJsonArray { LINK_ARROWS.forEach { add(it) } })
                put("none", facetsJson(CardFilter.NONE))
            }))
            filters.forEachIndexed { i, text ->
                val f = filterOf(obj(text))
                add(ParityCase("filter ${i + 1}", buildJsonObject { put("op", "matches"); put("filter", obj(text)) }, buildJsonObject {
                    put("matches", ids(main.filter(f::matches))); put("facets", facetsJson(f))
                }))
            }
            listOf(
                """{"categories":["MONSTER"],"effects":["DRAW"],"sort":"NAME","reverse":true,"onlyIds":[10001,10017],"banSource":"listed","rules":"Genesys","today":"2026-12-15","legalOnly":true,"points":[0,9],"releasedAfter":"2001-01-01","notYetInTcg":true,"ranked":[10017,10001],"format":"OCG"}""",
                """{"atkRange":[0,1],"frames":["LINK"],"abilities":["TUNER"],"properties":["Field"],"linkRatings":[1],"scales":[2],"linkArrows":["Top"],"extraDeckOnly":true,"levels":[4],"archetypes":["x"],"banStatuses":["LIMITED"],"races":["Zombie"],"attributes":["FIRE"],"defRange":[0,0]}""",
                """{}""",
            ).forEachIndexed { i, text ->
                val f = filterOf(obj(text))
                add(ParityCase("cleared ${i + 1}", buildJsonObject { put("op", "cleared"); put("filter", obj(text)) }, buildJsonObject {
                    put("before", facetsJson(f)); put("cleared", clearedJson(f.cleared()))
                }))
            }
            add(ParityCase("of type", buildJsonObject { put("op", "ofType") }, buildJsonObject {
                put("types", buildJsonArray {
                    main.forEach { c -> val f = CardFilter.ofType(c, Format.OCG); add(buildJsonArray { add(c.id.value); add(f.races.joinToString()); add(f.properties.joinToString()); add(f.format.name) }) }
                })
            }))
            orders.forEachIndexed { o, order ->
                val cards = order.map { id -> main.first { it.id.value == id } }
                CardSort.entries.forEach { sort ->
                    listOf(false, true).forEach { reverse ->
                        add(ParityCase("sort ${o + 1} ${sort.name} $reverse", buildJsonObject {
                            put("op", "sort"); put("sort", sort.name); put("reverse", reverse); put("ids", buildJsonArray { order.forEach { add(it) } })
                        }, buildJsonObject { put("ids", ids(sort.apply(cards, reverse))) }))
                    }
                }
            }
            listOf(
                """{}""", """{"format":"OCG"}""", """{"format":"OCG","rules":"Genesys OCG"}""", """{"format":"OCG","rules":"OCG"}""", """{"rules":"Genesys"}""",
            ).forEachIndexed { i, text ->
                val f = filterOf(obj(text))
                add(ParityCase("dates ${i + 1}", buildJsonObject { put("op", "dates"); put("filter", obj(text)) }, buildJsonObject {
                    put("dates", buildJsonArray { main.forEach { c -> add(buildJsonArray { add(c.id.value); add(nullable(f.releaseDate(c))); add(CardFilter.newest(c)) }) } })
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // CardIndex (core/search/CardIndex.kt): the pool, built once, and the ranked search over it.
    // ---------------------------------------------------------------------------------------------------------

    private class Search(val query: String, val filter: String = "{}", val scope: SearchScope = SearchScope.NAMES, val limit: Int = 120, val pool: String = "main", val cancelAfter: Int? = null)

    private val searches = listOf(
        Search(""), Search("", limit = 3), Search("", limit = 0), Search("", scope = SearchScope.ALL), Search("!!!"), Search("text:"), Search("text:", scope = SearchScope.NAMES),
        Search("lumen archer"), Search("lumen archer", limit = 1), Search("lumen"), Search("lumen", filter = """{"sort":"NAME"}"""),
        Search("lumen", filter = """{"sort":"NAME","reverse":true}"""), Search("lumen", filter = """{"sort":"DEF"}"""), Search("lumen", filter = """{"reverse":true}"""),
        Search("ash fall"), Search("ashfall"), Search("ash-fall cinder"), Search("tide"), Search("tide", scope = SearchScope.ALL), Search("tide", scope = SearchScope.TEXT),
        Search("vital"), Search("\u00e9lan"), Search("elan"), Search("star gazer"), Search("star"), Search("speaker"), Search("runeward speakr"), Search("orvak"),
        Search("wisp ember"), Search("q q q"), Search("Q/Q/Q"), Search("zzzzqqqq"), Search("dawn and dusk rite"), Search("dawn and dusk rite", scope = SearchScope.ALL),
        Search("dawn and dusk rite", scope = SearchScope.TEXT), Search("text:dawn and dusk rite"), Search("name:dawn and dusk rite", scope = SearchScope.TEXT),
        Search("e:dawn and dusk rite", scope = SearchScope.ALL), Search("\"dawn and dusk\"", scope = SearchScope.TEXT), Search("dawn and dusk ", scope = SearchScope.TEXT),
        Search("dawn dusk", scope = SearchScope.TEXT), Search("dawn and dusk ri", scope = SearchScope.TEXT), Search("hollow moon rite", scope = SearchScope.ALL),
        Search("rite", scope = SearchScope.ALL), Search("rite"), Search("rit", scope = SearchScope.ALL), Search("gy", scope = SearchScope.ALL),
        Search("special summon", scope = SearchScope.ALL), Search("special summon", scope = SearchScope.ALL, limit = 4),
        Search("special summon", scope = SearchScope.ALL, filter = """{"categories":["MONSTER"]}"""), Search("pot", filter = """{"categories":["MONSTER"]}"""),
        Search("quiet"), Search("quiet", filter = """{"sort":"NEWEST"}"""), Search("quiet", scope = SearchScope.ALL), Search("cinder", filter = """{"sort":"ATK"}"""),
        Search("ember"), Search("emberpetal"), Search("petal ember lan"), Search("gloam", filter = """{"legalOnly":true,"today":"2026-12-15"}"""),
        Search("", filter = """{"onlyIds":[10025,10001,10017,10002],"ranked":[10017,10002,10017,99]}"""),
        Search("", filter = """{"onlyIds":[10025,10001,10017,10002],"ranked":[10002]}"""),
        Search("", filter = """{"onlyIds":[10025,10001,10017,10002],"ranked":[]}"""),
        Search("", filter = """{"onlyIds":[10025,10001,10017,10002],"ranked":[10002],"sort":"ATK"}"""),
        Search("", filter = """{"onlyIds":[10025,10001,10017,10002],"ranked":[10002],"reverse":true}"""),
        Search("lumen", filter = """{"ranked":[10019,10018]}"""),
        Search("", filter = """{"categories":["SPELL"]}""", limit = 100), Search("", filter = """{"attributes":["FIRE"],"levels":[3]}"""),
        Search("", filter = """{"sort":"LEVEL"}"""), Search("", filter = """{"sort":"POINTS","reverse":true}""", limit = 10),
        Search("test", pool = "many", limit = 10), Search("test card 2", pool = "many", limit = 15), Search("test", pool = "many", limit = 10, cancelAfter = 0),
        Search("test", pool = "many", limit = 10, cancelAfter = 1), Search("test", pool = "many", limit = 10, cancelAfter = 2), Search("", pool = "many", limit = 5, cancelAfter = 0),
        Search("card 29", pool = "many", limit = 20), Search("tst card", pool = "many", limit = 5), Search("lumen", cancelAfter = 0), Search("lumen", cancelAfter = 1),
    )

    private fun cardIndex() = ParityLane(
        "card-index", "com.kaiharimoto.mastertool.core.search.CardIndex: build, byId, byName, races, archetypes, levels, size, search; SearchOutcome",
        buildList {
            listOf("main", "many").forEach { name ->
                val index = CardIndex.build(pool(name))
                add(ParityCase("build $name", buildJsonObject { put("op", "build"); put("pool", name) }, buildJsonObject {
                    put("size", index.size); put("races", buildJsonArray { index.races.forEach { add(it) } })
                    put("archetypes", buildJsonArray { index.archetypes.forEach { add(it) } }); put("levels", buildJsonArray { index.levels.forEach { add(it) } })
                }))
            }
            val index = CardIndex.build(main)
            val lookups = listOf(10001, 10006, 10106, 10020, 10120, 10150, 10034, 10035, 99999, 0, -1)
            add(ParityCase("byId main", buildJsonObject { put("op", "byId"); put("pool", "main"); put("ids", buildJsonArray { lookups.forEach { add(it) } }) },
                buildJsonObject { put("found", buildJsonArray { lookups.forEach { add(nullable(index.byId(CardId(it))?.id?.value)) } }) }))
            val names = listOf(
                "Lumen Archer", "lumen archer", "LUMEN-ARCHER", "Lumen Archer Girl", "Ash Fall Cinder", "ash-fall cinder", "bright vital \u00c9LAN", "Star Gazer", "star\ud83d\ude01gazer",
                "q q q tide lord", "Q / Q / Q Tide Lord", "", "!!!", "Lumen", "\u0130nkblot Tooner", "inkblot tooner",
            )
            add(ParityCase("byName main", buildJsonObject { put("op", "byName"); put("pool", "main"); put("names", buildJsonArray { names.forEach { add(it) } }) },
                buildJsonObject { put("found", buildJsonArray { names.forEach { add(nullable(index.byName(it)?.id?.value)) } }) }))
            add(ParityCase("empty", buildJsonObject { put("op", "empty") }, buildJsonObject {
                put("size", CardIndex.EMPTY.size); put("search", CardIndex.EMPTY.search("x").matchCount)
                put("outcome", buildJsonArray { add(SearchOutcome.EMPTY.cards.size); add(SearchOutcome.EMPTY.matchCount); add(SearchOutcome.EMPTY.effectMatchCount); add(SearchOutcome.EMPTY.truncated) })
            }))
            searches.forEachIndexed { i, s ->
                var asks = 0
                val built = if (s.pool == "main") index else CardIndex.build(pool(s.pool))
                val outcome = built.search(s.query, filterOf(obj(s.filter)), s.scope, s.limit) { val n = asks++; s.cancelAfter != null && n >= s.cancelAfter }
                add(ParityCase("search ${i + 1}", buildJsonObject {
                    put("op", "search"); put("pool", s.pool); put("query", s.query); put("filter", obj(s.filter)); put("scope", s.scope.name); put("limit", s.limit)
                    put("cancelAfter", nullable(s.cancelAfter))
                }, buildJsonObject {
                    put("cards", ids(outcome.cards)); put("matchCount", outcome.matchCount); put("effectMatchCount", outcome.effectMatchCount)
                    put("truncated", outcome.truncated); put("asked", asks)
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // CardLikeness (core/search/CardLikeness.kt): cards like these, under the rules in force.
    // ---------------------------------------------------------------------------------------------------------

    private val shingleTexts = listOf(
        "", "the a an", "Draw", "Draw 1", "draw 1 card", "Draw two cards now", "Add 1 card from your Deck to your hand.", "owner's hand, owners' hands",
        "\u0130nk the Engine", "\u212aEY RUNE speaker", "caf\u00e9 menu items", "x\u0301y z w", "A-B-C-D", "abc_def ghi jkl", "one two one two one two",
        "Ember Petal", "Hollow Moon Rite", "it's its it'", "\ud83d\ude00 smile at it now", "\u03a3\u0391\u03a3 \u03c3 word here", "1 2 3 4 5", "x" + "y".repeat(40) + " b c",
    )

    private fun likeness(a: Card, b: Card): JsonObject = ParityJson.double(CardLikeness.score(CardLikeness.profile(a), CardLikeness.profile(b)))

    private val pairs = listOf(
        10001 to 10002, 10002 to 10001, 10001 to 10001, 10001 to 10025, 10025 to 10039, 10025 to 10026, 10026 to 10025, 10027 to 10028, 10028 to 10029,
        10040 to 10041, 10041 to 10040, 10040 to 10040, 10042 to 10043, 10009 to 10024, 10024 to 10009, 10009 to 10021, 10017 to 10019, 10032 to 10012,
        10045 to 10035, 10045 to 10033, 10004 to 10020, 10044 to 10020, 10010 to 10011, 10033 to 10034, 10013 to 10015, 10037 to 10038,
    )

    private fun roomOf(o: JsonObject) = CardLikeness.Room(
        rules = o.text("rules")?.let(::rules), today = o.text("today") ?: "", pointsLeft = o.int("pointsLeft"),
        held = o["held"]?.jsonArray?.associate { CardId(it.jsonArray[0].jsonPrimitive.int) to it.jsonArray[1].jsonPrimitive.int } ?: emptyMap(),
    )

    /** An archetype and a text that does or does not name it, each text on a Spell of no archetype. */
    private val namings = listOf(
        "Quillfen" to "Send 1 \"Quillfen\" monster", "Quillfen" to "Send 1 quillfen monster", "Quillfen" to "\"Unquillfen\"", "Quillfen" to "\"Quillfen's Nest\"",
        "Ember Petal" to "1 \"Ember Petal\" monster", "Ember Petal" to "1 \"ember-petal Wisp\"", "Ember Petal" to "\"Ember\" and \"Petal\"", "Ember Petal" to "\"Petal\" Ember Petal \"Wisp\"",
        "Hollow Moon Rite" to "\"The Hollow Moon Rite\"", "Hollow Moon Rite" to "\"Hollow Moon\" Rite", "The Quiet" to "\"Pot of Quiet\"", "Quiet" to "an open \"Pot of Quiet",
        "\u2605" to "\"\u2605\" and \"\"", "\u0130nk" to "\"\u0130NK well\"", "\u00c9lan" to "\"\u00e9lan\"",
    )

    private val rooms = listOf(
        """{}""", """{"rules":"TCG","today":"2026-12-15"}""", """{"rules":"OCG","today":"2026-12-15"}""", """{"rules":"Genesys","today":"2026-12-15","pointsLeft":20}""",
        """{"rules":"Genesys","today":"2026-12-15","pointsLeft":0}""", """{"rules":"TCG","today":"2026-12-15","held":[[10002,3],[10017,1],[10025,1],[10001,1],[10022,-1],[10106,3]]}""",
        """{"rules":"listed","today":"2026-12-15","held":[[10025,1]]}""", """{"rules":"TCG then","today":"2026-12-15"}""", """{"pointsLeft":0,"held":[[10002,9]]}""",
    )

    private class Similar(val targets: List<Int>, val room: String = """{"rules":"TCG","today":"2026-12-15"}""", val limit: Int = 24, val floor: Double = 0.2)

    private val similars = listOf(
        Similar(listOf(10001)), Similar(listOf(10002)), Similar(listOf(10001, 10002)), Similar(listOf(10009)), Similar(listOf(10025)), Similar(listOf(10027)),
        Similar(listOf(10004)), Similar(emptyList()), Similar(listOf(10001), limit = 3), Similar(listOf(10001), limit = 0), Similar(listOf(10001), floor = 0.0),
        Similar(listOf(10001), floor = 0.5), Similar(listOf(10017), room = """{}"""), Similar(listOf(10006), room = """{}"""),
        Similar(listOf(10001, 10022, 10029), room = """{"rules":"Genesys","today":"2026-12-15","pointsLeft":20}"""),
        Similar(listOf(10033), room = """{"rules":"TCG","today":"2026-12-15","held":[[10034,3]]}"""), Similar(listOf(10040), floor = 0.0, room = """{}"""),
        Similar(listOf(10042), room = """{}"""),
    )

    private fun cardLikeness() = ParityLane(
        "card-likeness", "com.kaiharimoto.mastertool.core.search.CardLikeness: profile, score, shingles, similar, Room.admits, KINDS, FORM, STATS, ARCHETYPE, TEXT",
        buildList {
            add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                put("KINDS", ParityJson.double(CardLikeness.KINDS)); put("FORM", ParityJson.double(CardLikeness.FORM)); put("STATS", ParityJson.double(CardLikeness.STATS))
                put("ARCHETYPE", ParityJson.double(CardLikeness.ARCHETYPE)); put("TEXT", ParityJson.double(CardLikeness.TEXT))
            }))
            shingleTexts.forEachIndexed { i, text ->
                add(ParityCase("shingles ${i + 1}", buildJsonObject { put("op", "shingles"); put("text", text) }, buildJsonObject {
                    put("shingles", buildJsonArray { CardLikeness.shingles(text).sorted().forEach { add(it) } })
                }))
            }
            main.forEach { card ->
                val p = CardLikeness.profile(card)
                add(ParityCase("profile ${card.id.value}", buildJsonObject { put("op", "profile"); put("id", card.id.value) }, buildJsonObject {
                    put("kinds", buildJsonArray { p.kinds.forEach { add(it.name) } }); put("category", p.category.name); put("form", p.form); put("level", nullable(p.level))
                    put("attribute", nullable(p.attribute)); put("race", nullable(p.race)); put("archetype", nullable(p.archetype)); put("shingles", p.shingles.size); put("name", p.name)
                    put("quoted", buildJsonArray { p.quoted.forEach { add(it) } })
                }))
            }
            pairs.forEach { (a, b) ->
                add(ParityCase("score $a $b", buildJsonObject { put("op", "score"); put("a", a); put("b", b) }, buildJsonObject {
                    put("score", likeness(main.first { it.id.value == a }, main.first { it.id.value == b }))
                }))
            }
            namings.forEachIndexed { i, (archetype, text) ->
                val one = Card(CardId(1), "One", "Effect Monster", "effect", archetype = archetype)
                val other = Card(CardId(2), "Other", "Spell Card", "spell", text)
                add(ParityCase("named ${i + 1}", buildJsonObject { put("op", "named"); put("archetype", archetype); put("text", text) }, buildJsonObject {
                    put("score", likeness(one, other)); put("back", likeness(other, one))
                }))
            }
            val lines = StringBuilder()
            main.forEach { a -> main.forEach { b -> lines.append(likeness(a, b).getValue("bits").jsonPrimitive.content).append('\n') } }
            add(ParityCase("score sweep", buildJsonObject { put("op", "scoreSweep") }, buildJsonObject {
                put("pairs", main.size * main.size); put("sha256", ParityJson.sha256(lines.toString().encodeToByteArray()))
            }))
            rooms.forEachIndexed { i, text ->
                val room = roomOf(obj(text))
                add(ParityCase("room ${i + 1}", buildJsonObject { put("op", "admits"); put("room", obj(text)) }, buildJsonObject { put("admits", ids(main.filter(room::admits))) }))
            }
            similars.forEachIndexed { i, s ->
                val found = CardLikeness.similar(s.targets.map { id -> main.first { it.id.value == id } }, main, roomOf(obj(s.room)), s.limit, s.floor)
                add(ParityCase("similar ${i + 1}", buildJsonObject {
                    put("op", "similar"); put("targets", buildJsonArray { s.targets.forEach { add(it) } }); put("room", obj(s.room)); put("limit", s.limit)
                    put("floor", ParityJson.double(s.floor))
                }, buildJsonObject {
                    put("found", buildJsonArray { found.forEach { like -> add(buildJsonArray { add(like.card.id.value); add(ParityJson.double(like.score).getValue("bits")) }) } })
                }))
            }
        },
    )
}
