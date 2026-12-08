package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers

/**
 * What the governor is asked about a message of Ai's to Claude (REDTEAM C1.4, S5), every number computed by code from the
 * conversation and the traces: never from Ai's words.
 */
data class ChannelAsk(
    /** The conversation that speaks (a crew's root or the panel's). */
    val source: String,
    /** Its thread ([ChannelThread.of]). */
    val thread: String,
    /** Claude's turns in that thread since it began (S6's `desk_ai_say`): hops too. */
    val claudeTurns: Int = 0,
    /**
     * The changes kept in the conversation now: its crew's writes kept (the second review, L9) — never a write still waiting,
     * an undo, a memory line of its own, or an agent started or ended. The no-change stop asks it to rise.
     */
    val changes: Long = 0,
    /** Tokens Ai's runs read and wrote in the last day, and in the six days before it, all told (the traces'). */
    val spentToday: Long = 0,
    val spentBefore: Long = 0,
    /** Whether the traces could be read: spend that cannot be measured pauses the channel (finding 5), never opens it. */
    val spendKnown: Boolean = true,
)

/** The governor's answer: let through at [hop], or refused with [code] and [why]; [notify] puts the refusal up once. */
data class ChannelVerdict(
    val ok: Boolean,
    val hop: Int = 0,
    val code: String = "",
    val why: String = "",
    /** Put a notice in the inbox (and, for a pause, a note in the app): the first of its kind this hour. */
    val notify: Boolean = false,
    /** What the notice is about, so the next one of its kind is known as said. */
    val about: List<String> = emptyList(),
    /** The channel is paused by a spend spike: the app puts up a note for kai. */
    val pause: Boolean = false,
)

/**
 * The channel's governor (REDTEAM C1.4, C3, C4; AUTONOMY A6), pure: judged against the messages the inbox keeps, so a restart
 * reads the same counts — Ai's messages are kept apart from the app's ring, so its own messages never reset them. In order:
 * - spend that cannot be measured, a day over [DAY_CEILING] tokens whatever came before, or a spike — the last day over
 *   [SPIKE] times the six days before it, a day's worth, and at least [SPIKE_FLOOR] tokens — pauses the channel until it passes;
 * - at most [PER_DAY] messages a day from all of Ai, and [PER_SOURCE_HOUR] an hour from one conversation;
 * - a thread closes at [HOPS] hops (Ai's messages and Claude's turns) until the person speaks there again;
 * - a thread stops after [NO_CHANGE] messages over which the kept changes never rose above where they stood at the first of
 *   them (a strict increase: an undo and a write back again change nothing).
 *
 * Every refusal names why with [OperatorCodes.GOVERNOR] and is put up as a notice once an hour of its kind; Ai's words are never
 * in it. A message's words never raise anything: only its kind and its numbers are read.
 */
object ChannelGovernor {
    const val PER_DAY = 40
    const val PER_SOURCE_HOUR = 6
    const val HOPS = 6
    const val NO_CHANGE = 3
    const val SPIKE = 2.0
    const val SPIKE_FLOOR = 100_000L

    /**
     * The most a day's use (tokens read and written, cache included) may be before Ai's messages pause, whatever the six days
     * before it were (the review of S5, finding 5): about twice what a large overnight crew of a root and its agents reads.
     */
    const val DAY_CEILING = 100_000_000L
    const val HOUR_MS = 3_600_000L
    const val DAY_MS = 24 * HOUR_MS

    /** What a paused channel's notice is about. */
    const val PAUSED = "channel:paused"

