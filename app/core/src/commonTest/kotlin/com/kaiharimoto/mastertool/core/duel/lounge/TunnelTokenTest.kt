package com.kaiharimoto.mastertool.core.duel.lounge

import kotlin.test.Test
import kotlin.test.assertEquals

/** The tunnel's token read out of every install line Cloudflare shows, on every OS, and out of a bare paste. */
class TunnelTokenTest {
    private val t = "eyJhIjoiMTIzNDU2Nzg5MGFiY2RlZiIsInQiOiJhYmMtZGVmIiwicyI6Ilp6WXk9PSJ9"

    @Test
    fun everyOsLineGivesTheToken() {
        listOf(
            "cloudflared.exe service install $t",
            ".\\cloudflared.exe service install $t",
            "\"C:\\Program Files (x86)\\cloudflared\\cloudflared.exe\" service install $t",
            "sudo cloudflared service install $t",
            "brew install cloudflared && sudo cloudflared service install $t",
            "cloudflared tunnel run --token $t",
            "cloudflared tunnel run --token=$t",
            "cloudflared tunnel run --token \"$t\"",
            "  $t \n",
            t,
        ).forEach { assertEquals(t, TunnelToken.extract(it), it) }
    }

    @Test
    fun anythingElseIsThePasteTrimmed() {
        assertEquals("not-a-token", TunnelToken.extract("  not-a-token "))
    }
}
