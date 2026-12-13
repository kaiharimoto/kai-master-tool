package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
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
import com.kaiharimoto.neue.kit.NuDialog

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
    NuDialog(
        title = "Fine Tuning · $deck",
        onDismiss = { ai.tuneAsk = false },
        width = 560.dp,
        description = "Three ways for ${ai.name} to learn how this deck plays, one to write it up for you to read, and one to tidy what it knows. What it learns goes into the deck's guide — a document it keeps across sessions — and each session ends with a report and its confidence, as a PDF.",
        footer = {
            Action("Cancel", { ai.tuneAsk = false })
            Action(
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
                            if (ai.h.neue.reading == ai.h.builder.deckId) ai.h.neue.reading = null
                            ai.setOpen(true)
                        }
                    } else {
                        ai.startTuning(mode, intensity, against.takeIf { matchupOffered }, seminar = seminar.takeIf { mode == AiSession.MODE_SEMINAR })
                    }
                },
                primary = true,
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
        // Board `04-dialog`: the ways as big choices a line apart (§6.5 A), then what the chosen one asks, each part a line apart.
        Form {
            Option(
                "I'll teach you",
                "${ai.name} asks about the deck one question at a time — the plan, the lines, what each card is for, what you fear — " +
                    "and writes down what you say. You know things no list online does.",
                selected = mode == AiSession.MODE_TUNE,
            ) { mode = AiSession.MODE_TUNE }
            Option(
                "Study it yourself",
                "${ai.name} reads every card, the archetype's page and how recent tournament lists build it, works out the lines " +
                    "and thinks out loud as it goes, so you learn with it. Then it asks what it could not settle.",
                selected = mode == AiSession.MODE_STUDY,
            ) { mode = AiSession.MODE_STUDY }
            Option(
                "Learn it from first principles",
                "${ai.name} reads only the cards and the rules — no guides, no lists, nothing online — and works out what the deck is " +
                    "trying to do and how its cards pair, interact and connect, thinking out loud as it goes.",
                selected = mode == AiSession.MODE_PRINCIPLES,
            ) { mode = AiSession.MODE_PRINCIPLES }
            // The reader's guide (1.0.67): a book for people, written a chapter at a time from what it knows.
            Option(
                "Write the reader's guide",
                "${ai.name} writes a book about the deck for you to read — the lessons, every line with the board after each play, " +
                    "where it breaks, each matchup, hands to solve — a chapter at a time, from its notes and the cards. Read it in the app or as a PDF.",
                selected = mode == AiSession.MODE_WRITE,
            ) { mode = AiSession.MODE_WRITE }
            if (guided) {
                Option(
                    "Refactor the guide",
                    "${ai.name} rereads the whole guide against the cards and the list as it stands, drops what does not help — wrong, stale, " +
                        "generic, repeated, vague — sharpens the rest and puts it in order. You see every change before it is kept.",
                    selected = mode == AiSession.MODE_REFACTOR,
                ) { mode = AiSession.MODE_REFACTOR }
            }
            // Learn from a seminar (kai, 2026-12): what the person recorded teaching this deck, when one is kept.
            if (seminars.isNotEmpty()) {
                Option(
                    "Learn from a seminar",
                    "${ai.name} reads a seminar you recorded — what you said about your card choices and the hands you played — part by " +
                        "part, and writes it into the guide and the playbook, each entry citing its moment. You see every change before it is kept.",
                    selected = mode == AiSession.MODE_SEMINAR,
                ) { mode = AiSession.MODE_SEMINAR }
                if (mode == AiSession.MODE_SEMINAR && seminars.size > 1) {
                    Labelled("The seminar") {
                        Choice.menu(seminar, seminars, { s -> "${Seminars.day(s?.startedAt ?: 0)} · ${Seminars.clock(s?.durationMs ?: 0)}" }, { picked = it?.id }, name = "seminar")
                    }
                }
            }
            // Study a course (kai, 2026-10): a guide someone wrote, studied on its own in the person's browser.
            Option(
                "Study a course someone wrote",
                "Paste the address of a guide you own — a Metafy course, say. It opens in your browser for you to log in once; then " +
                    "${ai.name} reads it chapter by chapter at a person's pace, takes notes, and writes what it learned into the guide, citing it. " +
                    "You review every change when you come back.",
                selected = course,
            ) { mode = AiSession.MODE_COURSE }
            if (course) {
                Column {
                    Field(address, { address = it }, Modifier.fillMaxWidth(), label = "The course's address", placeholder = "https://metafy.gg/…")
                    Words(
                        "It only reads and follows the guide's own links: it never types, buys, posts, follows or signs out, and loads " +
                            "no more pages than a person would. A video chapter is played silently and read from its captions, or " +
                            "heard through the voice model on this computer (download it in Settings › Voice), with a picture kept at each new scene. " +
                            "The DuelingBook replays it links to are opened in the same browser and read move by move. " +
                            "Every page, picture and replay is kept on this computer, so nothing is opened twice.",
                        quiet = true,
                    )
                    ai.courses.problem?.let { Words(it) }
                }
                // Courses whose deck was deleted (W.md §12.1): kept, shown here, and pointed at the deck open in the builder.
                val ids = deckIds
                // Read off the frame thread (the review of the brain's finish): each course is a file.
                val orphans by produceState(emptyList<Course>(), ids, orphansVersion) {
                    value = if (ids == null) emptyList() else withContext(Dispatchers.IO) { CourseOrphans.orphaned(ai.courses.courses(), ids) }
                }
                val orphanScope = rememberCoroutineScope()
                if (orphans.isNotEmpty()) Labelled("Courses of a deleted deck") {
                    orphans.forEach { o ->
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Words("${o.label} · was for “${o.deckName.ifBlank { "a deck" }}”", Modifier.weight(1f), maxLines = 2)
                            Action("Point at “$deck”", {
                                val to = ai.h.builder.deckId.orEmpty()
                                orphanScope.launch {
                                    val why = withContext(Dispatchers.IO) { ai.courses.repoint(o.id, to, deck, ids.orEmpty()) }
                                    orphanSaid = why ?: "“${o.label}” now belongs to “$deck”."
                                    orphansVersion++
                                }
                            }, enabled = saved, reason = "Save this deck to your library first")
                        }
                    }
                    Words(if (saved) "Its notes, pages, replays and exams go with it. What it wrote into the deleted deck's guide went with that deck; study it again to write it into this one." else "Save this deck to your library first.", quiet = true)
                    orphanSaid?.let { Words(it) }
                }
                // The replays kept, the courses' and your own (1.1.51).
                Action("Replays", { ai.replays.open = true }, Modifier.flushStart(), opens = true)
            }
            if (matchupOffered) Labelled("A matchup, too") {
                Choice.menu(
                    against,
                    listOf<Pair<String, String>?>(null) + others,
                    { it?.let { (_, name) -> "Against $name" } ?: "No — the deck alone" },
                    { against = it },
                    name = "matchup",
                )
                Words(
                    if (others.isEmpty()) "Save the opponent's list as a deck of your library (import it, paste a ydke:// code or send a picture) to study a matchup."
                    else if (against == null) "Pick the deck you expect to face, and ${ai.name} learns that matchup with this deck: their plan from their cards, " +
                        "where each interruption lands both ways, the rulings it rests on, going first and second, and siding."
                    else if (mode == AiSession.MODE_TUNE) "You teach the matchup too: ${ai.name} asks how you play it, step by step."
                    else "After the deck, ${ai.name} reads every card of “${against?.second.orEmpty()}” and maps the matchup both ways, then reads its key decisions back for you to correct.",
                    quiet = true,
                )
            }
            if (!course) Labelled("Intensity") {
                Choice.row(intensity, TuneIntensity.entries, { it.label }, { intensity = it }, Modifier.flushStart())
                Words(if (study) intensity.studyTime else intensity.teachTime)
                Words(
                    quiet = true,
                    text = when (mode) {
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
                )
            }
            if (!saved) Words("Save “$deck” first: the guide belongs to a saved deck.")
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
    var intensity by remember { mutableStateOf(TuneIntensity.of(ai.prefs.tuneIntensity)) }
    NuDialog(
        title = "Learn About You",
        onDismiss = { ai.profileAsk = false },
        width = 520.dp,
        description = "${ai.name} interviews you — your goals, your preferences, how you work — and keeps what it learns as your profile, " +
            "which it reads in every conversation. It builds on it each time, and you can read or edit it whenever you like.",
        footer = {
            Action("Your profile", { ai.profileAsk = false; ai.openProfile() }, opens = true)
            Action("Cancel", { ai.profileAsk = false })
            Action("Start the interview", { ai.startProfile(intensity) }, primary = true, enabled = ai.configured, reason = "Set up ${ai.name} first")
        },
    ) {
        Labelled("Intensity") {
            Choice.row(intensity, TuneIntensity.entries, { it.label }, { intensity = it }, Modifier.flushStart())
            Words(intensity.teachTime)
            Words("About ${intensity.questions} questions, one at a time; stop whenever you like.", quiet = true)
        }
    }
}
