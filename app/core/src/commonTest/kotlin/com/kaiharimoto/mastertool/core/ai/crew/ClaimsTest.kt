package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** O.2c, D: the study's browser is a claim — one task drives it at a time, a second waits its turn, never interleaved. */
class ClaimsTest {
    @Test
    fun aSecondTaskWaitsItsTurnAndNeverInterleaves() = runTest {
        val claims = Claims()
        val used = mutableListOf<String>()
        val a = launch {
            claims.take(Claims.BROWSER, "t1")
            repeat(3) { used += "t1"; delay(1_000); claims.take(Claims.BROWSER, "t1") }
            claims.releaseAll("t1")
        }
        val b = launch {
            delay(10)
            claims.take(Claims.BROWSER, "t2")
            repeat(3) { used += "t2"; delay(1_000) }
            claims.releaseAll("t2")
        }
        a.join()
        b.join()
        assertEquals(listOf("t1", "t1", "t1", "t2", "t2", "t2"), used)
        assertNull(claims.holder(Claims.BROWSER))
    }
}
