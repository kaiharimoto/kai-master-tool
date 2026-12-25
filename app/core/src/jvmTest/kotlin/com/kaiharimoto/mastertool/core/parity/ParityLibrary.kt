package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.deck.DeckVersionCodec
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.layout.ArtCrop
import com.kaiharimoto.mastertool.core.layout.ArtFrame
import com.kaiharimoto.mastertool.core.layout.ArtWindow
import com.kaiharimoto.mastertool.core.layout.ContentBounds
import com.kaiharimoto.mastertool.core.layout.CropBox
import com.kaiharimoto.mastertool.core.layout.CropCorner
import com.kaiharimoto.mastertool.core.layout.ViewFit
import com.kaiharimoto.mastertool.core.library.DeckCovers
import com.kaiharimoto.mastertool.core.library.DeckSearch
import com.kaiharimoto.mastertool.core.library.DeckTags
import com.kaiharimoto.mastertool.core.library.StartingDeck
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardArt
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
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
 * R7.2a, what the Decks page is worked out from.
 *
 * deck-library: the deck the builder opens with, a deck's covers, its tags and whether it answers a search.
 * card-art: a card's alternate artworks and their addresses.
 * deck-versions: a deck's versions, their files, their numbers and what changed between two.
 * art-crop: a picture cropped into a card's art window, and a picture without its plain margins.
 *
 * Cards are made up, from 900000001 on. A float is its raw bits in hexadecimal.
 */
