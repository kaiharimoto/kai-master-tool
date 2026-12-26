package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.sync.Cloud
import com.kaiharimoto.mastertool.core.sync.CloudErrors
import com.kaiharimoto.mastertool.core.sync.CloudSignIn
import com.kaiharimoto.mastertool.core.sync.CloudTokens
import com.kaiharimoto.mastertool.core.sync.GoogleDriveStore
import com.kaiharimoto.mastertool.core.sync.ScriptedHttp
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.WebDavStore
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R7.10a, `sync-cloud`: the stores on a network as what they ask and what they make of the answers. Each case hands the
 * answers over beforehand; what is held is every request in its order (method, address, headers, body) and what came of it.
 * Every address, name, code and token is made up, but Google's own published addresses, which are Kotlin's fixed text.
 */
internal object ParitySyncCloud {
    fun lanes(): List<ParityLane> {
        val a = Asking()
        signIn(a)
        errors(a)
        drive(a)
        webDav(a)
        return listOf(ParityLane("sync-cloud", "com.kaiharimoto.mastertool.core.sync: Cloud, CloudSignIn, CloudTokens, CloudErrors, GoogleDriveStore and WebDavStore over answers written beforehand", a.cases.map { ParityCase(it.name, unlike(it.input), unlike(it.expect)) }.filterNot(::folder)))
    }

