package com.kaiharimoto.neue.site

import com.kaiharimoto.mastertool.core.files.writeWhole
import java.security.MessageDigest
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReview
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.site.SiteHead
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.mastertool.core.site.SiteState
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.guideHtmlDeck
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.FileToChange
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.UnreadableFile
import com.kaiharimoto.neue.res.Res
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
import java.io.File

/**
 * The person's guide on their own site (kai, 2026-12; [SitePublish]): one guide at a time, put up, updated and taken down
 * **only by the person's click** — the Publish dialog's yes, Settings › Your site's Update and Take down. Nothing here runs
 * by itself, and nothing in Ai's code reaches it (`SiteLawTest`).
 */
class SitePublisher(private val h: NeueHolders) {
    private val file = File(Platform.dataDir, SitePublish.STATE)

    /** What is kept, or null while it is there and cannot be read: what is up is not known then, and never written over (B430). */
    private fun kept(): SiteState? = try {
        SitePublish.read(FileToChange.read(file, SitePublish.STATE, { it }, tries = 1))
    } catch (e: UnreadableFile) {
        null
    }

    /** Whether what is kept could not be read yet, so that nothing is known of what is up. */
    var unread by mutableStateOf(false)
        private set

    var state by mutableStateOf(kept() ?: SiteState().also { unread = true })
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

    /** What the site is reached by; a test puts its own. */
    internal var client: () -> HttpClient = { HttpClientFactory.create() }

    /** The decks deleted since the app opened: a guide of one never stays up, one on its way up when it was deleted too. */
    private val gone = mutableSetOf<String>()

    /** Why nothing can be published yet, in words, or null when the site is set up. */
    val problem: String?
        get() = if (unread) UNREAD else SitePublish.repoProblem(state.repo) ?: SitePublish.branchProblem(state.branch)
            ?: if (!hasToken) "Save a token for the repository first (Settings › Your site)." else null

    val ready: Boolean get() = problem == null

    /** Whether what is kept is known, asked again when it was not; [said] says so when it still is not. */
    private fun known(): Boolean {
        if (!unread) return true
        val s = kept() ?: run { said = UNREAD; return false }
        state = s
        unread = false
        return true
    }

    private fun save(s: SiteState) {
        state = s
        val text = SitePublish.write(s)
        runCatching { file.writeWhole(text) }
            .onFailure { DiagnosticLog.event("the site's state could not be written: ${it.javaClass.simpleName}") }
    }

    /** The repository and branch, as typed. A different repository forgets what was up on the last one. */
    fun setRepo(typed: String, branch: String) {
        val repo = SitePublish.repoOf(typed)
        val b = branch.trim().ifBlank { "main" }
        if (!known()) {
            h.neue.note = Note(UNREAD, lastsMs = 10_000)
            return
        }
        if (repo == state.repo && b == state.branch) return
        save(if (repo == state.repo) state.copy(branch = b) else SiteState(repo = repo, branch = b))
    }

    /** The token kept with the app's secrets, none taken away. Whether it was: why not is said, and the one before it works still (B1012). */
    fun setToken(token: String): Boolean {
        val t = token.trim()
        val why = if (t.isEmpty()) SecretStore.drop(SitePublish.TOKEN) else SecretStore.keep(SitePublish.TOKEN, t)
        if (why == null) hasToken = t.isNotEmpty() else h.neue.note = Note(why, lastsMs = 10_000)
        return why == null
    }

    /**
     * The files in the repository that this app did not write and Publish would replace ([SitePublish.foreign]), read as the
     * Publish dialog opens; null while it is being read. Publish waits for it, so the person sees the names before saying yes.
     */
    var foreign by mutableStateOf<List<String>?>(null)
        private set

    /** Why the repository could not be read for [foreign], in words, or null. */
    var foreignProblem by mutableStateOf<String?>(null)
        private set