internal object ParityLibrary {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("deck-library", "com.kaiharimoto.mastertool.core.library: StartingDeck, DeckCovers, DeckTags, DeckSearch", library()),
        ParityLane("card-art", "com.kaiharimoto.mastertool.core.model.CardArt", arts()),
        ParityLane("deck-versions", "com.kaiharimoto.mastertool.core.deck: DeckVersion, DeckVersionCodec, DeckVersions", versions()),
        ParityLane("art-crop", "com.kaiharimoto.mastertool.core.layout: ArtWindow, ArtCrop, ContentBounds", crops()),
    )

    private const val BASE = 900000000

    private fun ask(op: String, more: JsonObjectBuilder.() -> Unit = {}): JsonObject = buildJsonObject { put("op", op); more() }

    private fun strings(all: Iterable<String?>): JsonArray = buildJsonArray { all.forEach { add(it) } }

    private fun ints(all: Iterable<Int>): JsonArray = buildJsonArray { all.forEach { add(it) } }

    private fun bits(x: Float): String = java.lang.Integer.toHexString(x.toRawBits()).padStart(8, '0')

    private fun line(vararg xs: Float): String = xs.joinToString(" ") { bits(it) }

    private fun card(n: Int, name: String, type: String, frame: String, archetype: String? = null, alts: List<Int> = emptyList(), url: String? = null, small: String? = null) =
        Card(CardId(BASE + n), name, type, frame, archetype = archetype, alternateIds = alts.map { CardId(BASE + it) }, imageUrl = url, imageUrlSmall = small)

    private fun json(c: Card): JsonObject = buildJsonObject {
        put("id", c.id.value); put("name", c.name); put("type", c.type); put("frame", c.frameType); put("archetype", c.archetype); put("alts", ints(c.alternateIds.map { it.value })); put("url", c.imageUrl); put("small", c.imageUrlSmall)
    }

    private val pool: List<Card> = listOf(
        card(1, "Lantern Keeper", "Effect Monster", "effect", "Lantern", listOf(101, 102)), card(2, "Lantern Bearer", "Normal Monster", "normal", "Lantern"), card(3, "Lantern Road", "Spell Card", "spell", "Lantern"),
        card(4, "Marsh Choir", "Effect Monster", "effect", "Marsh"), card(5, "Marsh Bell", "Trap Card", "trap", "Marsh"), card(6, "Tin Orchard", "Spell Card", "spell"), card(7, "Tin Rain", "Trap Card", "trap", " "),
        card(8, "Glass Heron", "Ritual Effect Monster", "ritual", "Glass"), card(9, "Glass Rite", "Spell Card", "spell", "Glass"), card(10, "Swinging Heron", "Pendulum Effect Fusion Monster", "Fusion_Pendulum", "Glass"),
        card(11, "Heron Crowned", "Fusion Monster", "fusion", "Marsh"), card(12, "Heron Tuned", "Synchro Monster", "SYNCHRO", "Lantern"), card(13, "Heron Stacked", "XYZ Monster", "xyz"), card(14, "Heron Joined", "Link Monster", "link"),
        card(15, "\u00c9tude of \u0130ron", "Effect Monster", "effect", "\u00c9tude"), card(16, "A Token", "Token", "token"), card(17, "Zeta", "Effect Monster", "effect", "alpha"), card(18, "Eta", "Effect Monster", "effect", "Zulu"),
    )
    private val byId: Map<CardId, Card> = pool.flatMap { c -> (listOf(c.id) + c.alternateIds).map { it to c } }.toMap()
    private val find: (CardId) -> Card? = byId::get

    private fun deck(main: List<Int>, extra: List<Int> = emptyList(), side: List<Int> = emptyList()) = Deck(main.map { CardId(BASE + it) }, extra.map { CardId(BASE + it) }, side.map { CardId(BASE + it) })

    private fun of(n: Int, copies: Int) = List(copies) { n }

    private fun json(d: Deck): JsonObject = buildJsonObject { put("main", ints(d.main.map { it.value })); put("extra", ints(d.extra.map { it.value })); put("side", ints(d.side.map { it.value })) }

    private val decks: List<Pair<String, Deck>> = listOf(
        "empty" to deck(emptyList()), "one archetype" to deck(of(1, 3) + of(2, 3) + of(3, 2) + of(4, 5) + of(6, 3), of(11, 1), of(5, 1)),
        "two archetypes, the larger first" to deck(of(4, 3) + of(5, 3) + of(1, 3) + of(2, 3) + of(3, 1)), "a tie, by name" to deck(of(18, 6) + of(17, 6) + of(4, 6)), "five is not enough" to deck(of(1, 5) + of(6, 5)),
        "three archetypes" to deck(of(8, 3) + of(9, 3) + of(4, 7) + of(1, 8)), "every way of summoning" to deck(of(8, 2) + of(9, 1), of(10, 2) + of(11, 1) + of(12, 2) + of(13, 2) + of(14, 2)), "one of each way" to deck(of(8, 1), listOf(10, 12, 13, 14)),
        "a pendulum fusion is both" to deck(emptyList(), of(10, 2)), "six in ten monsters" to deck(of(1, 6) + of(3, 4)), "under six in ten" to deck(of(1, 5) + of(3, 3) + of(5, 1)), "four in ten spells" to deck(of(3, 4) + of(5, 3) + of(4, 3)),
        "three in ten traps" to deck(of(5, 3) + of(1, 7)), "under three in ten traps" to deck(of(5, 2) + of(1, 5)), "cards nobody knows" to deck(of(77, 9) + of(5, 1), of(88, 2)), "an alternate artwork" to deck(listOf(1, 101, 102, 101, 101, 2), emptyList(), listOf(101)),
        "a blank archetype" to deck(of(7, 7)), "only a token" to deck(of(16, 1)), "an accent" to deck(of(15, 6)),
    )

    private fun library(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), ints(listOf(DeckTags.ARCHETYPE_FLOOR, DeckCovers.MAX))))
        val rows = listOf(Triple("a", 5L, 9L), Triple("b", 8L, 1L), Triple("c", 8L, 3L), Triple("d", 8L, 3L), Triple("e", 0L, 99L), Triple("b", 99L, 0L))
        val lists = listOf(0..5, 0..0, 0..1, 1..3, 4..4, 1..4).map { rows.slice(it) } + listOf(emptyList())
        for ((i, list) in lists.withIndex()) add(ParityCase("the deck opened with, ${i + 1}", ask("starting") { put("decks", strings(list.map { "${it.first} ${it.second} ${it.third}" })) }, strings(listOf(null, "a", "b", "e", "gone", "").map { d ->
            StartingDeck.pick(list.map { DeckEntry(it.first, "n", Deck(), it.third, it.second) }, d)
        })))
        val chosen = listOf(emptyList(), listOf(1), listOf(1, 2), listOf(1, 2, 4), listOf(1, 2, 4, 5), listOf(1, 1, 2), listOf(77), listOf(31, 5, 1, 4, 2), listOf(4, 1, 4, 5, 2))
        add(ParityCase("covers put on and taken off", ask("toggle") { put("chosen", buildJsonArray { chosen.forEach { add(ints(it)) } }) }, buildJsonArray { for (c in chosen) for (n in listOf(1, 2, 5, 9)) add(ints(DeckCovers.toggle(c, n))) }))
        val queries = listOf("", "  ", "lantern", " HERON ", "marsh", "fusion", "Heavy", "\u00e9tude", "\u0131ron", "iron", "nobody", "Parade", "parade  ", "a", "glass h")
        for ((name, d) in decks) {
            val tags = DeckTags.of(d, find)
            add(ParityCase("a deck, $name", ask("deck") { put("deck", json(d)); put("pool", buildJsonArray { pool.forEach { add(json(it)) } }); put("queries", strings(queries)); put("chosen", buildJsonArray { chosen.forEach { c -> add(ints(c.map { BASE + it })) } }) }, buildJsonObject {
                put("tags", strings(tags)); put("unknown", strings(DeckTags.of(d) { null }))
                put("shown", buildJsonArray { chosen.forEach { c -> add(ints(DeckCovers.shown(c.map { BASE + it }, d).map { it.value })) } })
                put("found", strings(queries.map { q -> DeckSearch.match("Lantern Parade", d, tags, q, find)?.let { "${it.byName} ${it.cards.joinToString("|")} ${it.tags.joinToString("|")}" } }))
            }))
        }
    }

    private fun arts(): List<ParityCase> = buildList {
        val at = "https://images.example/cards/"
        val cards = listOf(
            "with two more" to card(1, "A", "Effect Monster", "effect", null, listOf(101, 102), "$at${BASE + 1}.jpg", "${at}small/${BASE + 1}.png?x=1.2"), "with none" to card(2, "B", "Effect Monster", "effect", null, emptyList(), "$at${BASE + 2}.jpg"),
            "its own among them" to card(3, "C", "Effect Monster", "effect", null, listOf(3, 103, 103, 104)), "an address that is not its passcode" to card(4, "D", "Effect Monster", "effect", null, listOf(104), "${at}x${BASE + 4}.jpg", "$at${BASE + 4}"),
            "an address with no folder" to card(5, "E", "Effect Monster", "effect", null, listOf(105), "${BASE + 5}.a.b", ""), "a folder of its passcode" to card(6, "F", "Effect Monster", "effect", null, listOf(106), "$at${BASE + 6}/", "$at${BASE + 6}/x.jpg"),
        )
        for ((name, c) in cards) {
            val asked = listOf(null) + (listOf(c.id) + c.alternateIds + CardId(7)).distinct()
            add(ParityCase("a card, $name", ask("card") { put("card", json(c)); put("asked", buildJsonArray { asked.forEach { add(it?.value) } }) }, buildJsonObject {
                put("arts", ints(CardArt.arts(c).map { it.value }))
                put("step", ints(asked.flatMap { a -> listOf(0, 1, -1, 2, 7, -8, Int.MAX_VALUE, Int.MIN_VALUE).map { CardArt.step(c, a, it).value } }))
                put("show", strings(asked.map { a -> CardArt.show(c, a).let { "${it.id.value} ${it.imageUrl} ${it.imageUrlSmall} ${it.name}" } }))
            }))
        }
        val urls = listOf(null, "", "/", "a/7.jpg", "a/7", "7.jpg", "a/7.", "a/07.jpg", "a/7.tar.gz", "a/b/77.jpg", "a.7/7.png", "7/")
        add(ParityCase("addresses", ask("swap") { put("urls", strings(urls)) }, strings(urls.map { CardArt.swap(it, CardId(7), CardId(900000009), "own/") })))
    }

    private fun versions(): List<ParityCase> = buildList {
        val ids = listOf("d1", "", "../up", "a b/c", "\u00c9t\u00e9_1-2", "\ud83d\ude00", "\u0665x", "...")
        add(ParityCase("where they live", ask("paths") { put("ids", strings(ids)) }, strings(ids.flatMap { listOf(DeckVersions.dir(it), DeckVersions.path(it, it)) } + DeckVersions.FOLDER + DeckVersions.UNKNOWN + DeckVersion.VERSION.toString())))
        val texts = listOf(
            "", "{", "{}", "[]", """{"print":" "}""", """{"print":"p"}""", """{"print":"p","deckId":"d","name":"n","at":5,"main":[1,2],"extra":["3"],"side":[],"parent":"q","parentDeck":null,"label":"before","version":2,"later":{}}""",
            """{print:p,name:word,at:"7"}""", """{"print":"p","at":null,"main":null}""", """{"print":"p","main":["x"]}""", """{"print":7,"at":1.5}""", """{"print":"p","version":1,"label":""}""", """{"print":"p","parent":null} x""",
        )
        add(ParityCase("files read", ask("files") { put("files", strings(texts)) }, strings(texts.map { t -> DeckVersionCodec.decode(t)?.let(DeckVersionCodec::encode) })))
        fun v(print: String, at: Long, parent: String? = null, parentDeck: String? = null) = DeckVersion("d", print, "n", at, parent = parent, parentDeck = parentDeck)
        val sets = listOf(emptyList(), listOf(v("b", 5), v("a", 5), v("c", 1)), listOf(v("z", 9), v("y", 2), v("x", 9)),
            listOf(v("p", 1, "p", "d0"), v("q", 2, "p"), v("r", 3, "gone"), v("s", 4, "s")))
        for ((i, set) in sets.withIndex()) {
            val docs = strings(set.map(DeckVersionCodec::encode))
            val prints = listOf(null, "a", "b", "z", "gone")
            add(ParityCase("numbered, ${i + 1}", ask("numbered") { put("versions", docs); put("prints", strings(prints)) }, buildJsonObject {
                put("order", strings(DeckVersions.numbered(set).map { "${it.first} ${it.second.print}" })); put("names", strings(prints.map { DeckVersions.nameOf(it, set) }))
                put("from", strings(set.map { v -> DeckVersions.changedFrom(v, set)?.let { "${it.first} ${it.second.print}" } }))
            }))
            for ((name, d) in listOf(decks[1], decks[15], decks[0])) for (known in listOf(true, false)) for (from in listOf(null, "d0")) {
                val cards = if (known) find else null
                add(ParityCase("the next of ${i + 1}, $name, ${if (known) "cards known" else "cards unknown"}, from $from", ask("next") {
                    put("versions", docs); put("deck", json(d)); put("known", known); put("parentDeck", from); put("pool", buildJsonArray { pool.forEach { add(json(it)) } })
                }, buildJsonObject {
                    val made = DeckVersions.next(set, "d7", d, "Named", 77L, cards, from, from?.let { "p0" })
                    put("made", made?.let(DeckVersionCodec::encode)); put("again", made?.let { DeckVersions.next(set + it, "d7", d.copy(side = emptyList()), "Later", 78L, cards) == null }); put("print", DeckVersions.print(d, cards))
                }))
            }
        }
        val pairs = listOf(1 to 1, 1 to 2, 2 to 1, 0 to 1, 6 to 7, 15 to 1, 1 to 15, 0 to 0)
        for ((a, b) in pairs) for (known in listOf(true, false)) add(ParityCase("${decks[a].first} to ${decks[b].first}, ${if (known) "cards known" else "cards unknown"}", ask("changes") {
            put("from", json(decks[a].second)); put("to", json(decks[b].second)); put("known", known); put("pool", buildJsonArray { pool.forEach { add(json(it)) } })
        }, buildJsonObject {
            val changes = DeckVersions.changes(decks[a].second, decks[b].second, if (known) find else null)
            put("changes", strings(changes.map { "${it.section.name} ${it.card.value} ${it.delta}" }))
            put("words", strings(listOf(0, 1, 2, 3, 4, 5, 6, Int.MAX_VALUE).map { DeckVersions.words(changes, { id -> find(id)?.name ?: "#${id.value}" }, it) }))
        }))
        val families = mapOf(
            "a" to listOf(v("a2", 9), v("a1", 1, "b1", "b")), "b" to listOf(v("b1", 1, "c1", "c"), v("b0", 1, "x", "x")), "c" to listOf(v("c1", 5)), "round" to listOf(v("r", 1, "s", "about")), "about" to listOf(v("s", 1, "r", "round")),
            "own" to listOf(v("o", 1, "o", "own")), "half" to listOf(v("h", 1, null, "c")), "none" to emptyList(), "long" to listOf(v("l", 1, "r", "round")),
        )
        add(ParityCase("descended by duplication", ask("lineage") { put("asked", strings(families.keys)); put("families", buildJsonObject { families.forEach { (k, vs) -> put(k, strings(vs.map(DeckVersionCodec::encode))) } }) }, strings(families.keys.map { id ->
            DeckVersions.lineage(id) { families[it].orEmpty() }.joinToString(" ") { "${it.first}@${it.second}" }
        } + "gone:${DeckVersions.lineage("gone") { families[it].orEmpty() }.size}")))
    }

    private fun line(b: CropBox): String = line(b.x, b.y, b.width, b.height)

    private fun crops(): List<ParityCase> = buildList {
        val frames = listOf("effect", "link", "effect_pendulum")
        val sizes = listOf(813f to 1185f, 421f to 614f, 60f to 87.5f)
        for (f in frames) add(ParityCase("the window of $f", ask("window") { put("frame", f); put("sizes", buildJsonArray { sizes.forEach { add(line(it.first, it.second)) } }) }, buildJsonObject {
            val w = ArtWindow.of(ArtFrame.of(f)!!)
            put("window", line(w.left, w.top, w.right, w.bottom, w.cornerLeg)); put("aspect", strings(sizes.map { (a, b) -> bits(w.aspect(a, b)) })); put("outline", strings(sizes.map { (a, b) -> w.outline(a, b).joinToString(" ") { line(it.first, it.second) } }))
        }))
        add(ParityCase("constants", ask("constants"), strings(listOf(bits(ArtCrop.MIN_WIDTH), bits(ArtCrop.CARD_TOLERANCE)) + CropCorner.entries.map { it.name })))
        val random = SplitMix(20_261_231)
        fun drawn(low: Int, high: Int) = random.between(low * 4, high * 4) / 4f
        val images = listOf(1000f to 500f, 500f to 1000f, 813f to 1185f, 10f to 10f, 24f to 400f, 4000f to 30f, 1f to 1f)
        val shapes = listOf(1f, 1.31f, 0.4f, 6f)
        val windows = frames.map { ArtWindow.of(ArtFrame.of(it)!!) }
        for ((iw, ih) in images) for (aspect in shapes) {
            val first = ArtCrop.initial(iw, ih, aspect)
            val contents = listOf(null, CropBox(5f, 5f, 813f, 1185f), CropBox(2f, 1f, 23f, 100f), CropBox(0f, 0f, iw, iw / 0.686f), CropBox(3f, 4f, 100f, 145.8f * 1.0399f), CropBox(3f, 4f, 100f, 145.8f * 1.045f), CropBox(3f, 4f, 24f, 24f), CropBox(3f, 4f, 24f, 23f))
            val by = List(6) { drawn(-300, 300) to drawn(-300, 300) }
            val at = List(6) { drawn(-20, 1100) to drawn(-20, 1100) }
            val factors = listOf(0f, 0.01f, 0.5f, 0.9f, 1.1f, 40f)
            add(ParityCase("a picture ${iw.toInt()} by ${ih.toInt()}, cropped to $aspect", ask("crop") {
                put("image", line(iw, ih)); put("aspect", bits(aspect)); put("contents", strings(contents.map { it?.let(::line) })); put("by", strings(by.map { line(it.first, it.second) })); put("at", strings(at.map { line(it.first, it.second) })); put("factors", strings(factors.map(::bits)))
            }, buildJsonObject {
                put("initial", line(first)); put("ends", line(first.right, first.bottom))
                put("auto", strings(contents.flatMap { c -> (listOf<ArtWindow?>(null) + windows).map { w -> line(ArtCrop.auto(iw, ih, aspect, w, 813f / 1185f, c)) } }))
                put("moved", strings(by.map { line(ArtCrop.moved(first, it.first, it.second, iw, ih)) }))
                val small = ArtCrop.scaled(first, 0.5f, iw / 2, ih / 2, iw, ih)
                put("small", line(small)); put("far", strings(by.map { line(ArtCrop.moved(small, it.first, it.second, iw, ih)) }))
                put("scaled", strings(factors.zip(at).map { (f, a) -> line(ArtCrop.scaled(small, f, a.first, a.second, iw, ih)) }))
                put("resized", strings(CropCorner.entries.flatMap { c -> at.map { line(ArtCrop.resized(small, c, it.first, it.second, iw, ih)) } }))
            }))
        }
        for ((iw, ih) in images) for ((vw, vh) in listOf(640f to 480f, 100f to 900f)) {
            val f = ArtCrop.fit(iw, ih, vw, vh)
            val box = CropBox(iw / 4, ih / 4, iw / 2, ih / 2)
            val points = List(8) { drawn(0, vw.toInt()) to drawn(0, vh.toInt()) } + listOf(f.toView(box.x, box.y), f.toView(box.right, box.y), f.toView(box.right, box.bottom), f.toView(box.x, box.bottom)).flatMap { (x, y) -> listOf(x to y, x + 8f to y, x to y - 9f, x - 8f to y + 8f) }
            add(ParityCase("a picture ${iw.toInt()} by ${ih.toInt()} in a view ${vw.toInt()} by ${vh.toInt()}", ask("fit") { put("image", line(iw, ih)); put("view", line(vw, vh)); put("box", line(box)); put("points", strings(points.map { line(it.first, it.second) })) }, buildJsonObject {
                put("fit", line(f.scale, f.dx, f.dy)); put("image", strings(points.map { (x, y) -> f.toImage(x, y).let { line(it.first, it.second) } })); put("corner", strings(points.map { (x, y) -> ArtCrop.cornerAt(box, f, x, y, 8f)?.name })); put("all", strings(listOf(0f, 9_999f).map { ArtCrop.cornerAt(box, ViewFit(1f, 0f, 0f), box.right, box.bottom, it)?.name }))
            }))
        }
        // Pictures as rows of letters, each a colour: a plain margin of one colour, or two, round something else.
        val inks = mapOf('.' to 0xFFFFFFFF, ',' to 0xFFE8FFFF, ';' to 0xFFE7FFFF, 'o' to 0xFF000000, 'x' to 0xFF336699, ' ' to 0x00FFFFFF, '_' to 0x0F000000, '~' to 0x10000000)
        val pictures = listOf(
            "......|......|..xo..|..ox..|..xx..|......", "......|.xoxo.|......", "..|..", "ooo|ooo|ooo", "xo.|o.x|.xo", "...ooo|.xxxxo|.xoxoo|.xxxxo|oooooo", ",.,.,.|,xxxx,|.xoxo.|,xxxx,|.,.,.,", ";.....|.xxxx.|.xoxo.|.xxxx.|......",
            " _ _ _|_xxxx |_xoxo_| xxxx_|_ _ _ ", " ~ ~ ~|~xxxx |~xoxo~| xxxx~|~ ~ ~ ", "......|.x....|......|....x.|......|......", ".....x|......|..xx..|..xx..|..xx..|......", "...|.x.|...|.x.|...", "xxxxxx|xoooox|xoooox|xoooox|xxxxxx",
        )
        for ((i, p) in pictures.withIndex()) add(ParityCase("a picture's margins, ${i + 1}", ask("bounds") { put("picture", p); put("inks", buildJsonObject { inks.forEach { (k, v) -> put(k.toString(), v) } }) }, strings(listOf(24 to 1, 0 to 1, 255 to 1, 24 to 2, 24 to 5).map { (tolerance, step) ->
            val rows = p.split('|')
            ContentBounds.of(rows[0].length, rows.size, tolerance, step) { x, y -> inks.getValue(rows[y][x]).toInt() }?.let(::line)
        })))
    }
}
