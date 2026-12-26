package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.providers.Providers
import io.ktor.client.HttpClient
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.client.statement.request
import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.contentType
import io.ktor.http.decodeURLPart
import io.ktor.http.encodeURLPathPart
import io.ktor.util.encodeBase64

/**
 * A WebDAV folder as a sync store (1.0.68): Nextcloud, ownCloud, pCloud, Koofr, Synology, a NAS —
 * any server that speaks WebDAV, with an address, a user and an app password. The files go in a
 * `NeueMasterTool` folder under the address given, made the first time something is written there.
 *
 * The password goes with every request, so plain `http` is only for a server on this machine or the person's own network
 * ([Providers.plainHttpAllowed], the rule Ai's servers have): asked here, where every request passes, so an address an older
 * build saved is held to it as well (B665).
 */
class WebDavStore(
    private val http: HttpClient,
    url: String,
    private val user: String,
    password: String,
    override val label: String = "WebDAV",
) : SyncStore {
    private val root = url.trim().trimEnd('/') + "/" + ROOT + "/"
    private val auth = "Basic " + "$user:$password".encodeToByteArray().encodeBase64()
    private var made = false

    override suspend fun list(folder: String): List<String> {
        val url = root + folder.trim('/') + "/"
        val r = call(PROPFIND, url) {
            header("Depth", "1")
            contentType(ContentType.Application.Xml)
            setBody(PROPFIND_BODY)
        }
        if (r.status.value == 404) return emptyList()
        check(r, "list the folder")
        val self = path(url)
        val said = r.bodyAsText()
        // A page to sign in on is no empty folder: nothing would be kept, and nobody told (B1165). Nor is a list cut off on its way, whatever
        // the server's word for it: the other device's news would be missed, and the sync said to have gone well (B1230).
        if ("multistatus" !in said) throw SyncException(PAGE)
        if (!WHOLE.containsMatchIn(said)) throw SyncException(UNREAD)
        val hrefs = HREF.findAll(said).toList()
        val out = ArrayList<String>()
        val long = HashMap<String, Long>()
        hrefs.forEachIndexed { i, m ->
            val of = path(m.groupValues[1].trim())
            // What is said of a file stands between its address and the next one's.
            val about = said.substring(m.range.last + 1, hrefs.getOrNull(i + 1)?.range?.first ?: said.length)
            if (of.trimEnd('/') == self.trimEnd('/')) {
                // An answer about the folder has a status of its own, or one for each kind of its properties: what it lacks of those is no matter.
                val code = STATUS.find(about)?.takeIf { "propstat" !in about }?.groupValues?.get(1)?.toInt() ?: 200
                if (code == 404) return emptyList()
                if (code >= 400) throw refused(code, "list the folder")
            }
            if (of.trimEnd('/') == self.trimEnd('/') || of.endsWith("/")) return@forEachIndexed
            val name = of.substringAfterLast('/').ifEmpty { return@forEachIndexed }
            out += name
            LENGTH.find(about)?.groupValues?.get(1)?.toLongOrNull()?.let { long[name] = it }
        }
        lengths[folder.trim('/')] = long
        return out
    }

    private val lengths = HashMap<String, Map<String, Long>>()

    override suspend fun lengths(folder: String): Map<String, Long>? = lengths[folder.trim('/')]

    override suspend fun read(name: String): ByteArray? {
        val r = call(HttpMethod.Get, root + encode(name))
        if (r.status.value == 404) return null
        check(r, "read a file")
        return r.bodyAsBytes()
    }

    override suspend fun write(name: String, bytes: ByteArray) {
        if (!made) makeFolders()
        var r = call(HttpMethod.Put, root + encode(name)) {
            contentType(ContentType.Application.OctetStream)
            setBody(bytes)
        }
        if (r.status.value == 409 || r.status.value == 404) {
            // The folder went missing since: make it again and try once more.
            made = false
            makeFolders()
            r = call(HttpMethod.Put, root + encode(name)) {
                contentType(ContentType.Application.OctetStream)
                setBody(bytes)
            }
        }
        check(r, "write a file")
    }

    override suspend fun delete(name: String) {
        val r = call(HttpMethod.Delete, root + encode(name))
        if (r.status.value != 404) check(r, "delete a file")
    }

    /** Signs in and reads the folder: what Settings runs before saving a connection. */
    suspend fun test() {
        try {
            makeFolders()
            list(Sync.DEVICES)
        } catch (e: SyncException) {
            // Nothing is kept of it yet, so nothing tries again by itself.
            if (e.message?.endsWith(AGAIN) == true) throw SyncException(e.message!!.removeSuffix(AGAIN) + SOON, e)
            throw e
        }
    }

    private suspend fun makeFolders() {
        listOf(root, root + Sync.DEVICES + "/", root + Sync.BLOBS + "/").forEach { folder ->
            val r = call(MKCOL, folder)
            // 201 made, 405 already there; some servers answer 301 or 200 for a folder that exists.
            if (r.status.value !in setOf(200, 201, 204, 301, 405)) check(r, "make the folder")
        }
        made = true
    }

    private suspend fun call(method: HttpMethod, url: String, block: io.ktor.client.request.HttpRequestBuilder.() -> Unit = {}): HttpResponse {
        if (!Providers.plainHttpAllowed(root)) throw SyncException(NOT_ENCRYPTED)
        val r = try {
            http.request(url) {
                this.method = method
                header("Authorization", auth)
                block()
            }
        } catch (e: Exception) {
            throw SyncException("The server could not be reached. Check the address and that this device is online.", e)
        }
        // A read is sent on by the client, without the password; what came over a connection anyone can change is not taken.
        if (!Providers.plainHttpAllowed(r.request.url.toString())) throw SyncException(SENT_ON)
        return r
    }

    private suspend fun check(r: HttpResponse, doing: String) {
        val code = r.status.value
        if (code in 200..299 || code == 207) return
        if (code in 300..399 && r.headers["Location"]?.trim().orEmpty().let { it.startsWith("http://", ignoreCase = true) && !Providers.plainHttpAllowed(it) }) {
            throw SyncException(SENT_ON)
        }
        throw refused(code, doing, r.headers["Retry-After"])
    }

    private fun refused(code: Int, doing: String, wait: String? = null) = SyncException(
        when (code) {
            401 -> "The server refused the sign-in. Check the user name, and use an app password where the service has them."
            403 -> "The server would not let this account $doing. Check its permissions."
            404 -> "The address was not found. It should be the WebDAV address of a folder."
            429 -> "The server asked the app to slow down.$AGAIN"
            503 -> "The server is busy, or being looked after.$AGAIN"
            507 -> "The server is out of space."
            else -> "The server could not $doing ($code)."
        },
        waitMs = if (code == 429 || code == 503) waitMs(wait) else null,
    )

    /** A href as a decoded path, without scheme and host. */
    private fun path(href: String): String {
        val noHost = if ("://" in href) "/" + href.substringAfter("://").substringAfter('/', "") else href
        return runCatching { noHost.decodeURLPart() }.getOrElse { throw SyncException(UNREAD, it) }
    }

    private fun encode(name: String) = name.split('/').joinToString("/") { it.encodeURLPathPart() }

    companion object {
        const val ROOT = "NeueMasterTool"

        /** Said, in Settings' status, of an address the password would cross the internet to unencrypted. */
        const val NOT_ENCRYPTED = "Sync has stopped: this server's address is not encrypted, so others could read your password on its way. " +
            "Change it under Settings › Sync to one that starts with https://. A server on your own network can be given by its number, " +
            "as in http://192.168.1.20, or by its .local name, as in http://nas.local. " +
            "Your decks and what is on the server stay as they are."
        /** A list with an address nobody can read: what else it holds is not known, so nothing is synced by it (B150). */
        private const val UNREAD = "The server's list of files could not be read. Try again, or ask whoever runs it."
        private const val PAGE = "The server answered with a page instead of a list of files: a network's sign-in page may be in the way, " +
            "or the address is not a WebDAV folder's."
        private const val AGAIN = " Sync will try again in a few minutes."
        private const val SOON = " Try again in a few minutes."

        /** The longest a server is left alone, however long it asks. */
        const val WAIT_MOST_MS = 180_000L

        /** What a `Retry-After` asks for: its seconds, or for a date, which is not read, the longest there is (B1167). */
        fun waitMs(header: String?): Long? {
            val said = header?.trim().orEmpty().ifEmpty { return null }
            val seconds = said.takeIf { t -> t.all { it in '0'..'9' } }?.toLongOrNull() ?: return WAIT_MOST_MS
            return seconds.coerceAtMost(WAIT_MOST_MS / 1000) * 1000
        }

        private const val SENT_ON = "The server sends this device on to an address that is not encrypted, so it was not followed. Check the server's own https setting."
        private val PROPFIND = HttpMethod("PROPFIND")
        private val MKCOL = HttpMethod("MKCOL")
        /** The mark may name its own namespace (B1230). */
        private val HREF = Regex("""<(?:[A-Za-z0-9]+:)?href(?:\s[^>]*)?>([^<]+)</(?:[A-Za-z0-9]+:)?href\s*>""")
        private val WHOLE = Regex("""</(?:[A-Za-z0-9]+:)?multistatus\s*>|<(?:[A-Za-z0-9]+:)?multistatus(?:\s[^>]*)?/>""")
        private val STATUS = Regex("""<(?:[A-Za-z0-9]+:)?status[^>]*>\s*HTTP/[0-9.]+\s+([0-9]{3})""")
        private val LENGTH = Regex("""<(?:[A-Za-z0-9]+:)?getcontentlength[^>]*>\s*([0-9]+)\s*</""")
        private const val PROPFIND_BODY = """<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/></d:prop></d:propfind>"""

        /** Where the common services keep their WebDAV, for the address field's hints. */
        val PRESETS = listOf(
            "Nextcloud" to "https://your.server/remote.php/dav/files/USER/",
            "ownCloud" to "https://your.server/remote.php/webdav/",
            "Koofr" to "https://app.koofr.net/dav/Koofr/",
            "pCloud" to "https://webdav.pcloud.com/",
            "Synology" to "https://your.nas:5006/home/",
        )
    }
}
