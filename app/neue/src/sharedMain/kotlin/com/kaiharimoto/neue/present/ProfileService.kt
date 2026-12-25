package com.kaiharimoto.neue.present

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmBook
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileBrief
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.pictureCards
import com.kaiharimoto.mastertool.core.present.pictureNames
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.deliverFile
import com.kaiharimoto.neue.platform.decodePicture
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.withContext

/** One local path for the editor, import and assistant. No call to a language model or sharing service. */
internal class ProfileService(private val h: NeueHolders) {
    private val present get() = h.present

    suspend fun saved(deckId: String): ProfileInputs? {
        val stored = h.deps.deckRepository.byId(deckId) ?: return null
        val prefs = h.neue.prefs
        val deck = stored.entry.deck
        val ids = (deck.main + deck.extra + deck.side).map { it.value }.toSet()
        val snapshot = PresentEdits.snapshot(
            deck, DeckGroupsCodec.read(stored.extended).groups, stored.entry.name, stored.entry.id,
            prefs.groupArrangement, prefs.arts.filterKeys { it in ids },
            GroupMarkers.palettes.indexOfFirst { it.id == prefs.groupPalette }.coerceAtLeast(0), h.deps.now(),
        )
        return sources(snapshot)
    }

    /** The guide a profile is made from: it is for other people, so what a campaign wrote for its owner alone is not in it. */
    suspend fun book(id: String?): GuideBook? {
        if (id.isNullOrBlank()) return null
        return withContext(Dispatchers.IO) { GuideBook.read(h.ai.files.read(GuideBook.path(id)))?.let { SwarmBook.shared(it).withIds() } }
    }

    suspend fun sources(snapshot: DeckSnapshot): ProfileInputs = sources(snapshot, book(snapshot.deckId))

    suspend fun sources(snapshot: DeckSnapshot, guide: GuideBook?): ProfileInputs {
        val index = h.builder.index
        return withContext(Dispatchers.Default) {
            ProfileInputs(snapshot, guide) { index.byId(CardId(it)) }
        }
    }

    suspend fun live(p: Presentation): ProfileInputs? = p.deck?.deckId?.let { saved(it) }

    /** Missing art stays visible in Check. Never replace a missing print with someone else's print. */
    suspend fun attach(p: Presentation, progress: (String) -> Unit = {}): Presentation {
        val ids = p.pictureCards()
        val index = h.builder.index
        val pins = withContext(Dispatchers.IO) {
            p.cardMedia.filter { (id, key) -> id in ids && PresentFiles.intact(present.mediaDir, key) }.toMutableMap()
        }
        suspend fun pin(id: Int, file: File?): Boolean {
            if (file == null) return false
            val bytes = withContext(Dispatchers.IO) { file.takeIf { it.isFile && it.length() in 1..16_777_216L }?.readBytes() }
                ?: return false
            pins[id] = present.putMedia(bytes, file.extension)
            return true
        }
        val pending = (ids - pins.keys).mapNotNull { id ->
            currentCoroutineContext().ensureActive()
            val card = index.byId(CardId(id)) ?: return@mapNotNull null
            val choice = p.deck?.arts?.get(id)
            if (choice != null && choice < 0) {
                pin(id, h.customArt.files(id).getOrNull(-choice - 1))
                return@mapNotNull null
            }
            val print = h.customArt.drawn(card, choice)
            val path = h.art.fileFor(print.id.value) ?: File(h.art.dir, "${print.id.value}.jpg")
            if (pin(id, path)) null else id to print
        }.toMap().toMutableMap()
        // Use the existing paced queue (including its in-flight de-duplication), not one network
        // timeout per card. Work offline immediately when the player disabled HD downloads.
        if (pending.isNotEmpty() && h.art.enabled) {
            h.art.want(pending.values)
            withTimeoutOrNull(12_000L) {
                // not ambient: a user-requested export waits up to 12 seconds for missing prints, even after focus changes.
                while (pending.isNotEmpty() && h.art.enabled && h.art.problem == null) {
                    progress("Attaching pictures    ${pins.size} of ${ids.size}")
                    delay(160)
                    for ((id, print) in pending.toList()) {
                        if (pin(id, h.art.fileFor(print.id.value))) pending.remove(id)
                    }
                }
            }
        }
        return p.copy(cardMedia = pins.toMap())
    }

    /** The entire plan is checked before a media file or a document is installed. */
    suspend fun fromFile(bytes: ByteArray, progress: (String) -> Unit = {}): Presentation {
        val input = withContext(Dispatchers.IO) { ProfileArchive.read(bytes) }
        val id = present.newId()
        val now = h.deps.now()
        val keys = input.keys()
        val doc = if (input.plan != null) {
            input.plan.requireEvidence()
            val data = requireNotNull(saved(input.plan.deckId)) { "Sync the original deck first, or open a travel copy instead." }
            withContext(Dispatchers.Default) { data.compile(input.plan, id, now, keys) }
        } else {
            requireNotNull(input.document).copy(id = id, createdAt = now, updatedAt = now)
        }
        for ((key, data) in input.assets) {
            val stored = present.putMedia(data, key.substringAfterLast('.'))
            check(keys[key] == stored) { "A picture did not match its file name." }
        }
        return if (input.plan != null) attach(doc, progress) else doc
    }

