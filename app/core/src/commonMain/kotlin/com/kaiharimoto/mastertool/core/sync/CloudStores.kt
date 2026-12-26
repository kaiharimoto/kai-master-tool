package com.kaiharimoto.mastertool.core.sync

import io.ktor.client.HttpClient
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.contentType
import io.ktor.http.encodeURLParameter
import io.ktor.http.encodeURLPathPart
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * A refused call in words that say what to do (1.0.87, kai: "google drive would not let the app list its files"): the
 * service's own reason is read from the body, because a 403 is many things — the Drive API switched off for the app's
 * project (signing in again cannot help), the permission box left unticked at sign-in, a rate limit, a full Drive.
 */
object CloudErrors {
    const val DRIVE_BOX = "“See, create, and delete its own configuration data in your Google Drive”"

    /** What is not in the shape Google gives it is passed over (B150). */
    fun explain(label: String, code: Int, body: String, doing: String): String {
        val error = runCatching { Sync.json.parseToJsonElement(body).jsonObject["error"]?.jsonObject }.getOrNull()
        fun JsonObject.words(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull
        val reasons = buildList {
            for (key in listOf("errors", "details")) (error?.get(key) as? JsonArray)?.forEach { e -> (e as? JsonObject)?.words("reason")?.let(::add) }
            error?.words("status")?.let(::add)
        }
        val message = error?.words("message")?.takeIf { it.isNotBlank() }
        val project = message?.let { Regex("project (\\d+)").find(it)?.groupValues?.get(1) }
        return when {
            reasons.any { it == "accessNotConfigured" || it == "SERVICE_DISABLED" } ->
                "The $label API is switched off for this app's Google Cloud project, so $label refuses every request — " +
                    "signing in again will not help. Whoever registered the app turns it on: " +
                    "https://console.cloud.google.com/apis/library/drive.googleapis.com" + (project?.let { "?project=$it" } ?: "") + " › Enable."
            reasons.any { it == "insufficientPermissions" || it == "ACCESS_TOKEN_SCOPE_INSUFFICIENT" || it == "insufficientScopes" } ->
                "$label was not given leave to keep the app's files. Sign in again in Settings › Sync, and on Google's page tick $DRIVE_BOX."
            reasons.any { it == "storageQuotaExceeded" } || code == 507 -> "Your $label is full."
            reasons.any { it == "rateLimitExceeded" || it == "userRateLimitExceeded" } || code == 429 ->
                "$label asked the app to slow down. Sync will try again in a few minutes."
            code == 401 -> "$label has signed this device out. Sign in again in Settings › Sync."
            code == 403 -> "$label would not let the app $doing" + (message?.let { ": $it" } ?: ".") + " Signing in again in Settings › Sync may help."
            else -> "$label could not $doing ($code)" + (message?.let { ": $it" } ?: ".")
        }
    }
}

/** What a sign-in store needs: a token asked for before each call, and failures worded once. */
abstract class CloudStore(
    protected val http: HttpClient,
    protected val cloud: Cloud,
    /** A current access token; refreshed by the caller when it has run out, or when it is the one given, which the service refused. */
    private val token: suspend (refused: String?) -> String,
    account: String,
) : SyncStore {
    override val label: String = cloud.label + if (account.isNotBlank()) " · $account" else ""

    protected suspend fun call(method: HttpMethod, url: String, block: HttpRequestBuilder.() -> Unit = {}): HttpResponse {
        val t = token(null)
        val r = send(method, url, t, block)
        if (r.status.value != 401) return r
        // Its hour may be up by the service's clock and not by this device's: a new one is asked for, once (B1166).
        val fresh = token(t)
        return if (fresh == t) r else send(method, url, fresh, block)
    }

    private suspend fun send(method: HttpMethod, url: String, t: String, block: HttpRequestBuilder.() -> Unit): HttpResponse =
        try {
            http.request(url) {
                this.method = method
                header("Authorization", "Bearer $t")
                block()
            }
        } catch (e: SyncException) {
            throw e
        } catch (e: Exception) {
            throw SyncException("${cloud.label} could not be reached. Check that this device is online.", e)
        }

    protected suspend fun check(r: HttpResponse, doing: String) {
        val code = r.status.value
        if (code in 200..299) return
        val body = runCatching { r.bodyAsText() }.getOrDefault("")
        throw SyncException(CloudErrors.explain(cloud.label, code, body, doing))
    }

    /** What is no JSON is not the service's: a network has put its own page in the way (B1168). */
    protected suspend fun json(r: HttpResponse): JsonObject {
        val text = r.bodyAsText()
        return runCatching { Sync.json.parseToJsonElement(text) as JsonObject }
            .getOrElse { throw SyncException("${cloud.label} answered with a page instead of your files: a network's sign-in page may be in the way.", it) }
    }
}

/**
 * Google Drive's app data folder (`drive.appdata`): hidden from the person's Drive and from every
 * other app. Drive has no paths, so each file's name is its whole path (`blobs/<hash>`) in one flat
 * folder, and the names are read once per sync to find each file's id.
 */
class GoogleDriveStore(http: HttpClient, token: suspend (refused: String?) -> String, account: String = "") : CloudStore(http, Cloud.GOOGLE_DRIVE, token, account) {
    private var ids: MutableMap<String, String>? = null

