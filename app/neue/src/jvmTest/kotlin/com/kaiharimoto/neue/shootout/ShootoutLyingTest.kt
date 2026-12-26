package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.swipe
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * On a phone lying down Shootout shows every hand it asks about (B105). Until 2026-12-23 what it asked, the five answers
 * and the card being read took the page's whole height on a phone lying down: the hands had none, and an answer given to cards
 * nobody saw was kept and moved their ratings. The real page is composed there, one hand, two to choose from and against an
 * opponent, and every card of every hand is on show whole.
 */
@OptIn(ExperimentalTestApi::class)
class ShootoutLyingTest {
    private val mainIds = listOf(14558127, 27204311, 23434538, 10045474, 55144522, 12580477)
    private val names = setOf(
        "Ash Blossom & Joyous Spring", "Nibiru, the Primal Being", "Maxx \"C\"", "Infinite Impermanence", "Pot of Greed", "Raigeki",
    )

    private fun saved(h: NeueHolders, from: Int): String = runBlocking {
        h.builder.newDeck()
        h.builder.setCards(Deck(main = List(40) { CardId(mainIds[(it + from) % mainIds.size]) }))
        // Its own word that it is saved: until then a new deck would first be asked about.
        val saved = CompletableDeferred<String>()
        h.builder.save { saved.complete(it) }
        withTimeout(10_000) { saved.await() }
    }

