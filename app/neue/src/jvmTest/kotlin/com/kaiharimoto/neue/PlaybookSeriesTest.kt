package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.duel.match.series.PlaybookSeriesRecord
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** W.4's `prior` arm (the review of slice f): a package not admitted on this device never feeds a search seat. */
class PlaybookSeriesTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aPriorFromAPackageNotAdmittedHereIsRefused() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "d-prior-" + UUID.randomUUID()
        // Arrived from another device saying it was admitted there: no record of this device's.
        val passed = Admission(listOf(Admission.Gate("tests pass twice", true, "")))
        val main = "function main(args, ygo) { return { lines: [], answer: { 'Ash Blossom': 0.6 } }; }"
        val p = CodePackage("theirhand", 1, "prior", "their hand", main, "", admitted = passed)
        h.ai.files.write(CodePaths.version(deck, p.name, p.version), CodeCodec.write(p))
        h.ai.files.write(CodePaths.manifest(deck), CodeCodec.write(CodeManifest(mapOf(p.name to p.version))))
        val r = h.playbookSeries.priorOf(deck, "theirhand")
        assertTrue(r.isFailure && "not admitted" in (r.exceptionOrNull()?.message ?: ""), "${r.exceptionOrNull()?.message}")
    }

    private suspend fun until(what: String, holds: () -> Boolean) =
        runCatching { withTimeout(60_000) { while (!holds()) delay(10) } }.getOrElse { throw AssertionError("never: $what", it) }

    /** A deck in a web with one other, its playbook one checked line: what a run can be prepared for. */
    private suspend fun ready(h: NeueHolders): String {
        val card = h.builder.index.cards.first { !it.isExtraDeck }
        // The stored webs are read as the holders are made, and would take the place of one made before that.
        until("the webs read") { h.webs.loaded }
        val web = h.webs.create("Lake")
        suspend fun joined(name: String): String {
            val made = CompletableDeferred<String>()
            h.webs.add(web.id, name, YdkDocument(Deck(List(40) { card.id }, emptyList(), emptyList()))) { made.complete(it) }
            return withTimeout(5_000) { made.await() }
        }
        val deck = joined("Lantern Parade")
        joined("Harbour Bells")
        val line = Play("line-1", Play.Kind.LINE, "One line", needs = listOf(card.name), steps = listOf(Step(card.name, "Normal Summon")))
        val checked = line.copy(check = Check(Check.ENGINE, at = 1, deck = h.playbookSeries.printNow(deck).orEmpty(), entry = LinePrint.of(line)))
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(checked), 2)))
        return deck
    }

    /** B733: the plan stayed after its run, so Start played it again and judged a second attempt by the first one's bar. */
    @Test
    fun aPlanIsPlayedOnce() = runBlocking {
        val h = TestHolders.make(scope)
        val s = h.playbookSeries
        val deck = ready(h)
        assertNull(s.prepare(deck))
        val plan = assertNotNull(s.plan)
        s.start(deck)
        assertTrue(s.running && s.deals == plan.deals.size, "the run says how many deals it has")
        s.stop()
        until("stopped") { !s.running }
        assertTrue("Stopped before every deal" in s.problem.orEmpty(), s.problem)
        assertNull(s.plan, "a plan is of one attempt")
        s.start(deck)
        assertTrue(!s.running, "nothing is played that was not prepared")
        assertNull(s.prepare(deck))
        assertNull(s.problem, "how the last run ended is not said of the plan just prepared")
    }

    /** B733: another run was judged since, so this one is attempt 2 and its bar another; or the deck on show is not the one prepared. */
    @Test
    fun aPlanIsNotPlayedOnceWhatItWasMadeFromChanged() = runBlocking {
        val h = TestHolders.make(scope)
        val s = h.playbookSeries
        val deck = ready(h)
        assertNull(s.prepare(deck))
        val first = assertNotNull(s.plan)
        val was = PlaybookSeriesRecord.write(PlaybookSeriesRecord.after(null, deck, assertNotNull(s.printNow(deck)), false, "ahead on 9 deals", 5))
        h.ai.files.write(PlaybookSeriesRecord.path(deck), was)
        s.start(deck)
        until("refused") { !s.running }
        assertTrue("changed since this was prepared" in s.problem.orEmpty(), s.problem)
        assertEquals(was, h.ai.files.read(PlaybookSeriesRecord.path(deck)), "nothing was judged")
        assertNull(s.prepare(deck))
        assertTrue(assertNotNull(s.plan).bar < first.bar, "a second attempt has a bar of its own")
    }
}
