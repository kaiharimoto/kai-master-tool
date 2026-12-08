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
        val s = SiteState(repo = "kai/site", branch = "main", address = "https://labrynth.info", deck = "d1", title = "Labrynth", publishedAt = 5, bookAt = 4, pageHash = "h")
        assertEquals(s, SitePublish.read(SitePublish.write(s)))
        // A newer build's key is passed over; nothing at all is the empty state.
        assertEquals("kai/site", SitePublish.read("""{"repo":"kai/site","later":true}""").repo)
        assertEquals(SiteState(), SitePublish.read(null))
        assertEquals(SiteState(), SitePublish.read("{broken"))
        assertEquals("main", SiteState().branch)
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

    /** Option B (2026-12): the publisher writes a closed, named list of files, and nothing else. */
    @Test
    fun thePublisherWritesOnlyItsOwnFiles() {
        assertEquals(
            listOf("index.html", "favicon.ico", "icon-48.png", "icon-96.png", "icon-192.png", "icon-512.png", "apple-touch-icon.png"),
            SitePublish.FILES,
        )
        SitePublish.FILES.forEach { assertEquals("https://api.github.com/repos/kai/site/contents/$it", SitePublish.putUrl("kai/site", it)) }
        listOf("CNAME", "../index.html", "index.htm", "", "icons/favicon.ico", ".github/workflows/x.yml").forEach { path ->
            assertTrue(runCatching { SitePublish.putUrl("kai/site", path) }.isFailure, "may not write $path")
        }
        assertEquals("files/mark/favicon.ico", SitePublish.resource("favicon.ico"))
    }

    @Test
    fun theHeadLinksEveryIconRelativelyAndThePlaceholderToo() {
        SitePublish.ICONS.forEach { assertTrue("href=\"$it\"" in SitePublish.ICON_LINKS, it) }
        assertTrue("href=\"/" !in SitePublish.ICON_LINKS && "http" !in SitePublish.ICON_LINKS, "relative, so a project's page finds them")
        assertTrue(SitePublish.ICON_LINKS in SitePublish.PLACEHOLDER.substringBefore("</head>"), "the icons stay when the guide comes down")
    }

    @Test
    fun theListingIsReadForTheSitesFilesAlone() {
        val body = """[
            {"name":"index.html","path":"index.html","sha":"p1","type":"file"},
            {"name":"favicon.ico","path":"favicon.ico","sha":"f1","type":"file"},
            {"name":"CNAME","path":"CNAME","sha":"c1","type":"file"},
            {"name":"icon-48.png","path":"icon-48.png","sha":"d1","type":"dir"}
        ]"""
        assertEquals(mapOf("index.html" to "p1", "favicon.ico" to "f1"), SitePublish.shasIn(body))
        assertTrue(SitePublish.shasIn("""{"message":"This repository is empty."}""").isEmpty())
        assertTrue(SitePublish.shasIn("not json").isEmpty())
        assertEquals("abc", SitePublish.writtenSha("""{"content":{"name":"favicon.ico","sha":"abc"},"commit":{"sha":"zzz"}}"""))
        assertNull(SitePublish.writtenSha("""{"commit":{"sha":"zzz"}}"""))
        assertEquals("https://api.github.com/repos/kai/site/contents?ref=main", SitePublish.rootUrl("kai/site", "main"))
    }

    /** A file the app did not write is replaced only when the confirm said so, at the very blob it said. */
    @Test
    fun aFileTheAppDidNotWriteIsReplacedOnlyAsTheConfirmSaid() {
        val mine = mapOf("index.html" to "P", "favicon.ico" to "F", "icon-48.png" to "I48")
        val fresh = SiteState(repo = "kai/site")
        // An empty repository: everything is written.
        assertEquals(listOf("index.html", "favicon.ico", "icon-48.png"), SitePublish.plan(fresh, emptyMap(), mine, emptyMap()).write)
        // Someone else's favicon: kept, and said, unless the confirm named it at that blob.
        val there = mapOf("favicon.ico" to "theirs")
        assertEquals(mapOf("favicon.ico" to "theirs"), SitePublish.foreign(fresh, there, mine))
        val kept = SitePublish.plan(fresh, there, mine, emptyMap())
        assertEquals(listOf("favicon.ico"), kept.kept)
        assertFalse(kept.pageRefused)
        assertTrue(SitePublish.keptWords(kept.kept)!!.startsWith("favicon.ico was left as it was"))
        assertEquals(listOf("index.html", "favicon.ico", "icon-48.png"), SitePublish.plan(fresh, there, mine, mapOf("favicon.ico" to "theirs")).write)
        assertEquals(listOf("favicon.ico"), SitePublish.plan(fresh, mapOf("favicon.ico" to "changed"), mine, mapOf("favicon.ico" to "theirs")).kept, "changed since the confirm")
        // The app's own blob, or the same bytes: written over, or left as they are.
        val ours = fresh.copy(written = mapOf("favicon.ico" to "old"))
        assertEquals(listOf("index.html", "favicon.ico", "icon-48.png"), SitePublish.plan(ours, mapOf("favicon.ico" to "old"), mine, emptyMap()).write)
        assertEquals(listOf("favicon.ico"), SitePublish.plan(fresh, mapOf("favicon.ico" to "F"), mine, emptyMap()).same)
        assertTrue(SitePublish.foreign(fresh, mapOf("favicon.ico" to "F"), mine).isEmpty())
        // Someone else's page stops everything; one the app put up before it kept blobs does not.
        val page = mapOf("index.html" to "someone")
        assertTrue(SitePublish.plan(fresh, page, mine, emptyMap()).pageRefused)
        assertFalse(SitePublish.plan(fresh, page, mine, mapOf("index.html" to "someone")).pageRefused)
        assertFalse(SitePublish.plan(fresh.copy(publishedAt = 5), page, mine, emptyMap()).pageRefused)
        assertTrue(SitePublish.plan(fresh.copy(publishedAt = 5, written = mapOf("index.html" to "mine")), page, mine, emptyMap()).pageRefused, "changed since the app wrote it")
        assertEquals("This replaces favicon.ico and icon-48.png in the repository: they were not put there by the app.", SitePublish.replacing(listOf("favicon.ico", "icon-48.png")))
        assertNull(SitePublish.replacing(emptyList()))
        assertEquals("a, b and c", SitePublish.listed(listOf("a", "b", "c")))
    }

    @Test
    fun aStateKeptBeforeTheIconsReadsWithNoBlobs() {
        val old = SitePublish.read("""{"repo":"kai/site","deck":"d1","title":"Labrynth","publishedAt":5,"pageHash":"h"}""")
        assertEquals("kai/site", old.repo)
        assertTrue(old.written.isEmpty())
        assertEquals(old.copy(written = mapOf("favicon.ico" to "F")), SitePublish.read(SitePublish.write(old.copy(written = mapOf("favicon.ico" to "F")))))
    }
}
