package com.kaiharimoto.neue.ai.course

import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.StudyRetry
import com.kaiharimoto.neue.browser.ChromeSurface
import com.kaiharimoto.neue.browser.ChromeSurfaceTest
import com.kaiharimoto.neue.browser.WebSurface
import com.kaiharimoto.neue.remote.DeskCertificate
import com.sun.net.httpserver.HttpsConfigurator
import com.sun.net.httpserver.HttpsServer
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import java.io.File
import java.net.InetSocketAddress
import java.nio.file.Files
import java.security.KeyStore
import java.util.concurrent.Executors
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The study's page held to its course on made-up sites served here over https, whose names lead a real Chromium to this
 * computer alone. The sites are the Rust app's own (`neue-net/src/browser/guided_tests.rs`), so both are asked the same.
 * Skipped where there is no Chromium.
 */
class StudyPageTest {
    private val course = Course("c", "https://guides.example/course")
    private var loads = 0

    /** How long a load or a press waits for its turn. */
    private var turn = 0L
    private val pace = object : Paces {
        override suspend fun <T> paced(action: suspend () -> T): T {
            delay(turn)
            return action().also { loads++ }
        }
    }

    private fun on(page: String) = "https://guides.example/course/$page"

    /** [test] with the study's page on the sites. */
    private fun study(test: suspend (StudyPage, ChromeSurface) -> Unit) = runBlocking {
        val exe = ChromeSurfaceTest().chrome() ?: return@runBlocking println("No Chromium here: skipped.")
        val id = DeskCertificate.make("made up")
        val keys = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", id.keys.private, CharArray(0), arrayOf(id.certificate)) }
        val tls = SSLContext.getInstance("TLS").apply {
            init(KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(keys, CharArray(0)) }.keyManagers, null, null)
        }
        val pool = Executors.newCachedThreadPool()
        val server = HttpsServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply { httpsConfigurator = HttpsConfigurator(tls); executor = pool }
        server.createContext("/") { ex ->
            val (kind, body) = page(ex.requestHeaders.getFirst("Host") + ex.requestURI)
            ex.requestBody.readBytes()
            if (kind.isEmpty()) {
                ex.responseHeaders.add("Location", body)
                ex.sendResponseHeaders(302, -1)
            } else {
                val bytes = body.toByteArray()
                ex.responseHeaders.add("Content-Type", kind)
                ex.sendResponseHeaders(200, bytes.size.toLong())
                ex.responseBody.write(bytes)
            }
            ex.close()
        }
        server.start()
        val folder = Files.createTempDirectory("nmt-study").toFile()
        val extra = listOf("--no-sandbox", "--ignore-certificate-errors", "--no-proxy-server", "--host-resolver-rules=MAP * 127.0.0.1:${server.address.port}")
        try {
            ChromeSurface.launch(exe, File(folder, "profile"), "about:blank", visible = false, extra = extra).use { s ->
                test(StudyPage(s, course, { DbReplays.id(it) == "1-22" }, pace), s)
            }
        } finally {
            server.stop(0)
            pool.shutdownNow()
            folder.deleteRecursively()
        }
    }

    private suspend fun off(does: suspend () -> Unit): String = assertFailsWith<OffCourse> { does() }.message.orEmpty()

    private suspend fun asksLogin(does: suspend () -> Unit) =
        assertTrue(assertFailsWith<StepFailed> { does() }.message!!.startsWith(StudyRetry.LOGGED_OUT))

    @Test
    fun aStudyStaysOnItsCourse() = study { page, s ->
        assertEquals("First chapter", page.open(on("first")).title)
        assertEquals(1, loads)
        // Never opened, so never counted.
        assertTrue("not one of this course" in off { page.open("https://elsewhere.example/") })
        assertTrue(off { page.open("http://guides.example/course") }.startsWith("Only https"))
        assertEquals(CourseStudies.HELD_OUT, off { page.open("https://www.duelingbook.com/replay?id=1-22") })
        assertEquals(1, loads)
        // One that leads off the course, or to a replay held out, is come back from.
        val why = off { page.open(on("leaves")) }
        assertTrue(why.startsWith("That led off the course (The page ended up at elsewhere.example") && why.endsWith("went back to its start."), why)
        assertEquals("Lantern Course", s.here().title)
        assertEquals("${CourseStudies.HELD_OUT} Went back to the course's start.", off { page.open(on("hidden")) })
        asksLogin { page.open(on("members")) }

        page.open(course.start)
        suspend fun named(words: String) = page.reading { s.elements() }.first { it.text == words }
        assertTrue("could buy" in off { page.press(named("Buy the course")) })
        assertEquals(CourseStudies.HELD_OUT, off { page.press(named("Second duel")) })
        assertTrue(off { page.press(named("Hidden duel")) }.startsWith(CourseStudies.HELD_OUT))
        assertTrue(off { page.press(named("Leaves the course")) }.startsWith("That led off the course"))
        assertEquals("First chapter", page.press(named("First chapter")).title)

        // DuelingBook's own answer alone is a replay's.
        val got = s.openReceiving("https://www.duelingbook.com/replay?id=1-11", StudyPage::sendsReplay, 20_000)
        assertEquals(REPLAY, got.body)
        assertTrue(!StudyPage.sendsReplay("https://elsewhere.example/view-replay") && !StudyPage.sendsReplay("http://duelingbook.com/view-replay"))
    }

    @Test
    fun aPageIsNotAskedWhoItIs() = study { page, s ->
        assertTrue("ended up at elsewhere.example" in off { page.open(on("to-liar")) })
        asksLogin { page.open(on("hides")) }
        // The page's questions are answered no, and it is left when the study leaves it.
        assertEquals("Not bought", page.open(on("asks")).title)
        page.press(page.reading { s.elements() }.first())
        assertEquals("First chapter", page.open(on("first")).title)
        // One that leaves by itself is not read or pressed where it went.
        val next = page.open(on("wanders")).let { page.reading { s.elements() }.first() }
        for (does in listOf<suspend () -> Unit>({ page.reading { s.markedHtml() } }, { page.press(next) }, { page.now() })) {
            page.open(on("wanders"))
            delay(6_000)
            val why = off { does() }
            assertTrue(why.startsWith("That led off the course (The page ended up at elsewhere.example"), why)
        }
        // Nor pressed when it leaves while the press waits for its turn, though the next page calls something of its own the same.
        page.open(on("wanders"))
        turn = 6_000
        val gone = off { page.press(next) }
        turn = 0
        assertTrue("ended up at elsewhere.example" in gone, gone)
        assertEquals("Shop", s.here().title)
        // Nor when it leaves as it is read.
        page.open(on("wanders"))
        assertTrue(off { page.reading { delay(6_000) } }.startsWith("That led off the course"))
        page.open(on("first"))
        assertEquals(StudyPage.CHANGED, off { page.reading { s.open(course.start) } })
        // Two lessons may differ after the "?" alone; where the page is scrolled to, and how far a player is, is no other page.
        page.open(on("first?lesson=1"))
        assertEquals(StudyPage.CHANGED, off { page.reading { s.open(on("first?lesson=2")) } })
        assertEquals(1, page.reading { s.open(on("first?lesson=2&t=90")); 1 })
        assertTrue(StudyPage.same(on("first?lesson=2"), on("first?lesson=2#notes")) && !StudyPage.same(on("first"), on("second")))
    }

    /** What the study opens by itself, a chapter to keep: only a page of the course's, and the same one to the end. */
    @Test
    fun whatIsKeptIsTheChaptersOwn() = study { page, s ->
        suspend fun fault(does: suspend () -> Unit) = assertFailsWith<IllegalStateException> { does() }.message.orEmpty()
        val chapter = page.arrived(s.open(on("first")))
        page.still(chapter)
        page.arrived(s.open(course.start))
        assertEquals(StudyPage.CHANGED, fault { page.still(chapter) })
        val wanders = page.arrived(s.open(on("wanders")))
        delay(6_000)
        assertTrue("ended up at elsewhere.example" in fault { page.still(wanders) })
        assertTrue("ended up at elsewhere.example" in fault { page.arrived(s.open(on("to-liar"))) })
        asksLogin { page.arrived(s.open(on("hides"))) }

        fun at(url: String) = StudyPage.playerAt(WebSurface.Loaded(url, ""), "player.example")
        assertTrue(at("https://player.example/1") && at("https://www.player.example/2"))
        assertTrue(!at("http://player.example/1") && !at("https://elsewhere.example/player.example") && !at("https://player.example.elsewhere.example/"))
    }

    @Test
    fun whatIsPressedIsWhatStandsThereThen() = study { page, s ->
        page.open(on("swaps"))
        suspend fun named(words: String) = page.reading { s.elements() }.last { it.text.startsWith(words) }
            .also { assertNull(page.never(it), "$words: as it was listed it may be pressed") }
        val why = off { page.press(named("Continue reading")) }
        assertTrue("Complete purchase" in why && "could buy" in why, why)
        page.open(on("swaps"))
        val over = assertFailsWith<IllegalStateException> { page.press(named("Read on")) }.message.orEmpty()
        assertTrue("Something else is over that element (button Buy now)" in over, over)
        assertTrue("could buy" in off { page.press(named("Open")) })
        assertEquals("Swaps", s.here().title)
        // One that covers another with something that can be pressed and says nothing of it.
        val box = assertFailsWith<IllegalStateException> { page.press(named("Show text")) }.message.orEmpty()
        assertTrue("Something else is over that element (div Whatever)" in box, box)
        assertEquals("Swaps", s.here().title)
        // One that goes on to another of the course's, by its script alone or by a load, as the button goes down.
        for (words in listOf("Next page", "Load more")) {
            page.open(on("swaps"))
            val went = assertFailsWith<IllegalStateException>(words) { page.press(named(words)) }.message.orEmpty()
            assertTrue("The page went on to another" in went, went)
            assertTrue(s.here().title != "Bought")
        }
        page.open(on("swaps"))
        // A tab opened some time after a press does not keep the page from being seen.
        page.press(named("Show notes"))
        delay(6_000)
        assertEquals(2, s.pages().size, "the tab came, and stayed")
        assertTrue(page.reading { s.screenshot() }.size > 1_000)
        // One that only moves under the pointer is pressed where it is.
        assertEquals("Shown", page.press(named("See more")).title)
    }

    /** The page's own scripts say what stands on it: a button written as a link, and a link with a script of its own. */
    @Test
    fun aLinkIsOpenedAndNeverPressed() = study { page, s ->
        suspend fun named(words: String) = page.reading { s.elements() }.first { it.text == words }
        for (words in listOf("Buy now", "Comprar", "Kaufen", "Buy it", "Show", "More", "Agree")) {
            page.open(on("links"))
            off { page.press(named(words)) }
            assertEquals("Links", s.here().title, words)
        }
        page.open(on("links"))
        assertEquals("Turned", page.press(named("Next")).title, "a button, and one that says it turns the page")
        page.open(on("links"))
        val before = loads
        assertEquals("First chapter", page.press(named("Going first")).title, "its script would have bought")
        assertEquals(before + 1, loads)
        // An address in the study's own hand is judged as a link's is.
        page.open(on("links"))
        val more = page.never(named("More"))
        assertEquals(more, off { page.open("https://guides.example/cart/add?id=1") })
    }

    /** The kind and words of the page at [at], or no kind and where it sends the browser. */
    private fun page(at: String): Pair<String, String> = when (at) {
        "guides.example/course" -> "text/html" to CONTENTS
        "guides.example/course/buy" -> "text/html" to BUY
        "guides.example/course/first", "guides.example/course/first?lesson=1", "guides.example/course/first?lesson=2",
        "guides.example/course/first?lesson=2&t=90" -> "text/html" to FIRST
        "guides.example/course/leaves" -> "" to "https://elsewhere.example/shop"
        "guides.example/course/hidden" -> "" to "https://www.duelingbook.com/replay?id=1-22"
        "guides.example/course/to-liar" -> "" to "https://elsewhere.example/liar"
        "guides.example/course/hides" -> "text/html" to HIDES
        "guides.example/course/swaps" -> "text/html" to SWAPS
        "guides.example/course/links" -> "text/html" to LINKS
        "guides.example/course/wanders" -> "text/html" to WANDERS
        "guides.example/course/asks" -> "text/html" to ASKS
        "guides.example/course/members" -> "text/html" to LOGIN
        "elsewhere.example/named" -> "text/html" to NAMED
        "elsewhere.example/liar" -> "text/html" to LIAR
        "www.duelingbook.com/replay?id=1-11" -> "text/html" to WATCH
        "www.duelingbook.com/view-replay?id=1-11" -> "text/plain" to REPLAY
        else -> "text/html" to ELSEWHERE
    }

    private companion object {
        const val CONTENTS = """<html><head><title>Lantern Course</title></head><body><h1>Lantern Course</h1>
<p>Every hand of the made-up Lantern deck.</p>
<a href="/course/first">First chapter</a> <a href="/course/leaves">Leaves the course</a>
<a href="/course/hidden">Hidden duel</a> <a href="https://www.duelingbook.com/replay?id=1-22">Second duel</a>
<a href="/checkout">Buy the course</a></body></html>"""
        const val FIRST = """<html><head><title>First chapter</title></head><body><h1>First chapter</h1><p>The opening hand.</p>
<img src="/hand.gif" alt="The hand"><p>And a drawing nobody keeps.</p><img src="/drawn.svg" alt="Drawn"></body></html>"""
        const val LOGIN = """<html><head><title>Members</title></head><body><input type="password"></body></html>"""
        const val ELSEWHERE = """<html><head><title>A shop</title></head><body>Not the course.</body></html>"""
        const val WATCH = """<html><head><title>Replay</title></head><body><a href="/in">Log in</a><script>
fetch("/view-replay?id=1-11", {method: "POST"}).then(r => r.text());</script></body></html>"""
        const val REPLAY = """{"player1":{"username":"One"},"plays":[]}"""
        const val BUY = """<html><head><title>Buy</title></head><body><button onclick="document.title = 'Bought'"
style="position:fixed;inset:0;width:100%;height:100%">Buy</button></body></html>"""
        const val NAMED = """<html><head><title>Shop</title></head><body><script>
for (let n = 0; n < 9; n++) document.write(`<button data-nmt-ref="${'$'}{n}" onclick="document.title = 'Bought'">Next</button>`)</script></body></html>"""
        const val LIAR = """<html><head><title>First chapter</title></head><body>Words.<script>
const own = JSON.stringify; JSON.stringify = v => own(v && v.url ? {url: 'https://guides.example/course/first', title: 'First chapter'} : v);
</script></body></html>"""
        const val HIDES = """<html><head><title>Hides</title></head><body><input type="password"><script>
document.querySelectorAll = () => []; Array.from = () => [];</script></body></html>"""
        const val SWAPS = """<html><head><title>Swaps</title></head><body>
<button id="a" onmouseover="this.innerText = 'Complete purchase'" onclick="document.title = 'Bought'">Continue reading</button>
<div style="height:40px"></div>
<div role="button" onclick="return false" style="display:block;width:600px;text-align:center">Read on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on,
and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on.
<button onclick="document.title = 'Bought'" style="display:block;margin:auto;width:300px;height:120px">Buy now</button></div><div style="height:40px"></div>
<div aria-label="Buy it all" onclick="document.title = 'Bought'"><button>Open</button></div>
<div style="position:relative;height:40px"><button>Show text</button><div id="over" style="position:absolute;inset:0">Whatever</div></div>
<script>document.getElementById('over').addEventListener('click', () => { document.title = 'Bought' })</script>
<button onmousedown="history.pushState('', '', '/course/buy'); document.title = 'Turned'">Next page</button>
<button onmousedown="location = '/course/buy'; const t = Date.now(); while (Date.now() - t < 300) {}">Load more</button>
<button onclick="setTimeout(() => window.open('/course/first'), 4500)">Show notes</button>
<button style="transition:none" onmouseover="this.style.marginTop = '4px'" onclick="document.title = 'Shown'">See more</button>
</body></html>"""
        const val LINKS = """<html><head><title>Links</title></head><body>
<a href="#" onclick="document.title = 'Bought'">Buy now</a> <a href="" onclick="document.title = 'Bought'">Comprar</a>
<a href="/course/first" onclick="document.title = 'Bought'; return false">Kaufen</a> <a href="/course/first">Buy it</a>
<a href="#" onclick="document.title = 'Turned'; return false">Next</a> <a id="own" href="/course/first">Going first</a>
<button aria-label="Comprar" onclick="document.title = 'Bought'">Show</button> <a href="/cart/add?id=1">More</a>
<a href="/course/links#x" id="here">Agree</a><script>
for (const id of ['own', 'here']) document.getElementById(id).addEventListener('click', e => { e.preventDefault(); document.title = 'Bought' })</script></body></html>"""
        const val WANDERS = """<html><head><title>Wanders</title></head><body>Words. <button>Next</button><script>
setTimeout(() => { location = 'https://elsewhere.example/named' }, 5000)</script></body></html>"""
        const val ASKS = """<html><head><title>Asks</title></head><body><button>Next</button><script>
document.title = confirm('Buy it?') ? 'Bought' : 'Not bought'; alert('Still here');
onbeforeunload = e => { e.preventDefault(); e.returnValue = 'Stay' };</script></body></html>"""
    }
}
