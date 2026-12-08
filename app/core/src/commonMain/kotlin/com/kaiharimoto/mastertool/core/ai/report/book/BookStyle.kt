package com.kaiharimoto.mastertool.core.ai.report.book

import kotlin.math.floor
import kotlin.math.round

/**
 * The book's seam to Ai's one writing style (kai, 2026-12-08: "this writing style should probably be a part of the harness
 * as well"; docs/harness/DECISIONS.md). The style is `core/ai/style/WritingStyle`, owned by `claude/ai-lab` — its text in
 * every prompt that writes at length, its book part in the write and refactor prompts, `full()` for the prose pass, and
 * `measure()` for the numbers a pass is reported with. **There is no second style text**: the book reads it through here,
 * and `docs/guide/STYLE.md` says only what is the book's own.
 *
 * Until `WritingStyle` is on `main` this is a stub that says so: [version] 0, no [full] text and no [measure]s, and a
 * pass's result says the measures are not in this build. When it lands, each member becomes one line —
 * `WritingStyle.VERSION`, `WritingStyle.full()`, and `WritingStyle.measure(paragraphs)` read into [Measure]s — and
 * nothing else in the book changes.
 *
 * Measures are reported, never gates (DECISIONS 2026-12-08): kai's pick decides whether a pass reads better.
 */
object BookStyle {
    /** The style's version, recorded beside each pass's result; 0 while the style is not in this build. */
    val version: Int get() = 0

    /** The whole style a prose pass writes to: `WritingStyle.full()`. Empty while it is not in this build. */
    fun full(): String = ""

    /** One measure of prose, by its `WritingStyle.Measures` name, and its value. */
    data class Measure(val name: String, val value: Double)

    /** [paragraphs]' measures (`WritingStyle.measure`), or null while the style is not in this build. */
    @Suppress("UNUSED_PARAMETER")
    fun measure(paragraphs: List<String>): List<Measure>? = null

    /**
     * The line a pass's result carries: each measure before and after, with the style's version — or that the measures are
     * not in this build. Words only; never a verdict.
     */
    fun report(before: List<String>, after: List<String>): String {
        val a = measure(before)
        val b = measure(after)
        if (a == null || b == null) return "Style measures: not in this build yet (Ai's writing style has not reached it)."
        val byName = a.associateBy { it.name }
        return "Style measures (style v$version), before → after: " + b.mapNotNull { m ->
            byName[m.name]?.let { "${m.name} ${shown(it.value)} → ${shown(m.value)}" }
        }.joinToString("; ") + "."
    }

    private fun shown(v: Double): String = if (v == floor(v)) v.toLong().toString() else (round(v * 10) / 10).toString()
}
