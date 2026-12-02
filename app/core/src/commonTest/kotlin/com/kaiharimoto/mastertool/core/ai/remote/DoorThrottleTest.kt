package com.kaiharimoto.mastertool.core.ai.remote

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** The remote through kai's door (2026-12): throttled per address, from everywhere together, and at once. */
class DoorThrottleTest {
    @Test
    fun aPhoneIsLetThroughAndACrowdIsNot() {
        val t = DoorThrottle(perAddress = 3, total = 5, open = 2)
        assertNull(t.admit("a", 0))
        assertNull(t.admit("a", 1))
        assertNotNull(t.admit("b", 2), "two open at once")
        t.release("a"); t.release("a")
        assertNull(t.admit("a", 3))
        t.release("a")
        assertNotNull(t.admit("a", 4), "three a minute from one address")
        assertNull(t.admit("b", 5)); t.release("b")
        assertNull(t.admit("c", 6)); t.release("c")
        assertNotNull(t.admit("d", 7), "five a minute from everywhere")
        // A minute on, the counts are new.
        assertNull(t.admit("a", 60_010))
    }

    /** The red team on 680dbe9c: one address holds at most [DoorThrottle.openPerAddress] places at once, so others still get in. */
    @Test
    fun oneAddressCannotHoldEveryPlace() {
        val t = DoorThrottle(perAddress = 10, total = 30, open = 4, openPerAddress = 2)
        assertNull(t.admit("x", 0))
        assertNull(t.admit("x", 1))
        assertNotNull(t.admit("x", 2), "a third at once from one address")
        assertNull(t.admit("phone", 3), "another address still gets in")
        t.release("x")
        assertNull(t.admit("x", 4), "one ended makes room for that address again")
    }

    @Test
    fun theDoorsAddressIsItsOwnPath() {
        assertEquals("wss://labrynth.info/remote", DoorThrottle.url("labrynth.info"))
        assertEquals("wss://labrynth.info/remote", DoorThrottle.url("https://labrynth.info/"))
        assertNull(DoorThrottle.url(""))
        assertNull(DoorThrottle.url("evil.com/x"))
        assertNull(DoorThrottle.url("a b"))
    }
}
