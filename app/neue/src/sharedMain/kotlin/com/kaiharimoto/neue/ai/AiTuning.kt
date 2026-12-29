package com.kaiharimoto.neue.ai

import kotlinx.coroutines.currentCoroutineContext
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookReview
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.seminar.Seminars
import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.neue.platform.Platform

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import kotlinx.coroutines.withContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.GuideBudget
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.memory.ProfileCoverage
import com.kaiharimoto.mastertool.core.ai.report.GuideDoc
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.SessionQuestions
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.WriteBrief
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.world.Instruments
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.neue.world.WorldSnapshot
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.coroutines.launch
import java.io.File

// What Ai learns (phase 3), on [AiState]: Fine Tuning and Learn About You, the review of what they changed in memory,
// the reflection after a conversation, the guide and the reader's guide, and memory's folding and forgetting.

/**
 * The memory files as they stand, by path: what a review compares against. The skills Ai wrote are
 * in it too, so a skill written or patched in a session is shown at its end and Undo puts it back —
 * or deletes it, when it was not there before.
 */
internal fun AiState.reviewSnapshot(): Map<String, String?> = snapshot()

/** Whether a tool is asked by the panel's own teaching run, and not by a study, an agent of a swarm or Claude at the desk beside it. */
internal suspend fun AiState.inLesson(): Boolean = currentCoroutineContext().let { by ->
    tuneBefore != null && by[StudyRun] == null && by[CrewRun] == null && by[OperatorRun] == null
}

private fun AiState.snapshot(): Map<String, String?> {
    val paths = buildSet {
        add(MemoryKind.USER.file)
        add(MemoryKind.AGENT.file)
        // A playbook in words is drawn from its data, and what a run writes in that is kept as it is written ([AiState.tuneWrote]).
        files.memoryFiles().map { it.relativeTo(files.root).invariantSeparatorsPath }.filterNot { it.startsWith("${PlaybookPaths.DIR}/") }.forEach(::add)
        addAll(files.skillPaths())
        host.scope()?.path?.let(::add)
        // Every deck's book, not only the open one's: a review compares the same paths before and after, or Undo
        // takes a book that was not in the "before" for one that never existed and deletes it (1.0.98, the red team).
        files.file("guides").listFiles { f -> f.name.endsWith(".book.json") }?.forEach { add("guides/${it.name}") }
        h.builder.deckId?.let { add(GuideBook.path(it)) }
        session?.deckId?.let { add(GuideBook.path(it)) }
        // The Shootout rubric an interview writes (Phase S stage 3): reviewed like the guide.
        if (h.shootoutStarted) h.shootout.interviewing?.let { add(Shootouts.reviewPath(it)) }
    }
    // One that cannot be read is said so, never taken for one that is not there: Undo would delete it (B523).
    return paths.associateWith { path -> try { files.readToChange(path) } catch (e: UnreadableFile) { UNREAD } }
}

/** [path] was written since the person opened it, and what they typed cannot be laid beside that. */
class ChangedMeanwhile(path: String) :
    UnreadableFile(path, said = "$path was changed since you opened it, so yours was not written over that. Copy your words, open it again and put them in.")

/** What a snapshot holds for a file that could not be read when it was taken: no text any file has. */
private const val UNREAD = "\u0000unread"

/** [before] and [after] less the files either could not read: what changed in those is not known, so it is not listed. */
private fun bothRead(before: Map<String, String?>, after: Map<String, String?>): Pair<Map<String, String?>, Map<String, String?>> {
    val lost = (before.keys + after.keys).filterTo(HashSet()) { before[it] == UNREAD || after[it] == UNREAD }
    return (before - lost) to (after - lost)
}

/**
 * A memory file saved from the brain (1.0.98, the red team): the person's change, [loaded] to [text], made on what is
 * on disk now, so what Ai wrote meanwhile stays; and, while a Fine Tuning run is under review, made on its "before"
 * too, so the review lists Ai's changes alone and Undo never takes the person's back.
 */
fun AiState.saveByHand(path: String, loaded: String?, text: String) {
    val isMemory = path.endsWith(".md") && !Skills.isPath(path)
    val now = files.readToChange(path)
    // A skill is one piece of writing: two changes to it are not laid together, so the later one is stopped and said (B1314).
    if (!isMemory && now != null && now != loaded) throw ChangedMeanwhile(path)
    // What stands above the entries, as most of the voice does, is one piece of writing too.
    if (isMemory && now != null && setOf(above(loaded), above(now), above(text)).size == 3) throw ChangedMeanwhile(path)
    // One the person cleared is a line break and not nothing: sync takes a file with nothing in it for one a power cut left (B1265).
    files.write(path, (if (isMemory) laid(loaded, now, text) else text).ifEmpty { "\n" })
    notedByHand(path, loaded, text)
}

/** What a memory file says above its first entry. */
private fun above(text: String?): List<String> = AiMemory.parse(text.orEmpty()).preamble

/** The person's change, [loaded] to [text], made on [now]: its entries, and what stands above them where the person changed that. */
private fun laid(loaded: String?, now: String?, text: String): String {
    val next = MemoryReview.merge(loaded, now, text)
    if (now == loaded) return next
    val doc = AiMemory.parse(next)
    val over = if (now == null || above(text) != above(loaded)) above(text) else above(now)
    return if (over == doc.preamble) next else doc.copy(preamble = over).render()
}

