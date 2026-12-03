package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Competency
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import kotlin.math.roundToInt

/**
 * The guide's front page (Phase X, `X.md` §10.1): the book organised around winning the event, a reserved chapter written
 * whole by code from the ratings and the stores — where you stand, readiness by part, what to read first, how to win each
 * matchup, and what is still weak. **Every number shows its source; a number with none is not drawn**
 * (`RegionalViewTest.everyNumberHasItsSource`). Simulated and real results are shown side by side, never added.
 */
object RegionalView {
    const val ID = ProgressChapter.RESERVED_FIRST
    const val SOURCE = ProgressChapter.SOURCE

    /** A number with its range and source; drawn only when [source] is not blank. */
    data class Sourced(val value: Double, val low: Double, val high: Double, val source: String)

    data class Matchup(
        val part: Part,
        val theirPlan: String = "",
        val yourLine: String = "",
        val side: String = "",
        val win: Sourced? = null,
        val chapter: String = "",
        val missing: List<String> = emptyList(),
    )

    data class Input(
        val deckName: String,
        /** The match win from the person's own logged games (`EventOdds`). */
        val fromGames: Sourced?,
        /** The match win from simulated series (`SeriesReading`), never added to [fromGames]. */
        val fromSeries: Sourced?,
        /** The weekly sealed exam, one whole-deck number: shown, never a reading of any part. */
        val exam: Sourced?,
        val parts: List<Part>,
        val ratings: Map<String, Rating>,
        val readiness: Map<String, Competency.Readiness>,
        val matchups: List<Matchup>,
        /** Each weak part with what the swarm is doing about it now. */
        val doing: Map<String, String> = emptyMap(),
        /** The chapter teaching each part, by part id. */
        val chapters: Map<String, String> = emptyMap(),
    )

    fun build(i: Input): GuideBook.Chapter {
        fun pct(x: Double) = "${(x * 100).roundToInt()} %"
        fun sourced(label: String, s: Sourced?): List<String>? = s?.takeIf { it.source.isNotBlank() }?.let { listOf(label, "${pct(it.value)} (${pct(it.low)}–${pct(it.high)})", it.source) }
        val stand = listOfNotNull(
            sourced("Match win, from your games", i.fromGames),
            sourced("Match win, from simulated series", i.fromSeries),
            sourced("The sealed exam, whole deck", i.exam),
        )
        val ready = i.parts.sortedByDescending { it.weight }.map { p ->
            val r = i.ratings[p.id]
            val rd = i.readiness[p.id]
            listOf(
                p.words,
                if (r == null) "not rated" else "${pct(r.low)}–${pct(r.high)}" + if (r.kind == Rating.ESTIMATE) " (estimate)" else "",
                when {
                    rd == null || r == null -> "not measured yet"
                    rd.ready -> "ready"
                    else -> rd.missing.joinToString("; ")
                },
                if (r == null) "nothing measured" else r.readings.joinToString("; ") { it.source }.ifBlank { "the planner's estimate" },
            )
        }
        val readFirst = i.parts.filter { i.readiness[it.id]?.ready == true }
            .sortedWith(compareBy<Part>({ ORDER.indexOf(it.kind).let { k -> if (k < 0) ORDER.size else k } }, { -it.weight }))
            .mapNotNull { p -> i.chapters[p.id]?.let { "**${p.words}** — read chapter “$it”" } }
        val matchups = i.matchups.sortedByDescending { it.part.weight }.flatMap { m ->
            buildList {
                add(Block.Text("**${m.part.words}**" + if (m.chapter.isNotBlank()) " — chapter “${m.chapter}”" else "", id = "$ID/m/${m.part.target}/head"))
                if (m.missing.isNotEmpty()) add(Block.Callout("Not ready: " + m.missing.joinToString("; "), "warn", id = "$ID/m/${m.part.target}/missing"))
                if (m.theirPlan.isNotBlank()) add(Block.Text(m.theirPlan, label = "Their plan", id = "$ID/m/${m.part.target}/plan"))
                if (m.yourLine.isNotBlank()) add(Block.Text(m.yourLine, label = "Your line", id = "$ID/m/${m.part.target}/line"))
                if (m.side.isNotBlank()) add(Block.Text(m.side, label = "Side", id = "$ID/m/${m.part.target}/side"))
                sourced("Paired win rate", m.win)?.let { add(Block.Table(listOf("What", "Value", SOURCE), listOf(it), "$ID/m/${m.part.target}/win")) }
            }
        }
        val weak = i.parts.map { p -> p to (1.0 - (i.ratings[p.id]?.low ?: 0.0)) * p.weight }.sortedByDescending { it.second }.take(5)
        val sections = buildList {
            add(GuideBook.Section("$ID/stand", "Where you stand", listOf(
                if (stand.isEmpty()) Block.Text("Nothing measured yet: log games in Prep, or let the swarm play series.", id = "$ID/stand/none")
                else Block.Table(listOf("What", "Value", SOURCE), stand, "$ID/stand/t"),
            )))
            add(GuideBook.Section("$ID/ready", "Readiness by part", listOf(Block.Table(listOf("Part", "Rating", "Ready", SOURCE), ready, "$ID/ready/t"))))
            add(GuideBook.Section("$ID/first", "Read first", if (readFirst.isEmpty()) listOf(Block.Text("No part is ready yet.", id = "$ID/first/none")) else readFirst.mapIndexed { k, t -> Block.Text(t, id = "$ID/first/$k") }))
            if (matchups.isNotEmpty()) add(GuideBook.Section("$ID/matchups", "How to win each matchup", matchups))
            add(GuideBook.Section("$ID/weak", "Still weak", weak.map { (p, _) ->
                Block.Text("**${p.words}** — " + (i.doing[p.id] ?: "waiting its turn"), id = "$ID/weak/${p.id}")
            }))
        }
        return GuideBook.Chapter(ID, "Winning the regional with ${i.deckName}", "Written by the app from what was measured; every number names its source.", sections)
    }

    /** The order a player needs the parts in: the plan, the openers, then the matchups by share. */
    private val ORDER = listOf(Parts.PLAN, Parts.LINES, Parts.DECISIONS, Parts.MATCHUP, Parts.SIDING, Parts.FIELD, Parts.RULINGS, Parts.GUIDE)

    /** [book] with [chapter] first (§10.1). */
    fun into(book: GuideBook?, chapter: GuideBook.Chapter, title: String): GuideBook {
        val b = book ?: GuideBook(title = title)
        return b.copy(chapters = listOf(chapter) + b.chapters.filter { it.id != chapter.id })
    }

    /** Every number is in a table row with a non-blank source, and no text block holds a percentage. */
    fun everyNumberHasItsSource(c: GuideBook.Chapter): Boolean = c.sections.all { s ->
        s.blocks.all { b ->
            when (b) {
                is Block.Table -> b.header.lastOrNull() == SOURCE && b.rows.all { it.lastOrNull()?.isNotBlank() == true }
                is Block.Text -> !Regex("\\d+ ?%").containsMatchIn(b.text)
                is Block.Callout -> !Regex("\\d+ ?%").containsMatchIn(b.text)
                else -> true
            }
        }
    }
}
