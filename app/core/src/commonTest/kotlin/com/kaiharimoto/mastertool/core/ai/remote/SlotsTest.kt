package com.kaiharimoto.mastertool.core.ai.remote

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

/**
 * The red team on 680dbe9c: connections that never finish a handshake cannot hold a listener shut. When full, a newcomer takes
 * the oldest unproved place; a pinned phone's place is never taken, and only a listener full of pinned phones refuses.
 */
class SlotsTest {
    @Test
    fun unfinishedHandshakesGiveWayAndPinnedPhonesKeepTheirPlace() {
        val s = Slots<String>(3)
        assertEquals(Slots.Admit.In<String>(null), s.admit("slow1"))
        assertEquals(Slots.Admit.In<String>(null), s.admit("slow2"))
        assertEquals(Slots.Admit.In<String>(null), s.admit("slow3"))
        // Full of connections short of a handshake: the phone takes the oldest one's place.
        assertEquals(Slots.Admit.In("slow1"), s.admit("phone"))
        s.proved("phone")
        // More slow ones push out other slow ones, never the phone.
        assertEquals(Slots.Admit.In("slow2"), s.admit("slow4"))
        assertEquals(Slots.Admit.In("slow3"), s.admit("slow5"))
        assertEquals(3, s.size)
        s.proved("slow4"); s.proved("slow5")
        // Every place a proved phone's: refused.
        assertIs<Slots.Admit.Refused>(s.admit("slow6"))
        s.ended("slow4")
        assertEquals(Slots.Admit.In<String>(null), s.admit("next"))
        assertEquals(true, s.isProved("phone"))
        assertEquals(false, s.isProved("next"))
    }

    /** The re-check of f3caf14a: one source holds at most [Slots.perSource] unproved places; another still gets in. */
    @Test
    fun oneSourceHoldsAFewUnprovedPlaces() {
        val s = Slots<String>(5, perSource = 2)
        assertEquals(Slots.Admit.In<String>(null), s.admit("x1", "x"))
        assertEquals(Slots.Admit.In<String>(null), s.admit("x2", "x"))
        assertIs<Slots.Admit.Refused>(s.admit("x3", "x"))
        assertEquals(Slots.Admit.In<String>(null), s.admit("phone", "home"))
        s.proved("x1")
        assertEquals(Slots.Admit.In<String>(null), s.admit("x3", "x"), "a proved one no longer counts against its source")
    }
}
