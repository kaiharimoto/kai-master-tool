package com.kaiharimoto.neue.present

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.pictureCards
import com.kaiharimoto.mastertool.core.present.pictureNames
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.deliverFile
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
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

    suspend fun book(id: String?): GuideBook? {
        if (id.isNullOrBlank()) return null
        return withContext(Dispatchers.IO) { GuideBook.read(h.ai.files.read(GuideBook.path(id)))?.withIds() }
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
        val pins = mutableMapOf<Int, String>()
        val ids = p.pictureCards()
        val index = h.builder.index
        val existing = withContext(Dispatchers.IO) {
            p.cardMedia.filter { (id, key) ->
                id in ids && PresentFiles.validMedia(key) && File(present.mediaDir, key).isFile
            }
        }
        for ((i, id) in ids.withIndex()) {
            currentCoroutineContext().ensureActive()
            val key = existing[id]
            if (key != null) {
                pins[id] = key
                continue
            }
            progress("Card ${i + 1} of ${ids.size}")
            val card = index.byId(CardId(id)) ?: continue
            val choice = p.deck?.arts?.get(id)
            val file = if (choice != null && choice < 0) {
                h.customArt.files(id).getOrNull(-choice - 1)
            } else {
                val selected = h.customArt.drawn(card, choice)
                h.art.fileFor(selected.id.value) ?: h.art.ensure(selected)
            } ?: continue
            val data = withContext(Dispatchers.IO) { file.takeIf { it.isFile && it.length() in 1..16_777_216L }?.readBytes() }
                ?: continue
            pins[id] = present.putMedia(data, file.extension)
        }
        return p.copy(cardMedia = pins)
    }

    /** The entire plan is checked before a media file or a document is installed. */
    suspend fun fromFile(bytes: ByteArray, progress: (String) -> Unit = {}): Presentation {
        val input = withContext(Dispatchers.IO) { ProfileArchive.read(bytes) }
        val id = present.newId()
        val now = h.deps.now()
        val keys = input.keys()
        val doc = if (input.plan != null) {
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
        if (missing > 0) h.neue.note = Note("$missing prints are still online. Use Check to attach them before recording.")
    }

    fun importFile() = task("Reading profile") {
        val picked = Platform.pick("Open a profile or travel copy", setOf("json", "zip", ProfileArchive.EXT)) ?: return@task
        val doc = fromFile(picked.bytes) { present.progress = it }
        openNew(doc)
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

    fun outline(p: Presentation) = task("Preparing a starting outline") {
        val data = requireNotNull(live(p)) { "An assistant outline needs a saved deck. Save or sync the deck first." }
        val camera = p.webcam.preset.takeIf { p.webcam.enabled } ?: ProfileInputs.OFF
        val bytes = withContext(Dispatchers.Default) {
            ProfilePlan.write(GuideProfile.outline(data, p.name, p.creator, p.theme, camera,
                chapterIds = data.chapters.keys.toList())).encodeToByteArray()
        }
        save("${safeName(p.name)}.profile.json", "application/json", bytes)
    }

    suspend fun missing(p: Presentation): Set<String> = withContext(Dispatchers.IO) {
        p.pictureNames().filterNot { PresentFiles.validMedia(it) && File(present.mediaDir, it).isFile }.toSet()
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
