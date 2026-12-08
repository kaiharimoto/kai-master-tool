package com.kaiharimoto.mastertool.core.site

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmBook
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

/**
 * What this device publishes to the person's own site (kai, 2026-12: "have it show the guide that I designate"), kept in
 * `<data>/site/site.json` — this device's alone: sync, backups and the diagnostics file never read it, and no preference
 * names it, so neither Ai nor another device can point it anywhere.
 */
@Serializable
data class SiteState(
    /** The GitHub repository the host builds the site from, `owner/name`. */
    val repo: String = "",
    /** The branch the host builds; the page is written there. */
    val branch: String = "main",
    /** The site's own address, read from the repository's `CNAME` when there is one ("https://labrynth.info"). */
    val address: String = "",
    /** The deck whose guide is up, or empty when nothing of the person's is. */
    val deck: String = "",
    /** That guide's title as it went up. */
    val title: String = "",
    /** When it went up, and the book's own `updatedAt` then: a later edit to the book is said ([SitePublish.behind]). */
    val publishedAt: Long = 0,
    val bookAt: Long = 0,
    /** The SHA-256 of the page last written: an Update that would write the same page writes nothing. */
    val pageHash: String = "",
    /**
     * Each file the app wrote, by its path, with the blob GitHub gave back for it: what tells a file of the app's from one
     * someone else put there ([SitePublish.wroteIt]). Empty in a state an older build kept.
     */
    val written: Map<String, String> = emptyMap(),
)

/**
 * The person's guide on their own site: one page, `index.html`, written to a GitHub repository that their host builds
 * (labrynth.info is GitHub Pages from kai's repository). **Only ever the person's click** — Publish, Update, Take down —
 * never by itself and never by Ai: no `DeskAction`, no tool and no preference reaches it (`SiteLawTest`). Ai writes the
 * book, often more than the person has read, so nothing goes up on its own.
 *
 * **What goes up is the guide as shared** ([bookFor], [NOTES]): never the person's notes and highlights, never Heavy
 * Swarm's chapters. The page is the reader's own HTML (`BookHtml`), fonts and pictures inside it.
 */
object SitePublish {
    /** This device's state, under the data folder. */
    const val STATE = "site/site.json"

    /** The token, in `SecretStore`: never synced, never in a backup. */
    const val TOKEN = "site:github"

    /** The page the app writes. Everything but [FILES] in the repository is the person's (the `CNAME`, a cleanup worker). */
    const val PAGE = "index.html"

    /**
     * The site's icons (kai's option B, 2026-12): Ai's still mark as it stands outside the app, drawn by the Neue UI branch
     * (`docs/neue-ui/mark/` there) and kept among the app's resources under these names ([resource]). They go up beside the
     * page on the person's Publish or Update, and Take down leaves them.
     */
    val ICONS: List<String> = listOf("favicon.ico", "icon-48.png", "icon-96.png", "icon-192.png", "icon-512.png", "apple-touch-icon.png")

    /** Every file the publisher may write, and no other: a closed list ([putUrl] refuses the rest; `SiteLawTest`). */
    val FILES: List<String> = listOf(PAGE) + ICONS

    /** Where the app keeps [name] among its resources. */
    fun resource(name: String): String = "files/mark/$name"

    /**
     * The links in the page's head to [ICONS]: relative, so a project's page (`owner.github.io/name/`) finds them as the
     * site's own root does. The ico holds 16, 32 and 48; the PNGs are the whole face, transparent; the touch icon is opaque.
     */
    val ICON_LINKS: String =
        "<link rel=\"icon\" href=\"favicon.ico\" sizes=\"16x16 32x32 48x48\">" +
            listOf(48, 96, 192, 512).joinToString("") { "<link rel=\"icon\" type=\"image/png\" sizes=\"${it}x$it\" href=\"icon-$it.png\">" } +
            "<link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"apple-touch-icon.png\">"

    const val API = "https://api.github.com"

    /** Where a fine-grained token for one repository is made: Contents, read and write, is all it needs. */
    const val TOKEN_PAGE = "https://github.com/settings/personal-access-tokens/new"

    /** The book as it goes up: Heavy Swarm's chapters stay home ([SwarmBook.shared]). */
    fun bookFor(book: GuideBook): GuideBook = SwarmBook.shared(book)

    /** The person's notes never go up: the page is drawn with none. */
    val NOTES: BookNotes = BookNotes()

    private val REPO = Regex("""[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})/[A-Za-z0-9._-]{1,100}""")
    private val BRANCH = Regex("""[A-Za-z0-9._/-]{1,200}""")

    /** What is wrong with [repo] as `owner/name`, or null. A pasted address is read as its `owner/name` ([repoOf]). */
    fun repoProblem(repo: String): String? = when {
        repo.isBlank() -> "Type the repository as owner/name."
        !REPO.matches(repo) || repo.endsWith("/.") || repo.endsWith("/..") -> "The repository is owner/name, like kai/my-site."
        else -> null
    }

    /** [typed] as `owner/name`: a pasted `https://github.com/owner/name(.git)` too. */
    fun repoOf(typed: String): String = typed.trim()
        .removePrefix("https://").removePrefix("http://").removePrefix("github.com/").removePrefix("www.github.com/")
        .removeSuffix("/").removeSuffix(".git")

