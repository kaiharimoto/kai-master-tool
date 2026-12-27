package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardLinks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideDeckFit
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.Base64
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The browser check in tools/harness/guide.cjs opens this offline export. No local deck or art store required.
 *
 * What each page is made from is `fixtures/ui/reader/browser.json` (written with `NEUE_PARITY_WRITE=1`), so the Rust app makes
 * the same pages (`tools/guide/walk.sh`), and `lantern-*.html` are its own reader's made-up guide.
 */
class GuideBrowserTest {
    /** A page: which kind, and all it is made from. */
    private class Asked(
        val name: String,
        val book: GuideBook,
        val art: Map<String, String>,
        val cards: Map<String, Card>,
        val main: List<String>? = null,
        val extra: List<String>? = null,
        val side: List<String>? = null,
        val fit: GuideDeckFit? = null,
        /** One page with every layout in it, rather than a home over a reflowing guide. */
        val fixed: Boolean = false,
        val cover: String? = null,
    )

    private suspend fun page(asked: Asked): String = with(asked) {
        val type = AiDocs.bookType()
        val fonts = mapOf(Weight.REGULAR to type.regular.bytes, Weight.MEDIUM to type.medium.bytes)
        if (!fixed) return GuideHomePage.render(
            book, fonts, main, art = { art[it] }, marks = BookMarks(card = { it }), card = { cards[it] },
            extra = extra, side = side, fit = fit, coverImage = cover?.let { art[it] },
        )
        return BookHtml.render(
            book.withIds(), fonts, Faces.of(type), { art[it] }, deck = main, extra = extra, side = side,
            links = GuideCardLinks(book.withIds(), main.orEmpty() + extra.orEmpty() + side.orEmpty()) { cards[it] },
            cardJs = GuideHomePage.bytes("cards.js").decodeToString(), cardCss = GuideHomePage.bytes("cards.css").decodeToString(),
        )
    }

    private fun told(asked: Asked, pictures: List<String>): JsonObject = buildJsonObject {
        fun names(key: String, all: List<String>?) { if (all != null) putJsonArray(key) { all.forEach { add(it) } } }
        put("name", asked.name)
        put("fixed", asked.fixed)
        asked.cover?.let { put("cover", it) }
        names("main", asked.main)
        names("extra", asked.extra)
        names("side", asked.side)
        put("book", GuideBook.write(asked.book))
        putJsonObject("art") { for ((name, data) in asked.art) put(name, pictures.indexOf(data)) }
        putJsonArray("cards") {
            for (c in asked.cards.values) addJsonObject {
                put("id", c.id.value); put("name", c.name); put("type", c.type); put("frameType", c.frameType); put("desc", c.description)
                c.race?.let { put("race", it) }
                if (c.attribute != Attribute.UNKNOWN) put("attribute", c.attribute.name)
                c.atk?.let { put("atk", it) }
                c.def?.let { put("def", it) }
                c.level?.let { put("level", it) }
            }
        }
        asked.fit?.let { fit ->
            putJsonObject("fit") {
                putJsonArray("groups") {
                    for (g in fit.groups.groups) addJsonObject { put("id", g.id); put("name", g.name); put("order", g.order); put("color", g.color) }
                }
                putJsonObject("assignments") { for ((id, group) in fit.groups.assignments) put(id.value.toString(), group) }
                putJsonArray("fitted") { fit.groups.fitted.forEach { add(it.value) } }
                putJsonObject("ids") { for ((name, id) in fit.ids) put(name, id) }
                putJsonObject("palette") { for ((index, rgb) in fit.palette) put(index.toString(), rgb) }
            }
        }
    }

