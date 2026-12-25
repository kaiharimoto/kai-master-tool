package com.kaiharimoto.neue.start

import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.mastertool.core.offline.ArtCount
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.start.StartState
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.mastertool.core.start.StartSteps
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest

/*
 * The 2 GB of card pictures are asked about before they are fetched (kai, 2026-12-24: "ask before it downloads"). The setting
 * is on from the start, as it always was, so what tells a yes from a question nobody has answered is the setup's own step: while
 * that is still to be offered on this device nothing is fetched, and leaving it in any way but by its yes turns the setting off.
 * Whoever updates past the step, or answered it, goes on as before.
 */

/** Whether the setup's step about every card's picture is still to be answered on this device, with [count] of them here. */
fun artUnanswered(
    prefs: NeuePreferences,
    count: ArtCount = ArtCount.NONE,
    version: String = Platform.version,
    android: Boolean = Platform.os == DesktopOs.ANDROID,
): Boolean {
    // Of the other steps nothing matters here, so nothing is asked of what they are about.
    val state = StartState(
        hasDecks = false, syncOn = true, aiEnabled = false, aiConnected = false,
        artSettled = !prefs.hdArt || count.complete, rulesChosen = true,
    )
    return StartStep.ART in StartSteps.pending(version, prefs.start, state, android)
}

/** The step left with no yes to it, by Skip, Next, Later, Esc or Back: the pictures are not fetched. One already agreed to goes on. */
fun NeuePreferences.artPutOff(): NeuePreferences = if (artUnanswered(this)) copy(hdArt = false) else this

/** The step's yes. */
fun NeuePreferences.artAgreed(): NeuePreferences =
    copy(hdArt = true, start = start.copy(done = (start.done + StartStep.ART.id).distinct()))

/**
 * The library let run and held as the person's word and the network have it, for the app's lifetime. A phone's or tablet's
 * network is looked at again each half minute (touch swarm, rec 27); a desk's is never metered (`Platform.onUnmeteredNetwork`),
 * so it is looked at once: no wake-up every half minute for ever.
 */
suspend fun NeueHolders.followArt() {
    snapshotFlow { neue.ready && neue.prefs.hdArt && !artUnanswered(neue.prefs, art.count) }.collectLatest { agreed ->
        // not ambient: a phone's network looked at again each half minute, while the library waits for Wi-Fi
        while (true) {
            val free = Platform.onUnmeteredNetwork()
            neue.waitingForWifi = agreed && !free
            art.enable(agreed && free)
            if (!agreed || Platform.os != DesktopOs.ANDROID) break
            delay(30_000)
        }
    }
}
