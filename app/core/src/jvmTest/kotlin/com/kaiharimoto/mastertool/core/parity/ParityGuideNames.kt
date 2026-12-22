package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import com.kaiharimoto.mastertool.core.parity.ParityGuide.BLOCKS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.STATS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.one
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuide.thrown
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.2, `guide-names`: a guide's own vocabulary found in its words (`GuideCardIndex`): the cards it names, its deck's, the
 * author's short forms and its archetypes, each occurrence with where it is. Every name is made up; a card's id is its place
 * among the made-up ones, from 900000001.
 */
internal object ParityGuideNames {
    fun lanes(): List<ParityLane> = listOf(names())

    private val ids: Map<String, Int> = STATS.keys.withIndex().associate { (i, n) -> guideNameKey(n) to 900000001 + i } + ("nought" to 0) + ("below" to -5) + ("\u00e9clair" to 900000101) + ("wisp a" to 900000102) + ("alpha" to 900000103)

    private val head = """"cardAliases":{"wisp":"Alpha Wisp","Imp":"charlie imp","imp":"Charlie Imp","Ox":"Delta Ox","OX":"Bravo Wisp","shades":"Shade","lost":"A card nobody has","#fig":"Alpha Wisp","second":"wisp","Alpha Wisp":"Bravo Wisp","w":"Alpha Wisp","w.":"Alpha Wisp","x [[November Rank]]":"Alpha Wisp"},"archetypes":{"Shade":"They hide.","Alpha Wisp":"no","Echo":"[[Kilo Fused]]"},"""

    private val book = """{"title":"Made-up [[Golf Myth]]","methodology":"[[Oscar Rank]]","writingStyle":"[[Papa Link]]",$head
        "roles":[{"name":"Starters","cards":[{"card":"Alpha Wisp","copies":3},{"card":"ALPHA wisp"}]},{"name":"Traps","cards":[{"card":"Foxtrot Snare","copies":2}]}],
        "chapters":[{"id":"c","title":"Wisp choices","summary":"What an Imp does","sections":[{"id":"s","title":"Open with Echo","blocks":[
            {"type":"text","id":"b1","text":"Use [[ alpha wisp ]]. **This** is a wisp.\nThen an ox, and a [[Nobody]], and Romeo\u2019s Keep; [[#fig]] [[^wisp]]."},
            {"type":"table","id":"b2","header":["Lead","Why"],"rows":[["Wisp","It is a Shade"]],"mobileCards":{"Wisp":["Delta Ox"]}},
            {"type":"callout","id":"b3","text":"Shades hide.","kind":"wisp","card":"Alpha Wisp"},
            {"type":"later","id":"b4","text":"Alpha Wisp"},
            {"type":"text","id":"b5","text":"Hold it.","label":"Then","representativeCard":"  Delta Ox ","links":[{"label":"A wisp","url":"https://example.com"},{"label":"An imp","url":"http://example.com"}]},
            {"type":"text","id":"b6","text":"A wisp.","representativeCard":"Alpha Wisp"},{"type":"text","id":"b7","text":"No.","representativeCard":"Shade"},{"type":"text","id":"b8","text":"No [[Romeo's Keep]].","representativeCard":"Nobody"},
            {"type":"text","id":"b9","text":"No.","representativeCard":"Delta Ox","imageAsset":"a.png","imageAlt":"A wisp"},{"type":"text","id":"b10","text":"No.","imageAsset":"a.png","imageAlt":"A wisp"},{"type":"text","id":"b10a","text":"No.","representativeCard":"Delta Ox","imageAsset":"a.gif","imageAlt":"A wisp"},
            {"type":"cells","id":"b11"},{"type":"cells","id":"b12","layout":"fitted"},{"type":"cells","id":"b13","overview":true,"captions":{"Starters":" They are wisps, a wisp. ","Side Deck":"Bring the imp.","Gone":"No wisp."}},{"type":"cells","id":"b14","captions":{"Extra Deck":"A shade."}}]}]},
          {"id":"d","title":"${"x".repeat(50)} wisp ${"y".repeat(70)}","sections":[{"id":"t","title":"wisp ${"y ".repeat(40)}","blocks":[{"type":"text","id":"q","text":"${"z".repeat(45)} wisp ${"y".repeat(63)}"}]}]}]}"""

