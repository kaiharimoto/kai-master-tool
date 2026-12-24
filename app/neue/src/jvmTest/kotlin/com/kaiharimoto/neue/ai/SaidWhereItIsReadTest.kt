package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.duel.DuelLogRail
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.tools.DeckToolScenes
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext

/** What Ai says is drawn where the person looks, and what it is not to say there is not. */
@OptIn(ExperimentalTestApi::class)
class SaidWhereItIsReadTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun connected(): NeueHolders = TestHolders.make(scope, cards = DeckToolScenes.cards).also { h ->
        val conn = AiConnection("c-said", "anthropic", model = "scripted")
        h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id), duel = it.duel.copy(aiSeat = 1)) }
        h.ai.wizardOpen = false
    }

    /** B729: the run's end is said as a new conversation begins, whose greeting stood in its place. */
    @Test
    fun aLessonThatUsedItsRoomSaysSoOverTheNewConversation() {
        val h = connected()
        runBlocking {
            withContext(Dispatchers.Main) {
                h.ai.notice = "Of the last one."
                h.ai.tuneBefore = emptyMap()
                h.ai.guideFilled = "This run used all of its room."
                h.ai.newChat()
            }
        }
        runComposeUiTest {
            // Its face over the greeting never comes to rest by itself.
            mainClock.autoAdvance = false
            setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(420.dp, 900.dp)) { Transcript(h.ai) } } }
            assertEquals(1, onAllNodes(hasText("This run used all of its room.", substring = true)).fetchSemanticsNodes().size)
        }
        runBlocking { withContext(Dispatchers.Main) { h.ai.newChat() } }
        assertNull(h.ai.notice, "and the one after has nothing of it")
    }

    /** Critic A's two: an answer half typed is said to be in the box, and a lesson finished leaves nothing old over the next. */
    @Test
    fun onlyWhatIsSaidAsItEndsStandsOverTheNextConversation() = runBlocking {
        val h = connected()
        val conn = h.neue.prefs.ai.connection!!
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow<BackendEvent> { awaitCancellation() }
        }
        withContext(Dispatchers.Main) {
            h.ai.send("Good morning.")
            assertTrue(h.ai.running)
            h.ai.question = Question("Which one?", emptyList(), multiple = false).also { it.typed = "The second" }
            h.ai.newChat()
            assertTrue("was not sent" in h.ai.notice.orEmpty(), "${h.ai.notice}")
            assertTrue("The second" in h.ai.draft, h.ai.draft)
            h.ai.notice = "Stopped after 30 rounds of tools."
            h.ai.completeTuning()
            assertNull(h.ai.notice)
        }
    }

    /** B728: a replay of another duel is open over the table, whose cards hide nothing of what Ai holds in this one. */
    @Test
    fun aReplayOverTheTableNamesNoCardAiHolds() {
        val h = connected()
        val (warden, keeper) = DeckToolScenes.cards.take(2)
        fun dealt(id: String, theirs: Int) = DuelHeader(id, 3, listOf(SeatSetup("Sam", List(40) { keeper.id.value }), SeatSetup("Ai", List(40) { theirs })))
        runBlocking {
            withContext(Dispatchers.Main) {
                h.duel.catalog = DuelCatalog { code -> DeckToolScenes.cards.firstOrNull { it.id.value == code }?.let(DuelCardInfo::of) }
                h.duel.start(dealt("now", warden.id.value))
                h.ai.session = AiSession("s-log", connection = "c-said", mode = AiSession.MODE_DUEL, turns = listOf(ChatTurn.user("Your move."), ChatTurn.assistant("I keep ${warden.name} for later.")))
                h.duel.aiSession = "s-log"
                h.duel.openGame("Another", DuelGame.start(dealt("then", keeper.id.value), 1))
            }
        }
        runComposeUiTest {
            setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(420.dp, 900.dp)) { DuelLogRail(h.table, h.duel, h.duel.shown!!, null) } } }
            assertEquals(1, onAllNodes(hasText("for later", substring = true)).fetchSemanticsNodes().size)
            assertEquals(0, onAllNodes(hasText(warden.name, substring = true)).fetchSemanticsNodes().size)
        }
    }
}
