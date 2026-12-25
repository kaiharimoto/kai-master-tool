package com.kaiharimoto.neue

import java.awt.desktop.QuitResponse
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** B1115: a quit is never answered with "called off", which stops the logout or the shutdown that asked for it. */
class MacQuitTest {
    private val said = mutableListOf<String>()
    private val response = object : QuitResponse {
        override fun performQuit() { said += "goes on" }
        override fun cancelQuit() { said += "called off" }
    }

    @Test
    fun whatIsOwedIsKeptAndThenTheQuitGoesOn() {
        MacChrome.quits(response) { said += "kept" }
        assertEquals(listOf("kept", "goes on"), said)
    }

    @Test
    fun aSaveThatFailsStopsNoShutdown() {
        assertFailsWith<IllegalStateException> { MacChrome.quits(response) { error("the disk is full") } }
        assertEquals(listOf("goes on"), said)
    }
}
