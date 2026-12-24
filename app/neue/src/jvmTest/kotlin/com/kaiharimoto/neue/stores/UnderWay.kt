package com.kaiharimoto.neue.stores

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Sleeper
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.OperatorDeliveries
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.neue.stores.Samples.Companion.AT
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * Work this app was in the middle of as it closed for the last time, for the Rust app to go on with: a crew whose scout had begun, a
 * write of a crew's that waits, a campaign with a unit at work and a draft held for the person, a night of Sleep with one of its
 * two changes kept, and a message of Ai's nobody had read. Made up, and written by `:core`'s own codecs; the Rust app's half is `neue-ai/tests/swarm.rs`,
 * and `neue-operator/tests/center.rs` for the messages.
 */
internal object UnderWay {
    /** The deck slept on, the campaign's, and the one whose guide a crew wrote in. */
    private const val REEDS = "example-reeds"
    private const val MOORS = "example-moors"
    private const val FERNS = "example-ferns"

    private fun principle(id: String, title: String, source: String) =
        Play(id, Play.Kind.PRINCIPLE, title, body = "Hold it for their starter.", sources = listOf(Source(source)), updatedAt = 1)

    fun write(put: (String, String) -> Unit) {
        crew(put)
        campaign(put)
        sleep(put)
        messages(put)
    }

    /** What the app and Ai had to say to Claude at the desk: Ai's first was read, its second was not. */
    private fun messages(put: (String, String) -> Unit) {
        val now = System.currentTimeMillis() - 60_000
        fun ai(id: Long, words: String) = InboxMessage(id, now + id, "ai_done", words, from = "ai:made-up/root")
        put("operator/inbox.jsonl", OperatorInbox.line(InboxMessage(1, now, "notice", "A made-up notice.")) + "\n")
        put("operator/channel.json", OperatorInbox.encodeAi(listOf(ai(2, "The first is done."), ai(3, "The second is done."))))
        put("operator/delivered.json", OperatorDeliveries.encode(mapOf(OperatorDeliveries.key(ai(2, "")) to now + 10)))
    }

    private fun crew(put: (String, String) -> Unit) {
        val profile = RunProfile.preset(RunProfile.LOOK_ONLY).copy(resume = true)
        val entries = listOf(
            CrewEntry(1, AT, CrewEntry.PERSON, kind = CrewEntry.PROFILE, text = RunProfile.encode(profile)),
            CrewEntry(2, AT + 1, "t1", kind = CrewEntry.SPAWNED, text = "read three", role = "scout", parent = CrewEntry.ROOT, steps = 12, lane = "api:c-made"),
            CrewEntry(3, AT + 2, "t1", kind = CrewEntry.STARTED),
        )
        put("ai/crews/cut/log-$AT.jsonl", entries.joinToString("") { CrewLog.line(it) + "\n" })
        put("ai/crews/cut/t1/session.json", Json.encodeToString(ListSerializer(ChatTurn.serializer()), listOf(ChatTurn.user("read three", at = AT))))
        val guide = "ai/guides/$FERNS.md"
        val (before, after) = "- Ferns go first.\n" to "- Ferns go first.\n- Ferns go second too.\n"
        val base = CrewWrite(1, "t1", "worker", "memory", "guide:$FERNS", "Added one", AT, guide.removePrefix("ai/"), CrewWrite.MEMORY)
        put(guide, after)
        put("ai/crews/cut/wrote.json", CrewReview.write(listOfNotNull(CrewReview.memory(base, before, after))))
    }

    private fun campaign(put: (String, String) -> Unit) {
        val desk = "desk-made-up-one"
        val c = Campaign(id = "field", name = "A made-up field", deck = MOORS, made = AT, desk = desk)
        fun line(n: Int, kind: String, of: CampaignEntry.() -> CampaignEntry = { this }) = CampaignLog.line(CampaignEntry(n, AT + n, kind).of())
        put("ai/swarm/desk-id", desk)
        put("ai/" + SwarmPaths.campaign(c.id), CampaignCodec.write(c))
        put(
            "ai/" + SwarmPaths.log(c.id),
            line(1, CampaignKinds.MADE) +
                line(2, CampaignKinds.UNIT_QUEUED) { copy(unit = "u1", unitKind = "study-line", target = "Made Starter") } +
                line(3, CampaignKinds.UNIT_BEGAN) { copy(unit = "u1", unitKind = "study-line", target = "Made Starter", connection = "c-made") },
        )
        val held = principle("principle-7", "Hold the lantern", "Ai's own study")
        val writer = Who("w", "openai", "made-up")
        val d = Draft("d1", c.id, "u0", at = AT, resource = "playbook:$MOORS", ops = listOf(DraftCodec.add(held)), kind = held.kind.word, deck = MOORS, writer = writer, state = DraftState.HELD, entry = 1)
        put("ai/" + SwarmPaths.draft(c.id, d.id), DraftCodec.write(d))
        put(
            "ai/" + SwarmPaths.journal(c.id),
            KeepJournal.line(
                JournalEntry(
                    1, AT, c.id, d.id, "u0", d.kind, MOORS, resource = d.resource, title = held.title, outcome = JournalOutcome.HELD,
                    by = DecidedBy(keepers = listOf(Who("k", "anthropic", "made-up"))), reasons = listOf("Made up"), writer = writer,
                ),
            ),
        )
        put("ai/playbooks/$MOORS.json", PlaybookCodec.write(Playbook(MOORS, listOf(principle("principle-1", "Go second", "chapter 1")), 8)))
    }

    /** Two pairs that say one thing each: the first pair's merge kept here, the second's left to the person. */
    private fun sleep(put: (String, String) -> Unit) {
        val lantern = principle("principle-1", "Save the lantern for going second", "chapter 1")
        val kite = principle("principle-3", "Fly the kite before the storm comes", "chapter 2")
        val again = { p: Play, id: String, source: String -> p.copy(id = id, sources = listOf(Source(source))) }
        val book = Playbook(REEDS, listOf(lantern, again(lantern, "principle-2", "replay 1"), kite, again(kite, "principle-4", "replay 2")), 5)
        fun read(v: BrainView): Pair<BrainView, List<BrainItem>> {
            val items = BrainItems.of(v.book, checks = v.checks) + BrainItems.guide(v.guide, v.ledger)
            return v.copy(states = items.associate { it.id to it.state }, sources = v.book.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) }) to items
        }
        val (view, items) = read(BrainView(book))
        val night = Sleeper.light(1, REEDS, view, items, AT) { read(it) }
        val merges = night.ops.filter { it.kind == SleepOp.MERGE && it.status == SleepOp.PROPOSED }
        check(merges.size == 2) { "a night of ${night.ops}" }
        val first = merges.first()
        val kept = Sleeper.keep(view, items, first, night.probes, 1, AT) { read(it) }.getOrThrow()
        put("ai/playbooks/$REEDS.json", PlaybookCodec.write(kept.book))
        put("ai/" + SleepPaths.marks(REEDS), SleepCodec.write(kept.marks))
        put("ai/" + SleepPaths.archive(REEDS), SleepCodec.writeArchive(kept.archive))
        put("ai/" + SleepPaths.record(REEDS, 1), SleepCodec.write(night.copy(ops = night.ops.map { if (it.n == first.n) it.copy(status = SleepOp.KEPT) else it })))
    }
}