    fun judge(ask: ChannelAsk, kept: List<InboxMessage>, now: Long): ChannelVerdict {
        // Ai's own messages: a turn's hold is the app's (the review of G2, D), never counted against Ai.
        val ai = kept.filter(OperatorInbox::fromAi)
        fun said(about: List<String>) = kept.any { it.kind == OperatorInbox.NOTICE && it.about == about && now - it.at < HOUR_MS }
        fun no(why: String, about: List<String>, pause: Boolean = false) =
            ChannelVerdict(false, code = OperatorCodes.GOVERNOR, why = OperatorCodes.say(OperatorCodes.GOVERNOR, why), notify = !said(about), about = about, pause = pause)
        val from = "conversation:${ask.source}"

        if (!ask.spendKnown) {
            return no(
                "Ai's messages to Claude are paused: what Ai's runs spent today could not be read, and an unmeasured day is " +
                    "never let through. They open again by themselves once it can be read.",
                listOf(PAUSED), pause = true,
            )
        }
        if (ask.spentToday >= DAY_CEILING) {
            return no(
                "Ai's messages to Claude are paused: the last day's use (${ask.spentToday} tokens) is past the most a day " +
                    "($DAY_CEILING), whatever the days before were. They open again by themselves as it passes.",
                listOf(PAUSED), pause = true,
            )
        }
        if (spike(ask.spentToday, ask.spentBefore)) {
            return no(
                "Ai's messages to Claude are paused: the last day's use (${ask.spentToday} tokens) is over $SPIKE times the daily " +
                    "average of the six days before (${ask.spentBefore / 6}). They open again by themselves as it passes.",
                listOf(PAUSED), pause = true,
            )
        }
        if (ai.count { now - it.at < DAY_MS } >= PER_DAY) {
            return no("A message from $from was not sent: Ai has sent $PER_DAY in the last day, the most a day.", listOf("channel:day"))
        }
        if (ai.count { it.source == ask.source && now - it.at < HOUR_MS } >= PER_SOURCE_HOUR) {
            return no("A message from $from was not sent: it has sent $PER_SOURCE_HOUR in the last hour, the most an hour.", listOf("channel:hour", from))
        }
        val thread = ai.filter { it.thread == ask.thread }
        val hop = thread.size + ask.claudeTurns + 1
        if (hop > HOPS) {
            return no(
                "A message from $from was not sent: its thread has had $HOPS hops since the person's last words there. It opens " +
                    "again when the person speaks in that conversation.",
                listOf("channel:hops", from),
            )
        }
        val last = thread.takeLast(NO_CHANGE)
        if (last.size == NO_CHANGE && ask.changes <= last.first().changes) {
            return no(
                "A message from $from was not sent: over its last $NO_CHANGE messages no write was kept beyond where it stood " +
                    "at the first. The next goes once one is.",
                listOf("channel:no-change", from),
            )
        }
        return ChannelVerdict(true, hop = hop)
    }

    /**
     * Whether Claude may take a turn in [ask]'s thread (S6, `desk_ai_say`): only when Ai's answer to it could still be
     * delivered — the turn counted as a hop, the answer judged as any message of Ai's would be. Never puts a notice up: the
     * refusal is said to Claude, who asked.
     */
    fun mayTurn(ask: ChannelAsk, kept: List<InboxMessage>, now: Long): ChannelVerdict =
        judge(ask.copy(claudeTurns = ask.claudeTurns + 1), kept, now).let { v -> if (v.ok) v else v.copy(notify = false) }

    /**
     * Whether [today]'s use is a spike over the [before] six days' average (AUTONOMY A6). With no days before it there is no
     * average to be over: [DAY_CEILING] alone bounds such a day.
     */
    fun spike(today: Long, before: Long): Boolean {
        if (today < SPIKE_FLOOR || before <= 0) return false
        return today > SPIKE * (before / 6.0)
    }
}

/** A conversation's thread and what has changed in it (S5), read off its turns by code. */
object ChannelThread {
    /**
     * The thread a message from [conversation] belongs to, and Claude's turns in it: it begins at the person's latest words, or
     * at Claude's opening brief when the person has said none there ([claudeOpened]) — never at a turn of the app's, an
     * agent's or a schedule's ([ChatTurn.by]), so no turn but the person's resets the hops (the review of S5, finding 5). With
     * neither, the whole conversation is one thread. Named by that turn's time, so a summary that folds older turns away never
     * moves it.
     */
    fun of(conversation: String, turns: List<ChatTurn>): Pair<String, Int> {
        val person = turns.indexOfLast { it.personWords.isNotEmpty() }
        val start = if (person >= 0) person else turns.indexOfFirst { it.role == Role.USER && !it.isToolResults }.takeIf { claudeOpened(turns) } ?: -1
        if (start < 0) return "$conversation@0" to turns.count { it.by == OperatorWords.BY }
        val mark = turns[start].at.takeIf { it > 0 } ?: start.toLong()
        val claude = turns.drop(start + 1).count { it.by == OperatorWords.BY }
        return "$conversation@$mark" to claude
    }

    /**
     * Whether Claude opened the conversation (the review of S5, finding 4): its first words are Claude's — a brief Claude sent
     * as kai's operator (`desk_crew` start, `desk_ai_say` new), [ChatTurn.by] [OperatorWords.BY]. Only such a conversation, in
     * the panel's own run, may send Claude a word.
     */
    fun claudeOpened(turns: List<ChatTurn>): Boolean =
        turns.firstOrNull { it.role == Role.USER && !it.isToolResults }?.by == OperatorWords.BY

    /** The writes [turns] made that went through: a tool of Changes or Deleting whose result was not an error. */
    fun writes(turns: List<ChatTurn>): Int {
        val failed = turns.flatMap { it.toolResults }.filter { it.isError }.map { it.id }.toSet()
        return turns.flatMap { it.toolUses }.count { use ->
            val spec = AiTools.named(use.name) ?: return@count false
            use.id !in failed && ToolTiers.tiersOf(spec, use.input).any { it == ToolTier.WRITE || it == ToolTier.DESTRUCTIVE }
        }
    }
}
