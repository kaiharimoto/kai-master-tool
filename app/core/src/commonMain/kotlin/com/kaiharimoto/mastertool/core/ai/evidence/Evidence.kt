package com.kaiharimoto.mastertool.core.ai.evidence

import com.kaiharimoto.mastertool.core.ai.crew.KnowledgeReach
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.SeminarTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import com.kaiharimoto.mastertool.core.ai.report.book.SuggestionsTool

/**
 * Whether what Ai is about to write into a deck's guide has its numbers' proof in the conversation (1.0.98, the
 * evidence ledger). A percentage, odds or a probability must be one a tool computed in this conversation, or one the
 * person said; otherwise the write is refused with what to do instead — compute it, drop it, or say it is an estimate.
 */
object Evidence {
    /** Something said in the conversation a number can be read from: a tool's answer, or the person's own words. */
    data class Source(val tool: String, val input: String, val content: String)

    /** The person, as a source: in Fine Tuning they are the one who knows. */
    const val PERSON = "the person"

    /** The tools whose answers depend on the deck: their numbers go stale when it changes. */
    val DECK_TOOLS = setOf(
        "hand_odds", "world_tool", "world_run", "code_run", "analyze_deck", "expected_winrate", "matchup_matrix", "validate_deck",
        // The Mapper's and Shootout's numbers are the deck's too (2026-10, the red team's finding 12): they go stale with it.
        "mapper_map", "mapper_starters", "mapper_library", "shootout_state", "shootout_results", "shootout_whatif", "field_profile", "field_compare", "deck_compare", "mapper_ablate", "deck_ratios",
        // A version comparison reads the deck's games by version (Phase G, G.8).
        "compare_versions", "run_instrument",
        // Shootout's own write-up into the guide (S4.3, `ShootoutWriteUp.TOOL`): read off the deck's hands.
        "shootout",
        // A line's reach on real hands (W.2a, `BrainChecks.sources`): the deck's, and its effects'.
        LINE_REACH,
    )

    /** An advisor's answer (O.3a): an opinion, never a source of a number. */
    const val CONSULT = "consult"

    /**
     * What one model says to another (the review of 7e31419e): an advisor's opinion, a helper's or an agent's report, a note
     * between agents — model words, never a source of a number, however it is worded. Every crew tool is here, so a new one
     * joins by being a crew tool (`EvidenceOpinionsTest`).
     */
    val OPINIONS: Set<String> = CrewTools.names + setOf(CONSULT, "delegate")

    /** A playbook line run on real hands by the brain's check (W.2a): it vouches for a line's rate as the goldfish does. */
    const val LINE_REACH = "line_reach"

    /** The Mapper's tools: what it counts of dealt hands vouches for a line as the goldfish's does ([simulated]). */
    val MAPPER_TOOLS = setOf("mapper_map", "mapper_starters", "mapper_library", "deck_compare", "mapper_ablate", "deck_ratios")

    /**
     * The tools whose answers are other people's words read from outside the app: a number found only there is what its
     * author claims, never something a check of ours computed. It is written as theirs — [attributed] — and kept as
     * [Proven.Status.QUOTED] (the course study, Phase 1).
     */
    val QUOTED_TOOLS = setOf(
        "web_fetch", "web_search", "watch_video", "archetype_guide", "rulings",
        "browser_read", "browser_elements", "browser_screenshot", "course_read", "course_frames", "course_pictures", "replay_read",
        // What the study wrote down from the course is still the author's word (1.1.47): a number found there is theirs.
        "course_open", "course_search", "playbook_read", "playbook_search",
    )

    /** Whether [s] is someone else's words read from outside: a number it holds is theirs to vouch for. */
    fun quoted(s: Source): Boolean = s.tool in QUOTED_TOOLS || scripted(s)

    /**
     * A script Ai wrote and ran free in a World (`docs/operator/REDTEAM.md` X5): its output is Ai's own code's say-so — a
     * `print("96.0%")` vouched as a deck tool before. A number found only there is a tier, never a check: written "(per a
     * World script)" and kept as [Proven.Status.QUOTED]. The app's instruments (`world_tool`, `run_instrument`) and Ai's
     * admitted packages (`code_run`) stay proofs.
     */
    val SCRIPT_TOOLS = setOf("world_run")

    /** Whether [s] is a free World script's output ([SCRIPT_TOOLS]). */
    fun scripted(s: Source): Boolean = s.tool in SCRIPT_TOOLS

