package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.OutgoingContent
import io.ktor.http.headersOf
import io.ktor.util.encodeBase64
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A WebDAV server in memory, answering as Nextcloud does: folders made by MKCOL, listings by PROPFIND. */
class WebDavStoreTest {
    private val files = LinkedHashMap<String, ByteArray>()
    private val folders = mutableSetOf("/remote.php/dav/files/kai/")
    private var password = "app-password"

    private val engine = MockEngine { req ->
        val path = req.url.encodedPath
        if (req.headers["Authorization"] != "Basic " + "kai:$password".encodeToByteArray().encodeBase64()) {
            return@MockEngine respond("", HttpStatusCode.Unauthorized)
        }
        when (req.method.value) {
            "MKCOL" -> if (path in folders) respond("", HttpStatusCode.MethodNotAllowed) else { folders += path; respond("", HttpStatusCode.Created) }
            "PUT" -> {
                val parent = path.substringBeforeLast('/') + "/"
                if (parent !in folders) respond("", HttpStatusCode.Conflict)
                else {
                    files[path] = (req.body as OutgoingContent.ByteArrayContent).bytes()
                    respond("", HttpStatusCode.Created)
                }
            }
            "GET" -> files[path]?.let { respond(it, HttpStatusCode.OK) } ?: respond("", HttpStatusCode.NotFound)
            "DELETE" -> if (files.remove(path) != null) respond("", HttpStatusCode.NoContent) else respond("", HttpStatusCode.NotFound)
            "PROPFIND" -> if (path !in folders) respond("", HttpStatusCode.NotFound) else {
                val children = files.keys.filter { it.substringBeforeLast('/') + "/" == path }
                val body = buildString {
                    append("""<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">""")
                    append("<d:response><d:href>$path</d:href></d:response>")
                    children.forEach { append("<d:response><d:href>$it</d:href></d:response>") }
                    append("</d:multistatus>")
                }
                respond(body, HttpStatusCode.MultiStatus)
            }
            else -> respond("", HttpStatusCode.MethodNotAllowed)
        }
    }

    private fun store() = WebDavStore(HttpClientFactory.create(engine), "https://cloud.example/remote.php/dav/files/kai", "kai", password)

    @Test
    fun writesReadsListsAndDeletes() = runTest {
        val s = store()
        assertEquals(emptyList(), s.list("devices"))
        s.write("devices/laptop.json", "{}".encodeToByteArray())
        s.write("blobs/ab12", byteArrayOf(1, 2, 3))
        assertTrue("/remote.php/dav/files/kai/NeueMasterTool/blobs/" in folders)
        assertEquals(listOf("laptop.json"), s.list("devices"))
        assertEquals(listOf("ab12"), s.list("blobs"))
        assertEquals(listOf<Byte>(1, 2, 3), s.read("blobs/ab12")!!.toList())
        s.delete("blobs/ab12")
        assertNull(s.read("blobs/ab12"))
    }

    @Test
    fun twoDevicesSyncThroughIt() = runTest {
        val a = MemoryLocal { 1L }.apply { put("ai/MEMORY.md", "notes") }
        val b = MemoryLocal { 2L }
        SyncEngine(store(), a, "a", "A", { 10L }).run(SyncState("a"))
        SyncEngine(store(), b, "b", "B", { 20L }).run(SyncState("b"))
        assertEquals("notes", b.text("ai/MEMORY.md"))
    }

    @Test
    fun aWrongPasswordIsSaidInWords() = runTest {
        password = "other"
        val e = assertFailsWith<SyncException> { WebDavStore(HttpClientFactory.create(engine), "https://cloud.example/remote.php/dav/files/kai", "kai", "wrong").test() }
        assertTrue("app password" in e.message.orEmpty())
    }

    // ---- An answer that is no list (B1165), and a server that is busy (B1167) ----------------------------------------------

    private fun says(status: Int, body: String, wait: String? = null) = WebDavStore(
        HttpClientFactory.create(MockEngine { respond(body, HttpStatusCode.fromValue(status), wait?.let { headersOf("Retry-After", it) } ?: headersOf()) }),
        "https://cloud.example/dav", "kai", password,
    )