/** The person's change of [path], [loaded] to [text], made on the "before" of a run under review too, if there is one. */
internal fun AiState.notedByHand(path: String, loaded: String?, text: String) {
    val isMemory = path.endsWith(".md") && !Skills.isPath(path)
    val baseline = tuneBefore?.takeIf { it[path] != UNREAD } ?: return
    tuneBefore = baseline + (path to if (isMemory) laid(loaded, baseline[path], text) else text)
}

/**
 * A deck's guide as Ai reads it (1.0.98, the evidence ledger): each entry with a number wears what its proof says now —
 * checked, stale since the deck changed, contradicted, or an estimate — so Ai knows which of its own numbers to trust.
 * Numbers computed on another deck than the builder's are marked stale here, and checked again in the background.
 */
fun AiState.guideForPrompt(deckId: String): String = guideEntries(deckId).joinToString("\n") { "- $it" }

/**
 * The guide as a conversation is given it (1.1.11): within its room on the connection in use ([memoryRoom]) — the
 * entries most relevant to [query] and the deck, and the index line for the rest — each wearing its proof's mark. Null
 * when the guide is empty.
 */
fun AiState.guideShown(deckId: String, deckName: String, query: String = ""): MemoryBudget.Shown? {
    val entries = guideEntries(deckId).takeIf { it.isNotEmpty() } ?: return null
    return MemoryBudget.pick(entries, memoryRoom(MemoryKind.GUIDE), MemoryBudget.Focus(query, listOf(deckName)), MemoryKind.GUIDE, "guide")
}

/** [guideShown] as the block in front of a message: its heading, the entries marked as memory, the index line. */
fun AiState.guideBlock(deckId: String, deckName: String, query: String = ""): String? {
    val shown = guideShown(deckId, deckName, query) ?: return null
    return "Your guide to how “$deckName” plays (memory scope guide; a mark in brackets says whether its number still holds):\n" +
        MemoryBudget.tagged(AiMemory.path(MemoryKind.GUIDE, deckId), shown.lines()) + reference(deckId)
}

/**
 * What else Ai knows of the deck, named under its guide (mastery, 1.1.43): the playbook's size and the courses studied,
 * so it looks there — the guide holds the plan, the playbook and the course the detail.
 */
internal fun AiState.reference(deckId: String): String {
    val book = playbook(deckId)?.takeIf { it.entries.isNotEmpty() }
    val courses = courses.courses().filter { it.deckId == deckId && it.listed }
    if (book == null && courses.isEmpty()) return ""
    return buildString {
        append("\n")
        book?.let { b -> append("\nIts playbook holds ${b.size} entries — lines card by card, decisions, card roles, matchups: playbook_search, then playbook_read, before you answer how to play it.") }
        if (courses.isNotEmpty()) append("\nStudied for it: ${courses.size} course${if (courses.size == 1) "" else "s"} (${courses.joinToString { it.id }}) — course_search and course_open read it, chapter and replay, as the reference it is.")
    }
}

private fun AiState.guideEntries(deckId: String): List<String> {
    val entries = files.read(AiMemory.path(MemoryKind.GUIDE, deckId))?.let { AiMemory.parse(it).entries }.orEmpty()
    if (entries.isEmpty()) return emptyList()
    var ledger = Ledger.read(files.read(Ledger.path(deckId)))
    // Before the cards are read an alternate printing is not known for its card, so the deck reads as another: marked then, a
    // number that holds would be stale in its file.
    if (deckId == h.builder.deckId && ledger.isNotEmpty() && h.builder.index.size > 0) {
        val marked = Ledger.staleAgainst(
            ledger, Ledger.fingerprint(h.builder.deck, h.builder.index::byId), library = h.effects.trust().library(deckCodes()),
            also = setOf(Ledger.fingerprintV1(h.builder.deck)),
        )
        if (marked != ledger) {
            ledger = marked
            files.write(Ledger.path(deckId), Ledger.write(marked))
        }
        if (ledger.any { it.status == Proven.Status.STALE }) recheckGuide(deckId)
    }
    return Ledger.annotate(entries, ledger)
}

/**
 * The guide's stale numbers computed again on the deck as it is (1.0.98): each proof by a tool the app can run alone —
 * hand_odds, an instrument — asked the same question; the number found again is checked, a different one contradicted.
 */
fun AiState.recheckGuide(deckId: String) {
    if (rechecking || h.builder.index.size == 0) return
    rechecking = true
    scope.launch {
        try {
            val ledger = Ledger.read(files.read(Ledger.path(deckId)))
            val print = Ledger.fingerprint(h.builder.deck, h.builder.index::byId)
            val next = ledger.map entry@{ p ->
                if (p.status != Proven.Status.STALE || p.proofs.any { it.deck.isNotEmpty() && it.tool !in Evidence.RERUNNABLE }) return@entry p
                // A number of Ai's code is never revived here (the review of 7e31419e): only a new code_run of an admitted
                // package, judged again, makes it stand — never a recheck that would read its proof as the deck's own.
                if (p.proofs.any { it.code.isNotEmpty() }) return@entry p
                val again = mutableListOf<String>()
                // A goldfish run is minutes of work at worst: never on the frame thread.
                for (proof in p.proofs.filter { it.deck.isNotEmpty() }) again += withContext(Dispatchers.Default) { rerun(proof, deckId) } ?: return@entry p
                // What it says now, with what never depended on the deck (the person's words, a calculation) as it was.
                val kept = p.proofs.filter { it.deck.isEmpty() }
                val missing = Numbers.unsourced(
                    p.entry,
                    again + kept.filter { it.tool !in Numbers.BARE_TOOLS }.map { it.excerpt },
                    bare = kept.filter { it.tool in Numbers.BARE_TOOLS }.map { it.excerpt },
                )
                val now = System.currentTimeMillis()
                if (missing.isEmpty()) {
                    var k = 0
                    p.copy(
                        status = Proven.Status.CHECKED, checkedAt = now, note = "",
                        proofs = p.proofs.map {
                            if (it.deck.isEmpty()) it
                            else it.copy(deck = print, at = now, library = if (it.library.isEmpty()) "" else Evidence.libraryOf(again.getOrElse(k++) { "" }).ifEmpty { it.library })
                        },
                    )
                } else {
                    p.copy(status = Proven.Status.CONTRADICTED, checkedAt = now, note = "the check now says: " + again.joinToString(" / ") { it.lines().firstOrNull { l -> Numbers.values(l).isNotEmpty() }.orEmpty().take(160) })
                }
            }
            // Ai's code turned off as a proof stales what it vouched for; a package out of use, its numbers (W.4d).
            val held = if (!prefs.codeProofs) Evidence.codeOff(next) else next
            if (held != ledger && deckId == h.builder.deckId) files.write(Ledger.path(deckId), Ledger.write(held))
            AiCodeTools.restale(this@recheckGuide, deckId)
        } finally {
            rechecking = false
        }
    }
}

