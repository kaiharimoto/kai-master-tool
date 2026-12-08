package com.kaiharimoto.neue.site

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.mastertool.core.site.SiteState
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.Platform
import io.ktor.client.HttpClient
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.content.TextContent
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import com.kaiharimoto.neue.res.Res
import java.io.File
import java.security.MessageDigest

/**
 * The person's guide on their own site (kai, 2026-12; [SitePublish]): one guide at a time, put up, updated and taken down
 * **only by the person's click** — the Publish dialog's yes, Settings › Your site's Update and Take down. Nothing here runs
 * by itself, and nothing in Ai's code reaches it (`SiteLawTest`).
 */
class SitePublisher(private val h: NeueHolders) {
    private val file = File(Platform.dataDir, SitePublish.STATE)

    var state by mutableStateOf(SitePublish.read(runCatching { file.takeIf { it.exists() }?.readText() }.getOrNull()))
        private set

    var hasToken by mutableStateOf(SecretStore.get(SitePublish.TOKEN) != null)
        private set

    /** The deck whose guide the person is being asked to publish: [SitePublishDialog] is open while it is set. */
    var asking by mutableStateOf<String?>(null)

    /** What is under way, in words, or null. */
    var working by mutableStateOf<String?>(null)
        private set

    /** The last outcome, in words: said in Settings and in a note. */
    var said by mutableStateOf<String?>(null)
        private set

    private val scope = Background.scope("the site", Dispatchers.Main)

    /** Why nothing can be published yet, in words, or null when the site is set up. */
    val problem: String?
        get() = SitePublish.repoProblem(state.repo) ?: SitePublish.branchProblem(state.branch)
            ?: if (!hasToken) "Save a token for the repository first (Settings › Your site)." else null

    val ready: Boolean get() = problem == null

    private fun save(s: SiteState) {
        state = s
        val text = SitePublish.write(s)
        runCatching { file.parentFile?.mkdirs(); file.writeText(text) }
            .onFailure { DiagnosticLog.event("the site's state could not be written: ${it.javaClass.simpleName}") }
    }

    /** The repository and branch, as typed. A different repository forgets what was up on the last one. */
    fun setRepo(typed: String, branch: String) {
        val repo = SitePublish.repoOf(typed)
        val b = branch.trim().ifBlank { "main" }
        if (repo == state.repo && b == state.branch) return
        save(if (repo == state.repo) state.copy(branch = b) else SiteState(repo = repo, branch = b))
    }

    fun setToken(token: String) {
        val t = token.trim()
        if (t.isEmpty()) SecretStore.remove(SitePublish.TOKEN) else SecretStore.put(SitePublish.TOKEN, t)
        hasToken = t.isNotEmpty()
    }

    /** Whether the guide that is up has been changed since it went up: what Update is for. Read by [refresh]. */
    var behind by mutableStateOf(false)
        private set

    /** [deckId]'s guide as stored, or null when it has none; read off the frame thread (a book may be a megabyte). */
    suspend fun book(deckId: String): GuideBook? = withContext(Dispatchers.IO) { GuideBook.read(h.ai.files.read(GuideBook.path(deckId))) }

    /** Reads again whether the guide that is up has changed since: Settings calls it as it opens. */
    suspend fun refresh() {
        val s = state
        behind = s.deck.isNotBlank() && SitePublish.behind(s, book(s.deck)?.updatedAt ?: 0)
    }

    /**
     * The person's yes: [deckId]'s guide goes up as it is now, in place of whatever was there, with the site's icons beside
     * it. [replace] is what the confirm said it would replace that the app did not write, each at the blob it had then
     * ([survey]); anything else the app did not write is left as it is. Settings' Update passes none.
     */
    fun publish(deckId: String, replace: Map<String, String> = emptyMap()) = run("Publishing…") { publishNow(deckId, replace) }

    /** The person's Take down: the placeholder goes back up. The icons stay. */
    fun takeDown() = run("Taking it down…") { takeDownNow() }

    /** What the repository holds of the files the app writes, for the confirm: those it did not write, or why it could not look. */
    data class Survey(val foreign: Map<String, String> = emptyMap(), val problem: String? = null)