    /** Drive's MD5 of each file's content, by name, as listed: [stamps]. Forgotten for a file this store writes. */
    private val sums = HashMap<String, String>()

    /** Check the device files alone between full syncs. Never seed the blob index from a partial listing. */
    suspend fun deviceStamps(): Map<String, String>? {
        val checks = HashMap<String, String>()
        val devices = listing(checks, devicesOnly = true)
        return devices.keys.filter { it.startsWith("${Sync.DEVICES}/") && it.endsWith(".json") }
            .associate { it.removePrefix("${Sync.DEVICES}/") to (checks[it] ?: return null) }
    }

    private suspend fun index(): MutableMap<String, String> =
        ids ?: listing(sums, devicesOnly = false).also { ids = it }

    private suspend fun listing(checks: MutableMap<String, String>, devicesOnly: Boolean): MutableMap<String, String> {
        val out = HashMap<String, String>()
        val modified = HashMap<String, String>()
        val query = if (devicesOnly) "trashed = false and name contains '${Sync.DEVICES}/'" else "trashed = false"
        var page: String? = null
        do {
            val url = "$API?spaces=appDataFolder&pageSize=1000&fields=nextPageToken,files(id,name,md5Checksum,modifiedTime)" +
                "&q=${query.encodeURLParameter()}" + (page?.let { "&pageToken=${it.encodeURLParameter()}" } ?: "")
            val r = call(HttpMethod.Get, url)
            check(r, "list its files")
            val o = json(r)
            o["files"]?.jsonArray?.forEach { f ->
                val name = f.jsonObject["name"]!!.jsonPrimitive.content
                val id = f.jsonObject["id"]!!.jsonPrimitive.content
                // Drive permits duplicate names, e.g. after retrying a create whose response was lost.
                val change = f.jsonObject["modifiedTime"]?.jsonPrimitive?.content.orEmpty()
                if (name in out && (modified.getValue(name) > change ||
                        (modified[name] == change && out.getValue(name) >= id))) return@forEach
                modified[name] = change
                out[name] = id
                val sum = f.jsonObject["md5Checksum"]?.jsonPrimitive?.content
                if (sum.isNullOrBlank()) checks.remove(name) else checks[name] = sum
            }
            page = o["nextPageToken"]?.jsonPrimitive?.content
        } while (page != null)
        return out
    }

    override suspend fun list(folder: String): List<String> = index().keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") }

    override suspend fun stamps(folder: String): Map<String, String> {
        index()
        return sums.filterKeys { it.startsWith("$folder/") }.mapKeys { (k, _) -> k.removePrefix("$folder/") }
    }

    override suspend fun read(name: String): ByteArray? {
        val id = index()[name] ?: return null
        val r = call(HttpMethod.Get, "$API/$id?alt=media")
        if (r.status.value == 404) return null
        check(r, "read a file")
        return r.bodyAsBytes()
    }

    override suspend fun write(name: String, bytes: ByteArray) {
        val known = index()[name]
        // Forgotten once the names are read, since reading them brings the mark of what is written over (B150).
        sums.remove(name)
        if (known != null) {
            val r = call(HttpMethod.Patch, "$UPLOAD/$known?uploadType=media") {
                contentType(ContentType.Application.OctetStream)
                setBody(bytes)
            }
            check(r, "save a file")
            return
        }
        val boundary = "neue-${Sha256.hex(name).take(16)}"
        val meta = buildJsonObject {
            put("name", name)
            put("parents", JsonArray(listOf(JsonPrimitive("appDataFolder"))))
        }.toString()
        val body = ("--$boundary\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n$meta\r\n--$boundary\r\nContent-Type: application/octet-stream\r\n\r\n").encodeToByteArray() +
            bytes + "\r\n--$boundary--\r\n".encodeToByteArray()
        val r = call(HttpMethod.Post, "$UPLOAD?uploadType=multipart&fields=id") {
            setBody(io.ktor.http.content.ByteArrayContent(body, ContentType.parse("multipart/related; boundary=$boundary")))
        }
        check(r, "save a file")
        json(r)["id"]?.jsonPrimitive?.content?.let { index()[name] = it }
    }

    override suspend fun delete(name: String) {
        val id = index()[name] ?: return
        val r = call(HttpMethod.Delete, "$API/$id")
        if (r.status.value != 404) check(r, "delete a file")
        index().remove(name)
        sums.remove(name)
    }

    companion object {
        private const val API = "https://www.googleapis.com/drive/v3/files"
        private const val UPLOAD = "https://www.googleapis.com/upload/drive/v3/files"
    }
}