/** A proof's question asked again on the builder's deck, its answer's text; null when it cannot be. */
private suspend fun AiState.rerun(proof: Proof, deckId: String): String? {
    val input = runCatching { Json.parseToJsonElement(proof.input).jsonObject }.getOrNull() ?: return null
    val asked = when (proof.tool) {
        // Odds asked of another deck (a matchup's, wave 1) are that deck's: asked of it again, never of this one.
        "hand_odds" -> input["deck_id"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() && it != deckId }?.let { input }
            ?: JsonObject(input + ("deck_id" to JsonPrimitive(deckId)))
        "world_tool" -> input
        // Prep's numbers asked again: the same question of the games logged now.
        "expected_winrate", "matchup_matrix" -> input
        else -> return null
    }
    return when (proof.tool) {
        "world_tool" -> {
            val name = input["name"]?.jsonPrimitive?.contentOrNull ?: return null
            val args = (input["args"] as? JsonObject) ?: JsonObject(emptyMap())
            val withDeck = if ("deck" in args) args else JsonObject(args + ("deck" to JsonPrimitive(deckId)))
            runCatching { Instruments.run(name, withDeck, WorldSnapshot.of(h)).lines.joinToString("\n") }.getOrNull()
        }
        else -> host.run(Part.ToolUse("recheck-${System.nanoTime()}", proof.tool, asked)).takeIf { !it.isError }?.content
    }
}

/** Opens the Fine Tuning launcher, on [mode] when given. */
fun AiState.askTune(mode: String? = null) {
    tuneMode = mode
    tuneAsk = true
}

/**
 * Fine Tuning (1.0.48, kai: "for me to teach it how to play my deck and have it ask me
 * questions about my deck … or have the AI teach itself by reading the cards and going
 * online"): a conversation of its own about the deck open in the builder, [study] or
 * taught, at [intensity]; what it learns goes to the deck's guide.
 */
fun AiState.startTuning(mode: String, intensity: TuneIntensity, against: Pair<String, String>? = null, seminar: Seminar? = null) {
    if (AiState.PHASE < 3) return
    tuneAsk = false
    val connection = prefs.connection ?: run {
        openWizard()
        return
    }
    val deck = h.builder.deckName
    if (h.builder.deckId == null) {
        h.neue.note = com.kaiharimoto.neue.Note("Save the deck first: Fine Tuning writes a guide to a saved deck")
        return
    }
    // A swarm the person started works on, as it does past a new chat (REDTEAM R1): only its root's answer ends here.
    stop(keepProfiledCrew = true)
    // The teaching notes can be opened over the reader. Only leave it once a session really starts.
    if (h.neue.reading == h.builder.deckId) h.neue.reading = null
    h.neue.update { it.copy(ai = it.ai.copy(panelOpen = true, tuneIntensity = intensity.id)) }
    wizardOpen = false
    historyOpen = false
    demoOpen = false
    settleTuning()
    tuneBefore = snapshot()
    lastReport = null
    val deckId = h.builder.deckId
    // The guide's size now: the run may add its intensity's room to it, no more (1.0.66).
    guideStart = if (mode in AiSession.DECK_MODES && deckId != null) Triple(files.memory(MemoryKind.GUIDE, deckId, deck).used, intensity.guideBudget, intensity.label) else null
    // The run is about this deck to its end, whatever the builder shows meanwhile (1.0.98, the red team).
    guideFilled = null
    // A matchup learned with the deck (wave 1): the opponent's deck rides on the session, so its entries are keyed to it.
    val matchup = against?.takeIf { mode in AiSession.DECK_MODES && it.first != deckId }
    session = begin(connection, mode).copy(deckId = deckId, deckName = deck, againstId = matchup?.first, againstName = matchup?.second)
    // A run that filled its room left what it had left for this one (1.1.11): it begins there.
    val carried = deckId?.takeIf { mode == AiSession.MODE_TUNE || mode == AiSession.MODE_STUDY || mode == AiSession.MODE_PRINCIPLES }
        ?.let { GuideBudget.carryOver(files.reports(it).lastOrNull()) }
    val room = GuideBudget.brief(intensity) + (carried?.let { " $it" } ?: "") + (matchup?.let { (id, name) -> " " + matchupBrief(mode, name, id) } ?: "")
    send(
        when (mode) {
            AiSession.MODE_STUDY -> "Study “$deck” yourself, and think out loud so I can learn with you. Intensity: ${intensity.label} — ${intensity.studies} $room"
            AiSession.MODE_PRINCIPLES -> "Learn “$deck” from first principles: its card text and the rules, no guides or lists. Work out its goals and how its cards pair, " +
                "interact and connect, and think out loud so I can learn with you. Intensity: ${intensity.label} — about ${intensity.steps} rounds. $room"
            AiSession.MODE_REFACTOR -> refactorBrief(deck, deckId, intensity)
            AiSession.MODE_WRITE -> writeBrief(deck, deckId, intensity)
            AiSession.MODE_SEMINAR -> seminarBrief(deck, seminar, intensity, room)
            else -> "Let's do Fine Tuning on “$deck”: I'll teach you how I play it. Intensity: ${intensity.label}, about ${intensity.questions} questions. $room"
        },
    )
}