    /** Reads the repository's top folder once: which of [SitePublish.FILES] are there that the app did not write. */
    suspend fun survey(): Survey {
        problem?.let { return Survey(problem = it) }
        val token = SecretStore.get(SitePublish.TOKEN) ?: return Survey(problem = "Save a token first (Settings › Your site).")
        val s = state
        return try {
            val http = HttpClientFactory.create()
            try {
                val (there, failed) = listing(http, token, s)
                if (there == null) Survey(problem = failed) else Survey(SitePublish.foreign(s, there, icons().mapValues { blob(it.value) }))
            } finally {
                http.close()
            }
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            Survey(problem = "The repository could not be read: ${e.message ?: e.javaClass.simpleName}")
        }
    }

    /**
     * The deck [id] was deleted: a guide of it that is up comes down (the review of the site's plan), since the person can no
     * longer reach it to take it down.
     */
    fun forgetDeck(id: String) {
        if (state.deck != id) return
        if (ready) takeDown() else save(state.copy(deck = "", title = ""))
    }

    private fun run(what: String, body: suspend () -> String) {
        if (working != null) return
        working = what
        scope.launch {
            val words = try {
                body()
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                DiagnosticLog.event("the site: ${e.javaClass.simpleName}")
                "The site could not be reached: ${e.message ?: e.javaClass.simpleName}"
            } finally {
                working = null
            }
            said = words
            h.neue.note = Note(words)
            refresh()
        }
    }

    private suspend fun publishNow(deckId: String, replace: Map<String, String>): String {
        val stored = h.deps.deckRepository.byId(deckId) ?: return "That deck is gone."
        val book = book(deckId)?.withIds() ?: return "That deck has no guide yet."
        // The deck's own list from the library, so the page never depends on what the builder has open.
        fun names(section: DeckSection) = stored.entry.deck[section].mapNotNull { h.builder.index.byId(it)?.name }.takeIf { it.isNotEmpty() }
        val names = names(DeckSection.MAIN)
        val page = AiDocs.bookHtml(
            h, SitePublish.bookFor(book), names, SitePublish.NOTES, names(DeckSection.EXTRA), names(DeckSection.SIDE), head = SitePublish.ICON_LINKS,
        )
        val title = book.title.ifBlank { stored.entry.name }
        val files = linkedMapOf(SitePublish.PAGE to page.encodeToByteArray()).apply { putAll(icons()) }
        val written = write(files, replace, message = { if (it == SitePublish.PAGE) SitePublish.message(title) else SitePublish.iconMessage(it) })
        written.refused?.let { return it }
        save(
            state.copy(
                deck = deckId, title = title, publishedAt = if (written.wrote.isEmpty()) state.publishedAt else System.currentTimeMillis(),
                bookAt = book.updatedAt, pageHash = Sha256.hex(page), written = state.written + written.blobs,
            ),
        )
        val kept = SitePublish.keptWords(written.plan.kept)
        if (written.wrote.isEmpty()) return listOfNotNull("Already up to date at ${SitePublish.shownAt(state)}.", kept, written.failed).joinToString(" ")
        DiagnosticLog.event("the site: a guide published (${page.length / 1024} KB; ${written.wrote.size} file(s) written)")
        return listOfNotNull("Published “$title” at ${SitePublish.shownAt(state)}. It shows there in a minute or two.", kept, written.failed).joinToString(" ")
    }

    private suspend fun takeDownNow(): String {
        val placeholder = SitePublish.PLACEHOLDER.encodeToByteArray()
        val written = write(mapOf(SitePublish.PAGE to placeholder), emptyMap(), message = { SitePublish.TAKE_DOWN })
        if (written.plan.pageRefused) {
            // Someone else's page stands there: it is left, and the app's guide is no longer up.
            save(state.copy(deck = "", title = ""))
            return "index.html in the repository was not written by the app, or was changed since: it was left as it is."
        }
        written.refused?.let { return it }
        save(
            state.copy(
                deck = "", title = "", publishedAt = System.currentTimeMillis(), bookAt = 0,
                pageHash = Sha256.hex(SitePublish.PLACEHOLDER), written = state.written + written.blobs,
            ),
        )
        return "Taken down: ${SitePublish.shownAt(state)} shows the placeholder in a minute or two."
    }

    /** The site's icons as the app keeps them ([SitePublish.resource]), by their published names. */
    private suspend fun icons(): Map<String, ByteArray> =
        SitePublish.ICONS.associateWith { Res.readBytes(SitePublish.resource(it)) }