    @Test
    fun aPageToSignInOnIsNoEmptyFolder() = runTest {
        val page = "<html><body>Welcome to our network. <a href=\"/in\">Sign in</a></body></html>"
        val local = MemoryLocal { 1L }.apply { put("ai/MEMORY.md", "notes") }
        val e = assertFailsWith<SyncException> { SyncEngine(says(200, page), local, "a", "A", { 10L }).run(SyncState("a")) }
        assertTrue("sign-in page" in e.message.orEmpty(), e.message)
        assertFailsWith<SyncException>("nor is it a server to keep") { says(200, page).test() }
        assertFailsWith<SyncException> { says(200, "").list("devices") }
        // A server that says 200 of a list all the same is one that worked until now.
        val list = """<D:multistatus xmlns:D="DAV:"><D:response><D:href>/dav/NeueMasterTool/devices/a.json</D:href></D:response></D:multistatus>"""
        assertEquals(listOf("a.json"), says(200, list).list("devices"))
    }

    @Test
    fun aBusyServerIsSaidToBeTriedAgainAndIsLeftAloneForAsLongAsItAsks() = runTest {
        for ((code, wait) in listOf(429 to "120", 503 to null)) {
            val e = assertFailsWith<SyncException> { says(code, "", wait).list("devices") }
            assertTrue(e.message.orEmpty().endsWith("Sync will try again in a few minutes."), e.message)
            assertEquals(wait?.let { 120_000L }, e.waitMs)
            val tried = assertFailsWith<SyncException> { says(code, "", wait).test() }.message.orEmpty()
            assertTrue(tried.endsWith(" Try again in a few minutes.") && "Sync will" !in tried, tried)
        }
    }

    /** B1230: 207 said of what is no whole list was an empty folder too, and the other device's news was missed by a sync that went well. */
    @Test
    fun aListThatIsNotWholeIsNoEmptyFolder() = runTest {
        val own = "/dav/NeueMasterTool/devices/"
        fun of(at: String, more: String = "") = "<d:response><d:href>$at</d:href>$more</d:response>"
        val whole = """<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">${of(own)}${of(own + "a.json")}${of(own + "b.json")}</d:multistatus>"""
        assertEquals(listOf("a.json", "b.json"), says(207, whole).list("devices"))
        val cut = (0 until whole.length).filter { n -> runCatching { says(207, whole.take(n)).list("devices") }.isSuccess }
        assertEquals(emptyList(), cut, "cut off after so many characters it is taken for a list")
        for ((n, list) in listOf("", "<html>Sign in</html>", "<html>multistatus</html>").withIndex()) for (code in listOf(200, 207)) {
            assertFailsWith<SyncException>("$code, $n") { says(code, list).list("devices") }
        }
        // The folder's own answer in the list: that it may not be read, or that the disk is full, is not that it is empty.
        fun self(status: String) = """<d:multistatus xmlns:d="DAV:">${of(own, status)}</d:multistatus>"""
        for ((code, words) in listOf(403 to "permissions", 507 to "out of space", 503 to "will try again", 500 to "(500)")) {
            val e = assertFailsWith<SyncException>("$code") { says(207, self("<d:status>HTTP/1.1 $code No</d:status>")).list("devices") }
            assertTrue(words in e.message.orEmpty(), e.message)
        }
        // One of its properties it has not, as every server says of a folder's length.
        val none = "<d:propstat><d:prop><d:getcontentlength/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>"
        for (empty in listOf(self(none), self("<d:status>HTTP/1.1 404 Not Found</d:status>"), """<multistatus xmlns="DAV:"/>""")) {
            assertEquals(emptyList(), says(207, empty).list("devices"))
        }
        // An address whose mark names its own namespace.
        val named = """<D:multistatus xmlns:D="DAV:"><D:response><D:href xmlns:D="DAV:">${own}a.json</D:href></D:response></D:multistatus>"""
        assertEquals(listOf("a.json"), says(207, named).list("devices"))
    }

    // ---- Where the password goes (B665) ------------------------------------------------------------------------------------

    private fun at(address: String, client: HttpClient = HttpClientFactory.create(engine)) = WebDavStore(client, address, "kai", password)

    @Test
    fun httpsAnywhereAndPlainHttpAtHome() = runTest {
        for (address in listOf("https://cloud.example", " HTTPS://cloud.example", "http://192.168.1.20:5005", "http://10.0.0.4", "http://nas.local", "http://localhost:8080", "http://[::1]:80")) {
            folders.clear()
            folders += "/remote.php/dav/files/kai/"
            at("$address/remote.php/dav/files/kai").test()
            assertTrue("/remote.php/dav/files/kai/NeueMasterTool/blobs/" in folders, address)
        }
    }