/** The first message of Learn from a seminar (kai, 2026-12): which seminar, how long, and that it is read a part at a time. */
internal fun seminarBrief(deck: String, s: Seminar?, intensity: TuneIntensity, room: String): String {
    val which = s?.let { "seminar ${it.id} (${Seminars.day(it.startedAt)}, ${Seminars.clock(it.durationMs)}, ${it.speech.size} lines said, ${it.events.size} things done)" }
        ?: "the newest seminar of it (find it with seminar_search)"
    return "Learn “$deck” from my $which: what I said while I explained my card choices and what I did in the builder and at the table. " +
        "Read it a part at a time with seminar_read and write what you learn as you go, every entry citing its moment as seminar:<id>@mm:ss. " +
        "Intensity: ${intensity.label} — about ${intensity.steps * 2} rounds. $room"
}

/**
 * What the first message says of a matchup (wave 1): the opponent's deck by name and id, and that the skill's matchup
 * section is the second half of the run.
 */
internal fun matchupBrief(mode: String, name: String, id: String): String =
    "The matchup too: “$name” (deck_id $id) — follow the skill's section on a matchup, with against: “$name” on what is about it. " +
        if (mode == AiSession.MODE_TUNE) "I'll teach you how I play it after the deck." else "After the deck, learn it to the tee."

/** The writing session's first message: the intensity's chapters, and what is written already. */
private fun AiState.writeBrief(deck: String, deckId: String?, intensity: TuneIntensity): String {
    val book = deckId?.let { GuideBook.read(files.read(GuideBook.path(it))) }
    return WriteBrief.of(deck, intensity, book)
}

fun AiState.bookChanged() {
    bookVersion++
}

private fun AiState.guideDeck(deckId: String?): String? = (deckId ?: h.builder.deckId).also {
    if (it == null) h.neue.note = com.kaiharimoto.neue.Note("Save the deck first to open its guide")
}

/** The reader owns both existing books and the empty state for a saved deck. */
fun AiState.openBook(deckId: String? = null) {
    h.neue.reading = guideDeck(deckId) ?: return
}

/** What the host checks a guide write against (1.0.66), while a Fine Tuning run is going. */
fun AiState.guideRoom(): Triple<Int, Int, String>? = guideStart?.takeIf { session?.mode in AiSession.DECK_MODES }

/** Refactor guide's first message: what the guide holds now, so Ai knows the size of the job. */
private fun AiState.refactorBrief(deck: String, deckId: String?, intensity: TuneIntensity): String {
    val text = deckId?.let { files.read(AiMemory.path(MemoryKind.GUIDE, it)) }
    val doc = GuideDoc.parse(text)
    val sections = doc.sections.joinToString(", ") { "${it.name} ${it.entries.size}" }
    val used = deckId?.let { files.memory(MemoryKind.GUIDE, it, deck).used } ?: 0
    val depth = when (intensity) {
        TuneIntensity.QUICK -> "a quick pass: drop and merge, check only what looks wrong"
        TuneIntensity.STANDARD -> "check the claims that matter against the cards"
        TuneIntensity.DEEP -> "check every line and claim against the card text, step by step"
    }
    return "Refactor the guide for “$deck”: drop what is not helpful, sharpen what is, and put it in order. " +
        "It has ${doc.entryCount} entries, ${com.kaiharimoto.mastertool.core.ai.memory.GuideBudget.grouped(used)} characters ($sections). " +
        "Intensity: ${intensity.label} — $depth."
}

/**
 * Learn About You (1.0.54, kai: "the AI builds a profile of the user across sessions and
 * interviews them about anything that would help the Ai understand what the user's goals and
 * preferences are, as well as their workflow"): an interview about the person, not a deck, into
 * USER.md — the memory in front of every conversation.
 */
fun AiState.startProfile(intensity: TuneIntensity) {
    if (AiState.PHASE < 3) return
    profileAsk = false
    val connection = prefs.connection ?: run {
        openWizard()
        return
    }
    // A swarm the person started works on, as it does past a new chat (REDTEAM R1): only its root's answer ends here.
    stop(keepProfiledCrew = true)
    h.neue.update { it.copy(ai = it.ai.copy(panelOpen = true, tuneIntensity = intensity.id)) }
    wizardOpen = false
    historyOpen = false
    demoOpen = false
    settleTuning()
    tuneBefore = snapshot()
    lastReport = null
    session = begin(connection, AiSession.MODE_PROFILE)
    val profile = files.entries(MemoryKind.USER)
    // Where the profile is thin, so this interview starts there, not at the top of an outline (1.0.65).
    val coverage = ProfileCoverage.brief(ProfileCoverage.of(profile))
    send(
        "Let's do Learn About You: interview me so you understand my goals, my preferences and how I work. " +
            (if (profile.isNotBlank()) "Start from what you already know and fill the gaps. " else "") +
            "$coverage Intensity: ${intensity.label}, about ${intensity.questions} questions.",
    )
}