    /** Reads the repository's copies of the files Publish writes, and names those this app did not write. */
    suspend fun checkForeign() {
        known()
        foreign = null
        foreignProblem = null
        if (problem != null) {
            foreign = emptyList()
            return
        }
        val token = SecretStore.get(SitePublish.TOKEN) ?: run { foreign = emptyList(); return }
        val s = state
        // The mark's files are written only when the app's differ from those last written ([putMark]); the page always.
        val mark = SiteHead.ASSETS.map { it to siteFile(it) }
        val markHash = Sha256.hex(mark.joinToString("\n") { (name, bytes) -> name + " " + Sha256.hex(bytes) })
        val names = listOf(SitePublish.PAGE) + if (markHash != s.assetsHash) SiteHead.ASSETS else emptyList()
        val ours = mark.associate { (name, bytes) -> name to blobSha(bytes) }
        val http = client()
        try {
            val there = names.associateWith { name ->
                val r = http.get(SitePublish.contentsUrl(s.repo, name, s.branch)) { SitePublish.headers(token).forEach { (k, v) -> header(k, v) } }
                when (r.status.value) {
                    200 -> SitePublish.shaIn(r.bodyAsText())
                    404 -> null
                    else -> {
                        foreignProblem = SitePublish.failure(r.status.value, r.bodyAsText(), s)
                        null
                    }
                }
            }
            foreign = SitePublish.foreign(names, there, s, ours)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            foreignProblem = "The repository could not be read: ${e.message ?: e.javaClass.simpleName}"
            foreign = emptyList()
        } finally {
            http.close()
        }
    }

    /** Whether the guide that is up has been changed since it went up: what Update is for. Read by [refresh]. */
    var behind by mutableStateOf(false)
        private set

    /** [deckId]'s guide as stored, or null when it has none; read off the frame thread (a book may be a megabyte). */
    suspend fun book(deckId: String): GuideBook? = withContext(Dispatchers.IO) { GuideBook.read(h.ai.files.read(GuideBook.path(deckId))) }