    private fun answers(index: GuideCardIndex, texts: List<String>, asked: List<String>): JsonElement = buildJsonObject {
        put("archetypes", buildJsonArray { index.archetypes.entries.sortedByDescending { it.key }.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(v)) }) } })
        put("ids", buildJsonArray { asked.forEach { add(JsonPrimitive(index.id(it))) } })
        put("matches", buildJsonArray { texts.forEach { t -> add(buildJsonArray { index.matches(t).forEach { m -> add(buildJsonArray { add(JsonPrimitive(m.cardId)); add(JsonPrimitive(m.start)); add(JsonPrimitive(m.end)); add(JsonPrimitive(m.name)) }) } }) } })
        put("mentions", buildJsonArray { index.mentions.forEach { m -> add(buildJsonArray { add(JsonPrimitive(m.cardId)); listOf(m.chapterId, m.sectionId, m.blockId, m.name, m.excerpt).forEach { add(JsonPrimitive(it)) } }) } })
    }

    private fun names(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val asked = listOf("Alpha Wisp", "WISP ", "imp", "ox", "shade", "Shades", "second", "lost", "", "#fig", "Golf Myth", "Oscar Rank", "Papa Link", "Kilo Fused", "November Rank", "nought", "Echo", "romeo's keep", "Bravo Wisp", "w.")
        val texts = listOf(
            "", "wisp", "Wisps wisp_ _wisp wisp-wisp", "ALPHA WISP and Alpha  Wisp", "alpha wisp a", "wisp's", "Romeo\u2019s Keep, Romeo\u2018s keep", "[[Alpha Wisp]] [[wisp]] [[ wisp", "[[wisp [[imp]]", "[[]]wisp", "[wisp]", "\ud83d\ude00wisp \ud83d\ude00 imp", "\u00e9wisp \u0660wisp", "\u00c9clair", "w. w, w.w", "echo Echoes ECHO", "Shade shades", "[[wisp]]imp", "x[[wisp]]", "ox imp",
        )
        val main = listOf("Alpha Wisp", "alpha wisp", "Echo Gem", "Echo Gem", "\u00c9clair", "Wisp A", "Alpha", "Nought", "Below")
        val zones: List<Triple<String, List<List<String>?>?, String>> = listOf(
            Triple("its own names", null, book), Triple("a deck shown", listOf(main, listOf("India Fused", "India Fused"), listOf("Charlie Imp")), book), Triple("a deck its roles cover", listOf(List(4) { "Alpha Wisp" } + List(2) { "Foxtrot Snare" }, null, listOf()), book), Triple("no zones", listOf(null, null, null), book),
            Triple("every block", listOf(main, null, null), one(BLOCKS)), Triple("every block alone", null, one(BLOCKS)), Triple("nothing", null, """{"title":"T"}"""), Triple("a block that cannot be written", null, one(listOf("""{"type":"later","x":NaN}"""))),
        )
        for ((name, deck, text) in zones) {
            val b = GuideBook.read(text)!!
            val resolve = { n: String -> ids[guideNameKey(n)] }
            fun case(which: String, others: List<String>?, make: () -> GuideCardIndex) {
                cases += ParityCase("$name$which", buildJsonObject {
                    put("op", "index"); put("book", text); put("cards", buildJsonObject { ids.forEach { (k, v) -> put(k, v) } }); put("texts", strs(texts)); put("asked", strs(asked)); put("others", others?.let { strs(it) } ?: JsonNull)
                    put("zones", if (others == null && deck != null) buildJsonArray { deck.forEach { z -> add(z?.let { strs(it) } ?: JsonNull) } } else JsonNull)
                }, thrown { answers(make(), texts, asked) })
            }
            if (deck == null) case("", emptyList()) { GuideCardIndex.build(b, resolve) }
            else {
                case("", null) { GuideCardIndex.build(b, deck[0], deck[1], deck[2], resolve) }
                case(", as cards beside the book", deck.filterNotNull().flatten()) { GuideCardIndex.build(b, deck.filterNotNull().flatten(), resolve) }
            }
        }
        return ParityLane("guide-names", "com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex", cases)
    }
}