/** The underlying teaching notes are a secondary view. Keep the reader's current position underneath. */
fun AiState.openGuideNotes(deckId: String? = null, title: String? = null) {
    val id = guideDeck(deckId) ?: return
    val name = if (id == h.builder.deckId) h.builder.deckName else deckNames[id] ?: title?.takeIf { it.isNotBlank() } ?: "this deck"
    docOpen = LivingDoc.Guide(id, name)
}

fun AiState.openProfile() {
    docOpen = LivingDoc.Profile
}

val AiState.tuning: Boolean get() = session?.mode.let { it in AiSession.DECK_MODES || it == AiSession.MODE_PROFILE || it == AiSession.MODE_REFACTOR || it == AiSession.MODE_WRITE || it == AiSession.MODE_RUBRIC }

/** Writing the reader's guide (1.0.67). */
val AiState.writing: Boolean get() = session?.mode == AiSession.MODE_WRITE

/** Rewriting the deck's guide (1.0.66). */
val AiState.refactoring: Boolean get() = session?.mode == AiSession.MODE_REFACTOR

/** Studying on its own rather than being taught. */
val AiState.studying: Boolean get() = session?.mode == AiSession.MODE_STUDY || session?.mode == AiSession.MODE_PRINCIPLES || session?.mode == AiSession.MODE_SEMINAR

/** Learning about the person rather than a deck. */
val AiState.profiling: Boolean get() = session?.mode == AiSession.MODE_PROFILE

/**
 * Fine Tuning done: first, when the session taught Ai something and it has not filed its report,
 * it is asked to (1.0.54) — the scores and the PDF come from that — then what it learned, to keep
 * or undo, and an ordinary conversation.
 */
fun AiState.finishTuning() {
    val s = session
    val asksReport = s != null && s.mode in AiSession.DECK_MODES && !running && !wrapping &&
        !SessionQuestions.reported(s.turns) && s.turns.size > 2 && prefs.connection != null
    if (asksReport) {
        wrapping = true
        send("We're finishing here. File your session report now with session_report — your honest scores and why — then say goodbye in one line.")
        return
    }
    completeTuning()
}

internal fun AiState.completeTuning() {
    wrapping = false
    guideStart = null
    val ended = session
    // As a new conversation does (B729): only what is said from here on stands over the fresh one.
    notice = null
    stop()
    sayFilled()
    val report = lastReport?.takeIf { r -> ended != null && ended.mode in AiSession.DECK_MODES && r.at >= ended.createdAt }
    lastReport = null
    val before = tuneBefore ?: snapshot()
    tuneBefore = null
    offerReview(before, report)
    val connection = prefs.connection
    session = if (connection != null) begin(connection) else null
}

/**
 * A Fine Tuning run left by anything but Finish — a new conversation, Start fresh, another from the history, a switch of
 * connection, another run begun — still hands what it learned to the review (1.0.97, the red team): nothing is learned
 * behind the person's back.
 */
internal fun AiState.settleTuning() {
    val before = tuneBefore ?: return
    wrapping = false
    guideStart = null
    tuneBefore = null
    sayFilled()
    offerReview(before)
}

/** A run that used all of its room in the guide says so when it ends (1.1.11): the run was full, never the guide. */
private fun AiState.sayFilled() {
    val words = guideFilled ?: return
    guideFilled = null
    notice = words
}

private fun AiState.offerReview(was: Map<String, String?>, report: SessionReport? = null) {
    val (before, after) = bothRead(was, snapshot())
    // A book is JSON, not entries: its change is told a chapter at a time, and undone the same way (BookReview).
    val books = (before.keys + after.keys).filter(::isBook).distinct().mapNotNull { path ->
        val (added, removed) = BookReview.diff(before[path], after[path])
        MemoryChange(path, added, removed).takeUnless { it.isEmpty }
    }
    val played = tuneWrote.groupBy { it.path }.mapNotNull { (path, wrote) ->
        val deck = path.removePrefix("${PlaybookPaths.DIR}/").removeSuffix(".json")
        PlaybookReview.net(deck, wrote, playbookStored(deck))
    }
    val sided = tuneSided.toList()
    tuneWrote.clear()
    tuneSided.clear()
    val changes = MemoryReview.diff(before.filterKeys { !isBook(it) }, after.filterKeys { !isBook(it) }) + books + played
    if (changes.isEmpty() && report == null) {
        if (sided.isNotEmpty()) notice = sidedWords(sided)
        return
    }
    // One still before the person waits under this one: a study's is marked read by then, and its Undo is nowhere else (B732).
    if (review != null || endReport != null) reviewsUnder.addLast(ReviewUnder(reviewBefore, review, endReport, reviewSided))
    reviewBefore = before
    review = changes.ifEmpty { null }
    endReport = report
    reviewSided = sided
}

/** What a run did to siding, for its review: a plan is kept with its deck, not in Ai's memory. */
internal fun sidedWords(sided: List<String>): String =
    "It also wrote siding plans: ${sided.joinToString("; ")}. They are kept with the deck, on Siding: undoing its memory leaves them."

