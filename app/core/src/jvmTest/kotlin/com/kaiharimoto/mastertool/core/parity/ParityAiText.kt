package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.text.Align
import com.kaiharimoto.mastertool.core.ai.text.Block
import com.kaiharimoto.mastertool.core.ai.text.CardGroup
import com.kaiharimoto.mastertool.core.ai.text.CardLine
import com.kaiharimoto.mastertool.core.ai.text.ChatBoard
import com.kaiharimoto.mastertool.core.ai.text.ChatChart
import com.kaiharimoto.mastertool.core.ai.text.ChatFollow
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.ai.text.Inline
import com.kaiharimoto.mastertool.core.ai.text.MarkdownMemo
import com.kaiharimoto.mastertool.core.ai.text.MicroCaps
import com.kaiharimoto.mastertool.core.ai.text.TableFit
import com.kaiharimoto.mastertool.core.ai.text.TableLayout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-text`: how Ai's words are drawn. Its markdown read into blocks (`ChatMarkdown`) and kept while a reply
 * streams (`MarkdownMemo`, every prefix of every sample), its charts (`ChatChart`), a table fitted to the chat
 * (`TableFit`), whether the chat follows the reader (`ChatFollow`), and labels in capitals that keep a name
 * (`MicroCaps`, with `String.uppercase()`'s full mappings over every code point). Every text is made up; card names are
 * made up too.
 */
internal object ParityAiText {
    fun lanes(): List<ParityLane> = listOf(text())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun opt(x: String?): JsonElement = x?.let { JsonPrimitive(it) } ?: JsonNull

    private fun inline(i: Inline): JsonArray = buildJsonArray {
        when (i) {
            is Inline.Text -> { add(JsonPrimitive("text")); add(JsonPrimitive(i.text)) }
            is Inline.Bold -> { add(JsonPrimitive("bold")); add(JsonPrimitive(i.text)) }
            is Inline.Italic -> { add(JsonPrimitive("italic")); add(JsonPrimitive(i.text)) }
            is Inline.Code -> { add(JsonPrimitive("code")); add(JsonPrimitive(i.text)) }
            is Inline.Card -> { add(JsonPrimitive("card")); add(JsonPrimitive(i.name)) }
        }
    }

    private fun inlines(xs: List<Inline>): JsonArray = buildJsonArray { xs.forEach { add(inline(it)) } }

    private fun line(l: CardLine): JsonArray = buildJsonArray { add(JsonPrimitive(l.count)); add(JsonPrimitive(l.name)) }

    private fun group(g: CardGroup): JsonObject = buildJsonObject { put("label", g.label); put("lines", buildJsonArray { g.lines.forEach { add(line(it)) } }) }

    private fun slot(s: ChatBoard.Slot?): JsonElement = s?.let { buildJsonArray { add(JsonPrimitive(it.name)); add(JsonPrimitive(it.set)) } } ?: JsonNull

    private fun chart(c: ChatChart.Chart): JsonObject = buildJsonObject {
        put("type", c.type.name); put("title", c.title); put("labels", strs(c.labels)); put("unit", c.unit); put("cards", c.cards)
        put("series", buildJsonArray { c.series.forEach { s -> add(buildJsonObject { put("name", s.name); put("values", buildJsonArray { s.values.forEach { add(ParityJson.double(it)) } }) }) } })
        put("max", ParityJson.double(c.max)); put("min", ParityJson.double(c.min))
    }

    private fun block(b: Block): JsonObject = when (b) {
        is Block.Heading -> buildJsonObject { put("heading", b.level); put("inlines", inlines(b.inlines)) }
        is Block.Paragraph -> buildJsonObject { put("paragraph", inlines(b.inlines)) }
        is Block.Bullets -> buildJsonObject { put("bullets", buildJsonArray { b.items.forEach { add(inlines(it)) } }) }
        is Block.Numbered -> buildJsonObject { put("numbered", buildJsonArray { b.items.forEach { add(inlines(it)) } }); put("start", b.start) }
        is Block.Code -> buildJsonObject { put("code", b.text); put("lang", b.lang) }
        is Block.Quote -> buildJsonObject { put("quote", inlines(b.inlines)) }
        is Block.Table -> buildJsonObject {
            put("table", buildJsonArray { b.header.forEach { add(inlines(it)) } })
            put("rows", buildJsonArray { b.rows.forEach { r -> add(buildJsonArray { r.forEach { add(inlines(it)) } }) } })
            put("align", strs(b.align.map { it.name }))
        }
        Block.Rule -> buildJsonObject { put("rule", true) }
        is Block.Chart -> buildJsonObject { put("chart", chart(b.chart)) }
        is Block.Cards -> buildJsonObject { put("cards", buildJsonArray { b.lines.forEach { add(line(it)) } }); put("groups", buildJsonArray { b.groups.forEach { add(group(it)) } }) }
        is Block.Deck -> buildJsonObject { put("deck", buildJsonArray { b.sections.forEach { add(group(it)) } }) }
        is Block.Compare -> buildJsonObject { put("out", group(b.out)); put("into", group(b.into)) }
        is Block.Line -> buildJsonObject { put("line", buildJsonArray { b.steps.forEach { s -> add(buildJsonArray { add(opt(s.card)); add(inlines(s.action)) }) } }) }
        is Block.Board -> buildJsonObject { put("board", board(b.board)) }
        is Block.Pending -> buildJsonObject { put("pending", b.what) }
    }

    private fun board(x: ChatBoard): JsonObject = buildJsonObject {
        put("monsters", buildJsonArray { x.monsters.forEach { add(slot(it)) } }); put("emz", buildJsonArray { x.extraMonsters.forEach { add(slot(it)) } })
        put("spells", buildJsonArray { x.spells.forEach { add(slot(it)) } }); put("field", slot(x.field))
        put("hand", buildJsonArray { x.hand.forEach { add(line(it)) } }); put("gy", buildJsonArray { x.graveyard.forEach { add(line(it)) } })
        put("banished", buildJsonArray { x.banished.forEach { add(line(it)) } })
    }

    private fun blocks(xs: List<Block>): JsonArray = buildJsonArray { xs.forEach { add(block(it)) } }

    private val samples = listOf(
        "Caf\u00e9 \u2014 \u00fcber alles\n\nSecond paragraph \u00e9\u00e9\n\n- a list\n\nlast words \ud83d\ude00\n\nend",
        "## Plan\n\nAdd **three** [[Card A]].\n\n- one\n- two\n\n1. first\n2. second\n\n```\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |",
        "# H1\n###### six\n####### seven\n#nospace\n> quoted\n> more\n>\n\n---\n***\n___\n* star\n  continued\n\u2022 dot\n- \n-x",
        "a *italic* and _under_ and * not * and word*star* and `code` and ``` and **bold** and **open and [[ ]] and [[Card B]] [[x",
        "| x | `a|b` | c\\|d |\n| :--- | :---: | ---: |\n| 1 | 2 | 3 |\nafter\n\n| no rule |\n| still |",
        "```chart\n{\"type\": \"bar\", \"labels\": [\"1\", \"2\"], \"series\": [{\"name\": \"s\", \"values\": [42, 67.5]}], \"unit\": \"%\"}\n```\n\n```chart\n{\"labels\": []}\n```",
        "```cards\n3 Card A\nCard B x2\n## Extra\n[[Card C]]\n4x Card D\nnone\n```\n\n```cards\n\n```",
        "```deck\nSide:\n2 Card S\nMain Deck (40):\n3 Card A\nExtra: Card E, 2 Card F\n```\n\n```deck\nnothing: \n```",
        "```compare\n- Card A\n+ 2 Card B\n\u2212Card C\n```\n```compare\nIn: Card X\nOut: Card Y\n```\n```compare\nBefore: 1 Card P\nAfter: Card Q\n```",
        "```line\n1. [[Card A]]: summon it\n2) [[Card B]] \u2014 search\n- then pass\n\u2022 [[Card C]], end\nx [[Card D]] late\n```",
        "```board\nMonsters: Card A, - , Card B (set)\nEMZ: [[Card L]]\nSpells/Traps: Card S (face-down), empty\nField: \u2014, Card F\nHand: 2 Card H, Card I\nGY: Card G\nBanished: Card X\nNotes: ignored\n```",
        "```board\nnothing here\n```\n```combo\n\n```\n```weird lang\nbody\n```",
        "12. twelve\n13) thirteen\n  more\n1234. not\n\ntext before\n# heading after text",
        "line one\r\nline two\rthree\n\n- a\n\n\n- b",
        "unclosed fence\n```python\nprint(1)",
        "\ud83c\udccf **\ud83c\udccf** [[\ud83c\udccf Card]] *\ud83c\udccf*",
        "# a\u2028b\n- x\u0085y",
        "a|b\n--|--\n1|2\n\na|b\n||--|\n1|2\n\na|b\n--||\n1|2\n\na|b\n|--|\n1|2",
        "a|b\n |  :--:  |\t-- | \n1|2\n\na|b\n|-|-|\n1|2\n\na|b\n|- -|--|\n1|2\n\na|b\n|::--|--|\n1|2\n\na|b\n|\n1|2",
    )

    private fun text(): ParityLane {
        val cases = ArrayList<ParityCase>()
        for ((i, s) in (samples + ParityStir.texts("replies", samples, listOf("```", "```chart\n", "```cards\n", "```deck\n", "```line\n", "```board\n", "\n", "\n\n", "**", "*", "_", "`", "|", "| a | b |\n", "|---|---|\n", "# ", "- ", "1. ", "  - ", "[[", "]]", "[a](https://x.invalid)", "> ", "{", "}", ":", "~~", "\\"))).withIndex()) {
            for (streaming in listOf(false, true)) {
                cases += ParityCase("parse $i $streaming", buildJsonObject { put("op", "parse"); put("text", s); put("streaming", streaming) }, blocks(ChatMarkdown.parse(s, streaming)))
            }
            cases += ParityCase("settled $i", buildJsonObject { put("op", "settled"); put("text", s) }, JsonPrimitive(ChatMarkdown.settled(s)))
            cases += ParityCase("words $i", buildJsonObject { put("op", "words"); put("text", s) }, buildJsonObject {
                put("cards", strs(ChatMarkdown.cards(s))); put("plain", ChatMarkdown.plain(s))
                put("cardLines", buildJsonArray { ChatMarkdown.cardLines(s).forEach { add(line(it)) } })
                put("groups", buildJsonArray { ChatMarkdown.cardGroups(s).forEach { add(group(it)) } })
                put("deck", ChatMarkdown.deck(s)?.let { block(it) } ?: JsonNull); put("compare", ChatMarkdown.compare(s)?.let { block(it) } ?: JsonNull)
                put("line", ChatMarkdown.line(s)?.let { block(it) } ?: JsonNull); put("board", ChatMarkdown.board(s)?.let { board(it) } ?: JsonNull)
            })
            // The memo, a prefix at a time, streaming, then the whole text settled.
            val memo = MarkdownMemo()
            cases += ParityCase("memo $i", buildJsonObject { put("op", "memo"); put("text", s) }, buildJsonArray {
                val u = s.length
                var k = 0
                while (k <= u) {
                    add(blocks(memo.parse(s.substring(0, k), streaming = true)))
                    k += 5
                    if (k in 1 until u && s[k - 1].isHighSurrogate()) k++
                }
                add(blocks(memo.parse(s, streaming = false)))
            })
        }
        val inlines = listOf("", "*", "**", "a**", "_a_b_", "x_a_", "*a *", "* a*", "[[]]", "[[ ]]x", "`", "``", "a`b`c`", "\u00e9*x*", "2*x*", " *x*", "\u00a0*x*")
        cases += ParityCase("inlines", buildJsonObject { put("op", "inlines"); put("texts", strs(inlines)) }, buildJsonArray { inlines.forEach { add(inlines(ChatMarkdown.inline(it))) } })
        // Charts.
        val charts = listOf(
            "{\"labels\": [\"a\"], \"values\": [1]}", "{\"type\": \"Pie\", \"labels\": [\"a\", \"b\"], \"values\": [\"40%\", \" 60 \"], \"cards\": \"TRUE\"}",
            "{type: stacked, labels: [a, b], series: [{name: x, values: [1, -2]}, {name: y, data: [3, 4]}]}",
            "{type: stacked, labels: [a, b], series: [{name: x, values: [-5, 1]}, {name: y, values: [10, 2]}]}", "{\"type\": \"donut3\", \"labels\": [\"a\"]}",
            "{\"type\": 7, \"labels\": [\"a\"], \"values\": [1]}", "{\"labels\": [\"a\"], \"series\": {\"x\": 1}}", "{\"labels\": [\"a\"], \"series\": []}",
            "{\"labels\": [\"a\"], \"series\": [1]}", "{\"labels\": [\"a\", \"b\"], \"values\": [1]}", "{\"labels\": [\"a\"], \"series\": [{\"values\": [1, 2]}]}",
            "{\"labels\": [\"a\"], \"values\": [\"x\"]}", "{\"labels\": [\"a\"], \"values\": [null]}", "{\"labels\": [\"a\"], \"values\": [\"Infinity\"]}",
            "{\"labels\": [\"a\"], \"values\": [[1]]}", "{\"labels\": [\"a\"], \"values\": 1}", "{\"labels\": \"a\"}", "{}", "[1]", "not json", "",
            "{\"labels\": [" + (1..31).joinToString(",") { "\"$it\"" } + "], \"values\": [1]}",
            "{\"labels\": [\"a\"], \"series\": [" + (1..5).joinToString(",") { "{\"values\": [$it]}" } + "]}",
            "{\"type\": \"line\", \"title\": \"T\", \"unit\": \"cards\", \"labels\": [\"a\", null, 3], \"values\": [0.5, 1e2, \"2.5\"]}",
            "  {\"labels\": [\"a\"], \"values\": [\"5f\"]}  ",
        )
        for ((i, c) in (charts + ParityStir.documents("charts", charts)).withIndex()) {
            val r = ChatChart.parse(c)
            cases += ParityCase("chart $i", buildJsonObject { put("op", "chart"); put("text", c) }, r.fold(
                { buildJsonObject { put("ok", chart(it)) } },
                { e -> buildJsonObject { put("refused", if (e is IllegalArgumentException && ours(e.message)) e.message!! else "json") } },
            ))
        }
        val values = listOf(0.0, 42.0, 4.2, 0.42, 0.425, 0.435, -1.005, 1.0 / 3, 31.0, 38.1, 33.76, 1e21, -0.004, 100.5, 2.675, 0.125, -0.125)
        cases += ParityCase("chart words", buildJsonObject { put("op", "chartWords") }, buildJsonObject {
            put("label", buildJsonArray { for (u in listOf("", "%", "cards")) add(strs(values.map { ChatChart.label(it, u) })) })
            put("labels", buildJsonArray { for (u in listOf("", "%")) add(strs(ChatChart.labels(values, u))); add(strs(ChatChart.labels(listOf(31.0, 38.1), "%"))); add(strs(ChatChart.labels(emptyList(), ""))) })
            put("fixed", buildJsonArray { for (p in 0..2) add(strs(values.map { ChatChart.fixed(it, p) })) })
            put("ticks", buildJsonArray { listOf(0.0, -3.0, 1.0, 7.0, 40.0, 81.0, 100.0, 0.3, 123.0, 9.5).forEach { m -> add(buildJsonArray { ChatChart.ticks(m).forEach { add(ParityJson.double(it)) } }) } })
            put("ticks6", buildJsonArray { ChatChart.ticks(81.0, 6).forEach { add(ParityJson.double(it)) } })
        })
        // TableFit, its floats given and answered as doubles.
        val fits = listOf(
            listOf(listOf(100f, 50f), listOf(40f, 50f), 400f, 0f), listOf(listOf(100f, 200f), listOf(40f, 30f), 250f, 10f),
            listOf(listOf(100f, 200f), listOf(90f, 180f), 200f, 0f), listOf(listOf(100f, 200f), listOf(150f), 220f, 4f),
            listOf(emptyList<Float>(), emptyList<Float>(), 10f, 0f), listOf(listOf(60f, 60f, 60f), listOf(60f, 60f, 60f), 170f, 0f),
            listOf(listOf(10.5f, 20.25f), listOf(3f, 4f), 25f, 1.5f),
            listOf(listOf(100f, 200f), listOf(150f, 50f), 250f, 0f),
        )
        for ((i, f) in fits.withIndex()) {
            @Suppress("UNCHECKED_CAST")
            val natural = f[0] as List<Float>
            @Suppress("UNCHECKED_CAST")
            val minimum = f[1] as List<Float>
            val layout = TableFit.fit(natural, minimum, f[2] as Float, f[3] as Float)
            cases += ParityCase("fit $i", buildJsonObject {
                put("op", "fit"); put("natural", buildJsonArray { natural.forEach { add(ParityJson.double(it.toDouble())) } })
                put("minimum", buildJsonArray { minimum.forEach { add(ParityJson.double(it.toDouble())) } })
                put("available", ParityJson.double((f[2] as Float).toDouble())); put("gap", ParityJson.double((f[3] as Float).toDouble()))
            }, when (layout) {
                is TableLayout.Widths -> buildJsonObject { put("widths", buildJsonArray { layout.widths.forEach { add(ParityJson.double(it.toDouble())) } }) }
                TableLayout.Stacked -> buildJsonObject { put("stacked", true) }
            })
        }
        val follow = ChatFollow()
        cases += ParityCase("follow", buildJsonObject { put("op", "follow") }, buildJsonArray {
            add(JsonPrimitive(follow.following)); add(JsonPrimitive(follow.shouldFollow(false))); add(JsonPrimitive(follow.shouldFollow(true)))
            follow.readerScrolled(false); add(JsonPrimitive(follow.following)); add(JsonPrimitive(follow.shouldFollow(false)))
            follow.sent(); add(JsonPrimitive(follow.following))
            follow.readerScrolled(true); add(JsonPrimitive(follow.shouldFollow(false)))
            add(JsonPrimitive(ChatFollow(false).following))
        })
        // MicroCaps and Kotlin's full upper case.
        val caps = listOf(
            "Ask Ai", "Ai's notes", "Ai\u2019s notes", "Ai'sx", "air Maiden Ai", "AiAi", "xAi", "Ai2", "stra\u00dfe Ai", "\u0149 Ai", "Ai's", "Ai'", "\u00e9Ai",
            "Chessy and Ai", "\ud83c\udccfAi", "Ai\ud835\udc00",
        )
        cases += ParityCase("micro caps", buildJsonObject { put("op", "caps"); put("texts", strs(caps)) }, buildJsonArray {
            for (keep in listOf(setOf("Ai"), setOf("Ai", "Chessy"), emptySet(), setOf(" ", ""), setOf("A", "Ai"))) add(strs(caps.map { MicroCaps.of(it, keep) }))
        })
        cases += ParityCase("uppercase in full", buildJsonObject { put("op", "upperSpecial") }, buildJsonArray {
            for (cp in 0 until 0x110000) {
                if (cp in 0xD800..0xDFFF) continue
                val s = String(Character.toChars(cp))
                val up = s.uppercase()
                if (up != String(Character.toChars(Character.toUpperCase(cp)))) add(buildJsonArray { add(JsonPrimitive(cp)); add(JsonPrimitive(up)) })
            }
        })
        return ParityLane("ai-text", "com.kaiharimoto.mastertool.core.ai.text.*", cases)
    }

    /** Whether a chart's refusal is in Kotlin's own words, not kotlinx's. */
    private fun ours(m: String?): Boolean = m != null && (
        m.startsWith("unknown chart type ") || m == "a chart needs labels" || m.startsWith("at most ") || m == "each series is an object" ||
            m == "series is a list" || m == "a chart needs a series" || m.contains(" values for ") || m == "values are a list of numbers" ||
            m == "values are numbers" || m.endsWith(" is not a number") || m == "values are finite numbers"
        )
}
