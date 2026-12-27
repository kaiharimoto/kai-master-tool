package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.library.StartingDeck
import com.kaiharimoto.neue.ai.forgetDeckLearning
import com.kaiharimoto.neue.ai.losesDeck
import com.kaiharimoto.neue.sync.KeptAside
import com.kaiharimoto.neue.versions.forgetVersions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext

/**
 * The deck [id] has been deleted, whichever way the person took: from the library, by Ai at their word, out of its web, or
 * with its web (B426: those last two left all of this behind). Everything kept for it goes with it, a guide of it on the
 * person's site comes down (only ever down, never up; `NEUE.md` §4φ), and the builder never stays on a deck that is gone,
 * where the next save would bring it back. Never cut short: the run of Ai's that deletes a deck may be the one that ends with it.
 */
suspend fun NeueHolders.deckGone(id: String): Unit = withContext(NonCancellable) {
    // Before any file of it goes, what would write one again: the study of a course for it, its exam, a run of its playbook (B342).
    ai.losesDeck(id)
    // The builder next, before anything here is waited for: Auto save would bring the deck back.
    if (neue.prefs.defaultDeckId == id || id in neue.prefs.covers) {
        neue.update { it.copy(defaultDeckId = it.defaultDeckId?.takeIf { d -> d != id }, covers = it.covers - id) }
    }
    // Never kept first: that would write the deleted deck again. Nor is the builder left empty while there is one to open.
    if (builder.deckId == id) {
        builder.gone(StartingDeck.pick(deps.deckRepository.all().map { it.entry }, neue.prefs.defaultDeckId))
    }
    builder.goneBehind(id)
    ai.courses.deckGone(id)
    if (playbookSeriesStarted) playbookSeries.deckGone(id)
    swarmLoses(id)
    // Everything Ai learned about the deck goes with it: one list (W.1a, DeckLearning).
    ai.forgetDeckLearning(id)
    // Its Shootout trials too (1.1.2), and its goldfish's targets and results (Phase D step 4).
    shootout.forgetDeck(id)
    effects.forgetDeck(id)
    if (mapperStarted) mapper.forgetDeck(id)
    // And its versions (Phase G, G.8).
    forgetVersions(id)
    // And what sync put aside of any of it (B900): a deck's files are named by its id, or lie in a folder that is.
    withContext(Dispatchers.IO) { KeptAside.forget(id) }
    site.forgetDeck(id)
    decksReload++
}

/**
 * Heavy Swarm studies the deck [id] no more (B1320). Asked of it where it runs or ever has: a campaign it left running is taken
 * up as it is switched on, and with none it is not built.
 */
suspend fun NeueHolders.swarmLoses(id: String) {
    if (swarmStarted || withContext(Dispatchers.IO) { ai.files.file(SwarmPaths.ROOT).isDirectory }) swarm.campaigns.deckGone(id)
}