    /** Google's name for the app's hidden folder, and the app's own folder, written with a `~`: whole, each reads as a real one of a computer. */
    private fun unlike(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.mapValues { unlike(it.value) })
        is JsonArray -> JsonArray(e.map(::unlike))
        is JsonPrimitive -> if (e.isString) JsonPrimitive(e.content.replace("appdata", "app~data").replace("appData", "app~Data").replace("NeueMasterTool", "Neue~MasterTool").replace("/home/", "/home~/")) else e
    }

    /** Whether shaking left a name in letters of another case, which would read as a real folder all the same. */
    private fun folder(c: ParityCase): Boolean = listOf(c.input, c.expect).any { e -> e.toString().lowercase().let { t -> listOf("neuemastertool", "appdata", "/home/").any { it in t } } }

    private val drive = Cloud.GOOGLE_DRIVE
    private fun text(b: ByteArray): String = b.decodeToString().takeIf { it.encodeToByteArray().contentEquals(b) } ?: ("hex:" + ParityJson.hex(b))
    private fun bytes(t: String): ByteArray = if (t.startsWith("hex:")) ParityJson.unhex(t.drop(4)) else t.encodeToByteArray()

    /** Asks with [answers] to come, and says what was asked for beside what came of it. */
    private fun http(a: Asking, name: String, op: String, answers: List<Pair<Int, String>?>, vararg input: Pair<String, Any?>, of: suspend (ScriptedHttp) -> Any?) =
        a.ask(name, op, *input, "answers" to answers.map { it?.let { (s, b) -> listOf(s, b) } }) {
            val http = ScriptedHttp(answers.map { it?.let { (s, b) -> s to bytes(b) } })
            val end = ParitySync.outcome { runBlocking { of(http) } }
            mapOf("end" to end, "asked" to http.asked.map { listOf(it.method, it.url, it.headers, it.type, text(it.body)) })
        }

    // ---- Signing in ----------------------------------------------------------------------------------------------------

    private fun tokens(t: CloudTokens) = Json.encodeToString(CloudTokens.serializer(), t)

    private fun signIn(a: Asking) {
        a.ask("the service, and where it sends the browser back", "cloud") {
            mapOf(
                "drive" to listOf(drive.id, drive.label, drive.authorize, drive.token, drive.scope, drive.where), "of" to listOf("gdrive", "webdav", "").map { Cloud.of(it)?.id }, "ready" to drive.ready,
                "port" to CloudSignIn.PORT, "redirect" to CloudSignIn.REDIRECT, "box" to CloudErrors.DRIVE_BOX,
            )
        }
        // The first is RFC 7636's own example (its appendix B).
        val verifiers = listOf("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk", "", "v".repeat(43), "a-b_c.d~e", "\u00e9") + (1..12).map { "verifier-$it" }
        a.ask("the challenge of a verifier", "challenge", "of" to verifiers) { verifiers.map(CloudSignIn::challenge) }
        for ((v, s) in listOf("v".repeat(43) to "s", "x y" to "a b&c=d/\u00e9~*'()+%")) a.ask("the page the browser opens", "page", "verifier" to v, "state" to s) { CloudSignIn.authorizeUrl(drive, v, s) }
        val redirects = listOf(
            "?code=abc&state=s1", "code=abc&state=s1", "??code=abc&state=s1", "code=abc&state=other", "code=abc", "state=s1", "state=s1&code=", "error=access_denied&state=s1", "error=server+error%21&state=s1", "error=&state=s1", "error=access_denied", "code=a%2Fb+c&state=s1",
            "code=a%2&state=s1", "code=%zz&state=s1", "code=%G1&state=s1", "code=%1G&state=s1", "code=%e2%82%ac%ff&state=s1", "code=one&code=two&state=s1", "state=no&state=s1&code=x", "code=a=b&state=s1", "code&state=s1", "", "&&", "Code=a&state=s1", "code=\u00e9%C3%A9&state=s1",
        )
        for (q in redirects + ParityStir.texts("redirects", redirects, listOf("%", "+", "&", "=", "code=", "state=s1", "error=", "%41", "%4", "\u00e9", "?"))) a.ask("what the browser came back with", "code", "query" to q, "state" to "s1") {
            CloudSignIn.codeFrom(q, "s1").fold({ mapOf("ok" to it) }, { mapOf(if (it is SyncException) "said" to it.message else "fault" to true) })
        }
        val scope = drive.scope
        val answers = listOf(
            200 to "{\"access_token\":\"at-1\",\"expires_in\":3599,\"refresh_token\":\"rt-1\",\"scope\":\"$scope\",\"token_type\":\"Bearer\"}", 200 to "{\"access_token\":\"at-2\"}", 200 to "{}", 200 to "{\"access_token\":\"a\",\"scope\":\"openid $scope\"}", 200 to "{\"access_token\":\"a\",\"scope\":\"openid\"}", 200 to "{\"access_token\":\"a\",\"scope\":\"$scope.readonly\"}",
            200 to "{\"access_token\":\"a\",\"scope\":\"\"}", 200 to "{\"access_token\":\"a\",\"scope\":null}", 200 to "{\"access_token\":\"a\",\"expires_in\":\"120\"}", 200 to "{\"access_token\":\"a\",\"expires_in\":1.5}", 200 to "{\"access_token\":\"a\",\"expires_in\":[]}", 200 to "{\"access_token\":{}}", 200 to "{\"access_token\":null,\"refresh_token\":null}",
            200 to "{\"expires_in\":9223372036854775807}", 200 to "[]", 200 to "not json", 400 to "{\"error\":\"invalid_grant\",\"error_description\":\"x\"}", 400 to "{\"error\":\"invalid_client\"}", 401 to "{}", 500 to "", 503 to "[]", 400 to "{\"error\":{\"code\":1}}", 200 to "{\"error\":\"odd\",\"access_token\":\"a\"}", 299 to "{\"access_token\":\"a\"}", 300 to "{\"access_token\":\"a\"}", null,
        )
        val old = CloudTokens("rt-old +&", "at-old", 5, "someone")
        for ((i, x) in answers.withIndex()) {
            http(a, "a code made into tokens ${i + 1}", "exchange", listOf(x), "code" to "4/c d+e", "verifier" to "v~1", "now" to 1_000L) { tokens(CloudSignIn.exchange(it.client, drive, "4/c d+e", "v~1", 1_000L)) }
            http(a, "a token made new ${i + 1}", "refresh", listOf(x), "tokens" to tokens(old), "now" to 77_000L) { tokens(CloudSignIn.refresh(it.client, drive, old, 77_000L)) }
        }
        for ((i, x) in ParityStir.documents("tokens", answers.mapNotNull { it?.second }).withIndex()) http(a, "shaken tokens $i", "refresh", listOf((if (i % 3 == 0) 400 else 200) to x), "tokens" to tokens(old), "now" to 77_000L) { tokens(CloudSignIn.refresh(it.client, drive, old, 77_000L)) }
        val who = listOf(200 to "{\"user\":{\"emailAddress\":\"someone\"}}", 200 to "{\"user\":{}}", 200 to "{\"user\":3}", 200 to "{\"user\":{\"emailAddress\":null}}", 200 to "{\"user\":{\"emailAddress\":[]}}", 200 to "", 403 to "{\"user\":{\"emailAddress\":\"still\"}}", null)
        for ((i, x) in who.withIndex()) http(a, "who signed in ${i + 1}", "account", listOf(x), "access" to "at-1") { CloudSignIn.account(it.client, drive, "at-1") }
        val kept = listOf("{}", "{\"refresh\":\"r\",\"access\":\"a\",\"expiresAt\":5,\"account\":\"someone\"}", "{\"refresh\":null}")
        for (t in kept) a.ask("tokens as they are kept", "kept", "text" to t) { runCatching { tokens(Json.decodeFromString(CloudTokens.serializer(), t)) }.getOrNull() }
    }

    // ---- A refused call ------------------------------------------------------------------------------------------------

    private val refusals = listOf(
        "", "not json", "{}", "[]", "{\"error\":\"x\"}", "{\"error\":{}}", "{\"error\":{\"message\":\"The app has not been granted it.\"}}", "{\"error\":{\"message\":\" \"}}",
        "{\"error\":{\"message\":\"Google Drive API has not been used in project 123456 before.\",\"errors\":[{\"reason\":\"accessNotConfigured\"}],\"status\":\"PERMISSION_DENIED\"}}", "{\"error\":{\"message\":\"project x, project 7 and project 8\",\"details\":[{\"reason\":\"SERVICE_DISABLED\"}]}}", "{\"error\":{\"errors\":[{\"reason\":\"accessNotConfigured\"}]}}",
        "{\"error\":{\"errors\":[{\"reason\":\"insufficientPermissions\"}]}}", "{\"error\":{\"details\":[{\"@type\":\"x\"},{\"reason\":\"ACCESS_TOKEN_SCOPE_INSUFFICIENT\"}]}}", "{\"error\":{\"status\":\"insufficientScopes\"}}", "{\"error\":{\"errors\":[{\"reason\":\"storageQuotaExceeded\"}]}}", "{\"error\":{\"errors\":[{\"reason\":\"userRateLimitExceeded\"}]}}", "{\"error\":{\"errors\":[{\"reason\":\"rateLimitExceeded\"},{\"reason\":\"storageQuotaExceeded\"}]}}",
        "{\"error\":{\"errors\":[{\"reason\":\"rateLimitExceeded\"}]}}", "{\"error\":{\"message\":\"Project 12 of project x\",\"status\":\"accessNotConfigured\"}}",
        "{\"error\":{\"errors\":{}}}", "{\"error\":{\"errors\":[3]}}", "{\"error\":{\"errors\":[{\"reason\":[]}]}}", "{\"error\":{\"errors\":null}}", "{\"error\":{\"status\":{}}}", "{\"error\":{\"message\":[1]}}", "{\"error\":{\"message\":null}}",
    )

    private fun errors(a: Asking) {
        val codes = listOf(401, 403, 404, 429, 500, 507)
        for ((i, b) in refusals.withIndex()) a.ask("a refusal in words ${i + 1}", "explain", "body" to b, "codes" to codes) { codes.map { c -> ParitySync.outcome { CloudErrors.explain("Google Drive", c, b, "list its files") } } }
        for ((i, b) in ParityStir.documents("refusals", refusals).withIndex()) a.ask("a shaken refusal $i", "explain", "body" to b, "codes" to codes) { codes.map { c -> ParitySync.outcome { CloudErrors.explain("Google Drive", c, b, "list its files") } } }
    }

    // ---- A store asked one thing after another -------------------------------------------------------------------------

    private suspend fun each(s: SyncStore, calls: List<List<String>>): List<Any?> = calls.map { c ->
        try {
            mapOf("ok" to when (c[0]) {
                "label" -> s.label
                "list" -> s.list(c[1])
                "stamps" -> s.stamps(c[1])
                "lengths" -> s.lengths(c[1])
                "read" -> s.read(c[1])?.let(::text)
                "write" -> { s.write(c[1], bytes(c[2])); null }
                "delete" -> { s.delete(c[1]); null }
                "test" -> { (s as WebDavStore).test(); null }
                else -> (s as GoogleDriveStore).deviceStamps()
            })
        } catch (e: SyncException) {
            mapOf("said" to e.message)
        } catch (e: Exception) {
            mapOf("fault" to true)
        }
    }

    private fun file(id: String, name: String, sum: String? = "s-$id", at: String? = "2026-01-01T00:00:00Z") = "{\"id\":\"$id\",\"name\":\"$name\"" + (sum?.let { ",\"md5Checksum\":\"$it\"" } ?: "") + (at?.let { ",\"modifiedTime\":\"$it\"" } ?: "") + "}"
    private fun listing(vararg files: String, next: String? = null) = 200 to ("{" + (next?.let { "\"nextPageToken\":\"$it\"," } ?: "") + "\"files\":[${files.joinToString(",")}]}")

    private fun drive(a: Asking) {
        fun ask(name: String, answers: List<Pair<Int, String>?>, vararg calls: List<String>, account: String = "", token: String? = "at-1", fresh: String? = null) =
            http(a, "Drive: $name", "drive", answers, "calls" to calls.toList(), "account" to account, "token" to token, "fresh" to fresh) { each(GoogleDriveStore(it.client, { refused -> fresh.takeIf { refused == token } ?: token ?: throw SyncException("Sign in again.") }, account), calls.toList()) }
        val held = listing(file("i1", "devices/desk.json"), file("i2", "devices/phone.json"), file("i3", "blobs/ab"), file("i4", "devicesx/no.json"), file("i5", "blobs/cd", null))
        ask("its name", emptyList(), listOf("label")); ask("its name and whose", emptyList(), listOf("label"), account = "someone"); ask("its name and nobody's", emptyList(), listOf("label"), account = " ")
        ask("listed once for every folder", listOf(held), listOf("list", "devices"), listOf("list", "blobs"), listOf("stamps", "devices"), listOf("stamps", "blobs"), listOf("list", "none"))
        ask("a listing of two pages", listOf(listing(file("i1", "blobs/a"), next = "n x+/="), listing(file("i2", "blobs/b"), next = ""), listing(file("i3", "blobs/c"))), listOf("list", "blobs"))
        ask("two of one name, the later stands", listOf(listing(file("i1", "devices/a.json", "one", "2026-01-02"), file("i9", "devices/a.json", "two", "2026-01-01"), file("i1", "devices/b.json", "one", "2026-01-01"), file("i9", "devices/b.json", "two", "2026-01-02")), 200 to "a", 200 to "b"), listOf("stamps", "devices"), listOf("read", "devices/a.json"), listOf("read", "devices/b.json"))
        ask("two of one name and time, the later id stands", listOf(listing(file("i1", "devices/a.json", "one"), file("i2", "devices/a.json", "two"), file("i1", "devices/a.json", "three"), file("i2", "devices/a.json", "four")), 200 to "a"), listOf("stamps", "devices"), listOf("read", "devices/a.json"))
        ask("two of one name, the later with no hash", listOf(listing(file("i1", "devices/a.json", "one", null), file("i2", "devices/a.json", null), file("i3", "devices/b.json", " "))), listOf("stamps", "devices"))
        ask("a file read, one that is not there, one gone since", listOf(held, 200 to "hex:00ff", 404 to "", 403 to "{\"error\":{\"message\":\"No.\"}}"), listOf("read", "blobs/ab"), listOf("read", "blobs/none"), listOf("read", "blobs/cd"), listOf("read", "devices/desk.json"))
        ask("a file written over, and one made", listOf(held, 200 to "{}", 200 to "{\"id\":\"i7\"}", 200 to "{}", 200 to "x"), listOf("write", "devices/desk.json", "{}"), listOf("write", "blobs/ef", "hex:00ff0d0a"), listOf("write", "blobs/ef", "more"), listOf("stamps", "devices"), listOf("list", "blobs"), listOf("read", "blobs/ef"))
        ask("a file made whose answer names none", listOf(listing(), 200 to "{}", 200 to "{\"id\":\"i7\"}", 200 to "", 500 to ""), listOf("write", "blobs/a", "x"), listOf("write", "blobs/a", "x"), listOf("write", "blobs/b", "x"), listOf("write", "blobs/c", "x"), listOf("list", "blobs"))
        ask("a name with every mark", listOf(listing(), 200 to "{\"id\":\"a/b c\"}", 200 to "y"), listOf("write", "devices/a \"b\"\\\u00e9.json", ""), listOf("read", "devices/a \"b\"\\\u00e9.json"))
        ask("a file that may not be written over", listOf(held, 500 to ""), listOf("write", "devices/desk.json", "x"))
        ask("a file that may not be made", listOf(held, 500 to ""), listOf("write", "blobs/ef", "x"))
        ask("a stamp gone once its file is written over", listOf(held, 200 to "{}"), listOf("stamps", "devices"), listOf("write", "devices/desk.json", "{}"), listOf("stamps", "devices"))
        ask("a file deleted, one not there, one gone, one refused", listOf(held, 204 to "", 404 to "", 500 to "", 200 to "{\"id\":\"i8\"}"), listOf("delete", "blobs/ab"), listOf("delete", "blobs/none"), listOf("delete", "devices/desk.json"), listOf("delete", "blobs/cd"), listOf("list", "blobs"), listOf("stamps", "devices"), listOf("write", "blobs/ab", "z"), listOf("list", "blobs"))
        ask("a listing refused is asked again", listOf(403 to refusals[8], held), listOf("list", "devices"), listOf("list", "devices"))
        ask("a token refused before its hour, and a new one", listOf(401 to "", held, 200 to "a", 401 to "", 200 to "{}"), listOf("list", "devices"), listOf("read", "blobs/ab"), listOf("write", "devices/desk.json", "{}"), fresh = "at-2")
        ask("a new token refused as well", listOf(401 to "", 401 to "", held), listOf("list", "devices"), listOf("list", "devices"), fresh = "at-2")
        ask("a token refused and no other", listOf(401 to "", held), listOf("list", "devices"), listOf("list", "devices"))
        ask("a second page that fails", listOf(listing(file("i1", "devices/a.json"), next = "n"), null, held), listOf("list", "devices"), listOf("stamps", "devices"))
        ask("not reached", emptyList(), listOf("list", "devices"), listOf("write", "blobs/a", "x")); ask("no token to be had", emptyList(), listOf("list", "devices"), token = null)
        for ((i, x) in listOf("", "[]", "{}", "{\"files\":{}}", "{\"files\":[3]}", "{\"files\":[{\"id\":\"a\"}]}", "{\"files\":[{\"name\":\"a\"}]}", "{\"files\":[{\"id\":\"i\",\"name\":\"devices/a\",\"modifiedTime\":[]}]}", "{\"files\":[{\"id\":\"i\",\"name\":\"devices/a\",\"md5Checksum\":{}}]}", "{\"files\":[{\"id\":7,\"name\":\"devices/a\",\"md5Checksum\":null}]}", "{\"nextPageToken\":[]}").withIndex()) ask("a listing that is none ${i + 1}", listOf(200 to x), listOf("stamps", "devices"))
        ask("the manifests' stamps alone", listOf(held, held), listOf("deviceStamps"), listOf("list", "devices"))
        ask("the manifests' stamps, one with none", listOf(listing(file("i1", "devices/a.json"), file("i2", "devices/b.json", null)), listing(file("i2", "devices/b.txt", null), file("i1", "devices/a.json"), file("i3", "blobs/devices/x.json", null)), 500 to ""), listOf("deviceStamps"), listOf("deviceStamps"), listOf("deviceStamps"))
        ask("many files in the order Java keeps them", listOf(listing(*(1..60).map { file("i$it", "blobs/b$it") }.toTypedArray()), 204 to "", 200 to "{\"id\":\"n\"}"), listOf("list", "blobs"), listOf("delete", "blobs/b9"), listOf("write", "blobs/b9", "x"), listOf("list", "blobs"))
        for ((i, x) in ParityStir.documents("Drive listings", listOf(held.second, listing(file("i1", "devices/a.json", "one", "2026-01-02"), file("i9", "devices/a.json", "two", "2026-01-01")).second)).withIndex()) ask("a shaken listing $i", listOf(200 to x), listOf("stamps", "devices"), listOf("list", "blobs"))
    }

    private fun webDav(a: Asking) {
        fun ask(name: String, answers: List<Pair<Int, String>?>, vararg calls: List<String>, url: String = "https://cloud.test/dav/files/me") =
            http(a, "WebDAV: $name", "dav", answers, "calls" to calls.toList(), "url" to url, "user" to "me \u00e9", "password" to "p:w") { each(WebDavStore(it.client, url, "me \u00e9", "p:w", "Cloud"), calls.toList()) }
        fun answer(vararg href: String, tag: String = "d:href") = 207 to ("<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\">" + href.joinToString("") { "<d:response><$tag>$it</$tag></d:response>" } + "</d:multistatus>")
        val own = "/dav/files/me/NeueMasterTool/devices/"
        ask("its name", emptyList(), listOf("label"))
        ask("a folder listed", listOf(answer(own, own + "a.json", "${own}sub/", "${own}b%20c.json", "https://cloud.test${own}d.json", " ${own}e.json\n")), listOf("list", "devices"))
        ask("a folder listed with other marks", listOf(answer(own.dropLast(1), own + "a.json", tag = "href"), answer("https://cloud.test", "https://cloud.test/", "x.json", "/", "", tag = "D:href"), 207 to "<d:multistatus><HREF>/a</HREF><d:href></d:href><a:href>/b/c</b:href></d:multistatus>"), listOf("list", "/devices/"), listOf("list", "devices"), listOf("list", "blobs"))
        ask("a folder listed with an escape that is none", listOf(answer(own, "$own%zz.json"), answer("$own%C3%A9+%e2.json")), listOf("list", "devices"), listOf("list", "devices"))
        ask("a folder that is not there, and what else is said", listOf(404 to "", 401 to "", 403 to "", 507 to "", 500 to "", 301 to "", null), *Array(7) { listOf("list", "devices") })
        val long = "<d:multistatus><d:response><d:href>$own</d:href><d:getcontentlength>9</d:getcontentlength></d:response><d:response><d:href>${own}a.json</d:href><d:getcontentlength> 12 </d:getcontentlength></d:response>" +
            "<d:response><d:href>${own}b.json</d:href><d:getcontentlength/></d:response><d:response><d:href>${own}c.json</d:href><D:getcontentlength xmlns:D=\"DAV:\">7</D:getcontentlength></d:response><d:response><d:href>${own}d.json</d:href><getcontentlength>99999999999999999999</getcontentlength></d:response></d:multistatus>"
        ask("how long each file is", listOf(207 to long), listOf("lengths", "devices"), listOf("list", "devices"), listOf("lengths", "devices"), listOf("lengths", "/devices/"), listOf("lengths", "blobs"))
        ask("files read", listOf(200 to "hex:00ff", 404 to "", 403 to "", 401 to ""), listOf("read", "blobs/ab"), listOf("read", "blobs/cd"), listOf("read", "devices/a b\u00e9%?#.json"), listOf("read", "x"))
        val made = listOf(201 to "", 405 to "", 301 to "")
        ask("a file written, its folders made once", made + listOf(201 to "", 204 to ""), listOf("write", "blobs/a", "hex:00ff"), listOf("write", "devices/a;b.json", "{}"))
        ask("a file written whose folder went", made + listOf(201 to "", 409 to "") + made + listOf(201 to "", 404 to "") + made + listOf(404 to "", 201 to ""), listOf("write", "blobs/a", "1"), listOf("write", "blobs/b", "2"), listOf("write", "blobs/c", "3"), listOf("write", "blobs/d", "4"))
        ask("a file whose folder went and may not be made", made + listOf(201 to "", 409 to "", 500 to "") + made + listOf(201 to ""), listOf("write", "blobs/a", "1"), listOf("write", "blobs/b", "2"), listOf("write", "blobs/b", "2"))
        ask("a listing in each server's own marks", listOf(207 to "<multistatus><:href>/a/none.json</href><:href>/a/one.json</:href><DAV:href>/a/two.json</DAV:href><D:href>/a/three.json</:href><D:href>/a/four.json</DAV:href><D:href></D:href>/five.json</D:href></multistatus>"), listOf("list", "devices"))
        ask("a file refused", made + listOf(507 to "", 403 to "", 500 to ""), listOf("write", "blobs/a", "1"), listOf("write", "blobs/b", "2"), listOf("write", "blobs/c", "3"))
        ask("folders that cannot be made", listOf(200 to "", 409 to "", 201 to "", 204 to "", 201 to "", 201 to ""), listOf("write", "blobs/a", "1"), listOf("write", "blobs/a", "1"))
        ask("a file deleted", listOf(204 to "", 404 to "", 403 to ""), listOf("delete", "blobs/a"), listOf("delete", "blobs/b"), listOf("delete", "blobs/c"))
        ask("a connection tried", made + listOf(answer(own)), listOf("test")); ask("a connection tried with the wrong password", listOf(401 to ""), listOf("test")); ask("a connection that is not there", emptyList(), listOf("test"))
        for (u in listOf("  https://cloud.test/dav//  ", "https://cloud.test", "https://cloud.test/a%20b", "https://cloud.test:8443/dav/")) ask("an address written so: $u", listOf(answer("/"), 200 to "x"), listOf("list", "devices"), listOf("read", "blobs/a"), url = u)
        val page = "<html><a href=\"/in\">Sign in</a></html>"
        ask("a page in the way of a listing", listOf(200 to page, 200 to "", 206 to page, 200 to answer(own, own + "a.json").second, 207 to page), *Array(5) { listOf("list", "devices") })
        ask("a connection tried with a page in the way", listOf(200 to page, 200 to page, 200 to page, 200 to page), listOf("test"))
        ask("a server that is busy", listOf(429 to "", 503 to page, 429 to "", 503 to ""), listOf("list", "devices"), listOf("read", "blobs/a"), listOf("write", "blobs/a", "1"), listOf("delete", "blobs/a"))
        ask("a connection tried with a server that is busy", listOf(503 to "", 201 to "", 201 to "", 201 to "", 429 to ""), listOf("test"), listOf("test"))
        fun self(code: Int) = 207 to "<d:multistatus><d:response><d:href>$own</d:href><d:status>HTTP/1.1 $code No</d:status></d:response></d:multistatus>"
        val codes = listOf(200, 403, 404, 429, 500, 503, 507)
        ask("what a list says of the folder itself", codes.map(::self), *Array(codes.size) { listOf("list", "devices") })
        val none = "<d:propstat><d:prop/><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>"
        val odd = listOf(
            "<d:multistatus><d:response><d:href>$own</d:href>$none</d:response><d:response><d:href>${own}a.json</d:href><d:status>HTTP/1.1 403 No</d:status></d:response></d:multistatus>",
            "<d:multistatus xmlns:d=\"DAV:\"/>", "<multistatus />", "<d:multistatus>", "<d:multistatus xmlns:d=\"DAV:\">", "multistatus", "<d:multistatus></d:multistatus >", "<d:multistatusx/>", "",
            "<D:multistatus><D:href xmlns:D=\"DAV:\">${own}a.json</D:href><D:hrefx>${own}b.json</D:hrefx><D:href\n>${own}c.json</D:href ></D:multistatus>",
        )
        ask("a list that is whole, and one that is not", odd.map { 207 to it }, *Array(odd.size) { listOf("list", "devices") })
        val waits = listOf(null, "", " ", "0", "1", " 60 ", "179", "180", "181", "3600", "99999999999999999999", "-5", "1.5", "+7", "\u0663", "Fri, 31 Dec 1999 23:59:59 GMT")
        a.ask("how long a server asks to be left alone", "waits", "of" to waits) { waits.map(WebDavStore::waitMs) }
        a.ask("where the common services keep theirs", "presets") { listOf(WebDavStore.ROOT, WebDavStore.PRESETS) }
        val listed = listOf(answer(own, own + "a.json", "${own}sub/", "${own}b%20c.json", "https://cloud.test${own}d.json").second)
        for ((i, x) in ParityStir.texts("WebDAV listings", listed, listOf("<d:href>", "</d:href>", "<href>", "%", "%41", "://", "/", "a.json", "<", ">", "%zz", "+")).withIndex()) ask("a shaken listing $i", listOf(207 to x), listOf("list", "devices"))
    }
}