    /** How an entry names a World script as the source of its number. */
    const val PER_SCRIPT = "(per a World script)"

    /**
     * The guide as it was before a write, as a source of the numbers the new entries keep from it (passed by the guide's
     * writer). Like [REREAD_TOOLS], Ai's own words read back.
     */
    const val CARRIED = "the guide"

    /**
     * The tools that read Ai's own memory back — the guide, its notes, its past conversations. A number found only there
     * is one Ai wrote before, not one a check computed now: it is judged as a quoted one, written as its author's
     * ("(per Joe)") unless a check computes it here too, or unless the ledger's record of the entry it was read from was
     * computed ([judge]'s `carried`). Before this, the distil's `memory_read` of the guide turned an author's number into
     * a checked one.
     */
    val REREAD_TOOLS = setOf("memory_read", "recall", "session_search")

    /**
     * The tools whose answers the app itself works out: the only ones a number is checked by ([computed]). Every other tool's
     * answer may hold words Ai wrote before — a World's file, the brain, the guide's own book, a web's shares, a rubric — so a
     * number found only there is read back, never checked, and a new tool vouches for nothing until it is named here.
     */
    val PROOFS: Set<String> = setOf(
        "hand_odds", "calculate", "analyze_deck", "validate_deck", "expected_winrate", "matchup_matrix",
        "compare_versions", "side_coverage", "side_choose", "similar_cards", "proposals_scored", "world_tool",
        "run_instrument", "code_run", "field_profile", "field_compare", "ygopro_field_snapshot", "match_results",
        "prep_state", "mapper_map", "mapper_starters", "mapper_library", "mapper_stress", "mapper_solve",
        "mapper_ablate", "deck_compare", "deck_ratios", "shootout_state", "shootout_results", "shootout_whatif",
        "duel_solve", "duel_search", "duel_ladder", "duel_records", "duel_review", "eval_heldout", "train_status",
        "course_replays", "playbook_check", "brain_check", "brain_measure",
        GOLDFISH, LINE_REACH, "shootout",
    )

    /** Whether the app worked [s] out, or the person said it. Of the guide's book, the deck's facts alone. */
    fun computed(s: Source): Boolean = s.tool in PROOFS || s.tool == PERSON || facts(s)

    private fun facts(s: Source): Boolean = s.tool == "reader_guide" && FACTS.containsMatchIn(s.input)

