package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.carryLearning
import com.kaiharimoto.neue.builder.BuilderScripts
import com.kaiharimoto.neue.builder.Draw
import com.kaiharimoto.neue.builder.KeepUnsaved
import com.kaiharimoto.neue.builder.Step
import com.kaiharimoto.neue.deckGone
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.tools.card
import com.kaiharimoto.neue.tools.inDays
import com.kaiharimoto.neue.versions.carryMeasurements
import java.util.concurrent.atomic.AtomicLong
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What a person does on Decks, a step after another, on the page itself: a deck found, kept to by its tags, opened, copied, handed
 * out, given its covers and deleted, and after each step everything the page says, with every deck and what is chosen of them.
 */
@OptIn(ExperimentalTestApi::class)
internal class DecksScript(private val n: Int, h: NeueHolders, test: ComposeUiTest, private val handed: MutableList<String>) : PageScript(h, test, n) {
    private val d = Draw("DecksScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)

    /** The deck being deleted, as the window does it: never waited for on its own thread, which it needs. */
    private var deleting: Job? = null

    /** Everything there is to press but the fields; while something is asked, what answers it alone. */
    private fun others(): List<SemanticsNode> {
        val asked = page.indexOfLast { node -> own(node).singleOrNull()?.let { it == "Delete deck" || it == "Keep the unsaved deck?" || it.startsWith("Covers for “") } == true }
        return page.drop(asked + 1).filter { it.pressed() && !it.field() }
    }

    private val asks get() = h.neue.confirmDelete != null || h.neue.coverPicking != null || h.builder.asking != null

    private fun rows() = presses.filter { node -> own(node).any { it.matches(COUNTS) } }

    private fun pointer() = test.onNode(SemanticsMatcher("the page") { it.isRoot && it.id == page.first().id }, useUnmergedTree = true)

    /** The pointer off every row. */
    private fun off() = pointer().performMouseInput { moveTo(Offset(2f, HIGH - 2f)) }

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.DECKS; shown = true }
    }

    private fun outside(): Step = when (d.below(8)) {
        0, 1 -> listOf("away")
        2 -> listOf("opens", d.below(6))
        3, 4 -> h.builder.run { deck.main.indices.filter { index.byId(deck.main[it]) != null } }.let { if (it.isEmpty()) listOf("away") else listOf("loses", d.of(it)) }
        5 -> listOf("saves")
        else -> listOf("plans", d.below(6), d.below(SidingScripts.sidings.size))
    }

    private val said = listOf("lantern", "", " full ", "two", "Ember", "zzz", "copy", "a", "trap", "x")

    private fun next(): Step {
        val others = others()
        if (asks) return pressing(d.of(others.indices.filter { !off(others[it]) }), d)
        val at = d.below(20)
        val rows = rows().size
        return when {
            at < 3 -> listOf("find", d.of(said))
            at < 6 -> outside()
            at < (if (phone) 14 else 10) && rows > 0 -> listOf("menu", d.below(rows), d.below(8), d.below(2))
            at < 14 && rows > 0 -> listOf("act", d.below(rows), d.of(ACTIONS), d.below(2))
            else -> {
                val rest = others.indices.filter { k -> own(others[k]) != listOf("New deck") || d.rarely(3) }
                pressing(d.of(rest), d)
            }
        }
    }

    /** What a press opened over the page and put away again, what it handed out, and where it went, and back at once. */
    private fun went(): List<Any?> {
        deleting?.let { runBlocking { withTimeout(20_000) { it.join() } } }
        deleting = null
        test.waitForIdle()
        val opened = listOfNotNull(h.neue.versionsOf?.let { "versions of ${it.second}" }, h.neue.reading?.let { "a guide" })
        test.runOnIdle { h.neue.versionsOf = null; h.neue.reading = null }
        val files = handed.map(::told)
        handed.clear()
        val to = h.neue.page
        // Asked on the page it went to, it is answered there: a page turned to puts the question away.
        val asked = to != Page.DECKS && h.builder.asking != null
        if (asked) test.runOnIdle { h.builder.answer(save = false) }
        if (to != Page.DECKS) away {}
        return opened + files + listOfNotNull("asked".takeIf { asked }, to.name.takeIf { to != Page.DECKS })
    }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        when (step[0]) {
            "press" -> others()[int(1)].let { node ->
                val words = own(node)
                press(node)
                return listOf(words) + (if (phone) menus(int(2)) else emptyList()) + went()
            }
            "find" -> write(page.first { it.field() }, step[1] as String)
            "menu" -> {
                rightPress(rows()[int(1)])
                off()
                val rows = menu(int(2))
                test.waitForIdle()
                return listOf(rows) + (if (h.neue.menu != null) listOf(menu(int(3))) else emptyList()) + went()
            }
            // The row's own actions, which stand there while the pointer is on it.
            "act" -> {
                val row = rows()[int(1)]
                pointer().performMouseInput { moveTo(row.boundsInRoot.center) }
                look()
                val all = presses
                val words = step[2] as String
                press(all.first { own(it) == listOf(words) || words == "Make default" && own(it) == listOf("Not default") })
                test.waitForIdle()
                val rows = if (h.neue.menu != null) listOf(menu(int(3))) else emptyList()
                off()
                return rows + went()
            }
            "away" -> away {}
            "opens" -> away { if (h.builder.deckId != "deck-${step[1]}") h.openDeck("deck-${step[1]}") }
            "loses" -> away { h.builder.run { removeAt(index.byId(deck.main[int(1)])!!, DeckSection.MAIN, int(1)) } }
            "plans" -> test.runOnIdle { h.webs.saveSiding("deck-${step[1]}", SidingScripts.sidings[int(2)], h.builder) }
            "saves" -> away { h.builder.save(quiet = true) { h.decksReload++ } }
            else -> error("no such step: $step")
        }
        return null
    }

    private fun left(): Map<String, Any?> {
        settled()
        val decks = decks()
        val prefs = h.neue.prefs
        return mapOf(
            "words" to words(page), "presses" to others().joinToString("") { if (off(it)) "0" else "1" }, "decks" to decks,
            "covers" to prefs.covers.map { (id, cards) -> listOf(met(id), cards) }.sortedBy { it[0] as String }, "default" to prefs.defaultDeckId?.let(::met),
            "builder" to h.builder.run { listOf(deckId?.let(::met), deckName, dirty, deck.main.size) },
        )
    }

    fun played(): String {
        val on = if (d.rarely(6)) null else d.below(6)
        h.neue.update(persist = false) { NeuePreferences(autoSave = false, defaultDeckId = "deck-4", covers = mapOf("deck-0" to listOf(900000002, 900000007))) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        h.neue.page = Page.DECKS
        val slot = BarSlot()
        test.setContent {
            Held(slot) {
                Box(Modifier.requiredSize(wide.dp, HIGH.dp)) {
                    // What the window's bar holds of the page, before it.
                    Column {
                        slot.shown?.let { bar -> Row { bar.subject?.let { Words(it) }; bar.after?.invoke(this); bar.actions?.invoke(this) } }
                        // Its dialog is over it, as the window has the page.
                        Box(Modifier.weight(1f)) { if (shown) DecksPage(h.deps, h.builder, h.neue, h.decksReload, h.ai, hidden = h.webs.library.deckIds, onDuplicated = { from, to -> h.ai.carryLearning(from, to); h.carryMeasurements(from, to) }) }
                    }
                    // The window's own two questions over it (`NeueApp`).
                    KeepUnsaved(h.builder)
                    h.neue.confirmDelete?.let { (id, name) -> DeckDeletion(name, { h.neue.confirmDelete = null }) { deleting = CoroutineScope(Dispatchers.Main).launch { h.deps.deckRepository.delete(id); h.deckGone(id) } } }
                    OverlayLayer(h.overlays)
                }
            }
        }
        var was = left()
        val lines = mutableListOf(BuilderScripts.json(was).toString())
        repeat(STEPS) {
            val step = next()
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            settled()
            val said = said()
            val now = left()
            lines += BuilderScripts.json(listOf(step, answer, said, changed(was, now))).toString()
            was = now
        }
        return "{\"script\":$n${if (phone) ",\"phone\":true" else ""},\"on\":$on,\"web\":${DecksScripts.web(n)},\"file\":${DecksScripts.file(n)},\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 40
        val COUNTS = Regex("\\d+ · \\d+ · \\d+( · .+)?")
        val ACTIONS = listOf("Open", "Duplicate", "Export", "Make default", "Versions", "Delete")
    }
}

