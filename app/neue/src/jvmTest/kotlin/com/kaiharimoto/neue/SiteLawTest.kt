package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.site.SitePublish
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The person's guide on their own site (2026-12, `NEUE.md` §4φ) goes up only by their click. Ai writes the book, often more
 * than the person has read, so no tool, action, preference or prompt reaches the publisher: Ai's code names it only to take
 * a deleted deck's guide down, and the reader only to open the dialog that asks.
 */
class SiteLawTest {
    private fun sources(root: String) = File(root).walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()

    @Test
    fun aiNeverPutsAGuideUp() {
        val reaches = Regex("""\bsite\.(publish|takeDown|setRepo|setToken|asking)\b|SitePublisher|SitePublish\b""")
        val found = sources("src/sharedMain/kotlin/com/kaiharimoto/neue/ai").flatMap { f ->
            f.readLines().withIndex().filter { (_, line) -> reaches.containsMatchIn(line) }.map { (i, line) -> Triple(f, i + 1, line.trim()) }
        }.filterNot { (f, _, line) ->
            // The reader's Publish only opens the dialog; the person's yes in it is what writes.
            (f.parentFile.name == "reader" && Regex("""\bh\.site\.asking = deckId\b""").containsMatchIn(line))
        }
        assertTrue(found.isEmpty(), "Ai's code reaches the site: ${found.map { "${it.first.name}:${it.second} ${it.third}" }}")
        // What Ai's deck tools may do, and only that: take a deleted deck's guide down.
        val deckTools = File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiDeckTools.kt").readText()
        assertTrue(Regex("""\bh\.site\.(?!forgetDeck\b)""").find(deckTools) == null, "AiDeckTools names more of the site than forgetDeck")
    }

    @Test
    fun noActionToolOrPreferenceNamesIt() {
        assertTrue(DeskAction.entries.none { "SITE" in it.name || "PUBLISH" in it.name }, "a key or run_action could publish")
        // The preferences sync and Ai's settings tool reads them: the site is kept apart, in `site/site.json` on this device.
        val prefs = File("../core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/prefs/NeuePreferences.kt").readText()
        assertTrue(Regex("""val\s+(site|publish)\w*\s*:""", RegexOption.IGNORE_CASE).find(prefs) == null, "a preference names the site")
        // No tool of Ai's: the catalogue's names never mention it.
        val tools = AiTools.all.map { it.name }
        assertTrue(tools.size > 50 && tools.none { "site" in it || "publish" in it }, "a tool reaches the site: ${tools.filter { "site" in it || "publish" in it }}")
        assertTrue(SitePublish.STATE.startsWith("site/") && SitePublish.TOKEN.startsWith("site:"))
    }
}
