package com.kaiharimoto.mastertool.core.site

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmBook
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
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
    /** The SHA-256 of the mark's files last written beside it ([SiteHead.ASSETS]): written again only when they change. */
    val assetsHash: String = "",
    /**
     * Each file the publisher wrote, by its path, with git's blob hash of what it wrote (`index.html` and [SiteHead.ASSETS]):
     * a file there with another hash is one the person or another tool put there since, and Publish says it replaces it
     * ([SitePublish.foreign]). Empty before 2026-12-08's build.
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

    /** The one file the app writes. Everything else in the repository is the person's (the `CNAME`, a cleanup worker). */
    const val PAGE = "index.html"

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

    /** Every file the publisher may ever write: the page and the mark's files beside it. Nothing else, ever (`SiteLawTest`). */
    val FILES: List<String> get() = listOf(PAGE) + SiteHead.ASSETS

    /**
     * Of [names], the files in the repository that this app did not write and Publish would write over: [there] is each
     * path's blob hash in the repository (null when there is none), [ours] the blob hash of what Publish would write (a file
     * already holding exactly that is no one's loss). A file written by a build from before [SiteState.written] was kept
     * counts as the app's when the state says that build wrote it ([SiteState.pageHash], [SiteState.assetsHash]).
     */
    fun foreign(names: List<String>, there: Map<String, String?>, state: SiteState, ours: Map<String, String> = emptyMap()): List<String> =
        names.filter { name ->
            val sha = there[name] ?: return@filter false
            val known = state.written[name]
            when {
                sha == ours[name] -> false
                known != null -> sha != known
                name == PAGE -> state.pageHash.isBlank()
                else -> state.assetsHash.isBlank()
            }
        }

    /** The confirm's words for [foreign] files: named, and that Publish replaces them. Empty when there are none. */
    fun replacing(foreign: List<String>): String = when (foreign.size) {
        0 -> ""
        1 -> "${foreign[0]} is in the repository and was not written by this app: publishing replaces it."
        else -> foreign.dropLast(1).joinToString(", ") + " and ${foreign.last()} are in the repository and were not written by this app: publishing replaces them."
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