    /** What a write did: what it wrote, the blobs to remember, why nothing went up, or why an icon could not. */
    private class Written(val plan: SitePublish.Plan, val wrote: List<String>, val blobs: Map<String, String>, val refused: String?, val failed: String?)

    /**
     * Writes [files] (of [SitePublish.FILES] only, the page first) by [SitePublish.plan]: each over the blob there, or new;
     * one already as it would be written is left. A page that is not the app's and was not in [replace] stops everything.
     */
    private suspend fun write(files: Map<String, ByteArray>, replace: Map<String, String>, message: (String) -> String): Written {
        val none = SitePublish.Plan(emptyList(), emptyList(), emptyList())
        problem?.let { return Written(none, emptyList(), emptyMap(), it, null) }
        val token = SecretStore.get(SitePublish.TOKEN) ?: return Written(none, emptyList(), emptyMap(), "Save a token first (Settings › Your site).", null)
        val s = state
        val http: HttpClient = HttpClientFactory.create()
        try {
            fun HttpRequestBuilder.signed() = SitePublish.headers(token).forEach { (k, v) -> header(k, v) }
            val (there, failed) = listing(http, token, s)
            if (there == null) return Written(none, emptyList(), emptyMap(), failed, null)
            val mine = files.mapValues { blob(it.value) }
            val plan = SitePublish.plan(s, there, mine, replace)
            if (plan.pageRefused) return Written(plan, emptyList(), emptyMap(), SitePublish.PAGE_NOT_OURS, null)
            val blobs = LinkedHashMap<String, String>()
            plan.same.forEach { blobs[it] = mine.getValue(it) }
            val wrote = ArrayList<String>()
            var iconFailed: String? = null
            for (path in plan.write) {
                val body = SitePublish.putBody(message(path), files.getValue(path), s.branch, there[path]).toString()
                val put = http.put(SitePublish.putUrl(s.repo, path)) {
                    signed()
                    setBody(TextContent(body, ContentType.Application.Json))
                }
                if (put.status.value !in 200..201) {
                    val why = SitePublish.failure(put.status.value, put.bodyAsText(), s)
                    // The page is the point: without it nothing went up. An icon that fails is said after the page.
                    if (path == SitePublish.PAGE) return Written(plan, wrote, blobs, why, null)
                    iconFailed = "$path could not be written: $why"
                    break
                }
                blobs[path] = SitePublish.writtenSha(put.bodyAsText()) ?: mine.getValue(path)
                wrote += path
            }
            // The site's own address, once: its CNAME, so the person is told where to look.
            if (wrote.isNotEmpty() && s.address.isBlank()) {
                val cname = http.get(SitePublish.contentsUrl(s.repo, "CNAME", s.branch)) { signed() }
                if (cname.status.value == 200) {
                    SitePublish.addressFrom(SitePublish.textIn(cname.bodyAsText())).takeIf { it.isNotEmpty() }?.let { save(state.copy(address = it)) }
                }
            }
            return Written(plan, wrote, blobs, null, iconFailed)
        } finally {
            http.close()
        }
    }

    /** The repository's blobs of [SitePublish.FILES] on its branch (none in an empty repository), or why they could not be read. */
    private suspend fun listing(http: HttpClient, token: String, s: SiteState): Pair<Map<String, String>?, String?> {
        val there = http.get(SitePublish.rootUrl(s.repo, s.branch)) { SitePublish.headers(token).forEach { (k, v) -> header(k, v) } }
        return when (there.status.value) {
            200 -> SitePublish.shasIn(there.bodyAsText()) to null
            404 -> emptyMap<String, String>() to null
            else -> null to SitePublish.failure(there.status.value, there.bodyAsText(), s)
        }
    }

    companion object {
        /** [bytes]'s blob as git names it (SHA-1 of `blob <size>`, a zero byte and the bytes): what GitHub says a file in it is. */
        fun blob(bytes: ByteArray): String {
            val md = MessageDigest.getInstance("SHA-1")
            md.update("blob ${bytes.size}".encodeToByteArray())
            md.update(0)
            md.update(bytes)
            return md.digest().joinToString("") { "%02x".format(it) }
        }
    }
}
