package com.kaiharimoto.neue.ai.feedback

import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.neue.ai.AiFiles
import java.util.UUID

/**
 * The person's one-tap feedback (AUTONOMY §3), `<data>/ai/feedback.jsonl`: a line a tap, appended, never rewritten here (sync
 * merges both sides' by id). **The person's alone**: the desk's own controls (the chat's crew review, the advisor's journal)
 * and the phone's signed tap call [tap]; no tool, action or operator path does (`FeedbackLawTest`).
 */
class FeedbackStore(private val files: AiFiles) {
    /** [kind] on [target], given at [via]: kept, or null when either is not one a tap may be. Off the frame thread. */
    @Synchronized
    fun tap(target: String, kind: String, via: String = Feedback.DESK): Tap? {
        if (kind !in Feedback.KINDS || !Feedback.known(target)) return null
        val t = Tap(UUID.randomUUID().toString(), System.currentTimeMillis(), target, kind, via.take(80))
        val f = files.file(Feedback.FILE)
        f.parentFile?.mkdirs()
        f.appendText(Feedback.line(t) + "\n")
        return t
    }

    /** Every tap kept. */
    fun all(): List<Tap> = Feedback.read(files.read(Feedback.FILE))
}
