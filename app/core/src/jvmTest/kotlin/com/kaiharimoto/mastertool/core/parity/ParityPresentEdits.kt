package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.parity.ParityPresent.answered
import com.kaiharimoto.mastertool.core.parity.ParityPresent.ask
import com.kaiharimoto.mastertool.core.parity.ParityPresent.deck
import com.kaiharimoto.mastertool.core.parity.ParityPresent.doc
import com.kaiharimoto.mastertool.core.parity.ParityPresent.drawn
import com.kaiharimoto.mastertool.core.parity.ParityPresent.strings
import com.kaiharimoto.mastertool.core.parity.ParityPresent.text
import com.kaiharimoto.mastertool.core.present.Anim
import com.kaiharimoto.mastertool.core.present.Chart
import com.kaiharimoto.mastertool.core.present.ChartSeries
import com.kaiharimoto.mastertool.core.present.DeckFocus
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Fill
import com.kaiharimoto.mastertool.core.present.ModuleRef
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Run
import com.kaiharimoto.mastertool.core.present.RunStyle
import com.kaiharimoto.mastertool.core.present.Shadow
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.Stroke
import com.kaiharimoto.mastertool.core.present.ThemeOverride
import com.kaiharimoto.mastertool.core.present.edit.Align
import com.kaiharimoto.mastertool.core.present.edit.EditHistory
import com.kaiharimoto.mastertool.core.present.edit.EditorEdits
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.edit.RichText
import com.kaiharimoto.mastertool.core.present.edit.SlideClip
import com.kaiharimoto.mastertool.core.present.edit.SlidePicks
import com.kaiharimoto.mastertool.core.present.edit.SlideZoom
import com.kaiharimoto.mastertool.core.present.edit.Snap
import com.kaiharimoto.mastertool.core.present.edit.Transform
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.random.Random

/*
 * R7.7a, Present's edits.
 *
 * present-edits: every edit made to one presentation, the deck's slides made from its groups, the editor's own edits, the
 * slides picked in the sorter, and undo and redo over long runs of edits, every one undone giving back the same document.
 * present-shapes: boxes snapped, lined up, spaced, sized by every handle at many turns, and the slide zoomed.
 * present-text: styled words edited as plain text, with cases drawn from a seed.
 *
 * An edit is a list of words: what is done, then to what. Ids in one word are parted by spaces.
 */