    fun branchProblem(branch: String): String? = when {
        branch.isBlank() -> "Type the branch the site is built from."
        !BRANCH.matches(branch) || ".." in branch || branch.startsWith("/") || branch.endsWith("/") -> "That is not a branch name."
        else -> null
    }

    /** The contents API's address for [path] in [repo], on [branch] when reading. */
    fun contentsUrl(repo: String, path: String, branch: String? = null): String =
        "$API/repos/$repo/contents/$path" + (branch?.let { "?ref=$it" } ?: "")

    /** The repository's top folder on [branch]: one call says which of [FILES] are there, and their blobs ([shasIn]). */
    fun rootUrl(repo: String, branch: String): String = "$API/repos/$repo/contents?ref=$branch"

    /** The address a write goes to: only ever one of [FILES]. */
    fun putUrl(repo: String, path: String): String {
        require(path in FILES) { "the site writes only its own files" }
        return contentsUrl(repo, path)
    }

    /** The headers every call carries: the token, GitHub's JSON and version, and a name (GitHub refuses a call with none). */
    fun headers(token: String): Map<String, String> = mapOf(
        "Authorization" to "Bearer $token",
        "Accept" to "application/vnd.github+json",
        "X-GitHub-Api-Version" to "2022-11-28",
        "User-Agent" to "Neue-Master-Tool",
    )

    /** The body that writes [page] to [PAGE] on [branch]: over [sha] when the file is there, else a new file. */
    @OptIn(ExperimentalEncodingApi::class)
    fun putBody(message: String, page: ByteArray, branch: String, sha: String?): JsonObject = buildJsonObject {
        put("message", message)
        put("content", Base64.Default.encode(page))
        put("branch", branch)
        if (sha != null) put("sha", sha)
    }

    /** The commit's words: what went up, by its title. */
    fun message(title: String): String = "Publish the guide: ${title.ifBlank { "untitled" }.take(120)}"

    const val TAKE_DOWN = "Take the guide down"

    private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    private fun field(body: String, key: String): String? =
        runCatching { JSON.parseToJsonElement(body).jsonObject[key]?.jsonPrimitive?.contentOrNull }.getOrNull()

    /** The file's `sha` in a contents answer: what an update must name. */
    fun shaIn(body: String): String? = field(body, "sha")?.takeIf { it.isNotBlank() }

