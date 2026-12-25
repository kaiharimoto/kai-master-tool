package com.kaiharimoto.mastertool.ui

import io.ktor.client.HttpClient
import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import com.kaiharimoto.mastertool.ui.update.AppUpdater
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers

/** A deck file chosen by the user, as returned by the platform picker. */
data class ImportedFile(val name: String, val content: String)

/**
 * Platform file access.
 *
 * An interface rather than expect/actual so `:ui` stays free of platform source
 * sets: Android supplies an implementation backed by the Storage Access
 * Framework, desktop one backed by a file dialog.
 */
interface DeckFileAccess {
    /** Opens a picker. Returns null when the user cancels. */
    suspend fun importDeck(): ImportedFile?

    /** Writes [content] out, letting the user choose where, and says how it went. */
    suspend fun exportDeck(suggestedName: String, content: String): Exported

    /** Hands the file to the platform share sheet, where one exists. */
    suspend fun shareDeck(suggestedName: String, content: String)
}

/** How an export ended (B513): one that failed was told apart from one put away by nobody, so nothing was said of either. */
sealed interface Exported {
    data object Written : Exported

    /** The dialog was closed, and there is nothing to say. */
    data object PutAway : Exported

    /** [why] in words, as far as the system says it. */
    data class Failed(val why: String?) : Exported

    /** What is said of [name]; null when the person put the dialog away. */
    fun words(name: String): String? = when (this) {
        Written -> "Exported $name"
        PutAway -> null
        is Failed -> "$name could not be saved" + (why?.let { ": $it" } ?: "")
    }
}

/**
 * Everything the UI needs, assembled by each platform's entry point.
 *
 * Hand-rolled rather than reached for via a DI framework: the graph is four
 * objects deep and an explicit constructor is easier to follow than annotations.
 */
class AppDependencies(
    val cardRepository: CardRepository,
    val deckRepository: DeckRepository,
    val preferencesRepository: PreferencesRepository,
    val fileAccess: DeckFileAccess,
    val updateChecker: UpdateChecker,
    val updater: AppUpdater,
    val newDeckId: () -> String,
    val now: () -> Long,
    /** How far the person's own clock is ahead of UTC at a moment, in milliseconds, summer time and all. */
    val offsetAt: (Long) -> Long,
    /**
     * Where CPU-bound work runs.
     *
     * Searching scores every card in the pool, which is far too much to do on
     * the frame thread — and the scope the UI hands to its state holders is the
     * composition's, so anything launched there lands on the main dispatcher
     * unless it says otherwise.
     */
    val computeDispatcher: CoroutineDispatcher = Dispatchers.Default,
    /**
     * Directory for the card-art disk cache, or null to run memory-only.
     *
     * Card art has to survive a cold start without a network — the app's whole
     * premise is working at a venue with no signal, and a memory-only cache
     * quietly re-fetched every image on every launch.
     */
    val imageCacheDir: String? = null,
    /**
     * The HTTP client Ai's own web tools read pages with (its search, a page it fetches, rulings): the app's own where none is
     * given (a page Ai chose is then read by one that also checks where its name leads), a test's offline one in tests, so nothing a test drives reaches the network. A live search inside a scripted study
     * held StudyCrewProofTest past its 30 s on a CI runner (build-app 48009823802) while it took 1.8 s here.
     */
    val webClient: (() -> HttpClient)? = null,
) {
    /** The person's own calendar day at [at], `2026-12-25` (B142: it was UTC's, a day out for hours at every edge of a day). */
    fun day(at: Long = now()): String = IsoDate.of((at + offsetAt(at)).floorDiv(86_400_000L))
}
