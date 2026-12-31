package com.kaiharimoto.neue

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** Prep's odds went away under a busy computer: the reading made before the deck was known ended last, and wrote its end over them. */
@OptIn(ExperimentalTestApi::class)
class WhileWantedTest {
    @Test
    fun aReadingLetGoDoesNotStandOverTheOneAfterIt() = runComposeUiTest {
        var deck by mutableStateOf("first")
        val reading = CountDownLatch(1)
        val hold = CountDownLatch(1)
        val ended = CountDownLatch(1)
        var shown: String? = null
        setContent {
            val odds by produceState<String?>(null, deck) {
                val of = deck
                try {
                    value = whileWanted {
                        withContext(Dispatchers.IO) {
                            if (of == "first") {
                                reading.countDown()
                                hold.await(60, TimeUnit.SECONDS)
                            }
                            "$of's odds"
                        }
                    }.getOrNull()
                } finally {
                    if (hold.count == 0L) ended.countDown()
                }
            }
            shown = odds
        }
        assertTrue(reading.await(60, TimeUnit.SECONDS), "the first reading has begun")
        runOnIdle { deck = "second" }
        waitUntil(timeoutMillis = 60_000) { shown == "second's odds" }
        hold.countDown()
        waitUntil(timeoutMillis = 60_000) { ended.count == 0L }
        waitForIdle()
        assertEquals("second's odds", shown)
    }

    @Test
    fun aReadingThatFailsOrTakesTooLongIsSaid() = runComposeUiTest {
        var said: List<Boolean>? = null
        setContent {
            val failed by produceState<List<Boolean>?>(null) {
                value = listOf(whileWanted { error("no such file") }.isFailure, whileWanted { withTimeout(1) { delay(60_000) } }.isFailure, whileWanted { 1 }.isFailure)
            }
            said = failed
        }
        waitUntil(timeoutMillis = 60_000) { said != null }
        assertEquals(listOf(true, true, false), said)
    }
}
