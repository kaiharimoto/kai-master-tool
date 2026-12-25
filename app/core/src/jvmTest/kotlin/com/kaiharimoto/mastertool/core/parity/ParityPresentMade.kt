package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.parity.ParityPresent.answered
import com.kaiharimoto.mastertool.core.parity.ParityPresent.EVERY
import com.kaiharimoto.mastertool.core.parity.ParityPresent.ask
import com.kaiharimoto.mastertool.core.parity.ParityPresent.deck
import com.kaiharimoto.mastertool.core.parity.ParityPresent.doc
import com.kaiharimoto.mastertool.core.parity.ParityPresent.strings
import com.kaiharimoto.mastertool.core.present.Anim
import com.kaiharimoto.mastertool.core.present.DeckFocus
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Fill
import com.kaiharimoto.mastertool.core.present.ModuleRef
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileOrigin
import com.kaiharimoto.mastertool.core.present.ProfileSource
import com.kaiharimoto.mastertool.core.present.Run
import com.kaiharimoto.mastertool.core.present.RunStyle
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.Stat
import com.kaiharimoto.mastertool.core.present.ThemeOverride
import com.kaiharimoto.mastertool.core.present.Transition
import com.kaiharimoto.mastertool.core.present.ai.PresentBrief
import com.kaiharimoto.mastertool.core.present.ai.PresentReport
import com.kaiharimoto.mastertool.core.present.ai.PresentWriter
import com.kaiharimoto.mastertool.core.present.ai.RestyleBrief
import com.kaiharimoto.mastertool.core.present.modules.GroupOdds
import com.kaiharimoto.mastertool.core.present.modules.MatchRow
import com.kaiharimoto.mastertool.core.present.modules.ModuleInput
import com.kaiharimoto.mastertool.core.present.modules.Modules
import com.kaiharimoto.mastertool.core.present.modules.Pick
import com.kaiharimoto.mastertool.core.present.modules.RoundRow
import com.kaiharimoto.mastertool.core.present.modules.Shoutout
import com.kaiharimoto.mastertool.core.present.modules.SideMatchup
import com.kaiharimoto.mastertool.core.present.modules.SideTurn
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/*
 * R7.7a, what Present makes and what Ai does in it.
 *
 * present-modules: every module from much, little and nothing; a slide made again from newer data, what was changed or
 * added by hand kept; and which matchup a siding slide is about.
 * present-writer: Ai's operations, each made, each refused in Kotlin's words, and in batches where one stops the rest.
 * present-report: a presentation in words, what is wrong with a slide, and what "Build with Ai" and "Restyle" ask.
 *
 * Cards are made up: "Lantern 4" is passcode 900000004, and no other name is a card.
 */