internal object ParityPresentEdits {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("present-edits", "com.kaiharimoto.mastertool.core.present.edit: PresentEdits, EditorEdits, SlidePicks, EditHistory", edits()),
        ParityLane("present-shapes", "com.kaiharimoto.mastertool.core.present.edit: Snap, Align, Transform, SlideZoom", shapes()),
        ParityLane("present-text", "com.kaiharimoto.mastertool.core.present.edit.RichText", richText()),
    )

    // ---- present-edits ------------------------------------------------------------------------------------------------

    private val constants = listOf(
        PresentEdits.FORWARD, PresentEdits.BACKWARD, PresentEdits.FRONT, PresentEdits.BACK, SlideClip.ELEMENTS, SlideClip.SLIDES,
    )

    private val base = run {
        fun el(id: String, group: String? = null, anchor: String = Element.ANCHOR_CANVAS) =
            Element(id, Element.TEXT, 10f, 20f, 30f, 40f, anchor = anchor, group = group, paras = listOf(Para.of("Rill plays")), animations = listOf(Anim("x$id"), Anim("y$id", order = 1)))
        Presentation(
            "p", "Parade", deck = deck, creator = "Rill",
            slides = listOf(
                Slide("t", "Title", SlideLayouts.TITLE, elements = listOf(el("a", "g"), el("b"), el("c", "g"), el("d", "h", Element.ANCHOR_STAGE), el("e", "h"))),
                Slide("w", deck = DeckFocus(all = true), notes = "The whole of it"), Slide("m", module = ModuleRef("TECH"), elements = listOf(el("a"), el("b"))),
                Slide("o", deck = DeckFocus(groups = listOf("g1"))), Slide("z", layout = SlideLayouts.END_CARD),
            ),
        )
    }

    private fun set(ids: String): Set<String> = ids.split(' ').filter { it.isNotEmpty() }.toSet()

    /** One edit made. The runner makes the same from the same words. */
    private fun made(p: Presentation, e: List<String>, random: Random): Presentation = when (e[0]) {
        "steps" -> PresentEdits.stepsFromGroups(p, random)
        "add" -> PresentEdits.addSlide(p, SlideLayouts.slide(e[1], random), e.getOrNull(2)?.toInt())
        "hide" -> PresentEdits.updateSlide(p, e[1]) { it.copy(hidden = !it.hidden) }
        "drop" -> PresentEdits.removeSlides(p, set(e[1]))
        "copy" -> PresentEdits.duplicateSlides(p, set(e[1]), random)
        "move" -> PresentEdits.moveSlides(p, e[1].split(' '), e[2].toInt())
        "put" -> PresentEdits.addElements(p, e[1], listOf(Element("new", Element.SHAPE), Element("newer", Element.TEXT)))
        "name" -> PresentEdits.updateElements(p, e[1], set(e[2])) { it.copy(name = e[3], x = it.x + 1f) }
        "erase" -> PresentEdits.removeElements(p, e[1], set(e[2]))
        "twin" -> PresentEdits.duplicateElements(p, e[1], set(e[2]), e[3].toFloat(), random).first
        "order" -> PresentEdits.order(p, e[1], set(e[2]), e[3])
        "group" -> PresentEdits.group(p, e[1], set(e[2]), random)
        "ungroup" -> PresentEdits.ungroup(p, e[1], set(e[2]))
        "creator" -> EditorEdits.setCreator(p, e[1])
        "retell" -> EditorEdits.retell(p, e[1])
        else -> error("no edit ${e[0]}")
    }

    private val every: List<List<String>> = listOf(
        listOf("steps"), listOf("add", "TITLE"), listOf("add", "BLANK", "-1"), listOf("add", "QUOTE", "2"), listOf("add", "BLANK", "99"), listOf("add", "BLANK", "-7"), listOf("hide", "w"), listOf("hide", "gone"),
        listOf("drop", "w z gone"), listOf("drop", ""), listOf("copy", "t m"), listOf("copy", "gone"), listOf("move", "o t", "4"), listOf("move", "z", "0"), listOf("move", "t w", "1"), listOf("move", "t", "99"), listOf("move", "z", "-3"),
        listOf("move", "gone", "1"), listOf("put", "w"), listOf("put", "gone"), listOf("name", "t", "a c", "Lead"), listOf("name", "m", "b", "Lead"), listOf("name", "m", "gone", "Lead"), listOf("erase", "t", "a e gone"),
        listOf("twin", "t", "a c b d", "24.0"), listOf("twin", "t", "gone", "24.0"), listOf("twin", "gone", "a", "24.0"), listOf("twin", "m", "a", "-0.5"),
        listOf("order", "t", "b d", "FRONT"), listOf("order", "t", "b d", "BACK"), listOf("order", "t", "a b d", "FORWARD"), listOf("order", "t", "a b d", "BACKWARD"), listOf("order", "t", "d e", "FORWARD"), listOf("order", "t", "a b", "BACKWARD"),
        listOf("order", "t", "a", "LATER"), listOf("group", "t", "b d"), listOf("group", "t", "b"), listOf("group", "m", "a b"), listOf("ungroup", "t", "a c"), listOf("ungroup", "m", "a"),
        listOf("creator", "Brook"), listOf("creator", ""), listOf("creator", "Rill"), listOf("creator", " Sable "), listOf("retell", "BUILD_UP"), listOf("retell", "SLIDES"), listOf("retell", "SPOTLIGHT"),
    )

    private fun edits(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(constants)))
        val cards = Deck(listOf(1, 1, 2).map(::CardId), listOf(CardId(3)), listOf(CardId(1)))
        val groups = DeckGroups(listOf(DeckGroup("b", "B", 4, 1), DeckGroup("a", "A", 5, 0), DeckGroup("c", "C", 6, 1)), linkedMapOf(CardId(2) to "b", CardId(1) to "a"), listOf(CardId(2), CardId(1)))
        add(ParityCase("a snapshot taken", ask("snapshot"), JsonPrimitive(doc(Presentation("p", "n", deck = PresentEdits.snapshot(cards, groups, "Small", "d9", "AS_IS", mapOf(2 to 22), 3, 77L))))))
        val bare = deck.copy(groups = emptyList(), name = " ")
        val begun = listOf(deck to "SPOTLIGHT", deck.copy(assignments = deck.assignments - 900000005 + (900000003 to "g1") + (900000007 to "g1") + (900000008 to "g1")) to "BUILD_UP", bare to "SLIDES", bare.copy(main = emptyList()) to "BUILD_UP", DeckSnapshot(name = "Empty") to "SLIDES", null to "SLIDES")
        for ((i, b) in begun.withIndex()) for (creator in listOf("Rill", " ")) {
            val from = Presentation("p9", "A name", style = b.second, deck = b.first, creator = creator, webcam = WebcamZone(true))
            add(ParityCase("a new profile ${i + 1}, by '$creator'", ask("profile") { put("from", doc(from)); put("seed", i) }, JsonPrimitive(doc(PresentEdits.newProfile("p9", "A name", b.first, b.second, "ink", from.webcam, creator, 55L, DuelRandom.forEntry(3, i))))))
        }
        for (style in Presentation.STYLES) for ((name, p) in listOf("in the middle" to base, "further in" to base.copy(slides = listOf(base.slides[0], base.slides[2], base.slides[1], base.slides[3], base.slides[4])), "none there" to base.copy(slides = base.slides.filter { it.deck == null }), "no slides" to base.copy(slides = emptyList()), "no deck" to base.copy(deck = null))) {
            val styled = p.copy(style = style)
            add(ParityCase("slides from groups, $style, $name", ask("edit") { put("doc", doc(styled)); put("edit", strings(listOf("steps"))) }, JsonPrimitive(doc(made(styled, listOf("steps"), DuelRandom.forEntry(4, 0))))))
        }
        val unplayed = base.copy(deck = deck.copy(assignments = deck.assignments.filterValues { it != "g2" } + (900000999 to "g2")))
        add(ParityCase("slides from groups, one of cards the deck has not", ask("edit") { put("doc", doc(unplayed)); put("edit", strings(listOf("steps"))) }, JsonPrimitive(doc(made(unplayed, listOf("steps"), DuelRandom.forEntry(4, 0))))))
        for (e in every) add(ParityCase("the edit ${e.joinToString(" / ")}", ask("edit") { put("doc", doc(base)); put("edit", strings(e)) }, JsonPrimitive(doc(made(base, e, DuelRandom.forEntry(4, 0))))))
        val picked = listOf("", "a", "b", "a e", "gone", "d b", "e d c b a")
        add(ParityCase("what a click selects", ask("withGroups") { put("doc", doc(base)); put("picked", strings(picked)) }, buildJsonObject {
            put("ids", strings(picked.map { PresentEdits.withGroups(base.slides[0], set(it)).joinToString(" ") }))
            put("copies", strings(picked.map { PresentEdits.duplicateElements(base, "t", set(it), 1f, DuelRandom.forEntry(4, 1)).second.joinToString(" ") }))
        }))
        // Long runs of edits, each undone and made again: the document comes back whole, a step at a time.
        val drawing = SplitMix(20_261_224)
        for (run in 1..6) {
            val list = List(14) { every[drawing.below(every.size)] }
            val limit = if (run == 6) 5 else 200
            val history = EditHistory<Presentation>(limit)
            val random = DuelRandom.forEntry(8, run)
            var now = base
            val forward = arrayListOf(now)
            for (e in list) { history.push(now, e[0]); now = made(now, e, random); forward += now }
            val back = ArrayList<Presentation>()
            while (history.canUndo) { now = history.undo(now)!!; back += now }
            val again = ArrayList<Presentation>()
            while (history.canRedo) { now = history.redo(now)!!; again += now }
            check(back == forward.dropLast(1).reversed().take(back.size) && again == forward.takeLast(again.size)) { "Kotlin's own undo is not whole" }
            add(ParityCase("a run of edits undone and made again, $run", ask("run") { put("doc", doc(base)); put("edits", buildJsonArray { list.forEach { add(strings(it)) } }); put("limit", limit); put("run", run) }, buildJsonObject {
                put("made", strings(forward.map { ParityJson.sha256(doc(it).encodeToByteArray()) }))
                put("last", doc(forward.last()))
                put("undone", strings(back.map { ParityJson.sha256(doc(it).encodeToByteArray()) }))
                put("again", strings(again.map { ParityJson.sha256(doc(it).encodeToByteArray()) }))
            }))
        }
        val scripts = listOf(
            "push type a, push type a, push type b, undo, undo, undo, redo, redo, redo", "push drag k, push drag k, seal, push drag k, undo, push x -, redo", "undo, redo, seal, undo", "push a -, push a -, clear, undo, redo",
            "push a k, undo, push a k, push a k, undo, undo", "push a k, push b -, push c k, undo, undo, redo, push d k, undo", "push 1 -, push 2 -, push 3 -, push 4 -, undo, undo, undo, undo, redo", "push a k, undo, redo, push b k, undo, undo",
        )
        for ((i, script) in scripts.withIndex()) for (limit in listOf(200, 3)) add(ParityCase("a history, ${i + 1}, holding $limit", ask("history") { put("script", script); put("limit", limit) }, strings(run {
            val history = EditHistory<Int>(limit)
            var now = 0
            script.split(", ").map { step ->
                val words = step.split(' ')
                when (words[0]) {
                    "push" -> { history.push(now, words[1], words[2].takeIf { it != "-" }); now++ }
                    "seal" -> history.seal()
                    "clear" -> history.clear()
                    "undo" -> history.undo(now)?.let { now = it }
                    else -> history.redo(now)?.let { now = it }
                }
                "$now ${history.canUndo} ${history.canRedo} ${history.undoLabel} ${history.redoLabel}"
            }
        })))
        // Undo restyle.
        fun styled(id: String, vararg colors: String, bold: Int? = null) = Element(
            id, Element.TEXT, fill = Fill.solid(colors[0]), stroke = Stroke(colors[0]), shadow = Shadow(colors[0]), corner = colors.size.toFloat(),
            paras = colors.map { c -> Para(listOf(Run("$id one", RunStyle("mono", 9f, bold, true, true, true, c, "#1", 0.1f, true)), Run("$id two", RunStyle(color = "$c!")))) },
            chart = Chart(labels = colors.toList(), series = colors.map { ChartSeries(it, listOf(1f), it) }),
        )
        val plain = Element("plain", Element.TEXT, paras = listOf(Para(listOf(Run("w", RunStyle(size = 3f)), Run("x"), Run("y"))), Para.of("z")))
        val then = Presentation("p", "Then", theme = "neon", themeOverride = ThemeOverride(dim = 0.1f), slides = listOf(Slide("a", "Then", background = Fill.solid("#1"), elements = listOf(styled("e", "red", "blue", bold = 700), styled("plain", "green"), Element("bare", Element.CHART), styled("twice", "one"), styled("twice", "two"))), Slide("gone")))
        val now = Presentation("p", "Now", theme = "ink", slides = listOf(
            Slide("new", background = Fill.solid("#2"), elements = listOf(plain)),
            Slide("a", "Now", notes = "typed since", elements = listOf(styled("e", "x", "y", "z"), plain, styled("bare", "kept"), Element("added", Element.TEXT), styled("twice", "x"))),
        ))
        for ((name, pair) in listOf("the restyle undone" to (now to then), "the other way" to (then to now), "to itself" to (now to now))) add(ParityCase(name, ask("look") { put("now", doc(pair.first)); put("before", doc(pair.second)) }, JsonPrimitive(doc(EditorEdits.restoreLook(pair.first, pair.second)))))
        // The creator's name.
        val lines = listOf("Deck profile \u00b7 Rill", "Deck profile", "\u2014 Rill", "Rillion Rill, Rill's", "rill", "Rill", "By Rill\u0301 and Rill_", "\ud83d\ude00Rill\ud83d\ude00", "xRill Rillx 7Rill", "Q, R and R")
        val names = listOf("Rill" to "Brook", " Rill " to " Sable ", "Rill" to " ", "" to "Rill", "R" to "Q", "Rill" to "Rill", "Rill" to "Rill Rill", " " to "")
        for ((i, n) in names.withIndex()) {
            val p = Presentation("p", "n", creator = n.first, slides = listOf(SlideLayouts.TITLE, SlideLayouts.END_CARD, SlideLayouts.BLANK).mapIndexed { k, l -> Slide("s$k", layout = l, elements = listOf(Element("e", Element.TEXT, paras = lines.map(Para::of)), Element("f", Element.SHAPE))) })
            add(ParityCase("the creator renamed, ${i + 1}", ask("creator") { put("doc", doc(p)); put("name", n.second) }, buildJsonObject { put("doc", doc(EditorEdits.setCreator(p, n.second))); put("line", EditorEdits.creatorLine(n.second)) }))
        }
        val words = listOf(Triple("rho rho", "rho", "rh"), Triple("Thanks an an", "an", "x"), Triple("aaa a", "a", "b"), Triple("", "a", "b"), Triple("abc", "", "b"), Triple("one-one", "one", ""), Triple("\u0665a a\u0665 a", "a", "b"))
        add(ParityCase("whole words replaced", ask("words") { put("words", buildJsonArray { words.forEach { (a, b, c) -> add(strings(listOf(a, b, c))) } }) }, strings(words.map { (a, b, c) -> EditorEdits.replaceWord(a, b, c) })))
        val room = listOf(Box(48f, 48f, 1824f, 984f), Box(500f, 0f, 200f, 90f))
        val sizes = listOf(400f to 200f, 4000f to 200f, 400f to 2000f, 0f to 0f, 100f to 81f, 180f to 81f, -5f to 10f, 10f to -5f)
        add(ParityCase("where something lands", ask("place") { put("stages", strings(room.map(::text))); put("sizes", strings(sizes.map { "${it.first},${it.second}" })) }, strings(room.flatMap { r -> sizes.flatMap { (w, h) -> listOf(0.9f, 0.5f).map { text(EditorEdits.placeIn(r, w, h, it)) } } })))
        val whole = Slide("whole", deck = DeckFocus(all = true))
        val part = Slide("part", deck = DeckFocus(cards = listOf(1)))
        val main = Slide("main", deck = DeckFocus(all = true, sections = listOf("M")))
        val other = Slide("other")
        val told = listOf(listOf(other, whole, part, other.copy(id = "x"), part.copy(id = "q")), listOf(part, other, whole), listOf(whole, whole.copy(id = "v")), listOf(whole), emptyList(), listOf(main, part, whole), listOf(whole, main), listOf(part, main))
        for ((i, slides) in told.withIndex()) add(ParityCase("a deck retold, ${i + 1}", ask("retell") { put("doc", doc(Presentation("p", "n", slides = slides))) }, buildJsonArray {
            for (from in Presentation.STYLES) for (to in Presentation.STYLES) add(EditorEdits.retell(Presentation("p", "n", style = from, slides = slides), to).let { p -> p.style + " " + p.slides.joinToString(" ") { it.id } })
        }))
        val work = listOf(emptyList(), listOf(other.copy(notes = "n")), listOf(whole), listOf(whole.copy(notes = " ")), listOf(whole.copy(notes = "n")), listOf(part.copy(deck = DeckFocus(note = "n"))), listOf(part, part.copy(elements = listOf(plain))))
        add(ParityCase("deck slides that hold work", ask("work") { put("docs", strings(work.map { doc(Presentation("p", "n", slides = it)) })) }, buildJsonArray { work.map { Presentation("p", "n", slides = it) }.forEach { add(EditorEdits.deckSlides(it)); add(EditorEdits.deckSlidesHoldWork(it)) } }))
        val typed = listOf("", " ", "12", " 1,5 ", "1.5", "1,2,3", "-7", "1e3", "NaN", "Infinity", "-1e40", "abc", "5f", "0x10", "\u0665", "1200", "+.5", "12 px")
        for ((lo, hi) in listOf(-Float.MAX_VALUE to Float.MAX_VALUE, 0f to 100f, 5f to 1f, 7f to 7f)) add(ParityCase("numbers typed, $lo to $hi", ask("number") { put("typed", strings(typed)); put("low", lo.toString()); put("high", hi.toString()) }, buildJsonArray {
            typed.forEach { t -> add(answered { EditorEdits.number(t, lo, hi)?.let { JsonPrimitive(it.toString()) } ?: JsonNull }) }
        }))
        val order = listOf("a", "b", "c", "d", "e")
        val clicks = listOf("a", "c", "e", "gone").flatMap { id -> listOf("$id plain", "$id shift", "$id ctrl", "$id both") }
        val picks = listOf(SlidePicks("b"), SlidePicks("b", setOf("d", "a")), SlidePicks("c", setOf("c", "e")), SlidePicks("lost", setOf("a", "far")))
        for ((i, p) in picks.withIndex()) add(ParityCase("slides picked, ${i + 1}", ask("picks") { put("current", p.current); put("picked", strings(p.picked)); put("order", strings(order)); put("clicks", strings(clicks)) }, buildJsonObject {
            put("all", p.all(order).joinToString(" "))
            put("clicks", strings(clicks.map { c ->
                val (id, how) = c.split(' ')
                p.click(order, id, how == "shift" || how == "both", how == "ctrl" || how == "both").let { "${it.current}: ${it.picked.sorted().joinToString(" ")}" }
            }))
        }))
    }

    // ---- present-shapes -----------------------------------------------------------------------------------------------

    private val shapeConstants = listOf(
        Align.LEFT, Align.CENTER, Align.RIGHT, Align.TOP, Align.MIDDLE, Align.BOTTOM, Transform.MIN.toString(), SlideZoom.MIN.toString(), SlideZoom.MAX.toString(), SlideZoom.STEP.toString(),
        SlideZoom.ROOM.toString(),
    )

    private fun shapes(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(shapeConstants)))
        add(ParityCase("the handles", ask("handles"), strings(Transform.Handle.entries.map { "${it.hx},${it.hy}" })))
        val random = SplitMix(20_261_225)
        fun box() = Box(random.between(0, 60) * 10f, random.between(0, 40) * 10f, random.between(1, 20) * 10f, random.between(1, 20) * 10f)
        repeat(24) { i ->
            val moving = if (i % 3 == 0) box() else box().let { it.copy(x = it.x + drawn(random, -4, 4, 8), y = it.y + drawn(random, -4, 4, 8)) }
            val targets = List(i % 5) { box() } + if (i % 2 == 0) listOf(Box.CANVAS) else emptyList()
            val threshold = listOf(0f, 5f, 8f, 25f)[i % 4]
            add(ParityCase("snapped, ${i + 1}", ask("snap") { put("moving", text(moving)); put("targets", strings(targets.map(::text))); put("threshold", threshold.toString()) }, Snap.move(moving, targets, threshold).let { s ->
                strings(listOf("${s.dx},${s.dy}") + s.guides.map { "${it.vertical},${it.at},${it.from},${it.to}" })
            }))
        }
        val held = Box(100f, 0f, 50f, 50f)
        val beside = listOf(Box(100f, 200f, 50f, 50f), Box(100.5f, 400f, 20f, 20f), Box(99.5f, -300f, 20f, 20f))
        add(ParityCase("a guide past edges half a point off", ask("snap") { put("moving", text(held)); put("targets", strings(beside.map(::text))); put("threshold", "8.0") }, Snap.move(held, beside, 8f).let { s ->
            strings(listOf("${s.dx},${s.dy}") + s.guides.map { "${it.vertical},${it.at},${it.from},${it.to}" })
        }))
        for (n in listOf(0, 1, 2, 3, 6)) {
            val boxes = List(n) { box() } + if (n == 6) listOf(box().copy(x = 0f), box().copy(x = -0f)) else emptyList()
            add(ParityCase("$n boxes lined up and spaced", ask("align") { put("boxes", strings(boxes.map(::text))); put("to", "10.0,20.0,1000.0,500.0") }, buildJsonObject {
                for (edge in listOf(Align.LEFT, Align.CENTER, Align.RIGHT, Align.TOP, Align.MIDDLE, Align.BOTTOM, "LATER")) {
                    put(edge, strings(Align.align(boxes, edge).map(::text)))
                    put("$edge to", strings(Align.align(boxes, edge, Box(10f, 20f, 1000f, 500f)).map(::text)))
                }
                put("across", strings(Align.distribute(boxes, true).map(::text)))
                put("down", strings(Align.distribute(boxes, false).map(::text)))
            }))
        }
        val turns = listOf(0f, 30f, 45f, 90f, 137.5f, 180f, -90f, 360f, 725f)
        val drags = listOf(0f to 0f, 40f to 25f, -130f to 60f, 12.5f to -300f)
        for (b in listOf(Box(100f, 80f, 200f, 100f), Box(-20.5f, 7f, 33f, 150f), Box(0f, 0f, 0f, 50f))) for (turn in turns) {
            add(ParityCase("${text(b)} turned $turn, sized", ask("resize") { put("box", text(b)); put("turn", turn.toString()); put("drags", strings(drags.map { "${it.first},${it.second}" })) }, strings(Transform.Handle.entries.map { h ->
                drags.joinToString(" ") { (dx, dy) -> listOf(false to false, true to false, false to true, true to true).joinToString(";") { (keep, centre) -> text(Transform.resize(b, turn, h, dx, dy, keep, centre)) } }
            })))
            val at = List(12) { drawn(random, -100, 400, 4) to drawn(random, -100, 300, 4) } + (b.x to b.y) + (b.cx to b.cy)
            add(ParityCase("${text(b)} turned $turn, asked", ask("turned") { put("box", text(b)); put("turn", turn.toString()); put("at", strings(at.map { "${it.first},${it.second}" })) }, buildJsonObject {
                put("bounds", text(Transform.bounds(b, turn)))
                put("handles", strings(Transform.Handle.entries.map { h -> Transform.handlePoint(b, turn, h).let { "${it.first},${it.second}" } }))
                put("hit", at.joinToString("") { (x, y) -> if (Transform.hit(b, turn, x, y)) "1" else "0" })
                put("near", at.joinToString("") { (x, y) -> if (Transform.hit(b, turn, x, y, 40f)) "1" else "0" })
                put("points", strings(at.map { (x, y) -> "${Transform.rotation(b, x, y, false)},${Transform.rotation(b, x, y, true)}" }))
                put("moved", text(Transform.move(b, turn, -turn)))
            }))
        }
        val from = Box(10f, 10f, 100f, 50f)
        val group = listOf(Box(10f, 10f, 20f, 20f), Box(60f, 30f, 50f, 30f), Box(0f, 0f, 5f, 5f))
        val into = listOf(from, Box(0f, 0f, 50f, 200f), Box(5f, 5f, 0f, 0f), Box(-10f, 3.3f, 77f, 12f))
        val flat = listOf(from, from.copy(w = 0f), from.copy(h = 0f), from.copy(w = -5f))
        add(ParityCase("a group sized", ask("group") { put("boxes", strings(group.map(::text))); put("from", strings(flat.map(::text))); put("to", strings(into.map(::text))) }, strings(flat.flatMap { f -> into.map { t -> Transform.scaleGroup(group, f, t).joinToString(" ", transform = ::text) } })))
        val views = listOf(1920f to 1080f, 960f to 700f, 500f to 281.25f, 411.4f to 800f, 0f to 0f, 3000f to 200f)
        for ((w, h) in views) {
            val moves = List(40) { listOf("zoom", "zoom", "pan", "kept")[random.below(4)] + " ${listOf("1.25", "0.8", "3.0", "0.01", "1.0")[random.below(5)]} ${drawn(random, -200, 1200, 2)} ${drawn(random, -200, 900, 2)}" } + "kept 0.4 0.0 0.0" + "kept 1.0 0.0 0.0"
            var z = SlideZoom()
            add(ParityCase("a slide zoomed in a view $w by $h", ask("zoom") { put("view", "$w,$h"); put("moves", strings(moves)) }, buildJsonObject {
                put("fitted", SlideZoom.fitted(w, h).toString())
                put("views", strings(moves.map { m ->
                    val (what, factor, x, y) = m.split(' ')
                    z = when (what) {
                        "zoom" -> z.zoomAround(factor.toFloat(), x.toFloat(), y.toFloat(), w, h)
                        "pan" -> z.panned(x.toFloat() - 500f, y.toFloat() - 350f, w, h)
                        else -> SlideZoom(factor.toFloat() * 2f, x.toFloat(), -0f).kept(w, h)
                    }
                    listOf(z.zoom, z.panX, z.panY, z.percent, z.isFitted, z.scale(w, h), z.originX(w, h), z.originY(w, h), z.toCanvasX(x.toFloat(), w, h), z.toCanvasY(y.toFloat(), w, h)).joinToString(",")
                }))
            }))
        }
    }

    // ---- present-text -------------------------------------------------------------------------------------------------

    private fun paras(list: List<Para>): String = doc(Element("e", Element.TEXT, paras = list))

    private fun richText(): List<ParityCase> = buildList {
        val red = RunStyle(color = "red")
        val bold = RunStyle(weight = 700, size = 12.5f)
        val texts = listOf(
            "none" to emptyList(), "one plain" to listOf(Para.of("hello there")), "an empty one" to listOf(Para()), "an empty run" to listOf(Para.of("")),
            "styled" to listOf(Para(listOf(Run("one ", red), Run("two", bold), Run("", red), Run(" three")), Para.ALIGN_CENTER)),
            "lines" to listOf(Para(listOf(Run("first", bold)), list = Para.LIST_BULLET), Para(emptyList(), indent = 2), Para(listOf(Run("third", red), Run(" same", red)), Para.ALIGN_RIGHT), Para.of("last")),
            "emoji" to listOf(Para(listOf(Run("a\ud83d\ude00b", red), Run("\ud83d\ude01c", bold)))),
        )
        val spans = listOf(-1 to 3, 0 to 0, 0 to 2, 1 to 1, 2 to 5, 3 to 8, 4 to 99, 5 to 6, 7 to 12, 17 to 18, 50 to 60, 9 to 2)
        for ((name, ps) in texts) {
            val (flat, all) = RichText.flatten(ps)
            val typed = listOf(flat, "", flat + "!", "!$flat", flat.replace("e", "ee"), flat.replace("\n", ""), flat.replace("t", "\n"), "\n", "\n\n$flat\n", flat.take(3), flat.drop(4), "\ud83d\ude02", flat.replace("\ud83d\ude00", "\ud83d\ude02"), "hello", "$flat\n$flat")
            add(ParityCase("$name, read and typed over", ask("typed") { put("paras", paras(ps)); put("typed", strings(typed)) }, buildJsonObject {
                put("text", flat)
                put("spans", strings(all.map { "${it.start}-${it.end} ${doc(Element("e", "T", paras = listOf(Para(listOf(Run("", it.style))))))}" }))
                put("edited", strings(typed.map { paras(RichText.edit(ps, it)) }))
            }))
            // A cut through an emoji is left out: Kotlin's text holds half of one, and neither a file nor a fixture can.
            val whole = spans.filter { (a, b) -> name != "emoji" || a >= b || (listOf(a, b).none { it in listOf(2, 5) }) }
            add(ParityCase("$name, restyled", ask("restyled") { put("paras", paras(ps)); put("spans", strings(whole.map { "${it.first},${it.second}" })) }, buildJsonObject {
                put("restyled", strings(whole.map { (a, b) -> paras(RichText.restyle(ps, a, b) { it.copy(italic = true, color = "blue") }) }))
                put("cleared", strings(whole.map { (a, b) -> paras(RichText.restyle(ps, a, b) { RunStyle() }) }))
                put("styles", strings(whole.map { (a, b) -> paras(listOf(Para(listOf(Run("", RichText.styleOf(ps, a, b)))))) }))
            }))
        }
        // Drawn from a seed: styled lines, then a stretch of them taken out and something else typed in its place, again and again.
        val random = SplitMix(20_261_226)
        val styles = listOf(RunStyle(), red, bold, RunStyle(italic = true))
        repeat(30) { n ->
            var ps = List(1 + random.below(3)) { Para(List(random.below(4)) { Run("abba ab".take(random.below(8)), styles[random.below(4)]) }, listOf("LEFT", "RIGHT")[random.below(2)], indent = it) }
            val first = paras(ps)
            val typed = List(5) {
                val now = RichText.flatten(ps).first
                val from = random.below(now.length + 1)
                val to = from + random.below(now.length - from + 1)
                val next = now.substring(0, from) + listOf("", "a", "b\na", "\n", "abba")[random.below(5)] + now.substring(to)
                ps = RichText.edit(ps, next)
                next to paras(ps)
            }
            add(ParityCase("typed at random, ${n + 1}", ask("again") { put("paras", first); put("typed", strings(typed.map { it.first })) }, strings(typed.map { it.second })))
        }
    }
}