/** The window's question before a deck is deleted, as `NeueApp` has it. */
@Composable
private fun DeckDeletion(name: String, onDismiss: () -> Unit, delete: () -> Unit) = NuDialog(
    title = "Delete deck",
    onDismiss = onDismiss,
    width = 384.dp,
    description = "“$name” will be removed from this computer. This cannot be undone.",
    footer = {
        Action("Cancel", onDismiss)
        Action("Delete the deck", { onDismiss(); delete() }, primary = true)
    },
) {}

/** Tall enough for every deck. */
private const val HIGH = 3000

/** What a script begins with, and a file of them. */
internal object DecksScripts {
    /** Whether the field of four is a web's, whose decks the page leaves to it. */
    fun web(n: Int) = n % 3 == 2

    private val files = listOf(
        ImportedFile("A new.list.ydk", "#main\n900000001\n900000001\n900000002\n#extra\n900000008\n!side\n900000007\n"),
        ImportedFile("notes.txt", "Hello."),
        null,
    )

    fun file(n: Int) = n % files.size

    /** How long ago each deck was last changed: a moment, minutes, hours, days, and longer than is said in days. */
    private val ages = listOf(3L * DAY, 5_000L, 40L * DAY, 7 * 60_000L, 5 * 3_600_000L, 13L * DAY + 3_600_000)

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        PrepScripts.forgetVersions()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val began = System.currentTimeMillis()
            val (saved, last) = AtomicLong(0) to AtomicLong(0)
            // As old as [ages] has them while they are put there, and from then on each a moment after the last.
            val clock = { ages.getOrNull(saved.getAndIncrement().toInt())?.let { began - it } ?: last.updateAndGet { maxOf(it + 1, System.currentTimeMillis()) } }
            val handed = mutableListOf<String>()
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, clock = clock, picked = files[file(n)], handed = { name, text -> handed += "$name\n$text" }, library = Dispatchers.Unconfined) { library, prefs ->
                SidingScripts.decks.forEachIndexed { at, (name, deck, extended) -> library.save("deck-$at", name, deck, extended) }
                if (web(n)) prefs.saveWebs(WebLibrary(listOf(SidingScripts.web)))
            }
            BuilderScripts.waited { h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            lateinit var out: String
            runDesktopComposeUiTest(width = if (n >= PHONES) 412 else 1920, height = HIGH, effectContext = StandardTestDispatcher(), testTimeout = 10.minutes) { out = DecksScript(n, h, this, handed).played() }
            // Older than is said in days, a deck is said by its day, which is another one tomorrow.
            return out.replace(inDays(-40), "<today-40>")
        } finally {
            scope.cancel()
        }
    }

    fun file(which: List<Int>): String = buildString {
        fun <T> rows(all: List<T>, row: (T) -> Any?) = append(all.joinToString(",\n") { BuilderScripts.json(row(it)).toString() })
        append("{\"format\":1,\n\"cards\":[\n").append(BuilderScripts.pool.joinToString(",\n") { card(it).toString() })
        append("\n],\n\"decks\":[\n")
        rows(SidingScripts.decks) { (name, deck, extended) -> listOf(name, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, extended) }
        append("\n],\n\"web\":[\n")
        rows(SidingScripts.web.entries) { listOf(it.deckId, it.mine, it.share) }
        append("\n],\n\"sidings\":[\n")
        rows(SidingScripts.sidings) { SidingCodec.node(it) }
        append("\n],\n\"ages\":[\n")
        rows(ages) { JsonPrimitive(it) }
        append("\n],\n\"files\":[\n")
        rows(files) { file -> file?.let { JsonObject(mapOf("name" to JsonPrimitive(it.name), "text" to JsonPrimitive(it.content))) } }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}

private const val DAY = 86_400_000L