internal object ParityPresentMade {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("present-modules", "com.kaiharimoto.mastertool.core.present.modules.Modules and what it is made from", modules()),
        ParityLane("present-writer", "com.kaiharimoto.mastertool.core.present.ai.PresentWriter", writer()),
        ParityLane("present-report", "com.kaiharimoto.mastertool.core.present.ai: PresentReport, PresentBrief, RestyleBrief", report()),
    )

    private fun doc(i: ModuleInput): String = PresentCodec.json.encodeToString(ModuleInput.serializer(), i)

    // ---- present-modules ----------------------------------------------------------------------------------------------

    private val constants = listOf(
        Modules.SIDING, Modules.MATCHUPS, Modules.PERFORMERS, Modules.TOURNAMENT, Modules.SHOUTOUTS, Modules.ODDS, Modules.RATIOS, Modules.GET_THE_DECK, Modules.TECH, Modules.COMBO, Modules.DECKLIST,
        Modules.PARAM_MATCHUP, Modules.all.joinToString(),
    )

    private fun card(n: Int) = 900000000 + n

    private val siding = ModuleInput(
        title = "Regional", matchups = listOf(
            SideMatchup("Marsh Choir", SideTurn(listOf(card(1), card(1)), listOf(card(31)), "Slow them"), SideTurn(listOf(card(2)), listOf(card(32)), " "), "They go wide", listOf(card(9))),
            SideMatchup("Tin Orchard", SideTurn(note = "Nothing moves"), SideTurn(emptyList(), listOf(card(32)), "One in")), SideMatchup("marsh choir", second = SideTurn(listOf(card(3)))),
        ),
    )

    private fun rows(n: Int) = List(n) { i -> MatchRow("Deck ${i + 1}", i / 7.0, i, 0.505, 2, 0.995, 200, 0.004, 1, 1 - i / 9.0, i * 3, i) }

    private fun odds(n: Int) = List(n) { i -> GroupOdds("Group ${i + 1}", 0.125 * i, 1.0 / (i + 1), i * 2, i) }

    private val picks = List(10) { Pick(card(it + 1), if (it % 3 == 1) " " else "Reason ${it + 1}") }

    private val people = listOf(Shoutout("logo.png", "Brook", "@brook", "Thanks"), Shoutout(name = "Sable", line = "Always"), Shoutout(handle = "@only"), Shoutout()) + List(4) { Shoutout(name = "More $it") }

    private val inputs: List<Pair<String, ModuleInput>> = listOf(
        "nothing" to ModuleInput(), "a blank title" to ModuleInput(title = "  "), "siding" to siding, "siding, no title" to siding.copy(title = ""),
        "one row" to ModuleInput(rows = rows(1), expected = 0.555), "seven rows" to ModuleInput(title = "Against the field", rows = rows(7)), "twelve rows" to ModuleInput(rows = rows(12), expected = 1.0),
        "rates of no games" to ModuleInput(rows = listOf(MatchRow("Deck", 0.6, 0, 0.0, 4, 0.0, 0, 1.0, 1, 0.5, 0))), "strong and weak" to ModuleInput(strong = picks.take(2), weak = listOf(Pick(card(5)))), "a pick" to ModuleInput(picks = picks.take(1)), "three picks" to ModuleInput(title = "Why these", picks = picks.take(3)), "ten picks" to ModuleInput(picks = picks),
        "an event" to ModuleInput(subtitle = "Autumn Open", rounds = listOf(RoundRow(3, "Tin Orchard", "2-1"), RoundRow(1, "Marsh Choir", "2-0"), RoundRow(3, "Again", "0-2")), record = "2-1", placement = "Top 8"),
        "ten rounds" to ModuleInput(rounds = List(10) { RoundRow(10 - it, "Deck $it", "W") }, record = " "), "one person" to ModuleInput(shoutouts = people.take(1)), "four people" to ModuleInput(shoutouts = people.take(4)), "eight people" to ModuleInput(shoutouts = people),
        "two groups" to ModuleInput(odds = odds(2)), "four groups" to ModuleInput(odds = odds(4), handSize = 6), "eight groups" to ModuleInput(odds = odds(8)), "a group of none" to ModuleInput(odds = odds(1)),
        "a code" to ModuleInput(code = "ydke://AAAA!!!", params = mapOf("event" to "e1")), "odd numbers" to ModuleInput(expected = 1e12, rows = listOf(MatchRow("Deck", 0.005, 1, -0.5, 1, 1e300, 1, 0.014999999999999999, 1, 1.0 / 3, 1)), odds = listOf(GroupOdds("G", 0.285, 0.995, 3))),
    )

    private fun modules(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(constants)))
        val words = Modules.all + listOf("", "LATER", "siding")
        add(ParityCase("words", ask("words") { put("words", strings(words)) }, buildJsonObject {
            put("name", strings(words.map(Modules::name))); put("line", strings(words.map(Modules::line))); put("manual", strings(words.map { Modules.manual(it).toString() }))
        }))
        for ((name, input) in inputs) add(ParityCase("missing from $name", ask("missing") { put("input", doc(input)); put("words", strings(words)) }, strings(words.map { Modules.missing(it, input) })))
        // What each module reads, and every module with nothing and with a title.
        val reads = mapOf(
            Modules.SIDING to listOf("siding", "siding, no title"), Modules.MATCHUPS to listOf("one row", "rates of no games", "seven rows", "twelve rows", "odd numbers"), Modules.PERFORMERS to listOf("strong and weak"), Modules.TECH to listOf("a pick", "three picks", "ten picks"),
            Modules.COMBO to listOf("a pick", "three picks", "ten picks"), Modules.TOURNAMENT to listOf("an event", "ten rounds"), Modules.SHOUTOUTS to listOf("one person", "four people", "eight people"),
            Modules.ODDS to listOf("two groups", "four groups", "eight groups", "odd numbers"), Modules.RATIOS to listOf("eight groups", "a group of none"), Modules.GET_THE_DECK to listOf("a code"), Modules.DECKLIST to listOf("seven rows"),
        )
        for (type in Modules.all + "LATER") for (name in listOf("nothing", "a blank title") + reads[type].orEmpty()) {
            val input = inputs.first { it.first == name }.second
            add(ParityCase("$type from $name", ask("generate") { put("type", type); put("input", doc(input)) }, strings(Modules.generate(type, input, 99L, DuelRandom.forEntry(11, 0)).map(::doc))))
        }
        add(ParityCase("numbers that are not finite", ask("notFinite"), buildJsonArray {
            for (bad in listOf(Double.NaN, Double.POSITIVE_INFINITY)) add(answered { JsonPrimitive(Modules.generate(Modules.MATCHUPS, ModuleInput(expected = bad), 0L, DuelRandom.forEntry(11, 0)).size) })
        }))
        // Every shape a kept input may have.
        val kept = listOf(null, "", "{", "[]", "{}", """{"title":7,"later":1}""", """{"picks":[{"card":"900000001"}],"rounds":[{"round":1,"opponent":"a","result":"b"}]}""", """{"picks":[{"note":"no card"}]}""", """{"rows":[{"name":"n","first":"0.5","share":null}],"expected":null}""", """{"odds":[{"name":"n","opening":1,"count":2}]}""", """{"odds":[{"name":"n","opening":1,"openingSecond":2.5,"count":2}],"handSize":null}""", """{"rows":[{"name":"n","first":NaN}]}""")
        add(ParityCase("inputs read back", ask("inputs") { put("kept", strings(kept)) }, strings(kept.map { doc(Modules.inputOf(it?.let { t -> ModuleRef("SIDING", mapOf("input" to t)) })) } + doc(Modules.inputOf(null)) + doc(Modules.inputOf(ModuleRef("SIDING"))))))
        val one = ModuleInput(matchups = listOf(SideMatchup("m")), rows = listOf(MatchRow("r")), picks = listOf(Pick(1)), rounds = listOf(RoundRow(1, "a", "b")), shoutouts = listOf(Shoutout()), odds = listOf(GroupOdds("g", 0.5, 0.5, 1)))
        add(ParityCase("every default of an input", ask("defaults") { put("input", doc(one)) }, JsonPrimitive(EVERY.encodeToString(ModuleInput.serializer(), one))))
        // A slide made again, what the person touched left alone.
        val first = Modules.generate(Modules.ODDS, ModuleInput(odds = odds(3)), 1L, DuelRandom.forEntry(12, 0)).first()
        val fresh = Modules.generate(Modules.ODDS, ModuleInput(title = "Newer", odds = odds(5)), 2L, DuelRandom.forEntry(12, 1)).first()
        val own = Element("mine", Element.TEXT, paras = listOf(Para.of("my own")))
        val olds = listOf(
            "untouched" to first,
            "one changed by hand" to first.copy(notes = "mine", elements = first.elements.map { if (it.id.endsWith("odds1")) it.copy(edited = true, x = 0.77f) else it }),
            "one added, one taken out" to first.copy(title = "Retitled", elements = listOf(own) + first.elements.filterNot { it.id.endsWith("-title") }),
            "a slot the new one has not" to first.copy(elements = first.elements + first.elements[0].copy(id = "${first.id}-gone") + own.copy(id = "${first.id}x-odds0") + own.copy(id = first.id)),
            "every one changed" to first.copy(elements = first.elements.map { it.copy(edited = true) }), "nothing left" to first.copy(elements = emptyList()),
        )
        val stray = fresh.copy(elements = fresh.elements + own.copy(id = "stray"))
        for ((name, old) in olds) add(ParityCase("made again, $name", ask("refresh") { put("old", doc(old)); put("fresh", doc(stray)) }, JsonPrimitive(doc(Modules.refresh(old, stray)))))
        val made = Modules.generate(Modules.SIDING, siding, 3L, DuelRandom.forEntry(12, 2))
        val was = Modules.generate(Modules.SIDING, siding, 1L, DuelRandom.forEntry(12, 3))
        fun unlinked(s: Slide) = s.copy(module = s.module!!.copy(params = s.module!!.params - Modules.PARAM_MATCHUP))
        fun retitled(s: Slide, words: String, edited: Boolean = false) = s.copy(elements = s.elements.map { if (it.id.endsWith("-title")) it.copy(paras = listOf(Para.of(words)), edited = edited) else it })
        val only = Modules.generate(Modules.SIDING, siding.copy(matchups = siding.matchups.drop(1).take(1)), 1L, DuelRandom.forEntry(12, 4)).first()
        val about = listOf(
            "its link" to was[1], "a link in another case" to was[0].let { s -> s.copy(module = s.module!!.copy(params = s.module!!.params + (Modules.PARAM_MATCHUP to "TIN ORCHARD"))) }, "a link to one gone" to was[0].let { s -> s.copy(module = s.module!!.copy(params = mapOf(Modules.PARAM_MATCHUP to "Gone"))) },
            "its title" to unlinked(was[1]), "its title changed, its slide's not" to retitled(unlinked(was[1]), "vs Tin Orchard, again"), "its title changed by hand" to retitled(unlinked(was[1]).copy(title = "Siding vs Marsh Choir"), "vs Tin Orchard", true),
            "neither" to retitled(unlinked(was[1]).copy(title = "Mine"), "Mine"), "neither, but one matchup" to retitled(unlinked(only).copy(title = "Mine"), "vs "), "no matchups yet" to Modules.generate(Modules.SIDING, ModuleInput(), 1L, DuelRandom.forEntry(12, 5)).first(),
            "no module" to Slide("s", "Siding vs Tin Orchard"), "another module" to first, "another module linked" to first.copy(module = ModuleRef("TECH", mapOf("matchup" to "x"))), "a module gone" to first.copy(module = ModuleRef("LATER")),
        )
        for ((name, slide) in about) add(ParityCase("refreshed by $name", ask("refreshed") { put("old", doc(slide)); put("made", strings(made.map(::doc))) }, buildJsonObject {
            put("matchup", Modules.matchupOf(slide))
            for ((of, slides) in listOf("today's" to made, "nothing" to emptyList(), "unlinked" to made.map(::unlinked))) put(of, when (val r = Modules.refreshed(slide, slides)) {
                is Modules.Refreshed.Made -> "made ${doc(r.slide)}"
                is Modules.Refreshed.Gone -> "gone ${r.why}"
            })
        }))
    }

    // ---- present-writer -----------------------------------------------------------------------------------------------

    private fun cardOf(name: String): Int? = name.removePrefix("Lantern ").toIntOrNull()?.takeIf { name.startsWith("Lantern ") && it in 1..60 }?.let { card(it) }

    private val base = run {
        val slides = listOf(
            SlideLayouts.slide(SlideLayouts.TITLE, DuelRandom.forEntry(13, 0)).copy(id = "t", title = "Title"), Slide("w", "Whole", deck = DeckFocus(all = true)),
            Slide("m", module = ModuleRef("TECH"), elements = listOf(Element("m-title", Element.TEXT, 0f, 0f, 1f, 0.2f, anchor = Element.ANCHOR_STAGE, paras = listOf(Para(listOf(Run("old", RunStyle(size = 40f))), Para.ALIGN_RIGHT))), Element("box", Element.SHAPE, 100f, 100f, animations = listOf(Anim("x", order = 4))))),
            Slide("g", deck = DeckFocus(groups = listOf("g1"))), Slide("c", layout = SlideLayouts.CARD_FOCUS, elements = listOf(Element("slot", Element.CARD, anchor = Element.ANCHOR_STAGE, w = 0.3f, h = 0.9f))), Slide("z", "End card", SlideLayouts.END_CARD),
        )
        Presentation("p", "Parade", deck = deck, slides = slides, webcam = WebcamZone(true, WebcamZone.LEFT_COLUMN))
    }

    private fun write(p: Presentation, ops: String): JsonObject = answered {
        val r = PresentWriter.apply(p, Json.parseToJsonElement(ops).jsonArray.map { it.jsonObject }, PresentWriter.Context(::cardOf, 0L, DuelRandom.forEntry(14, 0)))
        buildJsonObject { put("doc", if (r.presentation == p) "unchanged" else doc(r.presentation)); put("lines", strings(r.lines)); put("ok", r.ok); put("touched", r.touched) }
    }

    /** One operation each, every part of it given and most of them given wrong. */
    private val each: List<String> = buildList {
        fun op(action: String, vararg more: String) = more.forEach { add("""{"action":"$action"${if (it.isEmpty()) "" else ",$it"}}""") }
        op("later", "", "\"slide\":1"); add("{}"); add("""{"action":null}"""); add("""{"action":["x"]}"""); add("""{"action":7}""")
        op(
            "set_props", "", "\"name\":\"New\",\"creator\":\"Brook\",\"style\":\"Build-Up\",\"theme\":\"master dark\"", "\"style\":\"build up\"", "\"style\":\"SLIDES\"", "\"style\":\"loud\"", "\"theme\":\"gone\"", "\"name\":7,\"style\":null",
            "\"webcam\":{\"enabled\":\"FALSE\",\"preset\":\"top_left\",\"size\":\"large\",\"shape\":\"circle\",\"fill\":\"chroma\",\"border\":\"#123\"}", "\"webcam\":{\"enabled\":7,\"size\":\"tiny\",\"fill\":\"gold\",\"border\":null}", "\"webcam\":{\"size\":\"\"}",
            "\"webcam\":{\"preset\":\"middle\"}", "\"webcam\":{\"shape\":\"star\"}", "\"webcam\":true", "\"colors\":{\"accent\":\"#123456\",\"bg\":7,\"text\":null}", "\"colors\":{}", "\"colors\":{\"accent\":[]}", "\"colors\":7",
            "\"heading_font\":\"BEBAS\",\"body_font\":\"playfair display\",\"flat\":true", "\"heading_font\":\"gone\"", "\"body_font\":\"Comic\"", "\"flat\":\"True\"", "\"flat\":\"yes\"",
        )
        op("apply_theme", "", "\"theme\":\"neon\"", "\"theme\":\"Clean\"", "\"theme\":\"\"")
        op("steps_from_groups", "")
        op(
            "set_steps", "", "\"steps\":[]", "\"steps\":[7,{\"title\":\"A\",\"groups\":[\"OPENERS\",\"g2\"],\"note\":\"n\",\"note_place\":\"Side\",\"notes\":\"say\"},{\"cards\":[\"Lantern 1\",900000021],\"note_place\":\"under\"},{\"all\":false,\"note_place\":\"none\"},{\"cards\":[\"Lantern 2\"],\"all\":\"true\",\"note_place\":\"bottom\"}]",
            "\"steps\":[{\"groups\":[\"Gone\"]}]", "\"steps\":[{\"cards\":[\"Nobody\",\"Lantern 1\",null,\"Also\"]}]", "\"steps\":[{\"cards\":[\"Lantern 50\",900000099]}]", "\"steps\":[{\"groups\":[[]]}]", "\"steps\":[{\"cards\":[[],{},\"900000001\"]}]", "\"steps\":[{\"groups\":7,\"cards\":7,\"title\":7}]", "\"steps\":{}",
        )
        op(
            "add_slide", "", "\"layout\":\"title\",\"slots\":{\"title\":\"Hello\",\"subtitle\":\"There\"}", "\"layout\":\"gone\",\"title\":\"Named\",\"after\":\"1\"", "\"layout\":\"DECK\"", "\"layout\":\"DECK\",\"deck\":{\"cards\":[\"Lantern 3\"]},\"notes\":\"n\",\"after\":\"z\"",
            "\"layout\":\"TWO_COLUMN\",\"slots\":{\"body\":\"- one\\n  \\u2022 two\\nthree\\n-four\",\"right\":\"r\"}", "\"layout\":\"TWO_COLUMN\",\"slots\":{\"left\":\"l\",\"caption\":\"none here\"}", "\"layout\":\"CARDS_ROW\",\"slots\":{\"cards\":[\"Lantern 1\",\"Lantern 2\"],\"caption\":\"c\"}",
            "\"layout\":\"CARD_FOCUS\",\"slots\":{\"card\":\"Lantern 7\",\"title\":\"${"A long title ".repeat(6)}\"}", "\"layout\":\"CARD_FOCUS\",\"slots\":{\"card\":[\"Lantern 7\",\"Lantern 8\"]}", "\"layout\":\"CARD_FOCUS\",\"slots\":{\"card\":null}", "\"layout\":\"CARD_FOCUS\",\"slots\":{\"card\":\"Nobody\"}",
            "\"layout\":\"BIG_NUMBER\",\"slots\":{\"number\":{\"value\":61,\"label\":\"wins\"}}", "\"layout\":\"BIG_NUMBER\",\"slots\":{\"number\":7}", "\"layout\":\"CARDS_ROW\",\"slots\":{\"cards\":null}", "\"layout\":\"BLANK\",\"transition\":\"push\"", "\"layout\":\"BLANK\",\"transition\":\"spin\"", "\"layout\":\"BLANK\",\"transition\":null",
            "\"layout\":\"BLANK\",\"transition\":{\"kind\":\"zoom\",\"duration_ms\":\"900\",\"direction\":\"up\"}", "\"layout\":\"BLANK\",\"transition\":{\"kind\":\"spin\",\"duration_ms\":1.5}", "\"layout\":\"BLANK\",\"transition\":[]", "\"layout\":\"BLANK\",\"elements\":[{\"type\":\"text\",\"text\":\"a\"},{\"type\":\"STAT\"}]",
            "\"layout\":\"BLANK\",\"elements\":[7]", "\"layout\":\"BLANK\",\"after\":\"gone\"", "\"layout\":\"BLANK\",\"after\":6", "\"layout\":\"BLANK\",\"after\":7", "\"layout\":\"BLANK\",\"after\":\"0\"", "\"layout\":\"BLANK\",\"elements\":[{\"type\":\"TEXT\",\"role\":\"TITLE\",\"text\":\"${"word ".repeat(20)}\"}]",
        )
        op(
            "edit_slide", "", "\"slide\":2,\"title\":\"T\",\"notes\":\"N\",\"hidden\":true,\"camera\":\"off\"", "\"slide\":\"w\",\"camera\":\"\"", "\"slide\":\"w\",\"camera\":\"right_column\"", "\"slide\":\"w\",\"camera\":\"custom\"", "\"slide\":\"w\",\"camera\":\"away\"", "\"slide\":\"w\",\"camera\":\"Default\"",
            "\"slide\":\"w\",\"background\":\"#123\"", "\"slide\":\"w\",\"background\":null", "\"slide\":\"w\",\"background\":{\"kind\":\"LINEAR\",\"stops\":[\"#1\",\"#2\"],\"angle\":\" 45 \",\"later\":1}", "\"slide\":\"w\",\"background\":[1]", "\"slide\":\"w\",\"background\":{\"stops\":7}", "\"slide\":\"w\",\"deck\":{\"groups\":[\"Bridges\"]}",
            "\"slide\":\"t\",\"slots\":{\"title\":\"New words\"},\"transition\":{\"kind\":7}", "\"slide\":0", "\"slide\":7", "\"slide\":\"gone\"", "\"slide\":-1", "\"slide\":[1]", "\"slide\":\"+1\"", "\"slide\":\"w\",\"hidden\":\"maybe\"",
        )
        op("set_notes", "\"slide\":1", "\"slide\":1,\"notes\":\"Hello\"", "\"slide\":1,\"notes\":null", "\"notes\":\"x\"")
        op(
            "add_element", "\"slide\":1", "\"slide\":1,\"element\":{}", "\"slide\":1,\"element\":{\"type\":\"blob\"}", "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"Hi\",\"size\":\"NaN\"}", "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"Hi\",\"size\":1e39}", "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"Hi\",\"size\":\"-Infinity\"}", "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"Hi\",\"box\":[100,200,300,50],\"color\":\"@accent\",\"size\":40,\"bold\":true,\"italic\":\"true\",\"align\":\"Centre\",\"font\":\"Marker\"}",
            "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"Hi\",\"font\":\"mono\",\"align\":\"right\",\"bold\":false}", "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"Hi\",\"align\":\"justify\",\"size\":\"NaN\"}", "\"slide\":1,\"element\":{\"type\":\"text\",\"box\":[0.1,0.2,0.3,0.4]}", "\"slide\":1,\"element\":{\"type\":\"text\",\"w\":0.5}",
            "\"slide\":1,\"element\":{\"type\":\"text\",\"x\":0.5}", "\"slide\":1,\"element\":{\"type\":\"text\",\"x\":0.5,\"w\":1.01,\"h\":1.01}", "\"slide\":1,\"element\":{\"type\":\"text\",\"box\":[1,2,3]}", "\"slide\":1,\"element\":{\"type\":\"text\",\"box\":[\"NaN\",\"Infinity\",null,\"1e39\",5]}", "\"slide\":1,\"element\":{\"type\":\"text\",\"box\":[\"NaN\",\"-Infinity\",\"1e39\",-5]}",
            "\"slide\":1,\"element\":{\"type\":\"text\",\"box\":[1e9,-1e9,1e30,9999]}", "\"slide\":1,\"element\":{\"type\":\"text\",\"anchor\":\"STAGE\",\"box\":[100,200,300,50]}", "\"slide\":1,\"element\":{\"type\":\"card\",\"cards\":[\"Lantern 1\",\"Lantern 2\"]}", "\"slide\":1,\"element\":{\"type\":\"card\",\"cards\":[\"Lantern 1\"]}",
            "\"slide\":1,\"element\":{\"type\":\"card\",\"cards\":[\"Nobody\"]}", "\"slide\":1,\"element\":{\"type\":\"shape\",\"id\":\"mine\",\"shape\":\"STAR\",\"fill\":\"@accent\"}", "\"slide\":1,\"element\":{\"type\":\"shape\",\"fill\":{\"kind\":\"RADIAL\"}}", "\"slide\":1,\"element\":{\"type\":\"shape\",\"fill\":null}", "\"slide\":1,\"element\":{\"type\":\"shape\",\"fill\":[]}",
            "\"slide\":1,\"element\":{\"type\":\"shape\",\"fill\":{\"angle\":\"x\"}}", "\"slide\":1,\"element\":{\"type\":\"text\",\"paras\":7}", "\"slide\":1,\"element\":{\"type\":\"text\",\"text\":\"a\",\"font\":\"gone\"}", "\"slide\":1,\"element\":{\"type\":\"camera\",\"box\":[1,2,300,400]}", "\"slide\":1,\"element\":[]", "\"slide\":1,\"element\":{\"type\":\"image\",\"media\":\"a.png\",\"opacity\":\" 0.5\"}",
        )
        op(
            "update_element", "\"slide\":3", "\"slide\":3,\"element\":\"gone\"", "\"slide\":3,\"element\":\"box\"", "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"text\":\"new\\n- lines\"}", "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"box\":[100,200,800,300]}", "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"w\":800}",
            "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"box\":[0.1,0.1,0.5,0.5]}", "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"anchor\":\"STAGE\",\"x\":3}", "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"anchor\":\"STAGE\",\"x\":900}", "\"slide\":3,\"element\":\"m-title\",\"patch\":{\"id\":\"other\",\"type\":\"shape\",\"size\":\"12\"}",
            "\"slide\":3,\"element\":\"box\",\"patch\":{\"fill\":\"#1\",\"stroke\":{\"width\":9}}", "\"slide\":3,\"element\":\"box\",\"patch\":{\"x\":0.1,\"y\":0.1,\"w\":0.5,\"h\":0.5}", "\"slide\":3,\"element\":\"box\",\"patch\":{\"cards\":[900000001]}", "\"slide\":3,\"element\":\"box\",\"patch\":{\"type\":\"blob\"}", "\"slide\":3,\"element\":\"box\",\"patch\":{\"x\":\"word\"}", "\"slide\":3,\"element\":\"box\",\"patch\":{}",
            "\"slide\":3,\"element\":\"box\",\"patch\":{\"animations\":null,\"rotation\":\"1e39\"}", "\"slide\":5,\"element\":\"slot\",\"patch\":{\"cards\":[\"Lantern 1\",\"Lantern 4\"]}", "\"slide\":1,\"element\":\"slot\",\"patch\":{}",
        )
        op("remove", "\"slide\":2", "\"slide\":3,\"element\":\"box\"", "\"slide\":3,\"element\":\"gone\"", "")
        op("reorder", "\"slide\":1", "\"slide\":1,\"to\":3", "\"slide\":\"z\",\"to\":\"1\"", "\"slide\":1,\"to\":99", "\"slide\":4,\"to\":-5", "\"slide\":1,\"to\":2.5")
        op("duplicate_slide", "\"slide\":3", "\"slide\":\"z\"")
        op(
            "set_animation", "\"slide\":3", "\"slide\":3,\"element\":\"box\"", "\"slide\":3,\"element\":\"box\",\"clear\":true", "\"slide\":3,\"element\":\"box\",\"clear\":false,\"kind\":\"Emphasis\"", "\"slide\":3,\"element\":\"box\",\"kind\":\"exit\",\"effect\":\"fly_left\",\"trigger\":\"with_previous\",\"duration_ms\":100,\"delay_ms\":-5",
            "\"slide\":3,\"element\":\"box\",\"kind\":\"emphasis\",\"effect\":\"spin\",\"trigger\":\"after_previous\"", "\"slide\":3,\"element\":\"box\",\"effect\":\"melt\",\"trigger\":\"later\"", "\"slide\":1,\"element\":\"box\"", "\"slide\":2,\"element\":\"x\"",
        )
    }

    private fun writer(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(PresentWriter.ACTIONS)))
        fun case(name: String, p: Presentation, ops: String) = add(ParityCase(name, ask("write") { put("doc", doc(p)); put("ops", ops) }, write(p, ops)))
        each.forEachIndexed { i, op -> case("operation ${i + 1}: ${op.take(120).replace("\"", "")}", base, "[$op]") }
        ParityStir.documents("operations", each).forEachIndexed { i, op -> case("shaken ${i + 1}", base, "[$op]") }
        // A profile's slide takes its title and its reason, and nothing it worked out by itself.
        val style = RunStyle(size = 50f)
        fun words(id: String, name: String, text: String, role: String = Element.ROLE_BODY) = Element(id, Element.TEXT, name = name, role = role, paras = listOf(Para.of(text, style)))
        val reasons = Slide("r", "Kept", notes = "kept", source = ProfileSource(focus = card(1), zone = "M", copies = 3, kind = "card"), elements = listOf(words("n", "Copies", "3"), words("h", "Title", "Kept", Element.ROLE_TITLE), words("x", "Explanation", "As it was")))
        val profile = base.copy(slides = listOf(
            reasons, reasons.copy(id = "i", source = ProfileSource(kind = "index")), reasons.copy(id = "l", elements = reasons.elements.map { it.copy(locked = true) }), reasons.copy(id = "d", elements = reasons.elements + reasons.elements.map { it.copy(id = it.id + "2") }),
            reasons.copy(id = "f", elements = reasons.elements.map { it.copy(paras = it.paras + Para.of("more", RunStyle(italic = true))) }), reasons.copy(id = "b", elements = emptyList()), reasons.copy(id = "e", elements = reasons.elements.map { it.copy(paras = emptyList()) }),
            reasons.copy(id = "k", elements = reasons.elements + words("h2", "Title", "Shaped", Element.ROLE_TITLE).copy(type = Element.SHAPE)),
            reasons.copy(id = "s", elements = reasons.elements.map { if (it.role == Element.ROLE_TITLE) it.copy(type = Element.SHAPE) else it }),
        ))
        val slots = listOf(
            "{}", "{\"title\":\"New\"}", "{\"title\":\"New\\nlines\"}", "{\"body\":\"Because\"}", "{\"left\":\"Because\"}", "{\"body\":\"One\\nTwo\"}", "{\"body\":\"As it was\"}", "{\"body\":\"\"}", "{\"title\":\"New\",\"body\":\"Because\"}", "{\"body\":\"a\",\"left\":\"b\"}", "{\"body\":null,\"left\":\"b\"}", "{\"caption\":\"c\"}",
            "{\"cards\":[]}", "{\"title\":null}", "{\"title\":[1]}", "{\"body\":[1]}", "{\"left\":7}", "{\"title\":\"New\",\"right\":\"r\"}",
        )
        for (s in profile.slides) for (given in slots) case("a profile's slide ${s.id}, ${given.replace("\"", "")}", profile, """[{"action":"edit_slide","slide":"${s.id}","notes":"n","slots":$given}]""")
        val bare = base.copy(deck = null, slides = base.slides.take(1))
        for (op in listOf("""{"action":"steps_from_groups"}""", """{"action":"set_steps"}""", """{"action":"add_slide","layout":"deck"}""", """{"action":"add_slide","deck":{}}""", """{"action":"remove","slide":1}""", """{"action":"add_slide"}""", """{"action":"edit_slide","slide":2}""")) case("with no deck, ${op.replace("\"", "")}", bare, "[$op]")
        case("a deck of nothing", base.copy(deck = deck.copy(main = emptyList(), extra = emptyList(), side = emptyList())), """[{"action":"set_steps","steps":[{}]}]""")
        case("nothing asked", base, "[]")
        case("to a presentation of no slides", base.copy(slides = emptyList()), """[{"action":"add_slide","layout":"BLANK"},{"action":"add_slide","layout":"END_CARD"},{"action":"add_slide","layout":"BLANK"}]""")
        case("two slides of one id", base.copy(slides = listOf(Slide("a", "one"), Slide("a", "two", elements = listOf(Element("e", Element.TEXT))))), """[{"action":"set_notes","slide":2,"notes":"n"},{"action":"set_animation","slide":2,"element":"e"},{"action":"duplicate_slide","slide":2}]""")
        case("a batch, all made", base, """[{"action":"set_props","theme":"neon","name":"Renamed"},{"action":"add_slide","layout":"TITLE_BODY","slots":{"title":"Why it wins","body":"- One\n- Two"}},{"action":"set_animation","slide":"m","element":"box"},{"action":"set_animation","slide":"m","element":"box","kind":"exit"},{"action":"reorder","slide":"m","to":1},{"action":"remove","slide":"w"},{"action":"apply_theme","theme":"arena"}]""")
        case("a transition's time alone", base, """[{"action":"edit_slide","slide":1,"transition":"push"},{"action":"edit_slide","slide":1,"transition":{"duration_ms":300}},{"action":"edit_slide","slide":1,"transition":{"direction":"up"}}]""")
        val two = Slide("two", elements = listOf(Element("e", Element.TEXT, paras = listOf(Para.of("a", align = Para.ALIGN_RIGHT), Para.of("b", align = Para.ALIGN_CENTER)))))
        case("words over two lines aligned two ways", base.copy(slides = listOf(two)), """[{"action":"update_element","slide":1,"element":"e","patch":{"text":"new"}}]""")
        case("a theme over colours of one's own", base, """[{"action":"set_props","colors":{"accent":"#123456"}},{"action":"apply_theme","theme":"neon"}]""")
        case("a batch the third stops", base, """[{"action":"set_notes","slide":1,"notes":"kept"},{"action":"add_slide","layout":"QUOTE"},{"action":"set_notes","slide":"gone","notes":"x"},{"action":"set_props","name":"never"}]""")
        case("a batch the first stops", base, """[{"action":"nope"},{"action":"set_props","name":"never"}]""")
        case("a batch one of whose operations throws", base, """[{"action":"set_props","name":"kept"},{"action":"set_props","colors":{"bg":{}}}]""")
        val words = listOf("Spotlight", "slides", "BUILD-UP", "build up", "buildup", "build__up", "", "loud")
        add(ParityCase("styles by name", ask("styles") { put("words", strings(words)) }, strings(words.map(PresentWriter::styleOf))))
        val asked = listOf("""{}""", """{"enabled":true,"size":"S"}""", """{"preset":"gone"}""", """{"shape":"pill","border":""}""")
        add(ParityCase("a camera's zone", ask("webcam") { put("asked", strings(asked)) }, strings(asked.map { a ->
            PresentWriter.webcamOf(WebcamZone(), Json.parseToJsonElement(a).jsonObject).fold({ PresentCodec.json.encodeToString(WebcamZone.serializer(), it) }, { "refused: ${it.message}" })
        })))
        // An element that cannot be written cannot be changed: one in memory whose words are sized by no number.
        val sizeless = Element("e", Element.TEXT, paras = listOf(Para(listOf(Run("w", RunStyle(size = Float.NaN))))))
        add(ParityCase("an element that cannot be written", ask("unwritten"), answered { JsonPrimitive(PresentWriter.elementOf(JsonObject(emptyMap()), sizeless, PresentWriter.Context(::cardOf, 0L, DuelRandom.forEntry(1, 1))).id) }))
        // Canvas numbers over a stage's box with no stage handed in: its anchor changes and its fractions stay.
        val staged = Element("e", Element.TEXT, 0.1f, 0.2f, 0.3f, 0.4f, anchor = Element.ANCHOR_STAGE)
        val patches = listOf("""{"x":500}""", """{"x":-1.011}""", """{"x":1.01}""", """{"box":[500,"x"]}""")
        add(ParityCase("a patch with no stage", ask("stageless") { put("element", doc(staged)); put("patches", strings(patches)) }, strings(patches.map { doc(PresentWriter.elementOf(Json.parseToJsonElement(it).jsonObject, staged, PresentWriter.Context(::cardOf, 0L, DuelRandom.forEntry(1, 1)))) })))
    }

    // ---- present-report -----------------------------------------------------------------------------------------------

    private val reportConstants = listOf(
        PresentReport.WORDS.toString(), PresentReport.SMALLEST.toString(), PresentReport.CONTRAST.toString(), PresentBrief.SHORT, PresentBrief.STANDARD, PresentBrief.DEEP,
        PresentBrief.LENGTHS.joinToString(), PresentBrief.TONE_TEACHING, PresentBrief.TONE_HYPE, PresentBrief.TONE_CALM, PresentBrief.TONES.joinToString(), PresentBrief.OFFERED.joinToString(),
        RestyleBrief.SUGGESTIONS.joinToString(),
    )

    private fun report(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(reportConstants)))
        fun words(n: Int) = List(n) { "word" }.joinToString(" ")
        fun t(id: String, text: String, x: Float, y: Float, w: Float, h: Float, role: String = Element.ROLE_NONE, style: RunStyle = RunStyle(), fill: Fill? = null) = Element(id, Element.TEXT, x, y, w, h, role = role, fill = fill, paras = text.split('\n').map { Para.of(it, style) })
        val busy = Slide(
            "busy", "Busy", notes = words(50), hidden = false, camera = "CUSTOM", cameraBox = Box(1300f, 600f, 500f, 400f), transition = Transition("PUSH"), layout = SlideLayouts.TITLE_BODY, elements = listOf(
                t("on", "Over the camera", 1200f, 500f, 400f, 400f), t("touch", "Barely", 1000f, 580f, 310f, 60f), t("off", "Away", -3f, 100f, 400f, 100f), t("edge", "Fits", -2f, -2f, 1924f, 90f, Element.ROLE_TITLE), t("low", "Down", 100f, 1000f, 100f, 83f), t("small", "tiny", 10f, 10f, 200f, 100f, style = RunStyle(size = 25.9f)),
                t("tall", words(30), 0f, 200f, 300f, 60f), t("faint", "grey", 0f, 300f, 300f, 60f, style = RunStyle(color = "#EEEEEE")), t("sub", "muted", 0f, 400f, 300f, 90f, Element.ROLE_SUBTITLE), t("cap", "on fill", 0f, 400f, 300f, 90f, Element.ROLE_CAPTION, fill = Fill.solid("#555555")), t("nocolour", "x", 0f, 0f, 90f, 90f, style = RunStyle(color = "blue"), fill = Fill.solid("red")),
                t("hair", "Away", -2.1f, 100f, 400f, 100f), t("foot", "Down", 100f, 1000f, 100f, 81f), t("sill", "Down", 100f, 1000f, 100f, 82.1f), t("least", "just read", 100f, 100f, 400f, 100f, style = RunStyle(size = PresentReport.SMALLEST)), t("tight", "a\nb\nc\nd\ne", 0f, 300f, 400f, 150f, style = RunStyle(size = 40f)),
                t("even", "a\nb\nc\nd\ne\nf\ng\nh", 0f, 300f, 400f, 250f, style = RunStyle(size = 40f)),
                t("thin", "a thin word", 500f, 100f, 5f, 40f), t("snug", "a\nb\nc", 0f, 300f, 400f, 100f, style = RunStyle(size = 40f)),
                Element("slot", Element.CARD, 0f, 0f, 10f, 10f), Element("slots", Element.CARDS, 0f, 0f, 10f, 10f, cards = listOf(card(1), card(99))), Element("pic", Element.IMAGE, 0f, 0f, 10f, 10f), Element("shape", Element.SHAPE, 0.4f, 0.5f, 0.1f, 0.1f, shape = "STAR", anchor = Element.ANCHOR_STAGE, edited = true, stat = Stat("61%", "wins"), animations = List(7) { Anim("a$it", order = it) }),
                Element("cam", Element.CAMERA, 1300f, 600f, 500f, 400f), Element("empty", Element.TEXT, paras = listOf(Para())),
            ) + listOf(Element.ROLE_NONE, Element.ROLE_TITLE, Element.ROLE_SUBTITLE, Element.ROLE_BODY, Element.ROLE_CAPTION, "LATER").map { t("as$it", words(30), 0f, 200f, 500f, 60f, it) },
        )
        val slides = listOf(
            busy, Slide("quiet"), Slide("said", "", notes = " ", hidden = true, section = "S"), Slide("whole", "Whole", deck = DeckFocus(all = true, note = "All of it"), notes = "n"), Slide("part", deck = DeckFocus(groups = listOf("g1", "gone"), cards = listOf(card(5), card(77))), notes = words(20)),
            Slide("none", deck = DeckFocus(), module = ModuleRef("TECH")), Slide("lost", deck = DeckFocus(cards = listOf(1)), camera = "HIDDEN"), Slide("paper", background = Fill.solid("#141414"), notes = "n", elements = listOf(t("ink", "\u3000 a\u00a0b \u2003 c\n\n d", 100f, 100f, 900f, 300f))), Slide("full", elements = listOf(t("all", words(PresentReport.WORDS), 100f, 100f, 1700f, 800f))), Slide("line", background = Fill(Fill.LINEAR, "later"), elements = listOf(t("long", "x".repeat(81), 100f, 100f, 900f, 50f))),
        )
        val shows = listOf(
            "a full one" to Presentation("p", "Parade", deck = deck, creator = "Rill", slides = slides, webcam = WebcamZone(true, WebcamZone.TOP_LEFT, shape = WebcamZone.SHAPE_PILL)), "told in slides" to Presentation("p", "Parade", style = "SLIDES", theme = "neon", deck = deck, slides = slides, themeOverride = ThemeOverride(mapOf("muted" to "#111111"))),
            "built up under a camera" to Presentation("p", "Parade", style = "BUILD_UP", theme = "clean", deck = deck.copy(groups = emptyList(), deckId = null), slides = slides, webcam = WebcamZone(true, WebcamZone.CUSTOM, box = Box(500f, 200f, 900f, 700f))),
            "no deck" to Presentation("p", "", slides = slides), "an empty deck" to Presentation("p", "n", deck = deck.copy(main = emptyList(), extra = emptyList(), side = emptyList()), slides = slides.drop(3)), "nothing" to Presentation("p", "n"),
        )
        val name: (Int) -> String? = { id -> if (id - 900000000 in 1..40) "Lantern ${id - 900000000}" else null }
        // What a slide rests on, words past where they were cut once, and cues beside their clicks.
        val rest = ProfileSource(listOf("c1", "c2"), "s1", "Brook", "M", card(5), 3, kind = "card")
        val sourced = Presentation("p", "Sourced", deck = deck, profile = ProfileOrigin("l"), slides = listOf(
            Slide("one", "One", source = rest, notes = "${words(90)}\n---\nafter", elements = listOf(t("long", words(60), 100f, 100f, 1700f, 800f), Element("in", Element.TEXT, 0f, 0f, 90f, 90f, paras = listOf(Para.of("61% + 7 = \u2014 \u00b7 \u2212 x")), animations = listOf(Anim("a1"))))),
            Slide("two", "Two", source = rest.copy(focus = card(77), copies = null, credit = "", topic = "", zone = "S"), notes = "a\n---\nb"), Slide("three", source = ProfileSource()), Slide("four", source = rest.copy(focus = null, chapters = emptyList(), topic = " "), notes = "x\n---"), Slide("five", hidden = true, notes = "x\n---\ny\n---\nz"),
            Slide("signs", notes = "n", elements = listOf(t("dots", List(40) { "\u00b7 - + =" }.joinToString(" ") + " " + words(45), 100f, 100f, 1700f, 800f), Element("none", Element.TEXT, paras = listOf(Para.of("\u00d7"))))),
        ))
        val pages = (-1..8).flatMap { start -> listOf(-1, 0, 1, 2, 6, 7, Int.MAX_VALUE).map { start to it } } + listOf(Int.MIN_VALUE to 1, Int.MAX_VALUE to 1)
        add(ParityCase("an outline a page at a time", ask("pages") { put("doc", doc(sourced)); put("pages", strings(pages.map { "${it.first} ${it.second}" })) }, strings(pages.map { (start, count) -> PresentReport.outline(sourced, name, start, count) })))
        for ((of, p) in shows + ("one made from a guide" to sourced)) {
            add(ParityCase("$of, its outline", ask("outline") { put("doc", doc(p)) }, JsonPrimitive(PresentReport.outline(p, name))))
            add(ParityCase("$of, what is wrong", ask("check") { put("doc", doc(p)) }, buildJsonArray { for (i in -1..p.slides.size) add(strings(PresentReport.check(p, i, name))) }))
            add(ParityCase("$of, its deck in words", ask("deckWords") { put("doc", doc(p)) }, strings((-1..p.slides.size).map { PresentReport.deckWords(p, it, name) })))
        }
        val briefs = listOf(
            PresentBrief(), PresentBrief("p1", length = PresentBrief.SHORT, tone = PresentBrief.TONE_HYPE, modules = listOf(Modules.SIDING, Modules.ODDS, "LATER"), script = false, extra = " Make it quick \n"),
            PresentBrief(deckId = "d1", deckName = "Parade", style = "BUILD_UP", length = PresentBrief.DEEP, tone = PresentBrief.TONE_CALM, extra = " "), PresentBrief(deckName = " ", style = "SLIDES", length = "LATER", tone = "LATER"),
        )
        add(ParityCase("what Build with Ai asks", ask("briefs"), strings(briefs.map { it.message() } + briefs.map { it.slides.toString() })))
        val lengths = PresentBrief.LENGTHS + PresentBrief.TONES + "LATER"
        add(ParityCase("lengths and tones", ask("lengths") { put("words", strings(lengths)) }, strings(lengths.map { "${PresentBrief.minutes(it)} ${PresentBrief.lengthName(it)} ${PresentBrief.lengthLine(it)} ${PresentBrief.toneName(it)}" })))
        val restyles = listOf(RestyleBrief("p1", " Neon, loud "), RestyleBrief("p1", " ", "s4", 4, false, true), RestyleBrief("p1", "x", "s4", 4, true, false), RestyleBrief("p1", "x", null, 4, false, true))
        add(ParityCase("what Restyle asks", ask("restyles"), strings(restyles.map { it.message() })))
    }
}