    fun openNew(p: Presentation, withAi: Boolean = false) {
        present.create(p)
        present.flushNow()
        if (present.saveProblem != null) return
        h.neue.update { it.copy(present = it.present.copy(open = p.id)) }
        present.creating = false
        if (withAi) present.briefing = true
        val missing = p.pictureCards().size - p.cardMedia.size
        if (missing > 0) h.neue.note = Note("$missing prints are missing. Use Check to attach them before recording.")
    }

    fun importFile() = task("Reading profile") {
        val picked = Platform.pick("Open a profile or travel copy", setOf("json", "zip", ProfileArchive.EXT)) ?: return@task
        val doc = fromFile(picked.bytes) { present.progress = it }
        openNew(doc)
    }

    /** A Builder override belongs to the player. Only change this talk, after its
     * replacement is available and decoded. A failure keeps the original art attached. */
    fun usePrint(p: Presentation, id: Int) = task("Preparing card picture") {
        val next = attach(p.forDefaultPrint(id)) { present.progress = it }
        val key = next.cardMedia[id]
        check(key != null && withContext(Dispatchers.IO) {
            PresentFiles.intact(present.mediaDir, key) &&
                decodePicture(File(present.mediaDir, key).readBytes()) != null
        }) { "The default card picture is unavailable. Your custom picture is still in place." }
        check(present.open === p) { "The presentation changed. Check the pictures again." }
        present.commit(next, "Use default card picture")
        present.seal()
        present.flushNow()
        present.retryPictures()
    }

    fun repair(p: Presentation) = task("Attaching card pictures") {
        val pinned = attach(p) { present.progress = it }
        check(present.open === p) { "The slides changed. Attach pictures again." }
        present.commit(pinned, "Attach card pictures")
        present.flushNow()
        present.retryPictures()
        val missing = pinned.pictureCards().size - pinned.cardMedia.size
        if (missing != 0) error("$missing card pictures are unavailable. Check the HD art library and try again.")
    }

    fun travel(p: Presentation) = task("Packing a travel copy") {
        val portable = attach(p) { present.progress = it }
        val bytes = withContext(Dispatchers.IO) {
            ProfileArchive.pack(portable) { key -> File(present.mediaDir, key).readBytes() }
        }
        save("${safeName(p.name)}.${ProfileArchive.EXT}", "application/zip", bytes)
    }

    fun cues(p: Presentation) = task("Preparing speaker notes") {
        val bytes = withContext(Dispatchers.Default) { ProfileBrief.cues(p).encodeToByteArray() }
        save("${safeName(p.name)}.speaker.txt", "text/plain", bytes)
    }

    fun outline(p: Presentation, includeReference: Boolean = false) = task("Preparing a starting outline") {
        val data = requireNotNull(live(p)) { "An assistant outline needs a saved deck. Save or sync the deck first." }
        val camera = p.webcam.preset.takeIf { p.webcam.enabled }?.let {
            if (it == WebcamZone.CUSTOM) WebcamZone.BOTTOM_RIGHT else it
        } ?: ProfileInputs.OFF
        val bytes = withContext(Dispatchers.Default) {
            val draft = GuideProfile.outline(data, p.name, p.creator, p.theme, camera,
                chapterIds = data.chapters.keys.toList())
            (if (includeReference) ProfileBrief.prepare(data, draft) else ProfilePlan.write(draft)).encodeToByteArray()
        }
        val kind = if (includeReference) "brief" else "profile"
        save("${safeName(p.name)}.$kind.json", "application/json", bytes)
    }

    suspend fun missing(p: Presentation): Set<String> = withContext(Dispatchers.IO) {
        p.pictureNames().filterNot { PresentFiles.intact(present.mediaDir, it) }.toSet()
    }

    private suspend fun save(name: String, mime: String, bytes: ByteArray) {
        deliverFile(name, mime, bytes)?.let { h.neue.note = Note(it) }
    }

    fun task(title: String, block: suspend () -> Unit) {
        if (present.transfer != null) return
        present.progress = title
        present.transfer = present.launchTask {
            try {
                block()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                present.transferError = e.message ?: "The presentation could not be prepared."
            } finally {
                present.progress = null
                present.transfer = null
            }
        }
        present.transfer?.start()
    }

    companion object {
        fun safeName(name: String) = name.replace(Regex("[\\\\/:*?\"<>|]"), " ").trim().take(122).ifEmpty { "Presentation" }
    }
}

/** Keep all other embedded art. A negative choice is a player-supplied picture. */
internal fun Presentation.forDefaultPrint(id: Int): Presentation {
    val list = requireNotNull(deck)
    require((list.arts[id] ?: 0) < 0 && id in pictureCards()) { "Choose a custom card picture." }
    return copy(deck = list.copy(arts = list.arts - id), cardMedia = cardMedia - id)
}