    /** The page on a phone's window under the bar and beside the tabs, as [set] leaves it. */
    private fun page(phone: Lying, against: Boolean, set: (NeueHolders, String, String?) -> Unit, look: SkikoComposeUiTest.(NeueHolders, List<SemanticsNode>) -> Unit) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            runSkikoComposeUiTest(phone.size, Density(phone.density, phone.letters)) {
                mainClock.autoAdvance = false
                val h = TestHolders.make(scope)
                val opponent = if (against) saved(h, 2) else null
                val mine = saved(h, 0)
                // The deck's own siding says who it is judged against.
                if (opponent != null) runBlocking {
                    h.webs.saveSiding(mine, DeckSiding(listOf(Matchup(id = "m", name = "Theirs", deckId = opponent))), h.builder)
                    withTimeout(10_000) {
                        while (h.deps.deckRepository.byId(mine)?.let { h.webs.sidingOf(it, h.builder).matchups.isEmpty() } != false) delay(20)
                    }
                }
                h.neue.formOverride = FormFactor.PHONE
                h.neue.form = FormFactor.PHONE
                h.neue.posture = Posture.WIDE
                h.neue.touchOverride = true
                set(h, mine, opponent)
                setContent {
                    CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true) {
                        NuTheme(NuLook.LIGHT) {
                            Box(Modifier.fillMaxSize().padding(start = 56.dp, top = 56.dp)) { ShootoutPage(h) }
                        }
                    }
                }
                mainClock.advanceTimeBy(2_000)
                waitForIdle()
                look(h, drawn())
            }
        } finally {
            scope.cancel()
        }
    }

    private fun SkikoComposeUiTest.drawn(): List<SemanticsNode> {
        mainClock.advanceTimeBy(1_000)
        waitForIdle()
        return onAllNodes(SemanticsMatcher("every node") { true }, useUnmergedTree = true).fetchSemanticsNodes()
    }

    private fun List<SemanticsNode>.said(words: String): SemanticsNode? = firstOrNull { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { it.text == words } == true }

    private fun SemanticsNode.whole() = Rect(positionInRoot, Size(size.width.toFloat(), size.height.toFloat()))

    /** Nothing round it cuts [node] short. */
    private fun shownWhole(node: SemanticsNode, phone: Lying, what: String) {
        val whole = node.whole()
        val shown = node.boundsInRoot
        val cut = maxOf(abs(whole.top - shown.top), abs(whole.bottom - shown.bottom), abs(whole.left - shown.left), abs(whole.right - shown.right))
        assertTrue(cut < 1f && whole.bottom <= phone.size.height, "$what shows $shown of $whole")
    }

    private fun trial(against: Boolean, compares: Boolean) = PHONES.forEach { trial(it, against, compares) }

    private fun trial(phone: Lying, against: Boolean, compares: Boolean) = page(
        phone, against,
        set = { h, mine, opponent ->
            for (answers in (if (compares) 20 else 0)..90) {
                h.shootout.demo(mine, opponent, answers, Shootouts.View.TRIAL)
                if ((h.shootout.proposal is Proposal.Compare) == compares) break
            }
            val proposal = assertNotNull(h.shootout.proposal)
            assertEquals(compares, proposal is Proposal.Compare)
            assertEquals(against, h.shootout.theirShown(proposal) != null, "their hand is asked about too")
        },
    ) { h, nodes ->
        val asked = "$phone, against $against, two $compares"
        val hands = when (val p = assertNotNull(h.shootout.proposal)) {
            is Proposal.Rate -> h.shootout.myShown(p).let { it.opening.size + (if (it.draw != null) 1 else 0) }
            is Proposal.Compare -> h.shootout.myPair(p).toList().sumOf { it.opening.size + (if (it.draw != null) 1 else 0) }
        } + (h.shootout.theirShown(h.shootout.proposal!!)?.let { it.opening.size + (if (it.draw != null) 1 else 0) } ?: 0)
        val cards = nodes.filter { it.config.getOrNull(SemanticsProperties.ContentDescription)?.firstOrNull() in names }.distinctBy { it.whole() }
        assertEquals(hands, cards.size, "every card of every hand asked about is drawn ($asked)")
        cards.forEach { card ->
            val name = card.config[SemanticsProperties.ContentDescription].first()
            shownWhole(card, phone, "$name ($asked)")
            assertTrue(card.whole().height >= 34 * phone.density && card.whole().width >= 24 * phone.density, "$name is ${card.whole()} ($asked)")
        }
        if (!compares) {
            ShootoutWords.SCALE.map { ShootoutWords.label(it, !against) }.forEach { label ->
                shownWhole(nodes.first { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { it.text == label } == true }, phone, "$label ($asked)")
            }
        }
    }

    @Test
    fun theOneHandAskedAboutIsOnShow() = trial(against = false, compares = false)

    @Test
    fun theirHandAndYoursAreOnShow() = trial(against = true, compares = false)

    @Test
    fun bothHandsToChooseFromAreOnShow() = trial(against = false, compares = true)

    @Test
    fun bothHandsToChooseFromAndTheirsAreOnShow() = trial(against = true, compares = true)

    /** The next hand's answers begin at their top, wherever the last one's column was drawn up to for a reason. */
    @Test
    fun theAnswersBeginAtTheirTopWithEachHand() = page(
        PHONES.first(), against = true, set = { h, mine, opponent -> h.shootout.demo(mine, opponent, 0, Shootouts.View.TRIAL) },
    ) { h, before ->
        val s = h.shootout
        val at = assertNotNull(before.said("Clear win")).whole()
        onNode(hasScrollAction() and hasAnyDescendant(hasText("Clear win"))).performTouchInput { swipeUp() }
        assertTrue(drawn().said("Clear win")!!.whole().top < at.top, "drawn up")
        val last = s.proposal
        runOnIdle { s.answer(Answer.entries[2]) }
        val until = System.currentTimeMillis() + 20_000
        while (s.asking != null || s.thinking || s.proposal === last || s.proposal !is Proposal.Rate) {
            check(System.currentTimeMillis() < until) { "no other hand to rate" }
            runOnIdle {
                if (s.asking != null) s.closeWhy(false) else if (!s.thinking && s.proposal !== last && s.proposal is Proposal.Compare) s.prefer(true)
            }
            Thread.sleep(20)
        }
        val next = drawn()
        assertEquals(at, next.said("Clear win")!!.whole())
        // The hand is another, so what was said of the last one is said now, and in sight.
        val said = assertNotNull(next.firstOrNull { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { it.text.startsWith("You answered: ") || it.text.startsWith("You chose ") } == true })
        assertTrue(said.boundsInRoot.height > 0f, "in sight")
    }

    /** A card read moves no answer, and its words are put away by a press on them. */
    @Test
    fun aCardReadLeavesTheAnswersWhereTheyAre() = listOf(false, true).forEach { compares ->
        listOf(false, true).forEach { against ->
            page(PHONES[1], against, set = { h, mine, opponent ->
                for (answers in (if (compares) 20 else 0)..90) {
                    h.shootout.demo(mine, opponent, answers, Shootouts.View.TRIAL)
                    if ((h.shootout.proposal is Proposal.Compare) == compares) break
                }
            }) { h, before ->
                val s = h.shootout
                val words = if (!compares) ShootoutWords.SCALE.map { ShootoutWords.label(it, !against) } else if (against) listOf("← This one", "This one →") else listOf("The upper one", "The lower one")
                val answers = words.map { assertNotNull(before.said(it)).whole() }
                assertEquals(!compares, before.any { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { "Swipe right for a win" in it.text } == true }, "a swipe answers no pair")
                runOnIdle { s.reading = s.card(mainIds[0]) }
                val reading = drawn()
                assertEquals(answers, words.map { reading.said(it)!!.whole() }, "against $against, two $compares")
                val description = s.card(mainIds[0])!!.description.replace('\n', ' ')
                assertTrue(assertNotNull(reading.said(description)).boundsInRoot.height > 0f, "it is read")
                if (against && !compares) {
                    onNodeWithText(description).performClick()
                    drawn()
                    assertNull(s.reading)
                }
            }
        }
    }

    /** B1057: the first step of the page is there without drawing the page up, with an opponent chosen and without. */
    @Test
    fun howToBeginIsInSight() = PHONES.forEach { phone ->
        listOf(false, true).forEach { against ->
            page(phone, against, set = { h, mine, opponent -> h.shootout.demo(mine, opponent, 0, Shootouts.View.SETUP) }) { _, nodes ->
                val begin = nodes.single { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { it.text == "Begin a session" } == true }
                shownWhole(begin, phone, "Begin a session ($phone, against $against)")
            }
        }
    }

    /**
     * B1194: with the system's letters at 200 % the hand had 14 dp or nothing. It keeps its room, whatever is asked of it and
     * whoever it is against, and what is past the window's foot is drawn up by a finger.
     */
    @Test
    fun withLargeLettersTheHandsKeepTheirRoom() {
        for (phone in listOf(Lying(640, 360, 2f, 2f), Lying(915, 412, 2.625f, 2f), Lying(800, 360, 2f, 1.3f))) for (against in listOf(false, true)) for (compares in listOf(false, true)) {
            page(phone, against, set = { h, mine, opponent ->
                for (answers in (if (compares) 20 else 0)..90) {
                    h.shootout.demo(mine, opponent, answers, Shootouts.View.TRIAL)
                    if ((h.shootout.proposal is Proposal.Compare) == compares) break
                }
            }) { h, before ->
                val asked = "$phone, against $against, two $compares"
                fun cards(nodes: List<SemanticsNode>) = nodes.filter { it.config.getOrNull(SemanticsProperties.ContentDescription)?.firstOrNull() in names }
                cards(before).forEach { card ->
                    assertTrue(card.whole().height >= 38 * phone.density, "a card is ${card.whole().height / phone.density} dp high ($asked)")
                }
                val hands = hasScrollAction() and hasAnyDescendant(hasContentDescription(names.first()))
                val inSight = { nodes: List<SemanticsNode> -> cards(nodes).filter { it.boundsInRoot.height >= it.whole().height - 1f }.map { it.id }.toSet() }
                val seen = inSight(before).toMutableSet()
                if (!compares) {
                    val up = onAllNodes(hasText("up for a coin flip", substring = true)).fetchSemanticsNodes().isNotEmpty()
                    assertEquals(onAllNodes(hands).fetchSemanticsNodes().isEmpty(), up, "up is a coin flip where nothing is drawn up ($asked)")
                }
                // Drawn up a little at a time, every card is whole in sight at one place or another.
                val s = h.shootout
                val (asks, answered) = s.proposal to s.log?.trials?.size
                repeat(12) {
                    onAllNodes(hands).fetchSemanticsNodes().firstOrNull()?.let { onAllNodes(hands).onFirst().performTouchInput { swipe(Offset(centerX, height * 0.6f), Offset(centerX, height * 0.4f), 200) } }
                    seen += inSight(drawn())
                }
                assertEquals(cards(before).map { it.id }.toSet(), seen, "every card is reached ($asked)")
                assertTrue(asks === s.proposal && answered == s.log?.trials?.size && s.asking == null, "and drawing them up answers nothing ($asked)")
            }
        }
    }

    private companion object {
        val PHONES = listOf(Lying(640, 360, 2f), Lying(800, 360, 2f), Lying(915, 412, 2.625f))
    }
}

/** A phone lying down, [wide] by [high] in dp. */
private data class Lying(val wide: Int, val high: Int, val density: Float, val letters: Float = 1f) {
    val size = Size(wide * density, high * density)
}
