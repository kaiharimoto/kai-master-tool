package com.kaiharimoto.neue.ai.course

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.StudyQueue
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words

/**
 * A course study in the panel, under its head while there is one: what it studies, what it is doing, and the person's
 * few controls — Begin once they are logged in, then Pause, Go on and Stop. Words only, space round it.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CourseStrip(ai: AiState) {
    val studies = ai.courses
    val exams = ai.exams
    val shown = studies.current
    // A finished course stays only while it has more to study (the replays it links to, 1.1.41).
    val more = shown != null && shown.state == Course.State.DONE && !studies.running && StudyQueue.more(shown, studies.canWatch)
    val studying = shown != null && !(shown.state == Course.State.DONE && !studies.running && !more)
    // The exam is the measure once the study is done (1.1.47: a finished course hid it): the deck in view's latest course
    // with held-out replays read, while no study is on screen.
    val deckId = ai.h.builder.deckId
    val examCourse = if (studying) shown else remember(deckId, studies.running, exams.running, shown?.id) {
        studies.courses().firstOrNull { it.deckId == deckId && heldRead(it) > 0 }
    }
    val course = (if (studying) shown else examCourse) ?: return
    Column(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Label((if (studying) "Studying · " else "Exam · ") + course.label)
        if (studying) {
            val of = course.chapters.size
            val replays = course.replays.size
            val progress = (if (of > 0) " · ${course.done} of $of chapters" else "") + if (replays > 0) " · ${course.replaysDone} of $replays replays" else ""
            Words(studies.line.ifBlank { "Ready" } + progress)
            // A stop sets both the line and the problem: said once (kai, 2026-10: it said it twice in a row).
            studies.problem?.takeIf { it != studies.line }?.let { Words(it, medium = true) }
        }
        // The exam (mastery's measure): how the last sitting went, or what it is doing now — this course's alone. The control
        // (wave 1, 2026-11: the same positions with nothing learned) is its own line, never taken for the last exam.
        val lastExam = remember(course.deckId, course.id, exams.running) { exams.last(course, control = false) }
        val lastControl = remember(course.deckId, course.id, exams.running) { exams.last(course, control = true) }
        if (exams.lineCourse == course.id && (exams.running || exams.line.isNotBlank())) {
            Words(exams.line)
        } else {
            lastExam?.let { Words("Last exam: " + it.words()) }
            lastControl?.let { Words(it.words()) }
        }
        studies.copySaid?.let { Words(it) }
        // What is kept on this computer, said once: the course never needs its pages opened again but to watch a video.
        if (studying) {
            val kept = course.chapters.count { it.saved }
            val pictures = course.chapters.sumOf { it.pictures }
            if (kept > 0) Words("Kept on this computer: $kept of ${course.chapters.size} pages" + (if (pictures > 0) ", $pictures pictures" else "") +
                (course.replays.count { it.state == Chapter.State.READ || it.state == Chapter.State.NOTED }.takeIf { it > 0 }?.let { ", $it replays" } ?: "") + ".", quiet = true)
        }
        // Videos waiting for the voice model are said plainly: until it is downloaded, they are not heard.
        val waiting = course.chapters.count { it.hasVideo && !it.watched }
        if (studying && waiting > 0 && !studies.canWatch) Words("$waiting chapter video${if (waiting == 1) "" else "s"} without captions wait for the voice model: download it in Settings › Voice, and they are watched next.", medium = true)
        // The panel is narrow: the controls wrap rather than run off its edge.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            // A study and an exam never run together: the exam asks one state of knowledge (1.1.47).
            val sitting = exams.running
            // The one to press stands last on its line, in Medium (NEUE-UI §6.2): Begin, or Study it in depth.
            val begin = studying && studies.awaitingLogin
            val deeper = studying && !studies.awaitingLogin && !studies.running && more
            if (studying) when {
                studies.awaitingLogin -> Unit
                studies.running -> {
                    // Waiting out the model's limit or the network (1.1.46): the person may try at once.
                    if (course.retryAt > 0) Action("Try now", { studies.tryNow() })
                    Action("Pause", { studies.pause() })
                }
                more -> Unit
                // Studying but not running (the app opened without a connection or a browser, or the study ended
                // unexpectedly): Go on, never a strip with only Stop (1.1.47).
                course.state == Course.State.PAUSED || course.state == Course.State.BLOCKED || course.state == Course.State.STUDYING ->
                    Action("Go on", { studies.resume() }, enabled = ai.configured && !sitting, reason = if (sitting) EXAM_GOING else "Set up ${ai.name} first")
            }
            // The exam: the held-out replays' turns, asked and graded (not while it studies — the study is reading them in).
            if (sitting) Action(if (exams.control) "Stop the control" else "Stop the exam", { exams.stop() })
            else if (heldRead(course) > 0) {
                val why = exams.refusal(course)
                Action("Take the exam", { exams.start(course); studies.monitor.open = true }, enabled = ai.configured && why == null, reason = why ?: "Set up ${ai.name} first")
                // The control: the same positions with nothing learned, what the exam's score is held against.
                Action("Sit the control", { exams.start(course, control = true); studies.monitor.open = true }, enabled = ai.configured && why == null, reason = why ?: "Set up ${ai.name} first")
            }
            // What is kept on this computer (1.1.51): the replays, read in the library; the whole course, as one file.
            if (course.replays.any { it.state == Chapter.State.READ || it.state == Chapter.State.NOTED }) Action("Replays", { ai.replays.open = true }, opens = true)
            if (course.chapters.any { it.state == Chapter.State.READ || it.state == Chapter.State.NOTED }) Action("Save a copy", { studies.saveCopy(course) })
            // Watch it study (kai, 2026-10): what it reads beside what it writes, live.
            if (studies.running || sitting || studies.monitor.written.isNotEmpty()) Action("Watch", { studies.monitor.open = true }, opens = true)
            if (studying) {
                if (more) Action("Not now", { studies.dismiss() })
                else Action("Stop", { studies.stop() })
            }
            if (begin) Action("Begin", { studies.begin() }, primary = true, goes = true, enabled = !sitting, reason = EXAM_GOING)
            if (deeper) Action("Study it in depth", { studies.resume() }, primary = true, enabled = ai.configured && !sitting, reason = if (sitting) EXAM_GOING else "Set up ${ai.name} first")
        }
    }
}

/** Held-out replays of [course] read: what the exam can ask. */
private fun heldRead(course: Course): Int = course.replays.count { it.exam && (it.state == Chapter.State.READ || it.state == Chapter.State.NOTED) }

private const val EXAM_GOING = "The exam is being sat: stop it first, or let it finish."
