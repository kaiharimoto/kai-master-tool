package com.kaiharimoto.mastertool.core.update

import com.kaiharimoto.mastertool.core.operator.Unattended
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The Mac's update scripts as this build writes them, put in `build/mac-scripts/` for the switch's trial
 * (`.github/workflows/rust-switch-trial.yml`, `docs/release/INSTALLERS.md`), which runs them on a real Mac to put the Rust app
 * over this one: as the bar's Install runs it, and as the operator's update does, which puts this app back when the new one
 * does not say it is alive. The runner replaces `@DMG@`, `@APP@` and `@DIR@`; the process waited for is none.
 */
class MacScriptsExportTest {
    @Test
    fun theScriptsAreWrittenForTheMacRunner() {
        val dir = File("build/mac-scripts")
        dir.deleteRecursively()
        dir.mkdirs()
        val none = 987654321L
        val check = MacInstall.Check("@DIR@/alive.json", "@VERSION@", "@FROM@", "@DIR@/update.log")
        // The same as an update asked for through the operator, whose server was open: the new build's has to open too.
        val served = check.copy(seconds = Unattended.aliveSeconds(true), server = true)
        mapOf(
            "manual.sh" to MacInstall.script("@DMG@", "@APP@", none, "@DIR@/out.log", quit = "@DIR@/quit"),
            "update.sh" to MacInstall.script("@DMG@", "@APP@", none, "@DIR@/out.log", check, quit = "@DIR@/quit"),
            "update-served.sh" to MacInstall.script("@DMG@", "@APP@", none, "@DIR@/out.log", served, quit = "@DIR@/quit"),
        ).forEach { (name, text) ->
            assertTrue("@DMG@" in text && "@APP@" in text, "$name names what the runner replaces")
            dir.resolve(name).writeText(text)
        }
    }
}