    private val FACTS = Regex(""""action"\s*:\s*"facts"""")

    /** Whether [s] is what was written before, read back: neither worked out, nor said, nor read outside, nor a script's. */
    fun reread(s: Source): Boolean = !computed(s) && !quoted(s) && s.tool !in OPINIONS

    /** What a number in the guide's book is held to ([forBook]). */
    class ForBook(
        /** Worked out by the app or said by the person, and the notes that stand on it. */
        val sources: List<String>,
        /** The answers of tools whose whole answer is a number. */
        val calculated: List<String>,
        /** Read outside or read back, estimates too: these stand behind words that say whose they are, and no others. */
        val heard: List<String>,
    )

    /** [sources] and the deck's [notes] sorted for the guide's book, by the rule [judge] holds the guide's entries to. */
    fun forBook(sources: List<Source>, notes: List<String>, admitted: (Source) -> Boolean = { false }): ForBook {
        val said = sources.filter { it.tool !in OPINIONS }
        val (vouch, other) = said.partition { computed(it) && (it.tool != CODE_RUN || (codeOf(it.content).isNotEmpty() && admitted(it))) }
        val (own, theirs) = notes.partition(::plain)
        return ForBook(
            vouch.filter { it.tool !in Numbers.BARE_TOOLS }.map { it.content } + own,
            vouch.filter { it.tool in Numbers.BARE_TOOLS }.map { it.content },
            other.filter { it.tool != CODE_RUN }.map { it.content } + theirs,
        )
    }

    /** Whether [text] states its numbers as checked: it says neither that they are an estimate nor whose they are. */
    fun plain(text: String): Boolean = !Numbers.isEstimate(text) && !attributed(text)

    /** The numbers of the book's [texts] nothing stands behind: [heard] only behind a text that says whose they are. */
    fun unsourced(texts: List<String>, sources: List<String>, calculated: List<String>, heard: List<String>): List<Numbers.Claimed> =
        texts.filter { !Numbers.isEstimate(it) }.flatMap { t -> Numbers.unsourced(t, if (attributed(t)) sources + heard else sources, calculated) }

    /**
     * Whether [entry] says whose number it is: "(per Joe, chapter 3)", "(quoted …)", "(source: …)" or "according to".
     * Only an explicit mark counts — "once per turn" is card text, not an attribution.
     */
    fun attributed(entry: String): Boolean = ATTRIBUTION.containsMatchIn(entry)

    private val ATTRIBUTION = Regex("""\((?:per|quoted|quoting|source:|from)\s[^)]*\)|\baccording\s+to\b""", RegexOption.IGNORE_CASE)

    /** The tools a stale number can be computed again with, by the app alone. */
    val RERUNNABLE = setOf("hand_odds", "world_tool", "expected_winrate", "matchup_matrix")

    /**
     * Words that claim a line or a hand reaches its board — "gets there", "goes off", "makes the board" — which, with a
     * percentage, only the goldfish may vouch for (Phase D step 4, [lineClaims]).
     */
    private val LINE = Regex(
        """\b(gets?\s+there|got\s+there|go(?:es)?\s+off|went\s+off|going\s+off|makes?\s+(?:the|its|this|that)\s+(?:end\s+)?board|made\s+(?:the|its|this|that)\s+(?:end\s+)?board|reach(?:es|ed)?\s+(?:the|its|this|that)\s+(?:end\s+)?board)\b""",
        RegexOption.IGNORE_CASE,
    )

    /**
     * Whether [entry] claims, with a number, that a line or a hand gets there, goes off or makes the board: such a number is
     * held to a `goldfish` source (the instrument through `world_tool`). Ai's own `world_run` simulation of play cannot vouch
     * for it — it did not use the written effects the app trusts.
     */
    fun lineClaims(entry: String): Boolean = LINE.containsMatchIn(entry) && Numbers.claimed(entry).isNotEmpty()

    /** Whether [s] is the goldfish's answer: the `goldfish` instrument run through `world_tool`. */
    fun goldfish(s: Source): Boolean =
        s.tool == GOLDFISH || (s.tool == "world_tool" && Regex(""""name"\s*:\s*"goldfish"""").containsMatchIn(s.input))

    /** Whether [s] played the deck's written effects out: the goldfish, or the Mapper over dealt hands. */
    fun simulated(s: Source): Boolean = goldfish(s) || s.tool in MAPPER_TOOLS || s.tool == LINE_REACH

    const val GOLDFISH = "goldfish"

    /** W.4d: a number Ai's own admitted code computed. Never the app's: shown apart, never CHECKED in the brain. */
    const val CODE_RUN = "code_run"

    /** The package line `code_run` writes ("code odds@1 #1a2b3c4d5e6f"), as "odds@1#1a2b3c4d5e6f"; empty when none. */
    fun codeOf(content: String): String =
        Regex("""(?m)^code ([A-Za-z][A-Za-z0-9_]*@\d+) #([0-9a-f]{12})$""").find(content)?.let { it.groupValues[1] + "#" + it.groupValues[2] }.orEmpty()

    /** The line `code_run` writes for [name]@[version] of the file with [hash]. */
    fun codeLine(name: String, version: Int, hash: String) = "code $name@$version #${hash.take(12)}"

    /** Whether [p] stands on Ai's own code: a proof by a package (shown apart from the app's own). */
    fun byCode(p: Proven): Boolean = p.proofs.any { it.code.isNotEmpty() }

    /** How a proof is said wherever it shows: "computed by Ai's code (odds@1)" apart from the app's own. */
    fun proofWords(p: Proof): String =
        if (p.code.isNotEmpty()) "computed by Ai's code (${p.code.substringBefore('#')})" else "computed by the app: " + p.tool + p.input.takeIf { it.length in 3..80 }?.let { " $it" }.orEmpty()

    /** The person turned Ai's code off as a proof (W.4d; the review of 7e31419e): every entry it vouched for goes stale. */
    fun codeOff(ledger: List<Proven>): List<Proven> = ledger.map { p ->
        if (p.status == Proven.Status.CHECKED && p.proofs.any { it.code.isNotEmpty() }) {
            p.copy(status = Proven.Status.STALE, note = "Ai's code is not counted as a proof now")
        } else {
            p
        }
    }

    /**
     * The ledger with every checked entry whose package is no longer [mounted] (its "name@v#hash" in use and admitted here)
     * made STALE (W.4d): a package Sleep's re-test or a new version takes out of use stops vouching.
     */
    fun unmounted(ledger: List<Proven>, mounted: Set<String>): List<Proven> = ledger.map { p ->
        if (p.status == Proven.Status.CHECKED && p.proofs.any { it.code.isNotEmpty() && it.code !in mounted }) {
            p.copy(status = Proven.Status.STALE, note = "its package of Ai's code is no longer in use")
        } else {
            p
        }
    }

    /** The library fingerprint a goldfish answer names ("library 1a2b3c4d5e6f"), or empty. */
    fun libraryOf(content: String): String = Regex("""\blibrary ([0-9a-f]{12})\b""").find(content)?.groupValues?.get(1).orEmpty()

    /** Every tool answer and every word of the person's in [turns], newest first. */
    fun sources(turns: List<ChatTurn>): List<Source> {
        val calls = turns.flatMap { it.toolUses }.associateBy { it.id }
        return turns.flatMap { t ->
            when {
                t.isToolResults -> t.toolResults.filter { !it.isError }.map { it.copy(content = KnowledgeReach.without(it.content)) }.flatMap { r ->
                    val call = calls[r.id]
                    val name = r.name.removePrefix("mcp__neue__")
                    val input = call?.input?.toString().orEmpty()
                    // A seminar's answer proves nothing as a tool's (the review, 2026-12: its actions and notes are not checks); what
                    // the person said in it is their own words, as a word in the chat is — only its lines of speech, nothing else.
                    if (name in SeminarTools.names) spoken(r.content).takeIf { it.isNotBlank() }?.let { listOf(Source(PERSON, input, it)) }.orEmpty()
                    // Editor Suggestions (2026-12-08): the person's lines in them are their own words; the writer's answers, the
                    // book's titles and passages, and the app's words around them prove nothing, as no tool's.
                    else if (name == "reader_guide" && call?.input?.let { ToolArgs.string(it, "action") } == SuggestionsTool.READ)
                        SuggestionsTool.personLines(r.content).takeIf { it.isNotBlank() }?.let { listOf(Source(PERSON, input, it)) }.orEmpty()
                    // A passage under review cannot prove its own numbers. The marker survives a compacted-away tool call.
                    else if (name == "reader_guide" && (call?.input?.let { ToolArgs.string(it, "action") } == ReaderGuideTool.REVIEW_QUEUE ||
                            r.content.trimStart().startsWith("{\"review_queue\":true"))) emptyList()
                    else if (name == "reader_guide" && (call?.input?.let { ToolArgs.string(it, "for") } == "writing_style" ||
                            r.content.trimStart().startsWith("{\"private_writing_style\":true"))) emptyList()
                    else if (name == "reader_guide") listOf(Source(name, input, BookStyle.withoutPreference(r.content)))
                    else if (name == "prep_state") listOf(Source(name, input, workedOut(r.content)))
                    else if (name == "brain_check") listOf(Source(name, input, CLAIMS.replace(r.content, "claims a rate")))
                    else listOf(Source(name, input, r.content))
                } + t.personWords.map { Source(PERSON, "", it) }
                t.role == Role.USER && t.personText.isNotBlank() -> listOf(Source(PERSON, "", t.personText))
                else -> emptyList()
            }
        }.asReversed()
    }

    /**
     * What `prep_state` worked out (B436): what stands above its countdown (the event's name and notes, the field's name) and
     * the opponents' names of the rounds were written by somebody, Ai too (`set_event`, `log_game`), and prove nothing.
     */
    fun workedOut(content: String): String =
        content.substringAfterLast("\nCountdown:\n", "").lineSequence().filterNot { it.startsWith("At the event: ") }.joinToString("\n")

    /** The rate an entry claims, said back by the check that judges it: the entry's own word, and no proof of it (B436). */
    private val CLAIMS = Regex("claims \\d{1,3} %")

    /**
     * [text] with the numbers taken out of those of [names] that state a rate (B436): a cup called "about 62% ours" would
     * else prove one, wherever the answer of a check names it. A name with no rate in it stands as it is.
     */
    fun unproved(text: String, names: Collection<String>): String =
        names.filter { Numbers.values(it).isNotEmpty() }.distinct().sortedByDescending { it.length }
            .fold(text) { said, name -> said.replace(name, name.map { if (it.isDigit()) '#' else it }.joinToString("")) }

    /**
     * The lines of a seminar's answer the person said, and nothing they did: a line that is a line of speech from its first
     * character — `[mm:ss–mm:ss] You: "…"`, after a search hit's own `seminar:<id>@mm:ss — ` — and never one that only holds
     * those words (every timeline line is one line, `SeminarTimeline.flat`, and no action's area is "You:").
     */
    fun spoken(content: String): String = content.lineSequence()
        .map { it.replace(HIT_PREFIX, "") }
        .filter { SPEECH_LINE.containsMatchIn(it) }
        .joinToString("\n")

    private val HIT_PREFIX = Regex("""^seminar:[^ ]+ — """)
    private val SPEECH_LINE = Regex("""^\[[0-9]+(:[0-9][0-9])+(–[0-9]+(:[0-9][0-9])+)?\] You: """")

    sealed interface Verdict {
        /** No number in it that needs a proof: words. */
        data object Words : Verdict

        /** Every number found: [proven] is what the ledger keeps. */
        data class Proved(val proven: Proven) : Verdict

        /** A number nobody computed: refused, with what to do instead. */
        data class Refused(val message: String) : Verdict
    }

    /**
     * [entry] judged against [sources]: each claimed number traced to the newest source that computed it; an entry that
     * says it is an estimate is kept as one. [deck] is the guide's deck as it stands ([Ledger.fingerprint]).
     *
     * A number found only in Ai's own memory read back ([reread]) is as strong as the record it came from: [carried] are
     * the ledger's records of the guide entries the write keeps from (the one it replaces, the guide as it was). One of
     * them that was computed and holds the number lends it its proofs and its status (stale stays stale); else the number
     * is judged as a quoted one — never stronger than [Proven.Status.QUOTED].
     */
    fun judge(
        entry: String,
        sources: List<Source>,
        deck: String,
        now: Long,
        carried: List<Proven> = emptyList(),
        /**
         * W.4d: whether a `code_run` answer may vouch — its package admitted on this device for the exact file it ran, and the
         * person's switch on. By default none does: a caller that has not asked this device never counts Ai's code.
         */
        admitted: (Source) -> Boolean = { false },
    ): Verdict {
        val claims = Numbers.claimed(entry)
        if (claims.isEmpty()) return Verdict.Words
        // Only the goldfish can vouch for a line (Phase D step 4): a line's percentage is traced to its answers alone.
        val line = lineClaims(entry)
        // An advisor's word is an opinion (O.3a): never a source of a number, however it is worded.
        val heard = sources.filterNot { it.tool in OPINIONS || (it.tool == CODE_RUN && !(codeOf(it.content).isNotEmpty() && admitted(it))) }
        val pool = if (line) heard.filter(::simulated) else heard
        val proofs = mutableListOf<Proof>()
        val missing = mutableListOf<Numbers.Claimed>()
        // A number one of our own checks computed outranks the same number read in someone's guide, or read back.
        val ours = pool.filter(::computed)
        var anyQuoted = false
        var status = Proven.Status.CHECKED
        fun keep(s: Source, c: Numbers.Claimed) {
            if (proofs.none { it.tool == s.tool && it.input == s.input }) {
                proofs += Proof(
                    s.tool, s.input, excerpt(s.content, c), now, if (s.tool in DECK_TOOLS || s.tool == GOLDFISH || facts(s)) deck else "",
                    library = if (simulated(s)) libraryOf(s.content) else "",
                    code = if (s.tool == CODE_RUN) codeOf(s.content) else "",
                )
            }
        }
        claims.forEach { c ->
            val s = ours.firstOrNull { Numbers.found(c, valuesOf(it)) }
            if (s != null) {
                keep(s, c)
                return@forEach
            }
            // Read back from Ai's own memory: the record of the entry it was written in vouches, when a check computed it.
            if (pool.any { reread(it) && Numbers.found(c, valuesOf(it)) }) {
                val records = carried.filter { r -> r.status in COMPUTED && r.proofs.isNotEmpty() && Numbers.found(c, Numbers.values(r.entry)) }
                if (records.isNotEmpty()) {
                    records.flatMap { it.proofs }.forEach { p -> if (p !in proofs) proofs += p }
                    status = (records.map { it.status } + status).minBy { COMPUTED.indexOf(it) }
                    return@forEach
                }
            }
            val q = pool.firstOrNull { (quoted(it) || reread(it)) && Numbers.found(c, valuesOf(it)) }
            if (q == null) {
                missing += c
            } else {
                anyQuoted = true
                keep(q, c)
            }
        }
        val unattributed = anyQuoted && !attributed(entry) && !Numbers.isEstimate(entry)
        return when {
            missing.isEmpty() && unattributed -> Verdict.Refused(refusedQuoted(proofs))
            missing.isEmpty() -> Verdict.Proved(
                Proven(entry, proofs, if (anyQuoted && !Numbers.isEstimate(entry)) Proven.Status.QUOTED else if (anyQuoted) Proven.Status.ESTIMATE else status, now),
            )
            Numbers.isEstimate(entry) -> Verdict.Proved(Proven(entry, proofs, Proven.Status.ESTIMATE, now))
            line -> Verdict.Refused(
                "Not written: a line's or a hand's percentage — that it gets there, goes off or makes the board — is held to the " +
                    "goldfish, which plays the deck's written effects through the engine, and nothing in this conversation from it " +
                    "computed " + missing.joinToString { "“${it.written}”" } + ". Run it (world_tool goldfish, with the deck and a " +
                    "target fx_target names) and write the number it gives; or write the line without the number; or mark it " +
                    "“(estimate)”. A world_run simulation cannot vouch for a line.",
            )
            else -> Verdict.Refused(
                "Not written: the guide keeps only numbers a check computed, and nothing in this conversation computed " +
                    missing.joinToString { "“${it.written}”" } + ". Compute it first (hand_odds, calculate, or an instrument with " +
                    "world_tool) and write it then; or write the entry without the number; or, if it is your judgment, say so " +
                    "in the entry with “(estimate)”. A number read in a guide, a page or a video is written as its author's: " +
                    "“(per <author>)”.",
            )
        }
    }

    /** The statuses of a record a check computed, weakest first: what a number read back from it may carry. */
    private val COMPUTED = listOf(Proven.Status.CONTRADICTED, Proven.Status.STALE, Proven.Status.CHECKED)

    private fun refusedQuoted(proofs: List<Proof>): String {
        val outside = proofs.filter { it.tool in QUOTED_TOOLS }.map { it.tool }.distinct()
        val back = proofs.filter { p -> reread(Source(p.tool, p.input, "")) }.map { it.tool }.distinct()
        val script = proofs.filter { it.tool in SCRIPT_TOOLS }.map { it.tool }.distinct()
        val why = listOfNotNull(
            outside.takeIf { it.isNotEmpty() }?.let { it.joinToString() + " only read that number in someone else's words — it is their claim, not a check of ours" },
            script.takeIf { it.isNotEmpty() }?.let {
                it.joinToString() + " only printed that number from a script written in a World — the app has not checked it; " +
                    "write it “$PER_SCRIPT”, or compute it with an instrument (world_tool, run_instrument) or hand_odds"
            },
            back.takeIf { it.isNotEmpty() }?.let {
                it.joinToString() + " only read that number back from what was written before — " +
                    "a number of the guide's own that no check of ours computed, or someone else's written down"
            },
        ).joinToString("; and ")
        return "Not written: $why. Say whose it is in the entry, “(per <author>, <where>)”, and it is kept as quoted; or " +
            "compute it yourself (hand_odds, calculate, world_tool) and write that; or write the entry without the number."
    }

    /** The probabilities [s] states: a calculation's or a script's every number, anything else's only as written ([Numbers.values]). */
    fun valuesOf(s: Source): List<Double> = Numbers.values(s.content, bare = s.tool in Numbers.BARE_TOOLS)

    /** The few lines of [content] around where [claim]'s number stands, so the proof shows what it rests on. */
    private fun excerpt(content: String, claim: Numbers.Claimed): String {
        val lines = content.lines()
        // The line that states it as a probability first; else any line holding the number (a calculation's bare one).
        val at = lines.indexOfFirst { l -> Numbers.found(claim, Numbers.values(l)) }.takeIf { it >= 0 }
            ?: lines.indexOfFirst { l -> Numbers.found(claim, Numbers.values(l, bare = true)) }
        val pick = if (at < 0) lines.take(3) else lines.subList((at - 1).coerceAtLeast(0), (at + 2).coerceAtMost(lines.size))
        return pick.joinToString("\n").take(400)
    }
}
