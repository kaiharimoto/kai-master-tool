package com.kaiharimoto.mastertool.core.site

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.ProgressChapter
import com.kaiharimoto.mastertool.core.ai.swarm.RegionalView
import com.kaiharimoto.mastertool.core.sync.InboundPath
import kotlinx.serialization.json.jsonPrimitive
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The person's guide on their own site (kai, 2026-12): what goes up, where, and what GitHub's answers mean. */
class SitePublishTest {

    @Test
    fun heavySwarmsChaptersAndTheNotesStayHome() {
        val book = GuideBook(
            "Labrynth",
            chapters = listOf(
                GuideBook.Chapter(id = "plan", title = "The plan"),
                GuideBook.Chapter(id = ProgressChapter.ID, title = "Progress"),
                GuideBook.Chapter(id = RegionalView.ID, title = "The regional"),
            ),
        )
        assertEquals(listOf("plan"), SitePublish.bookFor(book).chapters.map { it.id })
        assertTrue(SitePublish.NOTES.marks.isEmpty())
    }

    @Test
    fun aRepositoryIsOwnerAndName() {
        assertNull(SitePublish.repoProblem("kaiharimoto/CORI-NAWCQ-Prep"))
        assertNull(SitePublish.repoProblem("a/b.c_d"))
        assertNotNull(SitePublish.repoProblem(""))
        assertNotNull(SitePublish.repoProblem("just-a-name"))
        assertNotNull(SitePublish.repoProblem("a/b/c"))
        assertNotNull(SitePublish.repoProblem("-a/b"))
        assertNotNull(SitePublish.repoProblem("a/.."))
        assertEquals("kaiharimoto/CORI-NAWCQ-Prep", SitePublish.repoOf(" https://github.com/kaiharimoto/CORI-NAWCQ-Prep.git "))
        assertEquals("kai/site", SitePublish.repoOf("github.com/kai/site/"))
    }

    @Test
    fun aBranchIsABranch() {
        assertNull(SitePublish.branchProblem("main"))
        assertNull(SitePublish.branchProblem("claude/yugioh-site"))
        assertNotNull(SitePublish.branchProblem(""))
        assertNotNull(SitePublish.branchProblem("a b"))
        assertNotNull(SitePublish.branchProblem("a..b"))
        assertNotNull(SitePublish.branchProblem("/main"))
        assertNotNull(SitePublish.branchProblem("main?x=1"))
    }

    @OptIn(ExperimentalEncodingApi::class)
    @Test
    fun theBodyWritesThePageOverTheFileThere() {
        val page = "<!doctype html><p>Labrynth · ✓</p>".encodeToByteArray()
        val over = SitePublish.putBody("Publish the guide: Labrynth", page, "main", "abc123")
        assertEquals("main", over["branch"]!!.jsonPrimitive.content)
        assertEquals("abc123", over["sha"]!!.jsonPrimitive.content)
        assertEquals(page.decodeToString(), Base64.Default.decode(over["content"]!!.jsonPrimitive.content).decodeToString())
        // A new file names no sha.
        assertFalse("sha" in SitePublish.putBody("m", page, "main", null))
        assertEquals("https://api.github.com/repos/kai/site/contents/index.html?ref=main", SitePublish.contentsUrl("kai/site", SitePublish.PAGE, "main"))
        assertEquals("https://api.github.com/repos/kai/site/contents/index.html", SitePublish.contentsUrl("kai/site", SitePublish.PAGE))
        assertEquals("Bearer t0k", SitePublish.headers("t0k")["Authorization"])
        assertNotNull(SitePublish.headers("t")["User-Agent"])
    }

    @Test
    fun githubsAnswersAreRead() {
        // The contents API's shape: base64 wrapped at 60, with newlines.
        val cname = """{"name":"CNAME","sha":"9f1e","content":"bGFicnlu\ndGguaW5m\nbwo=\n","encoding":"base64"}"""
        assertEquals("9f1e", SitePublish.shaIn(cname))
        assertEquals("labrynth.info\n", SitePublish.textIn(cname))
        assertEquals("https://labrynth.info", SitePublish.addressFrom(SitePublish.textIn(cname)))
        assertEquals("", SitePublish.addressFrom(null))
        assertEquals("", SitePublish.addressFrom("not a host"))
        assertNull(SitePublish.shaIn("not json"))
        assertNull(SitePublish.shaIn("""{"sha":""}"""))
    }

