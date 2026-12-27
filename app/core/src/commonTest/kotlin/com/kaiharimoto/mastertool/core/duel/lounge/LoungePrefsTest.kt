package com.kaiharimoto.mastertool.core.duel.lounge

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class LoungePrefsTest {
    /** A friend is given an address that works from another device, or none (B1037). */
    @Test
    fun theAddressToShareWorksFromAnotherDevice() {
        val ip = "192.168.0.7"
        assertNull(LoungePrefs().toShare(ip), "the network is not let in")
        assertNull(LoungePrefs(lan = true).toShare(null), "there is no network")
        assertEquals("http://192.168.0.7:47381", LoungePrefs(lan = true, port = 47381).toShare(ip))
        assertEquals("https://duel.example", LoungePrefs(lan = true, address = "https://duel.example").toShare(ip))
    }
}