    /** Advisory only. Review evidence never enters the page, upload body or site settings. */
    suspend fun reviewSummary(deckId: String, book: GuideBook): String? = withContext(Dispatchers.IO) {
        val path = BookNotes.path(deckId)
        val raw = h.ai.files.read(path)
        if (raw == null && !h.ai.files.file(path).exists()) return@withContext null
        val notes = BookNotes.read(raw)
        if (raw == null || !notes.reviewStorageReadable || notes.unreadReviews.isNotEmpty() || notes.unread.isNotEmpty()) {
            return@withContext "Some review records could not be checked."
        }
        if (notes.reviewScope.isBlank() && notes.reviews.isEmpty()) return@withContext null
        val deck = h.deps.deckRepository.byId(deckId)?.entry?.deck ?: return@withContext "Check the saved deck before publishing."
        val hash = h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId))?.takeIf { it.isNotBlank() }?.let(ReaderGuide::hashOf)
        val items = GuideReview.scan(book, notes, Ledger.fingerprint(deck, h.builder.index::byId), deck, hash)
        val pending = items.count { !it.complete }
        if (pending == 0) "Review record complete when this dialog opened. Recheck after a sync or edit."
        else "Review Center · $pending open, including " + items.count { it.stale } + " changed since review."
    }

    /** Reads again whether the guide that is up has changed since: Settings calls it as it opens. */
    suspend fun refresh() {
        if (unread && known() && working == null) downIfGone()
        val s = state
        orphan = s.deck.isNotBlank() && h.deps.deckRepository.byId(s.deck) == null
        behind = s.deck.isNotBlank() && SitePublish.behind(s, book(s.deck)?.updatedAt ?: 0)
    }

    /** The person's yes: [deckId]'s guide goes up as it is now, in place of whatever was there. */
    fun publish(deckId: String) {
        if (working != null) return
        if (!known()) {
            h.neue.note = Note(UNREAD, lastsMs = 10_000)
            return
        }
        // A deck that came back (from a backup, or another device) goes up as any other: this click is the later word.
        gone -= deckId
        goneElsewhere -= deckId
        run("Publishing…") { publishNow(deckId) }
    }

    /** The person's Take down: the placeholder goes back up. */
    fun takeDown() = run("Taking it down…") { takeDownNow() }

    /**
     * The deck [id] was deleted: a guide of it that is up comes down (the review of the site's plan), since the person can no
     * longer reach it to take it down.
     */
    fun forgetDeck(id: String) {
        gone += id
        known()
        if (asking == id) asking = null
        // Whatever is under way is let finish: it may be this very guide going up.
        if (working == null) downIfGone()
    }

    /** Whether the guide that is up is of a deck this device no longer has. Read by [refresh]. */
    var orphan by mutableStateOf(false)
        private set

    /** The decks another device deleted, as sync brought it: said once, since [orphan] says it in Settings from then on. */
    private val goneElsewhere = mutableSetOf<String>()

    /**
     * The deck [id] was deleted on another device, and that arrived here (B678). What is up stays up: nobody at this device
     * asked for it to come down. The person is told, with where to take it down.
     */
    fun deletedElsewhere(id: String) {
        goneElsewhere += id
        known()
        if (asking == id) asking = null
        if (working == null) tellOrphan()
    }

    private fun tellOrphan() {
        val id = state.deck
        if (id.isBlank() || !goneElsewhere.remove(id)) return
        orphan = true
        val words = "“${state.title}” is still up on your site, though its deck was deleted on another device. Take it down in Settings › Your site if you want it gone."
        said = words
        h.neue.note = Note(words, lastsMs = 12_000)
    }

    /**
     * The guide that is up taken down when its deck is gone. Where it cannot be (no token, no network), the person is told, and
     * Settings › Your site keeps its Take down: what is still up is never forgotten (B426).
     */
    private fun downIfGone() {
        val deck = state.deck
        if (deck.isBlank() || deck !in gone) return
        scope.launch {
            // One that came back since, from a backup or another device, keeps its guide.
            if (h.deps.deckRepository.byId(deck) != null) gone -= deck
            else if (working == null && state.deck == deck) takeDownGone()
        }
    }

    private fun takeDownGone() {
        val title = state.title
        val stillUp = "“$title” is still up on your site, though its deck is gone. Take it down in Settings › Your site."
        problem?.let {
            said = "$stillUp $it"
            h.neue.note = Note("$stillUp $it", lastsMs = 12_000)
            return
        }
        run("Taking it down…", failed = stillUp) { takeDownNow() }
    }

    /** [failed] is said first when, once it is over, the guide of a deck that is gone is still up. */
    private fun run(what: String, failed: String? = null, body: suspend () -> String) {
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
            val out = if (failed != null && state.deck in gone) "$failed $words" else words
            said = out
            h.neue.note = Note(out, lastsMs = if (out == words) 6_000 else 12_000)
            refresh()
            // Deleted while its guide went up; one that would not come down is not tried again by itself.
            if (failed == null) downIfGone()
            if (working == null) tellOrphan()
        }
    }

    private suspend fun publishNow(deckId: String): String {
        val stored = h.deps.deckRepository.byId(deckId) ?: return "That deck is gone."
        val book = book(deckId)?.withIds() ?: return "That deck has no guide yet."
        // The deck's own list from the library, so the page never depends on what the builder has open.
        val shared = SitePublish.bookFor(book)
        val list = guideHtmlDeck(h, deckId, shared, saved = stored)
        val title = book.title.ifBlank { stored.entry.name }
        // The site's own address first, so the head can name its picture absolutely (a previewer needs that).
        learnAddress()
        // The head a link previewer reads, and Ai's mark as the page's icon (NEUE-UI §17).
        val page = SiteHead.into(
            AiDocs.bookHtml(h, shared, list.main, SitePublish.NOTES, list.extra, list.side, fit = list.fit),
            title,
            SiteHead.description(title, stored.entry.name),
            state.address,
        )
        val hash = Sha256.hex(page)
        val now = System.currentTimeMillis()
        if (hash == state.pageHash && state.deck == deckId) {
            putMark()?.let { return it }
            save(state.copy(bookAt = book.updatedAt))
            return "Already up to date at ${SitePublish.shownAt(state)}."
        }
        // Written down as it is sent, no sooner: an answer that is lost, or an error after the page was taken, leaves a guide that
        // may be up, and what may be up must be there to be taken down. A plain refusal means nothing changed, and so does a
        // network that was not there to ask: what was up still is, and is still the one named.
        val was = state
        upload(page.encodeToByteArray(), SitePublish.message(title)) {
            save(state.copy(deck = deckId, title = title, pageHash = ""))
        }?.let { refused ->
            save(state.copy(deck = was.deck, title = was.title, pageHash = was.pageHash))
            return refused
        }
        save(state.copy(publishedAt = now, bookAt = book.updatedAt, pageHash = hash))
        putMark()?.let { return "“$title” is up at ${SitePublish.shownAt(state)}, but its icon is not: $it" }
        DiagnosticLog.event("the site: a guide published (${page.length / 1024} KB)")
        return "Published “$title” at ${SitePublish.shownAt(state)}. It shows there in a minute or two."
    }

    private suspend fun takeDownNow(): String {
        // The placeholder wears the mark too, so the address keeps its icon while no guide is up.
        val page = SiteHead.into(SitePublish.PLACEHOLDER, "Guide", SiteHead.description("Guide", ""), state.address)
        upload(page.encodeToByteArray(), SitePublish.TAKE_DOWN)?.let { return it }
        save(state.copy(deck = "", title = "", publishedAt = System.currentTimeMillis(), bookAt = 0, pageHash = Sha256.hex(page)))
        putMark()?.let { return "The guide is taken down at ${SitePublish.shownAt(state)}, but the icon could not be written: $it" }
        return "Taken down: ${SitePublish.shownAt(state)} shows the placeholder in a minute or two. The icon files stay, so the address keeps its icon."
    }

    /**
     * The outside mark's files beside the page (NEUE-UI §17: the favicon, the touch icon, the previewer's picture), written by
     * the same click as the page and only when they differ from the ones last written. The problem in words, or null.
     */
    private suspend fun putMark(): String? {
        val files = SiteHead.ASSETS.map { it to siteFile(it) }
        val hash = Sha256.hex(files.joinToString("\n") { (name, bytes) -> name + " " + Sha256.hex(bytes) })
        if (hash == state.assetsHash) return null
        files.forEach { (name, bytes) -> upload(bytes, "The guide's icon: $name", name)?.let { return it } }
        save(state.copy(assetsHash = hash))
        return null
    }

    /** The site's own address from the repository's `CNAME`, once, when it is not known yet; quiet when it cannot be read. */
    private suspend fun learnAddress() {
        if (state.address.isNotBlank() || problem != null) return
        val token = SecretStore.get(SitePublish.TOKEN) ?: return
        val s = state
        val http = client()
        try {
            val cname = http.get(SitePublish.contentsUrl(s.repo, "CNAME", s.branch)) { SitePublish.headers(token).forEach { (k, v) -> header(k, v) } }
            if (cname.status.value == 200) {
                SitePublish.addressFrom(SitePublish.textIn(cname.bodyAsText())).takeIf { it.isNotEmpty() }?.let { save(state.copy(address = it)) }
            }
        } catch (_: Exception) {
            // The address is a nicety for the previewer's picture; the publish goes on without it.
        } finally {
            http.close()
        }
    }

    /**
     * Writes [page] to the repository's [path] (`index.html`), over the one there; the problem in words, or null. [sending] is
     * told as the file goes out: from then on it may be there, whatever the answer.
     */
    private suspend fun upload(page: ByteArray, message: String, path: String = SitePublish.PAGE, sending: () -> Unit = {}): String? {
        problem?.let { return it }
        val token = SecretStore.get(SitePublish.TOKEN) ?: return "Save a token first (Settings › Your site)."
        val s = state
        val http = client()
        try {
            fun HttpRequestBuilder.signed() = SitePublish.headers(token).forEach { (k, v) -> header(k, v) }
            val there = http.get(SitePublish.contentsUrl(s.repo, path, s.branch)) { signed() }
            val sha = when (there.status.value) {
                200 -> SitePublish.shaIn(there.bodyAsText())
                404 -> null
                else -> return SitePublish.failure(there.status.value, there.bodyAsText(), s)
            }
            val body = SitePublish.putBody(message, page, s.branch, sha).toString()
            sending()
            val put = http.put(SitePublish.contentsUrl(s.repo, path)) {
                signed()
                setBody(TextContent(body, ContentType.Application.Json))
            }
            if (put.status.value !in 200..201) {
                val why = SitePublish.failure(put.status.value, put.bodyAsText(), s)
                // The server's own trouble says nothing of whether the file was taken; a refusal does.
                if (put.status.value >= 500) throw java.io.IOException(why)
                return why
            }
            // What was written, by git's own hash of it: a later file there with another is someone else's (Publish names it).
            save(state.copy(written = state.written + (path to blobSha(page))))
            // The site's own address, once: its CNAME, so the person is told where to look.
            if (s.address.isBlank()) {
                val cname = http.get(SitePublish.contentsUrl(s.repo, "CNAME", s.branch)) { signed() }
                if (cname.status.value == 200) {
                    SitePublish.addressFrom(SitePublish.textIn(cname.bodyAsText())).takeIf { it.isNotEmpty() }?.let { save(state.copy(address = it)) }
                }
            }
            return null
        } finally {
            http.close()
        }
    }
}

private const val UNREAD = "What is kept of your site is there but could not be read just now, so nothing was changed. Try again in a moment."

/** Git's blob hash of [bytes] (`git hash-object`): what GitHub calls a file's `sha`, so a file there can be told for the app's. */
internal fun blobSha(bytes: ByteArray): String {
    val md = MessageDigest.getInstance("SHA-1")
    md.update("blob ${bytes.size}\u0000".encodeToByteArray())
    md.update(bytes)
    return md.digest().joinToString("") { "%02x".format(it) }
}

/** One of the outside mark's files the site's publish writes beside the page ([SiteHead.ASSETS]), as the app carries it. */
suspend fun siteFile(name: String): ByteArray = Res.readBytes("files/site/$name")