/** A review not yet answered: what was there, what changed, and the report over it. */
internal class ReviewUnder(val before: Map<String, String?>, val changes: List<MemoryChange>?, val report: SessionReport?, val sided: List<String>)

/** The review before the person is answered: the one under it, if any, is before them again. */
private fun AiState.nextReview() {
    val under = reviewsUnder.removeLastOrNull()
    review = under?.changes
    reviewBefore = under?.before ?: emptyMap()
    endReport = under?.report
    reviewSided = under?.sided.orEmpty()
}

/** The deck whose files are [its] is gone: they go from every review, one of those alone with them, since its Undo would write them again. */
internal fun AiState.dropReviewsOf(its: Set<String>) {
    fun List<MemoryChange>?.only() = this != null && all { it.path in its }
    reviewsUnder.removeAll { it.changes.only() }
    reviewsUnder.replaceAll { u -> ReviewUnder(u.before - its, u.changes?.filterNot { it.path in its }, u.report, u.sided) }
    if (review.only()) nextReview() else {
        reviewBefore = reviewBefore - its
        review = review?.filterNot { it.path in its }
    }
    // A lesson not left yet would list them all as taken out by it.
    tuneBefore = tuneBefore?.minus(its)
    tuneWrote.removeAll { it.path in its }
}

/**
 * What a course study wrote into the deck's guide, put before the person when it ends or when they come back: the same
 * Keep or Undo all as Fine Tuning's. A review already waiting is not replaced; the study's is offered on its next opening.
 */
internal fun AiState.offerCourseReview(before: Map<String, String?>, changes: List<MemoryChange>): Boolean {
    if (review != null || endReport != null) return false
    reviewBefore = before
    review = changes
    reviewSided = emptyList()
    return true
}

fun AiState.keepReview() = nextReview()

/**
 * One entry of the review put back (Phase W, W.1b): an entry [added] taken out of [path], or a removed one returned, and
 * nothing else in the file touched. The review lists it no longer, so Undo all never puts it back twice. Memory files and
 * the reader's guide, a chapter at a time ([BookReview.revert], 2026-12-08); a skill is not made of entries.
 */
fun AiState.undoEntry(path: String, entry: String, added: Boolean) {
    if (!entryWise(path)) return
    orSaid {
        val now = files.readToChange(path)
        val text = if (isBook(path)) {
            BookReview.revert(reviewBefore[path], now, entry, added)
        } else {
            MemoryReview.revert(now, MemoryChange(path, if (added) listOf(entry) else emptyList(), if (added) emptyList() else listOf(entry)))
        }
        files.putBack(path, text)
    } ?: return
    if (isBook(path)) bookChanged()
    val left = review.orEmpty().map { c ->
        if (c.path != path) c else c.copy(added = if (added) c.added - entry else c.added, removed = if (added) c.removed else c.removed - entry)
    }.filterNot { it.isEmpty }
    if (left.isEmpty() && endReport == null) nextReview() else review = left.ifEmpty { null }
}

/**
 * Whether a reviewed file is undone entry by entry: memory files, and the reader's guide a chapter at a time — never a
 * skill, which is put back whole, nor the playbook's words, which are drawn from its data and would come back on the next save.
 */
fun entryWise(path: String): Boolean = !Skills.isPath(path) && !path.startsWith("playbooks/")

private fun isBook(path: String) = path.endsWith(".book.json")

/**
 * Everything the review lists put back as it was: a memory file entry by entry ([MemoryReview.revert]), so what anyone
 * else wrote to it meanwhile stays (1.1.52: the whole file was put back, and a study's review undid days of other edits);
 * the reader's guide a chapter at a time ([BookReview.revert]) and the playbook an entry at a time ([PlaybookReview.revert]), for
 * the same reason; a skill whole, as it is not entries. A siding plan is the deck's, not Ai's memory: it is said and left.
 * A file that cannot be read just now is left as it is and stays in the review, to be undone again.
 */
fun AiState.undoReview() {
    val listed = review.orEmpty()
    val changed = listed.map { it.path }.distinct()
    val left = changed.filter { path -> orSaid { putBack(path, listed) } == null }
    if (changed.any { it.endsWith(".book.json") && it !in left }) bookChanged()
    if (left.isNotEmpty()) {
        review = listed.filter { it.path in left }
        return
    }
    nextReview()
}

/** What the review lists of one file taken back. */
private fun AiState.putBack(path: String, listed: List<MemoryChange>) {
    if (PlaybookReview.isPath(path)) return playbookBack(path, listed)
    val now = files.readToChange(path)
    val text = if (isBook(path)) {
        // A chapter at a time, as Undo on each would: a chapter someone else wrote meanwhile stays.
        listed.filter { it.path == path }.flatMap { c -> c.added.map { it to true } + c.removed.map { it to false } }
            .fold(now) { text, (entry, added) -> BookReview.revert(reviewBefore[path], text, entry, added) }
    } else if (Skills.isPath(path)) {
        reviewBefore[path]
    } else {
        listed.filter { it.path == path }.fold(now) { text, change -> MemoryReview.revert(text, change) }
    }
    files.putBack(path, text)
}

