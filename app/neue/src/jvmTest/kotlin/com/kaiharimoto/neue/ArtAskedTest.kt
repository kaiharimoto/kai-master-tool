package com.kaiharimoto.neue

import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.neue.start.StartScreen
import com.kaiharimoto.neue.start.artUnanswered
import com.kaiharimoto.neue.start.followArt
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.sun.net.httpserver.HttpServer
import java.net.InetAddress
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * The 2 GB of card pictures are asked about before they are fetched (kai, 2026-12-24): what a made-up server on this computer is
 * asked for, before the setup's step is answered, after each way of leaving it, and by somebody who only updates.
 */
@OptIn(ExperimentalTestApi::class)
class ArtAskedTest {
    /** The app as it opens with [start] kept, its pool's originals on the made-up server; [then] is told how often that was asked. */
    private fun opened(start: StartPrefs, steps: List<StartStep> = emptyList(), late: Boolean = false, then: ComposeUiTest.(NeueHolders, AtomicInteger) -> Unit) {
        val asked = AtomicInteger()
        val server = HttpServer.create(InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0)
        server.createContext("/") { it.sendResponseHeaders(404, -1); it.close(); asked.incrementAndGet() }
        server.start()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            runComposeUiTest {
                val h = TestHolders.make(scope)
                h.neue.start()
                waitUntil(timeoutMillis = 20_000) { h.neue.ready }
                h.neue.update { it.copy(start = start) }
                h.neue.startSteps = steps
                h.art.start()
                val at = "http://${server.address.hostString}:${server.address.port}"
                if (late) {
                    // Let run, looked for something to fetch, and asleep.
                    scope.launch { h.followArt() }
                    waitUntil(timeoutMillis = 20_000) { h.art.sweeping }
                    Thread.sleep(400)
                }
                h.art.catalogue(List(5) { Card(CardId(900_000_001 + it), "Made-up $it", "Normal Monster", "normal", imageUrl = "$at/$it.jpg") })
                if (!late) scope.launch { h.followArt() }
                setContent { NuTheme(NuLook.LIGHT) { if (h.neue.starting) StartScreen(h) } }
                then(h, asked)
            }
        } finally {
            scope.cancel()
            server.stop(0)
        }
    }

    /** Time for the library to ask, had it been let: it begins at once and asks four times a second. */
    private fun ComposeUiTest.silent(h: NeueHolders, asked: AtomicInteger, why: String) {
        repeat(8) { waitForIdle(); Thread.sleep(100) }
        assertEquals(0, asked.get(), why)
        assertFalse(h.art.enabled, why)
    }

    private fun ComposeUiTest.goes(asked: AtomicInteger) = waitUntil(timeoutMillis = 20_000) { asked.get() == 5 }

    private val seen = StartPrefs(seen = "1.3.5")

    @Test
    fun nothingIsAskedForBeforeTheYesNorAfterARestartInTheMiddle() {
        opened(StartPrefs(), listOf(StartStep.LOOK, StartStep.ART)) { h, asked ->
            silent(h, asked, "nobody was asked yet")
            onNodeWithText("Next").performClick()
            silent(h, asked, "asked, and not answered")
            onNodeWithText("Download them").performClick()
            goes(asked)
            assertTrue(h.neue.prefs.hdArt && "art" in h.neue.prefs.start.done)
        }
        opened(StartPrefs(done = listOf("look", "play"))) { h, asked ->
            silent(h, asked, "closed in the middle of the steps")
            assertTrue(artUnanswered(h.neue.prefs), "so it is asked again")
        }
    }

    @Test
    fun leftWithoutAYesInAnyWayNothingIsFetched() {
        val ways: List<Pair<String, ComposeUiTest.(NeueHolders) -> Unit>> = listOf(
            "Skip" to { onNodeWithText("Skip").performClick() },
            "Next" to { onNodeWithText("Next").performClick() },
            "Not on this device" to { onNodeWithText("Not on this device").performClick() },
            "Later" to { onNodeWithText("Later").performClick() },
            "Esc" to { it.neue.dismissTop() },
        )
        for ((way, leaves) in ways) opened(StartPrefs(), listOf(StartStep.ART, StartStep.LOOK)) { h, asked ->
            leaves(h)
            silent(h, asked, way)
            assertFalse(h.neue.prefs.hdArt, way)
            assertFalse(artUnanswered(h.neue.prefs), way)
            // The switch in Settings is the way back.
            h.neue.update { it.copy(hdArt = true) }
            goes(asked)
        }
        // Later on a step before it says no to it too.
        opened(StartPrefs(), listOf(StartStep.LOOK, StartStep.ART)) { h, asked ->
            onNodeWithText("Later").performClick()
            silent(h, asked, "Later, two steps before")
            assertFalse(h.neue.prefs.hdArt)
        }
    }

    /** Back in this app after the Rust one, whose version is above any of this one's, nothing is asked and the pictures go on. */
    @Test
    fun whoeverComesBackFromALaterVersionGoesOn() = opened(StartPrefs(seen = "2.0.0")) { h, asked ->
        goes(asked)
        assertFalse(artUnanswered(h.neue.prefs, version = "1.3.6"))
    }

    /** Let run before the pool was read, the library slept until a card came on screen (B888). */
    @Test
    fun cardsThatComeAfterItWasLetRunAreFetched() = opened(seen, late = true) { _, asked -> goes(asked) }

    @Test
    fun whoeverUpdatesGoesOnAndIsNotStoppedByLookingAtTheStepsAgain() = opened(seen, listOf(StartStep.LOOK, StartStep.ART)) { h, asked ->
        goes(asked)
        onNodeWithText("Next").performClick()
        onNodeWithText("Skip").performClick()
        assertTrue(h.neue.prefs.hdArt)
        h.neue.startSteps = listOf(StartStep.LOOK, StartStep.ART)
        waitForIdle()
        h.neue.dismissTop()
        waitForIdle()
        assertTrue(h.neue.prefs.hdArt && h.art.enabled)
    }
}