    /** The reader's own made-up guide, over the builder's made-up cards. */
    private fun lantern(): List<Asked> {
        val root = File("../../fixtures/ui")
        val rows = Json.parseToJsonElement(root.resolve("builder/pool.json").readText()).jsonObject.getValue("data").jsonArray
        val cards = rows.map { it.jsonObject }.map { row ->
            fun word(key: String) = row[key]?.jsonPrimitive?.contentOrNull
            fun number(key: String) = row[key]?.jsonPrimitive?.intOrNull
            Card(
                CardId(number("id")!!), word("name")!!, word("type")!!, word("frameType")!!, word("desc")!!, race = word("race"),
                attribute = Attribute.entries.firstOrNull { it.name == word("attribute") } ?: Attribute.UNKNOWN,
                atk = number("atk"), def = number("def"), level = number("level"),
            )
        }.associateBy { it.name }
        val names = cards.keys.toList()
        val shades = listOf(0x2060dc, 0xdc4820, 0x2b9348, 0xf5b700, 0x7a3fc2, 0x1aa6b7, 0x8a6b3d, 0xc23f7a).map(::picture)
        val art = names.filter { it != "Made-up Kettle" }.withIndex().associate { (i, name) -> name to shades[i % shades.size] }
        val main = names.take(12).flatMap { name -> List(3) { name } } + names.slice(12..15)
        val book = GuideBook.read(root.resolve("reader/guide.json").readText())!!.copy(updatedAt = 0).withIds()
        val asked = Asked("lantern-fixed", book, art, cards, main, names.slice(20..29), names.slice(32..41), fixed = true)
        // A cover that is a while in painting, with a pulse in its place until it has (docs/guide/HOME.md).
        val home = GuideHome(
            enabled = true, artwork = "custom",
            css = """
                #deck-size { --guide-reader: progress; }
                .illustration { position:relative }
                .illustration::before { content:""; position:absolute; inset:0; margin:auto; width:32px; height:32px; pointer-events:none; background:#ccc }
                @media screen and (prefers-reduced-motion:no-preference) {
                  .illustration:has(> #guide-component)::before { animation:guide-cover-pulse 4.5s infinite }
                }
                .illustration:has(> #guide-component[data-art-painted])::before { display:none }
            """.trimIndent(),
            component = "<style>html,body{background:#fff}canvas{width:100%;height:100%}</style><canvas width=\"60\" height=\"72\"></canvas><script>" +
                "setTimeout(() => { const c = document.querySelector('canvas').getContext('2d'); c.fillStyle = '#2060dc'; " +
                "c.fillRect(0, 0, 60, 72); window.guideArtworkReady?.() }, 1500)</script>",
        )
        fun homely(name: String, home: GuideHome, cover: String? = null) =
            Asked(name, book.copy(home = home), art, cards, main, asked.extra, asked.side, cover = cover)
        return listOf(
            asked,
            homely("lantern-home", home),
            homely("lantern-cover", GuideHome(enabled = true, artwork = "cover"), "Made-up Lantern"),
        )
    }

    private fun picture(rgb: Int): String {
        val image = BufferedImage(48, 70, BufferedImage.TYPE_INT_RGB)
        for (y in 0 until image.height) for (x in 0 until image.width) image.setRGB(x, y, rgb)
        val bytes = ByteArrayOutputStream()
        check(ImageIO.write(image, "png", bytes))
        return "data:image/png;base64," + Base64.getEncoder().encodeToString(bytes.toByteArray())
    }

