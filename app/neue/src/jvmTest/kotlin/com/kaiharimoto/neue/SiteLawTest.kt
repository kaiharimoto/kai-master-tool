package com.kaiharimoto.neue

import com.kaiharimoto.neue.site.blobSha
import kotlin.test.assertEquals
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
    fun thePublisherWritesItsNamedFilesAndNothingElse() {
        // The closed list (the coordinator's condition 1): the page and the mark's five, by name.
        assertEquals(listOf("index.html", "favicon.svg", "favicon.ico", "apple-touch-icon.png", "mark-192.png", "mark-512.png"), SitePublish.FILES)
        assertEquals("index.html", SitePublish.PAGE)
        val src = File("src/sharedMain/kotlin/com/kaiharimoto/neue/site/SitePublisher.kt").readText()
        // One way to write to the repository, and no way to delete or post.
        assertEquals(1, Regex("""\bhttp\.put\(""").findAll(src).count(), "the publisher writes from one place")
        assertTrue(Regex("""\bhttp\.(delete|post|patch)\(""").find(src) == null, "the publisher deletes or posts")
        // Every upload names the page (its default path) or a mark file from SiteHead.ASSETS, nothing else.
        val calls = src.lines().filter { "upload(" in it && "fun upload(" !in it }.map { it.substring(it.indexOf("upload(")) }
        assertTrue(calls.size >= 3, "the uploads are found: $calls")
        calls.forEach { call ->
            val third = Regex(""", name\)""").containsMatchIn(call)
            assertTrue(third || call.count { it == ',' } == 1, "an upload names a path that is not the page or a mark file: $call")
        }
        assertTrue(Regex("""SiteHead\.ASSETS\.map \{ it to siteFile\(it\) \}""").containsMatchIn(src), "the mark's files are SiteHead.ASSETS")
    }

    @Test
    fun aBlobHashIsGitsOwn() {
        // `printf 'hello\n' | git hash-object --stdin`
        assertEquals("ce013625030ba8dba906f756967f9e9ca394464a", blobSha("hello\n".encodeToByteArray()))
        assertEquals("e69de29bb2d1d6434b8b29ae775ad8c2e48c5391", blobSha(ByteArray(0)))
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
