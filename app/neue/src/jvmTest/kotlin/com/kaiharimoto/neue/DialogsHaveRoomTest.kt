package com.kaiharimoto.neue

import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.lab.LabPaths
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.modules.Modules
import com.kaiharimoto.mastertool.core.shootout.bench.Behind
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.ai.LivingDoc
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.art.ArtCropping
import com.kaiharimoto.neue.duel.matches
import com.kaiharimoto.neue.effects.goldfishDeck
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.PickTarget
import com.kaiharimoto.neue.qr.QrShown
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.neue.world.desk.DeskDialog
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking

/**
 * Every dialog, opened in the app's own window at a desk's size and at a phone's: what is said in it has a height, and a place
 * inside the window. One drawn within a page that scrolls has no end to its height, and its body gets none (B1188).
 */
@OptIn(ExperimentalTestApi::class)
class DialogsHaveRoomTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    @AfterTest
    fun finish() {
        scope.cancel()
        // The folder is every test's.
        File(Platform.dataDir, LabPaths.FOLDER).resolve(LabPaths.trial("room")).deleteRecursively()
    }

    /** One dialog: what its title begins with, the page it stands over, what has to be there first, and how it is opened. */
    private class Case(val title: String, val page: Page = Page.BUILDER, val before: Opening.() -> Unit = {}, val touch: String? = null, val onlyPhone: Boolean = false, val opens: Opening.() -> Unit)

    /** What opens a dialog: the app's state, or a press on the words that do. */
    private inner class Opening(val h: NeueHolders, private val ui: ComposeUiTest) {
        fun set(what: () -> Unit) {
            ui.runOnUiThread(what)
            ui.settle()
        }

        fun press(words: String) {
            fun found() = ui.onAllNodes(SemanticsMatcher("“$words”, to be pressed") { it.config.getOrNull(SemanticsActions.OnClick) != null && words in said(it) }).fetchSemanticsNodes()
            ui.until("“$words” is there to be pressed") { found().isNotEmpty() }
            set { found().last().config[SemanticsActions.OnClick].action!!() }
        }

        /** A topic of Settings, which a phone keeps in a list of its own. */
        fun topic(family: String, topic: String) {
            if (h.neue.phone) press("Topics")
            press(family)
            press(topic)
        }

        private fun said(node: SemanticsNode): List<String> =
            node.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } + node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
    }

    /** A few frames, by hand: something on some page asks for the next one as long as it is drawn, so no window ever falls idle. */
    private fun ComposeUiTest.settle() = repeat(8) { mainClock.advanceTimeBy(32); Thread.sleep(2) }

    private fun ComposeUiTest.titled(title: String): List<SemanticsNode> =
        onAllNodes(SemanticsMatcher("a title") { words(it).startsWith(title) }, useUnmergedTree = true).fetchSemanticsNodes()

    private fun ComposeUiTest.until(what: String, holds: () -> Boolean) {
        val end = System.currentTimeMillis() + 5_000
        while (!holds()) {
            check(System.currentTimeMillis() < end) { "not in five seconds: $what" }
            settle()
        }
    }

    private fun words(node: SemanticsNode): String =
        (node.config.getOrNull(SemanticsProperties.Text).orEmpty().joinToString("") { it.text } + node.config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty()).trim()

    private fun all(node: SemanticsNode): List<SemanticsNode> = listOf(node) + node.children.flatMap(::all)

    /** Why [node] cannot be read, or null: no height or width, outside the window, or in a part that scrolls and shows nothing. */
    private fun unread(node: SemanticsNode, dialog: SemanticsNode?, window: Size): String? {
        val own = Rect(node.positionInRoot, Size(node.size.width.toFloat(), node.size.height.toFloat()))
        val scroller = generateSequence(node.parent) { it.parent }.takeWhile { it.id != dialog?.id }
            .lastOrNull { SemanticsProperties.VerticalScrollAxisRange in it.config || SemanticsProperties.HorizontalScrollAxisRange in it.config }
        // What scrolls is reached by scrolling, if there is anywhere to see it.
        val seen = if (scroller == null) node.boundsInRoot else scroller.boundsInRoot
        val why = when {
            own.width < 2f || own.height < LINE -> "is ${own.width.toInt()} by ${own.height.toInt()}"
            seen.height < minOf(own.height, 40f) - 1f || seen.width < minOf(own.width, 40f) - 1f -> "has ${seen.width.toInt()} by ${seen.height.toInt()} to be seen in, of ${own.width.toInt()} by ${own.height.toInt()}"
            seen.top < -1f || seen.left < -1f || seen.bottom > window.height + 1f || seen.right > window.width + 1f -> "is outside the window: $seen"
            else -> return null
        }
        return "“${words(node).take(40)}” $why"
    }

    /** The app's window, a deck saved and open in it, and [wrong]: what of it cannot be read. */
    private fun window(size: Size, phone: Boolean, wrong: ComposeUiTest.(Opening, NeueHolders) -> List<String>) = runSkikoComposeUiTest(size) {
        mainClock.autoAdvance = false
        // A long list of replays, of duels or of courses, scrolls its dialog's title and actions away on a phone lying down.
        nothingLeftIn("duel", "ai/courses", "ai/replays")
        val h = TestHolders.make(scope)
        until("the pool") { h.builder.index.size > 0 }
        runOnUiThread {
            if (phone) {
                h.neue.touchOverride = true
                h.neue.formOverride = com.kaiharimoto.mastertool.core.layout.FormFactor.PHONE
            }
            h.builder.setCards(DECK, "Lanterns")
            h.builder.updateGroups { DeckGroups(listOf(DeckGroup("room", "Openers", 0, 0)), mapOf(CardId(14558127) to "room")) }
            h.builder.save {}
        }
        until("the deck kept") { h.builder.deckId != null }
        setContent { NeueRoot(h, launchEffects = false) }
        val found = wrong(Opening(h, this), h)
        assertTrue(found.isEmpty(), found.joinToString("\n", prefix = "\n"))
    }

    private fun check(cases: List<Case>, size: Size, phone: Boolean) = window(size, phone) { on, h ->
        cases.filter { phone || !it.onlyPhone }.flatMap { case ->
            val name = case.touch?.takeIf { phone } ?: case.title
            val said = runCatching {
                on.set { h.neue.companionOpen = false; h.neue.reading = null; h.neue.go(case.page) }
                case.before(on)
                val there = titled(name).map { it.id }.toSet()
                case.opens(on)
                until("it opens") { h.overlays.dialogOpen }
                settle()
                // The title is the dialog's own child, before any action of the same words; the dialog is a node of its own, with more in it.
                val dialog = titled(name).filter { it.id !in there }.mapNotNull { it.parent }.firstOrNull { node -> all(node).count { words(it).isNotEmpty() } > 1 } ?: error("it is open and its title is not there")
                val texts = all(dialog).count { words(it).isNotEmpty() }
                println("ROOM ${size.width.toInt()} ${case.title}: $texts texts, ${dialog.boundsInRoot}")
                all(dialog).filter { words(it).isNotEmpty() }.mapNotNull { unread(it, dialog, size) }
            }.getOrElse { listOf("could not be opened: ${it.message?.lines()?.first()}") }
            runOnUiThread { if (h.presentStarted) h.present.progress = null }
            // Some are left by one step at a time, or say something first.
            repeat(4) { runOnUiThread { h.overlays.dismissDialog() }; settle() }
            if (h.overlays.dialogOpen) println("ROOM still open after ${case.title}")
            said.map { "${size.width.toInt()} by ${size.height.toInt()}, ${case.title}: $it" }
        }
    }

    /** A web of the deck and another. */
    private val webbed: Opening.() -> Unit = {
        runBlocking { h.deps.deckRepository.save("room-other", "Marsh Choir", DECK) }
        set { h.webs.restore(WebLibrary(listOf(DeckWeb("tides", "Tides", entries = listOf(WebEntry(h.builder.deckId!!, mine = true), WebEntry("room-other")))))); h.webs.selectedId = "tides" }
    }

    /** A presentation of two slides, open in the editor. */
    private val profiled: Opening.() -> Unit = {
        set { if (h.present.open == null) h.present.create(Presentation("room", "Lanterns", deck = DeckSnapshot(main = DECK.main.map { it.value }), slides = listOf(SlideLayouts.slide(SlideLayouts.TITLE)))) }
    }

    /** The deck's guide, read as a book. */
    private val guided: Opening.() -> Unit = {
        h.ai.files.write(GuideBook.path(h.builder.deckId!!), GuideBook.write(GuideBook("Lanterns", chapters = listOf(
            GuideBook.Chapter("ch", "Timing", sections = listOf(GuideBook.Section("s", "Window", listOf(Block.Text("Hang the first lantern before the tide.", id = "a"))))),
        ))))
        set { h.ai.bookChanged(); h.neue.reading = h.builder.deckId }
    }

    /** A trial of two runs, both read, neither book picked. */
    private val tried: Opening.() -> Unit = {
        val plan = TrialPlan("room", deckId = h.builder.deckId!!, connection = "c", arms = listOf("plain", "other"))
        fun put(path: String, text: String) = File(h.lab.root, path).run { parentFile.mkdirs(); writeText(text) }
        put(LabPaths.plan(plan.id), LabPaths.json.encodeToString(TrialPlan.serializer(), plan))
        plan.arms.forEachIndexed { i, arm ->
            put("${LabPaths.run(plan.id, i, arm)}/run.json", LabPaths.json.encodeToString(RunRecord.serializer(), RunRecord(plan.id, arm, 1, i, end = RunRecord.DONE)))
        }
        topic("Assistant", "Runs & usage")
    }

    private val shot: Opening.() -> Unit = {
        set { h.shootout.demo(h.builder.deckId!!, null, 30, Shootouts.View.RESULTS) }
    }

    private val matched: Opening.() -> Unit = { set { h.neue.companionOpen = true } }

    private val scenes = listOf(
        Case("Rename the set") { set { h.neue.renamingSet = h.builder.groupSets.current.id } },
        Case("Lanterns") { set { h.neue.qr = QrShown("Lanterns", DECK, null, "ydke://") } },
        Case("Your own art") { set { h.neue.cropping = ArtCropping(h.builder.index.byId(CardId(12580477))!!) } },
        Case("Publish the guide", Page.BUILDER, guided) { set { h.site.asking = h.builder.deckId } },
        Case("Start a campaign") { set { h.swarm.startDeck = h.builder.deckId } },
        Case("The advisor's journal") { set { h.swarm.journalOpen = true } },
        Case("Covers for", Page.DECKS) { set { h.neue.coverPicking = StoredDeck(DeckEntry(h.builder.deckId!!, "Lanterns", DECK, 1, 1), null) } },
        // Settings', in a page that scrolls.
        Case("Restore a backup", Page.SETTINGS, { topic("Data & offline", "Backups & restore") }) { press("Restore") },
        Case("Which book teaches better", Page.SETTINGS, tried) { press("Compare") },
        // Present's, over the editor.
        Case("Delete Lanterns", Page.PRESENT, profiled) { set { h.present.confirmDelete = h.present.open } },
        Case("Build with Ai", Page.PRESENT, profiled) { set { h.present.briefing = true } },
        Case("Restyle", Page.PRESENT, profiled) { set { h.present.restyling = true } },
        Case("Make the deck slides again", Page.PRESENT, profiled) { set { h.present.confirmFromGroups = true } },
        Case("Presentation check", Page.PRESENT, profiled) { set { h.present.reviewing = true } },
        Case("Profile slide", Page.PRESENT, profiled) { set { h.present.composingProfile = true } },
        Case("Takes of Lanterns", Page.PRESENT, profiled) { set { h.present.takes.showing = true } },
        Case("Camera and microphone", Page.PRESENT, profiled) { set { h.present.takes.settingUp = true } },
        Case("Add a card", Page.PRESENT, profiled) { set { h.present.pickingCards = PickTarget.NEW } },
        Case(Modules.name(Modules.COMBO), Page.PRESENT, profiled) { set { h.present.addingModule = Modules.COMBO } },
        // Ai's World.
        Case("New file", Page.WORLD) { set { h.world.desk.dialog = DeskDialog.NewFile } },
        Case("Delete lanterns.md", Page.WORLD) { set { h.world.desk.dialog = DeskDialog.Delete("lanterns.md") } },
        // Shootout's.
        Case("Every hand", Page.SHOOTOUT, shot) { set { h.shootout.behind = Behind.All } },
        Case("Trust", Page.SHOOTOUT, shot) { set { h.shootout.teach.trustOpen = true } },
        Case("Rubric", Page.SHOOTOUT, shot) { set { h.shootout.teach.rubricOpen = true } },
        Case("Into the guide", Page.SHOOTOUT, shot) { set { h.shootout.deckReading.writeUp = emptyList() } },
        // The duel companion's, which stands in the page's place.
        Case("Duel companion", Page.BUILDER, matched) { press("More") },
        Case("Next game", Page.BUILDER, matched) { press("Next game") },
        Case("Round timer", Page.BUILDER, matched) { press("Time") },
        Case("Start a new match?", Page.BUILDER, { matched(); press("More") }) { press("New match") },
        Case("Choose a deck", Page.BUILDER, { matched(); press("Cards") }) { press("Deck") },
        // The reader's, over the whole window.
        Case("Guide tools", Page.BUILDER, guided) { press("More") },
        Case("Review Center", Page.BUILDER, { guided(); press("More") }) { press("Review Center") },
        Case("Update guide", Page.BUILDER, guided) { press("Update") },
        Case("Guide design", Page.BUILDER, { guided(); press("More") }) { press("Guide design") },
        Case("Key tagline", Page.BUILDER, { guided(); press("More") }) { press("Edit key tagline") },
        Case("Chapter writing pass", Page.BUILDER, { guided(); press("More") }) { press("Writing pass") },
        // A web's, last: its deck is the web's from here on.
        Case("Delete “Tides”", Page.FORMAT, webbed) { press("Delete web") },
        Case("Choose for the field", Page.SIDING, { webbed(); press(if (h.neue.phone) "Coverage" else "Side Deck coverage") }) { press("Choose for the field…") },
    )

    /** What is not a dialog and stands over the page all the same: a drawer, a menu, a box beside what opened it. Its words are those that were not there. */
    private fun over(size: Size, phone: Boolean) = window(size, phone) { on, h ->
        // Lying down, a phone has the table's rails in their place.
        val upright = phone && size.height > size.width
        val opened = listOfNotNull<Triple<String, Page, (Boolean) -> Unit>>(
            Triple("Legality", Page.BUILDER) { h.neue.drawer = if (it) Drawer.ISSUES else null },
            Triple("Share of the deck", Page.BUILDER) { h.neue.sharesAt = if (it) Offset(size.width - 4f, size.height - 4f) else null },
            Triple("a menu", Page.BUILDER) { open -> h.neue.menu = if (open) MenuSpec(Offset(size.width - 4f, size.height - 4f), List(30) { MenuEntry("Lantern $it") {} }) else null },
            Triple("a list", Page.BUILDER) { open -> if (open) h.overlays.show(Offset(size.width - 4f, size.height - 4f), {}) { Words("A lantern", Modifier.width(120.dp)) } else h.overlays.dismiss() },
            if (upright) Triple("The card", Page.DUEL) { h.duel.drawer = if (it) "card" else null } else null,
            if (upright) Triple("Log", Page.DUEL) { h.duel.drawer = if (it) "log" else null } else null,
        )
        // A duel dealt, for the table's own drawers.
        on.set { h.duel.openGame("Lanterns", DuelGame.start(DuelHeader(seed = 5))) }
        opened.flatMap { (name, page, open) ->
            on.set { h.neue.go(page) }
            repeat(4) { settle() }
            val there = texts().map { it.id }.toSet()
            on.set { open(true) }
            repeat(4) { settle() }
            val new = texts().filter { it.id !in there }
            println("ROOM ${size.width.toInt()} $name: ${new.size} new texts")
            val said = if (new.isEmpty()) listOf("says nothing") else new.mapNotNull { unread(it, null, size) }
            on.set { open(false) }
            said.map { "${size.width.toInt()} by ${size.height.toInt()}, $name: $it" }
        }
    }

    private fun ComposeUiTest.texts() = onAllNodes(SemanticsMatcher("words") { words(it).isNotEmpty() }, useUnmergedTree = true).fetchSemanticsNodes()

    private val cases = listOf(
        // The window's own, over any page.
        Case("Forget everything") { set { h.ai.forgetAsked = true } },
        Case("Remove your picture") { set { h.neue.confirmRemoveArt = h.builder.index.byId(CardId(12580477))!! to 1 } },
        Case("Delete deck") { set { h.neue.confirmDelete = "none" to "Lanterns" } },
        Case("Versions of") { set { h.neue.versionsOf = h.builder.deckId!! to "Lanterns" } },
        Case("Keyboard and mouse", touch = "Fingers") { set { h.neue.helpOpen = true } },
        Case("How Ai scores") { set { h.ai.trustOpen = true } },
        Case("Picture") { set { h.ai.pictureOpen = ImageBitmap(400, 300) } },
        Case("Fine Tuning") { set { h.ai.tuneAsk = true } },
        Case("Learn About You") { set { h.ai.profileAsk = true } },
        Case("Ai's brain") { set { h.ai.memoryOpen = "USER.md" } },
        Case("What Ai learned") { set { h.ai.review = listOf() } },
        Case("How Lanterns plays") { set { h.ai.docOpen = LivingDoc.Guide(h.builder.deckId!!, "Lanterns") } },
        Case("What Ai knows about you") { set { h.ai.docOpen = LivingDoc.Profile } },
        Case("Ai · settings") { set { h.ai.quickOpen = true } },
        Case("Ai's context") { set { h.ai.contextOpen = true } },
        Case("Voice on this computer") { set { h.ai.voiceAsk = true } },
        Case("Start a swarm") { set { h.ai.crewStartOpen = true } },
        Case("Record a seminar") { set { h.seminars.asking = true } },
        Case("Seminars") { set { h.seminars.listOpen = true } },
        Case("Replays") { set { h.ai.replays.open = true } },
        Case("A new question") { set { h.builder.newGoal() } },
        // Duel's.
        Case("New duel", Page.DUEL) { set { h.duel.setupOpen = true } },
        Case("The Lounge", Page.DUEL) { set { h.lounge.dialogOpen = true } },
        Case("Ai vs Ai", Page.DUEL) { set { h.duel.matches.dialogOpen = true } },
        Case("Solve this turn", Page.DUEL) { set { h.solver.start() } },
        Case("Save as puzzle", Page.DUEL) { set { h.puzzles.saving = true } },
        Case("Replays", Page.DUEL) { set { h.duel.libraryOpen = true } },
        Case("Ai and combos", Page.DUEL) { set { h.duel.combosOpen = true } },
        // Gameplay Mapper's.
        Case("Compare with", Page.MAPPER) { set { h.mapper.comparing = true } },
        Case("Map again", Page.MAPPER, before = { set { h.mapper.demo(h.goldfishDeck(), h.goldfishKit(), 1, 20) } }, onlyPhone = true) { set { h.mapper.runSettings = true } },
        Case("Search the ratios", Page.MAPPER) { set { h.mapper.searchingRatios = true } },
        // Present's.
        Case("New deck profile", Page.PRESENT) { set { h.present.creating = true } },
        Case("Check the profile", Page.PRESENT) { set { h.present.transferError = "It could not be read." } },
        Case("Present", Page.PRESENT) { set { h.present.progress = "Reading the profile" } },
        // Siding's, on a deck in no web.
        Case("New opponent", Page.SIDING) { press("New opponent") },
    )

    @Test
    fun atADesk() = check(cases, DESK, phone = false)

    @Test
    fun onAPhone() = check(cases, PHONE, phone = true)

    @Test
    fun onAPhoneLyingDown() = check(cases + scenes, LYING, phone = true)

    @Test
    fun overWhatIsOpenAtADesk() = check(scenes, DESK, phone = false)

    @Test
    fun overWhatIsOpenOnAPhone() = check(scenes, PHONE, phone = true)

    /** B1282: deleting a deck on a phone said that it goes "from this computer". */
    @Test
    fun aDeckIsDeletedFromWhatItIsOn() {
        for (phone in listOf(true, false)) window(if (phone) PHONE else DESK, phone) { on, h ->
            on.set { h.neue.confirmDelete = "none" to "Lanterns" }
            settle()
            val here = if (phone) "device" else "computer"
            val deck = titled("“Lanterns” will be removed from this $here.").isNotEmpty()
            // And the person's own picture of a card, which said "tablet" on a phone (B1293).
            val card = h.builder.index.byId(CardId(12580477))!!
            on.set { h.neue.confirmDelete = null; h.neue.confirmRemoveArt = card to 1 }
            settle()
            val art = titled("Your picture for “${card.name}” will be deleted from this $here.").isNotEmpty()
            listOfNotNull("the deck's words".takeIf { !deck }, "the picture's words".takeIf { !art }).map { "$it have no “$here”, on a phone: $phone" }
        }
    }

    @Test
    fun drawersAndMenus() {
        over(DESK, phone = false)
        over(PHONE, phone = true)
        over(LYING, phone = true)
    }

    private companion object {
        /** Lower than this, no line of the smallest letters stands whole: what a column out of room does to a button. */
        const val LINE = 14f
        val DESK = Size(1440f, 900f)
        val PHONE = Size(412f, 915f)
        val LYING = Size(915f, 412f)
        val DECK = Deck(main = List(3) { CardId(14558127) } + List(3) { CardId(27204311) } + List(3) { CardId(10045474) }, extra = listOf(CardId(86066372)), side = List(3) { CardId(12580477) })
    }
}