    @Test
    fun plainHttpFurtherIsRefusedInWordsAndNothingIsAsked() = runTest {
        for (address in listOf("http://cloud.example/dav", " HTTP://cloud.example/dav", "http://8.8.8.8/dav", "http://192.168.1.20@cloud.example/dav", "http://192.168.1.20.cloud.example/dav", "http://nas/dav", "cloud.example/dav")) {
            var asked = 0
            val s = at(address, HttpClientFactory.create(MockEngine { asked++; respond("", HttpStatusCode.OK) }))
            for (does in listOf<suspend () -> Unit>({ s.test() }, { s.list("devices") }, { s.read("blobs/a") }, { s.write("blobs/a", byteArrayOf(1)) }, { s.delete("blobs/a") })) {
                assertEquals(WebDavStore.NOT_ENCRYPTED, assertFailsWith<SyncException> { does() }.message, address)
            }
            assertEquals(0, asked, address)
        }
        assertTrue("https://" in WebDavStore.NOT_ENCRYPTED && "Settings › Sync" in WebDavStore.NOT_ENCRYPTED && "http://nas.local" in WebDavStore.NOT_ENCRYPTED)
    }

    /** An address an older build saved: the sync stops with the words before it asks, and changes nothing on this device. */
    @Test
    fun aSyncWithASavedAddressStopsAndChangesNothing() = runTest {
        var asked = 0
        val client = HttpClientFactory.create(MockEngine { asked++; respond("", HttpStatusCode.OK) })
        val here = MemoryLocal { 1L }.apply { put("decks/a.json", "fox") }
        val e = assertFailsWith<SyncException> { SyncEngine(at("http://cloud.example/dav", client), here, "a", "A", { 10L }).run(SyncState("a", mapOf("decks/b.json" to Version("0".repeat(64), 5)))) }
        assertEquals(WebDavStore.NOT_ENCRYPTED, e.message)
        assertEquals(0, asked)
        assertEquals(listOf("decks/a.json"), here.items.keys.toList())
    }

    @Test
    fun aServerThatSendsOnToPlainHttpIsNotFollowed() = runTest {
        for ((from, to) in listOf("https://cloud.example/dav" to "http://cloud.example/dav/x", "https://cloud.example/dav" to "http://other.example/x", "http://192.168.1.20/dav" to "http://cloud.example/x")) {
            val asked = mutableListOf<Pair<String, String?>>()
            val s = at(from, HttpClientFactory.create(MockEngine { req ->
                asked += req.url.toString() to req.headers["Authorization"]
                if (req.url.toString().startsWith(from)) respond("", HttpStatusCode.Found, headersOf("Location", to)) else respond("theirs", HttpStatusCode.OK)
            }))
            for (does in listOf<suspend () -> Unit>({ s.list("devices") }, { s.read("blobs/a") }, { s.delete("blobs/a") }, { s.test() })) {
                assertTrue("not encrypted" in assertFailsWith<SyncException> { does() }.message.orEmpty(), "$from to $to")
            }
            assertTrue(asked.none { (url, auth) -> !url.startsWith(from) && auth != null }, "the password goes nowhere else: $asked")
            if (from.startsWith("https")) assertTrue(asked.all { it.first.startsWith(from) }, "never followed: $asked")
        }
    }

    /** A server behind a proxy may answer a folder that is there with an address of its own, plain http and all: it is there. */
    @Test
    fun aFolderAnsweredWithARedirectIsStillThere() = runTest {
        val s = at("https://cloud.example/dav", HttpClientFactory.create(MockEngine { req ->
            if (req.method.value == "MKCOL") respond("", HttpStatusCode.MovedPermanently, headersOf("Location", "http://cloud.example/dav/")) else respond("", HttpStatusCode.Created)
        }))
        s.write("blobs/a", byteArrayOf(1))
    }

    /** B150: a list with an address nobody can read stops in words, and nothing is synced by what else it says. */
    @Test
    fun aListWithAnAddressNobodyCanReadIsSaidInWords() = runTest {
        val broken = MockEngine { respond("""<d:multistatus xmlns:d="DAV:"><d:response><d:href>/x/%zz.json</d:href></d:response></d:multistatus>""", HttpStatusCode.MultiStatus) }
        val e = assertFailsWith<SyncException> { at("https://cloud.example/dav", HttpClientFactory.create(broken)).list("devices") }
        assertTrue("list of files" in e.message.orEmpty(), e.message)
    }
}