    /** Which of [FILES] the top folder's listing holds, each with its blob; anything else in it is not read. */
    fun shasIn(body: String): Map<String, String> = runCatching {
        JSON.parseToJsonElement(body).jsonArray.mapNotNull { e ->
            val o = e.jsonObject
            val name = o["path"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
            val sha = o["sha"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
            if (name in FILES && o["type"]?.jsonPrimitive?.contentOrNull == "file") name to sha else null
        }.toMap()
    }.getOrDefault(emptyMap())

    /** The blob GitHub gave a file it just wrote (the answer's `content.sha`). */
    fun writtenSha(body: String): String? = runCatching {
        JSON.parseToJsonElement(body).jsonObject["content"]?.jsonObject?.get("sha")?.jsonPrimitive?.contentOrNull
    }.getOrNull()?.takeIf { it.isNotBlank() }

    /**
     * Whether the file at [path], whose blob in the repository is [sha], is one the app wrote: the blob it was given back
     * when it wrote it, the very bytes it would write now ([mine], their blob), or — for the page, which builds before this
     * kept blobs wrote — any page while one of the app's went up.
     */
    fun wroteIt(state: SiteState, path: String, sha: String, mine: String?): Boolean =
        sha == mine || state.written[path] == sha || (path == PAGE && PAGE !in state.written && state.publishedAt > 0)

    /** The files in the repository ([there], by blob) the app did not write: what the person's confirm names before it replaces them. */
    fun foreign(state: SiteState, there: Map<String, String>, mine: Map<String, String>): Map<String, String> =
        FILES.mapNotNull { path -> there[path]?.takeIf { !wroteIt(state, path, it, mine[path]) }?.let { path to it } }.toMap()

    /**
     * What a Publish or Update writes. [there] is the repository's blobs now, [mine] the blobs of what the app would write,
     * [replace] the files the person was told it would replace, each at the blob it had then. A file already as the app
     * would write it is left ([same]); a file the app did not write is written only if the person was told so at that very
     * blob, and otherwise [kept] as it is.
     */
    data class Plan(val write: List<String>, val same: List<String>, val kept: List<String>) {
        /** The page itself is someone else's and the person was not asked: nothing goes up. */
        val pageRefused: Boolean get() = PAGE in kept
    }

    fun plan(state: SiteState, there: Map<String, String>, mine: Map<String, String>, replace: Map<String, String>): Plan {
        val write = ArrayList<String>()
        val same = ArrayList<String>()
        val kept = ArrayList<String>()
        FILES.filter { it in mine }.forEach { path ->
            val sha = there[path]
            when {
                sha != null && sha == mine[path] -> same += path
                sha == null || wroteIt(state, path, sha, mine[path]) || replace[path] == sha -> write += path
                else -> kept += path
            }
        }
        return Plan(write, same, kept)
    }

    /** [paths] in words: "favicon.ico", "favicon.ico and icon-48.png", "a, b and c". */
    fun listed(paths: List<String>): String = when (paths.size) {
        0 -> ""
        1 -> paths[0]
        else -> paths.dropLast(1).joinToString(", ") + " and " + paths.last()
    }

    /** What the confirm says before it replaces files the app did not write, or null when there are none. */
    fun replacing(foreign: Collection<String>): String? = foreign.takeIf { it.isNotEmpty() }?.let {
        "This replaces ${listed(it.toList())} in the repository: ${if (it.size == 1) "it was" else "they were"} not put there by the app."
    }

    /** What is said of files left as they were because the app did not write them, or null. */
    fun keptWords(kept: List<String>): String? = kept.filter { it != PAGE }.takeIf { it.isNotEmpty() }?.let {
        "${listed(it)} ${if (it.size == 1) "was" else "were"} left as ${if (it.size == 1) "it was" else "they were"}: the app " +
            "did not put ${if (it.size == 1) "it" else "them"} there. Publish from the reader to replace ${if (it.size == 1) "it" else "them"}."
    }

    /** Why nothing went up when the page is someone else's. */
    const val PAGE_NOT_OURS = "index.html in the repository was not written by the app, or was changed since: publish from the " +
        "reader, which asks before it replaces it."

    /** The commit's words for an icon. */
    fun iconMessage(name: String): String = "The guide's icon: $name"

    /** A small file's text in a contents answer (its base64 `content`, wrapped at 60). */
    @OptIn(ExperimentalEncodingApi::class)
    fun textIn(body: String): String? = field(body, "content")?.let { c ->
        runCatching { Base64.Default.decode(c.filterNot(Char::isWhitespace)).decodeToString() }.getOrNull()
    }

    /** The site's address from its `CNAME` file: its first line, as https. */
    fun addressFrom(cname: String?): String {
        val host = cname?.lineSequence()?.map { it.trim() }?.firstOrNull { it.isNotEmpty() }.orEmpty()
            .removePrefix("https://").removePrefix("http://").substringBefore('/')
        return if (host.isNotEmpty() && host.all { it.isLetterOrDigit() || it == '.' || it == '-' } && '.' in host) "https://$host" else ""
    }

    /** Where the person reads it: the site's address, or the repository when its address is not known. */
    fun shownAt(state: SiteState): String = state.address.ifBlank { "github.com/${state.repo}" }

    /** What GitHub's answer [status] means, in words; [body] gives its own message when it sent one. */
    fun failure(status: Int, body: String, state: SiteState): String {
        val said = field(body, "message").orEmpty()
        return when {
            status == 401 -> "GitHub refused the token: make a new one (Settings › Your site)."
            status == 403 && "rate limit" in said.lowercase() -> "GitHub's limit on calls was reached: try again in an hour."
            status == 403 -> "The token may not write to ${state.repo}: give it Contents, read and write, on that repository."
            status == 404 -> "GitHub found no ${state.repo} with a branch ${state.branch}, or the token cannot see it."
            status == 409 -> "The branch moved while the page was written: press it again."
            status == 422 -> "GitHub refused the page" + (if (said.isNotBlank()) ": $said" else ".")
            else -> "GitHub answered $status" + (if (said.isNotBlank()) ": $said" else ".")
        }
    }

    /** Whether the published guide's book has changed since it went up: what Update is for. */
    fun behind(state: SiteState, bookUpdatedAt: Long): Boolean = state.deck.isNotBlank() && bookUpdatedAt > state.bookAt

    fun read(text: String?): SiteState = text?.let { runCatching { JSON.decodeFromString(SiteState.serializer(), it) }.getOrNull() } ?: SiteState()

    fun write(state: SiteState): String = JSON.encodeToString(SiteState.serializer(), state)

    /** What stands at the address while no guide is up: a page of its own, in the guide's paper and ink. */
    val PLACEHOLDER: String = """
        <!doctype html>
        <html lang="en">
        <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <title>Guide</title>
        $ICON_LINKS
        <style>
          :root { color-scheme: light dark; --paper: #f7f6f2; --ink: #111; --ink70: #4a4a48; }
          @media (prefers-color-scheme: dark) { :root { --paper: #111; --ink: #f2f1ec; --ink70: #b4b3ae; } }
          html, body { margin: 0; background: var(--paper); color: var(--ink); }
          body { font: 16px/24px -apple-system, "Segoe UI", system-ui, sans-serif; min-height: 100vh; display: grid; place-items: center; }
          main { max-width: 32rem; padding: 24px 16px; }
          h1 { font-size: 24px; line-height: 32px; font-weight: 500; margin: 0 0 8px; }
          p { margin: 0; color: var(--ink70); }
        </style>
        </head>
        <body>
        <main>
          <h1>The guide is on its way.</h1>
          <p>This page will show a deck guide as soon as one is published here.</p>
        </main>
        </body>
        </html>
    """.trimIndent() + "\n"
}