/** The playbook at [path] without what the run under review wrote in it; an entry changed since is somebody's own, left and said. */
private fun AiState.playbookBack(path: String, listed: List<MemoryChange>) {
    val deck = path.removePrefix("${PlaybookPaths.DIR}/").removeSuffix(".json")
    val stored = PlaybookCodec.read(files.readToChange(path), deck) ?: throw UnreadableFile(path)
    var book = stored
    val left = ArrayList<String>()
    listed.filter { it.path == path }.forEach { change ->
        val back = PlaybookReview.revert(book, change, now())
        book = back.book
        left += back.left.map { "“${it.title}”" }
    }
    if (book != stored) AiLearn(h, this).save(book)
    if (left.isNotEmpty()) h.neue.note = Note("${left.joinToString()} ${if (left.size == 1) "was" else "were"} changed since, and left as the playbook has ${if (left.size == 1) "it" else "them"} now.")
}

/**
 * [does], a press's own write, or null when a file it needs is there and could not be read ([UnreadableFile]): said in a note,
 * and the app carries on.
 */
internal inline fun <T : Any> AiState.orSaid(does: () -> T): T? = try {
    does()
} catch (e: UnreadableFile) {
    h.neue.note = com.kaiharimoto.neue.Note(e.message.orEmpty(), lastsMs = 10_000)
    null
}

/**
 * After a conversation, a short pass to keep what will matter (Hermes's nudge): the
 * model reads the conversation back and writes durable facts to memory. Quiet: a note
 * says how many things were remembered, with Undo. No skills: the pass runs with no
 * one watching, and a skill changes how Ai does a whole kind of task, so skills are
 * written in a conversation, where the person sees it (and is asked over one of the
 * app's). Only for conversations long enough to teach something, only on an API
 * connection (a CLI would run a whole session for it), and never one that read from
 * outside the app ([mayReadBack]).
 */
internal fun AiState.reflect(finished: AiSession) {
    if (AiState.PHASE < 3 || finished.mode != AiSession.MODE_CHAT) return
    if (finished.unreflected < AiState.REFLECT_AFTER) return
    val connection = prefs.connection?.takeIf { it.id == finished.connection } ?: return
    val model = runCatching { backendFor(connection) }.getOrNull()?.takeIf { !it.runsOwnLoop } ?: return
    // Read once: a conversation reopened and left again is reflected on for what is new.
    save(finished.copy(reflected = finished.turns.size))
    // The person's words wherever they are, queued ones in a results turn too (2026-12, `ChatTurn.personWords`).
    // Claude's words to Ai are never learned as the person's (REDTEAM S1): left out of what the reflection reads.
    val transcript = finished.turns.drop(finished.reflected).filter { (!it.isToolResults || it.hasQueued) && it.by.isEmpty() }.joinToString("\n") { t ->
        (if (t.role == Role.USER) "Person: " + t.personText else "$name: " + t.text).take(1200 + 8)
    }.takeLast(16_000)
    val allowed = tools.filter { it.name == "memory" || it.name == "memory_read" }
    val request = TurnRequest(
        finished.system,
        listOf(
            ChatTurn.user(
                "Our conversation just ended. Here it is:\n\n$transcript\n\n" +
                    "Save to memory what will still matter next week about the person or about doing this job for them " +
                    "(memory tool; replace what changed rather than adding duplicates). If you worked out a repeatable " +
                    "procedure, note it in your own notes (memory scope agent) in a line or two; skills are not written here. " +
                    "If nothing is worth keeping, do nothing. Then answer in one word: done.",
            ),
        ),
        allowed,
        connection.model,
        "low",
    )
    backgroundJobs.removeAll { it.isCompleted }
    val about = stood?.takeIf { it.first == finished.id }?.second
    backgroundJobs += scope.launch(ReadBack(about)) {
        if (!withContext(Dispatchers.IO) { mayReadBack(finished) }) return@launch
        // Only what it was offered answers: a tool it names anyway is refused, not run.
        val names = allowed.map { it.name }.toSet()
        // Only what its own calls changed is its (1.0.98, the red team): each memory write measured on its own, so a
        // conversation, a Fine Tuning run, a brain edit or a sync writing meanwhile is never counted as the reflection's.
        var changes = emptyList<MemoryChange>()
        val run = ToolRunner { call ->
            if (call.name.removePrefix("mcp__neue__") in names) {
                val pre = snapshot()
                host.run(call).also { changes = changes + bothRead(pre, snapshot()).let { (was, now) -> MemoryReview.diff(was, now) } }
            } else {
                Part.ToolResult(call.id, call.name, "${call.name} is not used after a conversation: only memory.", isError = true)
            }
        }
        runCatching { AgentLoop(model, run, maxSteps = 6).run(request).tracedFor(this@reflect, "reflect", finished.id, connection).collect { } }
        if (changes.isNotEmpty()) {
            val n = MemoryReview.count(changes)
            h.neue.note = com.kaiharimoto.neue.Note("$name remembered $n thing${if (n == 1) "" else "s"} from that conversation", "Undo", lastsMs = 10_000) {
                // Its own entries taken back, one by one: never a whole file put back, never a waiting review touched.
                changes.forEach { c -> orSaid { files.putBack(c.path, MemoryReview.revert(files.readToChange(c.path), c)) } }
            }
        }
    }
}

/** The studio's pictures of Fine Tuning: a question waiting, or a review to keep. */
fun AiState.previewTuning(asking: Question?, changes: List<MemoryChange>?) {
    question = asking
    review = changes
}

/**
 * A library deck copied into a web: its notes go with it into the web's file, marked
 * with its name, since from now on the web's notes are the ones read for it.
 */
