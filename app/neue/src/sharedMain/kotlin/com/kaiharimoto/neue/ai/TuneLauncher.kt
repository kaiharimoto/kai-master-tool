package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.seminar.Seminars
import com.kaiharimoto.mastertool.core.ai.course.Course
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.produceState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.course.CourseOrphans
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

/**
 * Fine Tuning's three ways in (1.0.54 adds the third, kai: "a 'Learn this deck from first
 * principles' which studies without looking online for guides and focuses/refines on the goals of
 * the deck and how the cards pair, interact, and connect with each other"). The first two: (1.0.48, kai: "two options for the user: 1) have the user teach
 * it, and 2) have the AI teach itself by reading the cards and going online. The user can set
 * the intensity of how long it takes the AI and how much effort"). Both are about the deck
 * open in the builder, and both write its guide (`MemoryKind.GUIDE`), which the person sees
 * change by change before it is kept.
 */
@Composable
fun TuneLauncher(ai: AiState) {
    if (!ai.tuneAsk) return
    val c = Mu.colors
    val deck = ai.h.builder.deckName
    val saved = ai.h.builder.deckId != null
    var mode by remember { mutableStateOf(ai.tuneMode ?: AiSession.MODE_TUNE) }
    // Refactor guide (1.0.66) is offered once there is a guide to refactor.
    val guided = remember(ai.h.builder.deckId) { ai.h.builder.deckId?.let { AiMemory.hasEntries(ai.files.read(AiMemory.path(MemoryKind.GUIDE, it))) } ?: false }
    val study = mode != AiSession.MODE_TUNE
    var intensity by remember { mutableStateOf(TuneIntensity.of(ai.prefs.tuneIntensity)) }
    // Study a course: the guide's address, pasted.
    var address by remember { mutableStateOf("") }
    val course = mode == AiSession.MODE_COURSE
    // A matchup learned with the deck (wave 1, 2026-11, kai: "understand a certain matchup to the tee"): another deck of the
    // library, for the three ways of learning the deck.
    // The seminars kept for this deck, newest first (kai, 2026-12): Learn from a seminar is offered when there is one.
    LaunchedEffect(Unit) { ai.h.seminars.refresh() }
    val seminars = ai.h.seminars.entries.map { it.seminar }.filter { it.deck == ai.h.builder.deckId }
    var picked by remember { mutableStateOf<String?>(null) }
    val seminar = seminars.firstOrNull { it.id == picked } ?: seminars.firstOrNull()
    val matchupOffered = mode == AiSession.MODE_TUNE || mode == AiSession.MODE_STUDY || mode == AiSession.MODE_PRINCIPLES
    var against by remember { mutableStateOf<Pair<String, String>?>(null) }
    var others by remember { mutableStateOf(emptyList<Pair<String, String>>()) }
    // The library's deck ids, so a course whose deck was deleted shows as orphaned (2026-12, `CourseOrphans`).
    var deckIds by remember { mutableStateOf<Set<String>?>(null) }
    var orphanSaid by remember { mutableStateOf<String?>(null) }
    var orphansVersion by remember { mutableStateOf(0) }
    LaunchedEffect(ai.h.builder.deckId) {
        val all = runCatching { ai.h.deps.deckRepository.all() }.getOrDefault(emptyList())
        deckIds = all.map { it.entry.id }.toSet()
        others = all
            .map { it.entry.id to it.entry.name.ifBlank { "Untitled" } }
            .filter { it.first != ai.h.builder.deckId }
            .sortedBy { it.second.lowercase() }
    }
    MuDialog(
        title = "Fine Tuning · $deck",
        onDismiss = { ai.tuneAsk = false },
        width = 560.dp,
        description = "Three ways for ${ai.name} to learn how this deck plays, one to write it up for you to read, and one to tidy what it knows. What it learns goes into the deck's guide — a document it keeps across sessions — and each session ends with a report and its confidence, as a PDF.",
        footer = {
            MuButton("Cancel", { ai.tuneAsk = false }, variant = BtnVariant.GHOST)
            MuButton(
                when (mode) {
                    AiSession.MODE_STUDY -> "Start studying"
                    AiSession.MODE_PRINCIPLES -> "Start learning"
                    AiSession.MODE_REFACTOR -> "Start refactoring"
                    AiSession.MODE_WRITE -> "Start writing"
                    AiSession.MODE_SEMINAR -> "Start learning"
                    AiSession.MODE_COURSE -> "Open the course"
                    else -> "Start teaching"
                },
                {
                    if (course) {
                        if (ai.courses.prepare(address) != null) {
                            ai.tuneAsk = false
                            ai.setOpen(true)
                        }
                    } else {
                        ai.startTuning(mode, intensity, against.takeIf { matchupOffered }, seminar = seminar.takeIf { mode == AiSession.MODE_SEMINAR })
                    }
                },
                variant = BtnVariant.PRIMARY,
                arrow = true,
                enabled = saved && ai.configured && (mode != AiSession.MODE_REFACTOR || guided) && (!course || address.isNotBlank()),
                reason = when {
                    !saved -> "Save the deck first"
                    !ai.configured -> "Set up ${ai.name} first"
                    course -> "Paste the course's address"
                    else -> "The guide is empty: teach or study the deck first"
                },
            )
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Choice(
                "I'll teach you",
                "${ai.name} asks about the deck one question at a time — the plan, the lines, what each card is for, what you fear — " +
                    "and writes down what you say. You know things no list online does.",
                selected = mode == AiSession.MODE_TUNE,
            ) { mode = AiSession.MODE_TUNE }
            Choice(
                "Study it yourself",
                "${ai.name} reads every card, the archetype's page and how recent tournament lists build it, works out the lines " +
                    "and thinks out loud as it goes, so you learn with it. Then it asks what it could not settle.",
                selected = mode == AiSession.MODE_STUDY,
            ) { mode = AiSession.MODE_STUDY }
            Choice(
                "Learn it from first principles",
                "${ai.name} reads only the cards and the rules — no guides, no lists, nothing online — and works out what the deck is " +
                    "trying to do and how its cards pair, interact and connect, thinking out loud as it goes.",
                selected = mode == AiSession.MODE_PRINCIPLES,
            ) { mode = AiSession.MODE_PRINCIPLES }
            // The reader's guide (1.0.67): a book for people, written a chapter at a time from what it knows.
            Choice(
                "Write the reader's guide",
                "${ai.name} writes a book about the deck for you to read — the lessons, every line with the board after each play, " +
                    "where it breaks, each matchup, hands to solve — a chapter at a time, from its notes and the cards. Read it in the app or as a PDF.",
                selected = mode == AiSession.MODE_WRITE,
            ) { mode = AiSession.MODE_WRITE }
            if (guided) {
                Choice(
                    "Refactor the guide",
                    "${ai.name} rereads the whole guide against the cards and the list as it stands, drops what does not help — wrong, stale, " +
                        "generic, repeated, vague — sharpens the rest and puts it in order. You see every change before it is kept.",
                    selected = mode == AiSession.MODE_REFACTOR,
                ) { mode = AiSession.MODE_REFACTOR }
            }
            // Learn from a seminar (kai, 2026-12): what the person recorded teaching this deck, when one is kept.
            if (seminars.isNotEmpty()) {
                Choice(
                    "Learn from a seminar",
                    "${ai.name} reads a seminar you recorded — what you said about your card choices and the hands you played — part by " +
                        "part, and writes it into the guide and the playbook, each entry citing its moment. You see every change before it is kept.",
                    selected = mode == AiSession.MODE_SEMINAR,
                ) { mode = AiSession.MODE_SEMINAR }
                if (mode == AiSession.MODE_SEMINAR && seminars.size > 1) {
                    MuSelect(seminar, seminars, { s -> "${Seminars.day(s?.startedAt ?: 0)} · ${Seminars.clock(s?.durationMs ?: 0)}" }, { picked = it?.id }, small = true)
                }
            }
            // Study a course (kai, 2026-10): a guide someone wrote, studied on its own in the person's browser.
            Choice(
                "Study a course someone wrote",
                "Paste the address of a guide you own — a Metafy course, say. It opens in your browser for you to log in once; then " +
                    "${ai.name} reads it chapter by chapter at a person's pace, takes notes, and writes what it learned into the guide, citing it. " +
                    "You review every change when you come back.",
                selected = course,
            ) { mode = AiSession.MODE_COURSE }
            if (course) {
                MuInput(address, { address = it }, Modifier.fillMaxWidth(), placeholder = "https://metafy.gg/…", mono = true)
                Help(
                    "It only reads and follows the guide's own links: it never types, buys, posts, follows or signs out, and loads " +
                        "no more pages than a person would. A video chapter is played silently and read from its captions, or " +
                        "heard through the voice model on this computer (download it in Settings › Voice), with a picture kept at each new scene. " +
                        "The DuelingBook replays it links to are opened in the same browser and read move by move. " +
                        "Every page, picture and replay is kept on this computer, so nothing is opened twice.",
                    color = c.ink70,
                )
                ai.courses.problem?.let { Help(it, color = c.ink) }
                // Courses whose deck was deleted (W.md §12.1): kept, shown here, and pointed at the deck open in the builder.
                val ids = deckIds
                // Read off the frame thread (the review of the brain's finish): each course is a file.
                val orphans by produceState(emptyList<Course>(), ids, orphansVersion) {
                    value = if (ids == null) emptyList() else withContext(Dispatchers.IO) { CourseOrphans.orphaned(ai.courses.courses(), ids) }
                }
                val orphanScope = rememberCoroutineScope()
                if (orphans.isNotEmpty()) {
                    Micro("Courses of a deleted deck", color = c.ink45)
                    orphans.forEach { o ->
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Small("${o.label} · was for “${o.deckName.ifBlank { "a deck" }}”", Modifier.weight(1f), color = c.ink, maxLines = 2)
                            MuButton("Point at “$deck”", {
                                val to = ai.h.builder.deckId.orEmpty()
                                orphanScope.launch {
                                    val why = withContext(Dispatchers.IO) { ai.courses.repoint(o.id, to, deck, ids.orEmpty()) }
                                    orphanSaid = why ?: "“${o.label}” now belongs to “$deck”."
                                    orphansVersion++
                                }
                            }, size = BtnSize.SM, variant = BtnVariant.GHOST, enabled = saved)
                        }
                    }
                    Help(if (saved) "Its notes, pages, replays and exams go with it. What it wrote into the deleted deck's guide went with that deck; study it again to write it into this one." else "Save this deck to your library first.", color = c.ink70)
                }
                orphanSaid?.let { Help(it, color = c.ink) }
                // The replays kept, the courses' and your own (1.1.51).
                MuButton("Replays", { ai.replays.open = true }, size = BtnSize.SM, variant = BtnVariant.GHOST, arrow = true)
            }
            if (matchupOffered) {
                Micro("A matchup, too", color = c.ink45)
                MuSelect(
                    against,
                    listOf<Pair<String, String>?>(null) + others,
                    { it?.let { (_, name) -> "Against $name" } ?: "No — the deck alone" },
                    { against = it },
                    Modifier.fillMaxWidth(),
                )
                Help(
                    if (others.isEmpty()) "Save the opponent's list as a deck of your library (import it, paste a ydke:// code or send a picture) to study a matchup."
                    else if (against == null) "Pick the deck you expect to face, and ${ai.name} learns that matchup with this deck: their plan from their cards, " +
                        "where each interruption lands both ways, the rulings it rests on, going first and second, and siding."
                    else if (mode == AiSession.MODE_TUNE) "You teach the matchup too: ${ai.name} asks how you play it, step by step."
                    else "After the deck, ${ai.name} reads every card of “${against?.second.orEmpty()}” and maps the matchup both ways, then reads its key decisions back for you to correct.",
                    color = c.ink70,
                )
            }
            if (!course) Micro("Intensity", color = c.ink45)
            if (!course) Segmented(intensity, TuneIntensity.entries, { it.label }, { intensity = it })
            if (!course) Small(if (study) intensity.studyTime else intensity.teachTime, color = c.ink)
            if (!course) Help(
                when (mode) {
                    AiSession.MODE_STUDY -> intensity.studies
                    AiSession.MODE_PRINCIPLES -> "About ${intensity.steps} rounds of reading and reasoning, from the card text alone."
                    AiSession.MODE_SEMINAR -> "About ${intensity.steps * 2} rounds: the seminar read a part at a time, each written up as it goes."
                    AiSession.MODE_REFACTOR -> when (intensity) {
                        TuneIntensity.QUICK -> "A quick pass: drops and merges, checking only what looks wrong."
                        TuneIntensity.STANDARD -> "Checks the claims that matter against the cards."
                        TuneIntensity.DEEP -> "Checks every line and claim against the card text, step by step."
                    }
                    AiSession.MODE_WRITE -> when (intensity) {
                        TuneIntensity.QUICK -> "The essentials: the deck on one page, the lessons, how it works, the main lines and the matchups."
                        TuneIntensity.STANDARD -> "Every chapter but the card-by-card, building and rulings ones; the lines and matchups that matter."
                        TuneIntensity.DEEP -> "Every chapter, every line and every matchup, each step checked against the card text."
                    } + if (guided) "" else " With no notes on the deck yet, it studies the cards as it writes."
                    else -> "About ${intensity.questions} questions, one at a time; stop whenever you like."
                } + if (mode == AiSession.MODE_REFACTOR || mode == AiSession.MODE_WRITE) "" else " It may add up to ${com.kaiharimoto.mastertool.core.ai.memory.GuideBudget.grouped(intensity.guideBudget)} characters to the guide.",
                color = c.ink70,
            )
            if (!saved) Help("Save “$deck” first: the guide belongs to a saved deck.", color = c.ink)
        }
    }
}

