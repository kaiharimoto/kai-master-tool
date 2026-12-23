package com.kaiharimoto.neue.perf

import com.kaiharimoto.neue.NeueHolders

/**
 * What the app is doing now, as the memory guard, `desk_restart` and `desk_update` all ask it (`docs/PERFORMANCE.md` §1):
 * one list, so no path that ends the app can cut short what another path would have waited for. Read on the main thread.
 * Holders that were never opened are never built here (their `…Started`).
 *
 * The card art library's download is not on it: it resumes from the file it was on.
 */
fun NeueHolders.restartBlockers(): List<String> = buildList {
    val ai = ai
    if (ai.running) add("Ai is answering in the panel")
    runCatching { ai.crews.shown.toMap() }.getOrDefault(emptyMap()).forEach { (c, s) ->
        if (s.active.isNotEmpty()) add("swarm $c: ${s.active.size} task${if (s.active.size == 1) "" else "s"} at work")
    }
    if (swarmStarted) runCatching { swarm.units.size }.getOrDefault(0).takeIf { it > 0 }?.let { add("Heavy Swarm: $it unit${if (it == 1) "" else "s"} at work") }
    if (runCatching { ai.courses.running }.getOrDefault(false)) add("a course study")
    if (runCatching { ai.exams.running }.getOrDefault(false)) add("a course's exam")
    if (ai.hearing || ai.transcribing) add("the microphone is open")
    if (ai.talkMode) add("talk mode")
    if (ai.aloud) add("Ai is speaking aloud")
    if (ai.voiceDownload != null) add("the speech model is downloading")
    if (mapperStarted && mapper.busy) add("a Gameplay Mapper run")
    if (trainingStarted && training.running) add("the Mapper's training")
    if (shootoutStarted && shootout.thinking) add("a Shootout fit")
    if (duelStarted) {
        if (duel.role != null && duel.network.canLeave) add("a duel over the network")
        if (runCatching { duel.match.running }.getOrDefault(false)) add("an Ai vs Ai match")
    }
    if (runCatching { lounge.open }.getOrDefault(false)) add("the Lounge is open")
    if (seminars.recording) add("a seminar recording")
    if (presentStarted && (present.takes.recording != null || present.takes.rendering != null)) add("a take recording or rendering")
    if (runCatching { backups.working != null }.getOrDefault(false)) add("a backup")
    if (runCatching { sync.running }.getOrDefault(false)) add("a sync")
    if (updates.downloading) add("an update downloading")
    if (builder.dirty && !neue.prefs.autoSave) add("unsaved changes to the deck")
}
