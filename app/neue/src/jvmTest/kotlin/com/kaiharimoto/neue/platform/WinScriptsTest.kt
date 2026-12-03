package com.kaiharimoto.neue.platform

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Heavy Swarm's Windows scripts (the X.2 review): sent encoded, so a path with spaces and quotes reaches Windows as written. */
class WinScriptsTest {
    private fun decoded(args: List<String>): String = String(java.util.Base64.getDecoder().decode(args.last()), Charsets.UTF_16LE)

    @Test
    fun theRunEntryIsTheQuotedPathWhateverItHolds() {
        val exe = "C:\\Program Files\\Neue Master Tool\\it's \"here\".exe"
        val args = WinScripts.powershell(WinScripts.runKey("NeueMasterTool", exe, on = true))
        assertEquals(listOf("powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"), args.dropLast(1))
        // No argument but the encoded one carries the path: nothing for the command line to split or unquote.
        assertTrue(args.dropLast(1).none { "Program" in it })
        val script = decoded(args)
        assertTrue("-Value '\"C:\\Program Files\\Neue Master Tool\\it''s \"here\".exe\"'" in script, script)
        assertTrue(script.endsWith("Write-Output 'DONE'"))
        assertTrue("Remove-ItemProperty" in decoded(WinScripts.powershell(WinScripts.runKey("NeueMasterTool", exe, on = false))))
    }

    @Test
    fun keepingAwakeSaysHeldOnlyOnceWindowsTookIt() {
        val script = decoded(WinScripts.powershell(WinScripts.keepAwake(4242)))
        assertTrue("-eq 0) { exit 1 }; Write-Output 'HELD'" in script, script)
        assertTrue("Get-Process -Id 4242" in script)
    }
}