/**
 * Learn About You's way in (1.0.54): how long an interview about the person, and a start. Not
 * about a deck, so it needs none; what it learns is their profile, read in every conversation.
 */
@Composable
fun ProfileLauncher(ai: AiState) {
    if (!ai.profileAsk) return
    val c = Mu.colors
    var intensity by remember { mutableStateOf(TuneIntensity.of(ai.prefs.tuneIntensity)) }
    MuDialog(
        title = "Learn About You",
        onDismiss = { ai.profileAsk = false },
        width = 520.dp,
        description = "${ai.name} interviews you — your goals, your preferences, how you work — and keeps what it learns as your profile, " +
            "which it reads in every conversation. It builds on it each time, and you can read or edit it whenever you like.",
        footer = {
            MuButton("Your profile", { ai.profileAsk = false; ai.openProfile() }, variant = BtnVariant.GHOST)
            MuButton("Cancel", { ai.profileAsk = false }, variant = BtnVariant.GHOST)
            MuButton("Start", { ai.startProfile(intensity) }, variant = BtnVariant.PRIMARY, arrow = true, enabled = ai.configured, reason = "Set up ${ai.name} first")
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Micro("Intensity", color = c.ink45)
            Segmented(intensity, TuneIntensity.entries, { it.label }, { intensity = it })
            Small(intensity.teachTime, color = c.ink)
            Help("About ${intensity.questions} questions, one at a time; stop whenever you like.", color = c.ink70)
        }
    }
}