    @Test fun exportForBrowser() = runBlocking {
        val blue = "aBC & the Blue Comet"
        val red = "X/Y, the Red Comet"
        val missing = "Star Without Art"
        val pictures = mapOf(blue to picture(0x2060dc), red to picture(0xdc4820))
        val cards = listOf(
            Card(CardId(101), blue, "Effect Monster", "effect", "Add one star to your hand.", atk = 1300, def = 600, level = 3),
            Card(CardId(102), red, "Trap Card", "trap", "Return one star to the Deck.", race = "Normal"),
        ).associateBy { it.name }
        fun chapter(title: String, heading: String, vararg blocks: Block) = GuideBook.Chapter(
            title = title, sections = listOf(GuideBook.Section(title = heading, blocks = blocks.toList())),
        )
        val book = GuideBook(
            title = "The comet guide",
            home = GuideHome(enabled = true, artwork = "none", css = "#deck-size { --guide-reader: progress; }"),
            cardAliases = mapOf("Comet A" to blue),
            archetypes = mapOf("Celestial" to "Celestial cards build a hand of stars over two turns."),
            chapters = listOf(
                chapter("Opening turns", "The first decision",
                    Block.Text("Keep [[$blue]] for the last action. Celestial cards reward patience. See [[#card-choices]]."),
                    Block.Callout("Wait for the next turn.", kind = "note", card = red),
                ),
                chapter("Card choices", "Cards to keep",
                    Block.CardNotes(listOf(
                        ReaderGuide.RoleCard(blue, "This copy closes the turn.", 2),
                        ReaderGuide.RoleCard(missing, "An alternative when the first card is unavailable."),
                    )),
                    Block.Text("Comet A starts the Celestial turn. See [[#opening-turns/the-first-decision]]."),
                ),
            ),
        )
        val asked = mutableListOf<Asked>()
        suspend fun made(one: Asked): String = page(one).also { html ->
            asked += one
            File("build/guide-browser/${one.name}.html").apply { parentFile.mkdirs() }.writeText(html)
        }
        val page = made(Asked("index", book, pictures, cards, listOf(blue, blue, red, missing)))
        for (data in pictures.values) assertTrue(data in page, "The guide dropped a card picture")
        // A synthetic list exercises both the overview and groups without depending on a local deck.
        val roles = listOf(12, 12, 8, 8).mapIndexed { group, count ->
            ReaderGuide.Role("Group $group", List(count) { ReaderGuide.RoleCard("Piece $group-$it", copies = 1) })
        }
        val main = roles.flatMap { role -> role.cards.map { it.card } }
        val extra = List(15) { "Extra $it" }
        val side = List(14) { "Side $it" } + "A very long printed name for a card without a picture"
        val names = main + extra + side
        val catalog = names.mapIndexed { i, n -> Card(CardId(201 + i), n, "Trap Card", "trap", "Try another card.") }
            .associateBy { it.name }
        val captions = (roles.map { it.name } + listOf("Extra Deck", "Side Deck")).associateWith { "Why I use $it." }
        val deckBook = book.copy(roles = roles, chapters = listOf(chapter("The deck", "The list",
            Block.Cells("deck", "fitted", overview = true, captions = captions))))
        fun names(all: List<String>, data: (String) -> String?) = all.mapNotNull { name -> data(name)?.let { name to it } }.toMap()
        val overview = made(Asked("deck", deckBook, names(names) { if (it == side.last()) null else pictures[if (it in extra) red else blue] },
            catalog, main, extra, side))
        val ids = names.mapIndexed { i, n -> n to (201 + i) }.toMap()
        val defs = roles.indices.map { DeckGroup("g$it", "Builder $it", it, it) }
        val assignments = roles.flatMapIndexed { i, role ->
            role.cards.map { CardId(ids.getValue(it.card)) to defs[i].id }
        }.toMap() + (CardId(270) to defs.first().id)
        val groups = DeckGroups(defs, assignments, main.reversed().map { CardId(ids.getValue(it)) })
        val fit = GuideDeckFit(groups, ids, mapOf(0 to 0x1D5FBF, 1 to 0xF5B700, 2 to 0x2B9348, 3 to 0xE63322))
        val blues = names(names) { if (it == side.last()) null else pictures[blue] }
        val grouped = made(Asked("grouped", deckBook, blues, catalog, main, extra, side, fit))
        val tab = "class=\"cg-fit-tab\""
        assertTrue(tab in grouped && "Builder 0" in grouped && tab !in overview)
        // Reuse the same rows in an ordinary table to catch art leaking between blocks.
        val plain = Block.Table(
            header = listOf("Opening", "Odds", "Use"),
            rows = listOf(
                listOf("Starter & payoff", "27%", "Set a trap."),
                listOf("Starter", "36%", "Keep a follow-up."),
                listOf("Alternative", "12%", "Check the count."),
            ),
        )
        val missingArt = side.last()
        val illustrated = plain.copy(mobileCards = mapOf(
            "Starter & payoff" to main.take(5),
            "Alternative" to listOf(missingArt),
        ))
        val odds = book.copy(cardAliases = mapOf("First piece" to main.first()), chapters = listOf(
            chapter("Math", "Opening odds", illustrated, plain),
            chapter("Matchups", "Example",
                Block.Text("[[${main.first()}]] starts the turn. First piece can also finish it.", representativeCard = main.first()),
                Block.Text("The alternative is [[${main[1]}]].", representativeCard = main.first()),
                Block.Text("Keep [[${main.first()}]] in reserve.", representativeCard = missingArt)),
        ))
        made(Asked("odds", odds, blues, catalog, main, side = side))
        made(Asked("fixed", book, pictures, cards, fixed = true))
        // A deck file is only offered when every zone matches the displayed copies.
        val file = "I21haW4KMTAxCjEwMQoxMDIKI2V4dHJhCjEwMgohc2lkZQoxMDEK" // Main 101, 101, 102. Extra 102. Side 101.
        val download = book.copy(
            home = book.home.copy(css = "#deck-size { --guide-reader: progress; --guide-ydk: '$file'; }"),
            chapters = listOf(chapter("List", "Groups", Block.Cells("list", "fitted"))),
        )
        for ((stem, reserve) in listOf("matched" to blue, "stale" to red)) {
            made(Asked(stem, download, pictures, cards, listOf(blue, blue, red), listOf(red), listOf(reserve)))
        }
        for (one in lantern()) made(one)
        val drawn = asked.flatMap { it.art.values }.distinct()
        val written = buildJsonObject {
            putJsonArray("pictures") { drawn.forEach { add(it) } }
            putJsonArray("pages") { asked.forEach { add(told(it, drawn)) } }
        }
        // Once the Rust app is the app, the kept pages are its own to write (`docs/rust/start/switch.md`).
        if (File("../../fixtures/SWITCHED").isFile) return@runBlocking println("GuideBrowserTest: the kept pages stand aside, since fixtures/SWITCHED is there")
        val fixture = File("../../fixtures/ui/reader/browser.json")
        val text = Json { prettyPrint = true; prettyPrintIndent = " " }.encodeToString(JsonObject.serializer(), written) + "\n"
        if (System.getenv("NEUE_PARITY_WRITE") != null) fixture.writeText(text)
        assertTrue(fixture.isFile && fixture.readText() == text, "Write it again with NEUE_PARITY_WRITE=1")
    }
}