    @Test
    fun aRefusalIsSaidInWords() {
        val s = SiteState(repo = "kai/site", branch = "main")
        assertTrue("token" in SitePublish.failure(401, """{"message":"Bad credentials"}""", s))
        assertTrue("Contents" in SitePublish.failure(403, """{"message":"Resource not accessible by personal access token"}""", s))
        assertTrue("limit" in SitePublish.failure(403, """{"message":"API rate limit exceeded"}""", s))
        assertTrue("kai/site" in SitePublish.failure(404, "", s) && "main" in SitePublish.failure(404, "", s))
        assertTrue("again" in SitePublish.failure(409, "", s))
        assertTrue("too big" in SitePublish.failure(422, """{"message":"too big"}""", s))
        assertTrue("502" in SitePublish.failure(502, "<html>", s))
    }

    @Test
    fun anEditAfterPublishingIsSaid() {
        val s = SiteState(deck = "d1", bookAt = 100)
        assertFalse(SitePublish.behind(s, 100))
        assertTrue(SitePublish.behind(s, 101))
        assertFalse(SitePublish.behind(SiteState(), 101))
    }

    @Test
    fun theStateReadsOldAndNew() {
        val s = SiteState(repo = "kai/site", branch = "main", address = "https://labrynth.info", deck = "d1", title = "Labrynth", publishedAt = 5, bookAt = 4, pageHash = "h", written = mapOf("index.html" to "b1"))
        assertEquals(s, SitePublish.read(SitePublish.write(s)))
        // The state an earlier build wrote, before `written` was kept: what it wrote is read, and nothing is known written.
        val before = SitePublish.read("""{"repo":"kai/site","address":"https://labrynth.info","deck":"d1","pageHash":"h","assetsHash":"a"}""")
        assertEquals("h", before.pageHash)
        assertEquals(emptyMap(), before.written)
        // A newer build's key is passed over; nothing at all is the empty state.
        assertEquals("kai/site", SitePublish.read("""{"repo":"kai/site","later":true}""").repo)
        assertEquals(SiteState(), SitePublish.read(null))
        assertEquals(SiteState(), SitePublish.read("{broken"))
        assertEquals("main", SiteState().branch)
    }

    @Test
    fun aFileThisAppDidNotWriteIsNamedBeforeItIsReplaced() {
        val written = SiteState(written = mapOf("index.html" to "p1", "favicon.ico" to "f1"), pageHash = "h", assetsHash = "a")
        val there = mapOf("index.html" to "p1", "favicon.ico" to "f2", "favicon.svg" to null, "mark-512.png" to "m9")
        // favicon.ico was changed since it was written; mark-512.png the state never recorded, but the mark went up before.
        assertEquals(listOf("favicon.ico"), SitePublish.foreign(SitePublish.FILES, there, written))
        // A file holding exactly what Publish would write is nobody's loss.
        assertEquals(emptyList(), SitePublish.foreign(SitePublish.FILES, there, written, ours = mapOf("favicon.ico" to "f2")))
        // Nothing written yet: whatever is there is someone else's.
        assertEquals(listOf("index.html", "favicon.ico", "mark-512.png"), SitePublish.foreign(SitePublish.FILES, there, SiteState()))
        // A page an older build wrote (its SHA-256 kept, its blob hash not) is the app's.
        assertEquals(listOf("favicon.ico", "mark-512.png"), SitePublish.foreign(SitePublish.FILES, there, SiteState(pageHash = "h")))
        assertEquals("", SitePublish.replacing(emptyList()))
        assertEquals("favicon.ico is in the repository and was not written by this app: publishing replaces it.", SitePublish.replacing(listOf("favicon.ico")))
        assertTrue(SitePublish.replacing(listOf("index.html", "favicon.ico", "mark-512.png")).startsWith("index.html, favicon.ico and mark-512.png are"))
        assertEquals(listOf("index.html", "favicon.svg", "favicon.ico", "apple-touch-icon.png", "mark-192.png", "mark-512.png"), SitePublish.FILES)
    }

    @Test
    fun theStateNeverArrivesFromAnotherDevice() {
        val folder = SitePublish.STATE.substringBefore('/')
        assertTrue(folder in InboundPath.DEVICE_FOLDERS)
        assertNull(InboundPath.safe(SitePublish.STATE))
        assertNull(InboundPath.restorable(SitePublish.STATE))
    }

    @Test
    fun thePlaceholderIsAPage() {
        assertTrue(SitePublish.PLACEHOLDER.startsWith("<!doctype html>"))
        assertFalse("script" in SitePublish.PLACEHOLDER)
        assertEquals("https://labrynth.info", SitePublish.shownAt(SiteState(repo = "kai/site", address = "https://labrynth.info")))
        assertEquals("github.com/kai/site", SitePublish.shownAt(SiteState(repo = "kai/site")))
    }
}