fun AiState.foldIntoWeb(deckId: String, deckName: String, webId: String) {
    val deckNotes = files.read(AiMemory.path(MemoryKind.DECK, deckId)) ?: return
    val deck = AiMemory.parse(deckNotes)
    if (deck.entries.isEmpty()) return
    val webName = h.webs.library.byId(webId)?.name ?: "the web"
    // The web's notes out of reach: the deck has joined it all the same, and its own notes stay where they are.
    orSaid { files.save(MemoryKind.WEB, webId, AiMemory.fold(files.memoryToChange(MemoryKind.WEB, webId, webName), deck, deckName)) }
}

/**
 * A deck copied — duplicated, put in a web, copied out of one (1.0.98, the red team): what Ai learned about it goes
 * with it, its guide, reader's guide and reports, so the copy does not start knowing nothing. Never over a copy that
 * has its own already.
 */
fun AiState.carryLearning(from: String, to: String) {
    if (from == to) return
    fun copy(fromPath: String, toPath: String, change: (String) -> String = { it }) {
        val text = files.read(fromPath) ?: return
        // There, whether or not it reads: the copy has its own already.
        if (!files.file(toPath).exists()) files.write(toPath, change(text))
    }
    // One list (W.1a, DeckLearning.carried); what names its deck is rewritten to the copy.
    DeckLearning.carried(from, to).forEach { (f, t) ->
        when (f) {
            ReportLog.path(from) -> copy(f, t) { text -> ReportLog.write(ReportLog.read(text).map { it.copy(deckId = to) }) }
            PlaybookPaths.of(from) -> copy(f, t) { text -> PlaybookCodec.read(text, to)?.let { PlaybookCodec.write(it.copy(deckId = to)) } ?: text }
            else -> copy(f, t)
        }
    }
}

/**
 * A deck deleted (W.1a): everything Ai learned about it goes — the one list, [DeckLearning] — and Ai's combos for it,
 * which live with the duel's files. The Mapper's, the goldfish's, Shootout's and the versions are their holders' to forget.
 */
fun AiState.forgetDeckLearning(deckId: String) {
    // A seminar of it being written out stops, and is never written back (the review, 2026-12).
    h.seminars.forgetDeck(deckId)
    files.deleteLearning(deckId)
    DeckLearning.outside(deckId).forEach { File(Platform.dataDir, it).delete() }
}

/** The print of deck [deckId] as it stands (`Ledger.fingerprint`); empty when it cannot be read. */
internal suspend fun AiState.deckPrint(deckId: String): String = try {
    withContext(Dispatchers.Main) {
        val deck = if (deckId == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deckId)?.entry?.deck
        deck?.let { Ledger.fingerprint(it, h.builder.index::byId) }.orEmpty()
    }
} catch (c: CancellationException) {
    throw c
} catch (_: Exception) {
    ""
}

/** Whether the library has no deck [deckId]; one that cannot be read is not taken for gone. */
internal suspend fun AiState.deckIsGone(deckId: String): Boolean = try {
    h.deps.deckRepository.byId(deckId) == null
} catch (c: CancellationException) {
    throw c
} catch (_: Exception) {
    false
}

/**
 * The deck [deckId] was deleted, whoever did (B1303): an answer in a conversation that is about that deck to its end — a lesson, its
 * guide being written — is paid for no further, nor is a crew that the person started on that deck alone, and a schedule of one
 * is paused (B1304).
 */
suspend fun AiState.losesDeck(deckId: String) {
    val on = if (crews.here) crews.studying(deckId) else emptySet()
    val about = session?.takeIf { (it.pinsGuide && it.deckId == deckId) || it.id in on }
    val ends = running && about != null
    if (ends) stop()
    val working = on.filter { it in crews.working }
    on.forEach(crews::stop)
    val paused = crews.here && crews.schedules.losesDeck(deckId)
    val called = about?.takeIf { it.pinsGuide }?.deckName.orEmpty().ifBlank { "the deck" }.let { if (it == "the deck") it else "“$it”" }
    if (ends || working.isNotEmpty()) h.neue.note = Note("${name} stopped: $called was deleted.")
    else if (paused) h.neue.note = Note("A schedule was paused: the deck it studies was deleted.")
}

/**
 * Memory, skills and conversations deleted; the connections stay. How many files would not go, or could not be written without what
 * was forgotten: each step is gone through whatever came of the one before, a full disk's too.
 */
fun AiState.forgetEverything(): Int {
    stop()
    noToCards(null)
    // A study going, or waiting for a login, stops for good: it would write the forgotten guide again (1.1.52).
    var left = courses.letGo(forget = true)
    cancelBackground()
    forgetSaves()
    // Every crew stopped and let go, this desk's schedules out of the synced list, before the folders are emptied.
    if (crews.here) left += crews.forget()
    left += files.forgetEverything()
    unsent.forgetAll()
    forgetLearned()
    session = null
    return left
}

/** What teaching runs learned, and what stood before them, let go with everything else: an Undo would write it back (B1381). */
private fun AiState.forgetLearned() {
    tuneBefore = null
    tuneWrote.clear()
    tuneSided.clear()
    wrapping = false
    guideStart = null
    guideFilled = null
    lastReport = null
    reviewsUnder.clear()
    review = null
    reviewBefore = emptyMap()
    reviewSided = emptyList()
    endReport = null
}

/** What is said once [name] forgot everything but [left] files. */
internal fun forgotWords(name: String, left: Int): String = "$name forgot everything" + when (left) {
    0 -> ""
    1 -> " but one file, which would not go"
    else -> " but $left files, which would not go"
}

/** The builder's deck's Main and Extra Deck passcodes: what the goldfish's library fingerprint is taken over. */
private fun AiState.deckCodes(): List<Int> = (h.builder.deck.main + h.builder.deck.extra).map { it.value }
