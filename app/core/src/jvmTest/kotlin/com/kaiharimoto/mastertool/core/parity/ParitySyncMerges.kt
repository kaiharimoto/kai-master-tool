package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.brain.sleep.Archived
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainMarks
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.predict.Prediction
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/*
 * R6.4a, `sync-merges`: two devices' copies of what Ai learned made one, entry by entry: a deck's playbook and evidence
 * ledger, Ai's predictions, the person's feedback, and sleep's marks and archive. Files as text, both ways round.
 */
internal object ParitySyncMerges {
    private val plain = Json { }
    /** Every side asked of an op, for the shaken ones. */
    private val sides = LinkedHashMap<String, MutableList<String>>()

    /** Three sides at a time, each one shaken. */
    private fun shaken(a: Asking) {
        val merges = mapOf<String, (ByteArray?, ByteArray, ByteArray) -> ByteArray?>(
            "playbook" to SyncMerges::playbook, "ledger" to SyncMerges::ledger, "predictions" to SyncMerges::predictions,
            "feedback" to { _, x, y -> SyncMerges.feedback(x, y) }, "marks" to SyncMerges::brainMarks, "archive" to SyncMerges::brainArchive,
        )
        for ((op, merge) in merges) {
            val drawn = ParityStir.documents("merged $op", sides.getValue(op))
            for ((b, m, t) in drawn.windowed(3)) a.ask("shaken", op, "base" to b, "mine" to m, "theirs" to t) { text(merge(bytes(b), m.encodeToByteArray(), t.encodeToByteArray())) }
        }
    }

    private fun bytes(t: String?) = t?.encodeToByteArray()
    private fun text(b: ByteArray?) = b?.decodeToString()

    fun lane(): ParityLane {
        val a = Asking()
        rules(a)
        playbooks(a)
        ledgers(a)
        lists(a)
        marks(a)
        archives(a)
        shaken(a)
        sides.clear()
        return ParityLane(
            "sync-merges",
            "com.kaiharimoto.mastertool.core.sync: SyncMerges' playbook, ledger, predictions, feedback, brainMarks and brainArchive, and Sync.rule's paths to them",
            a.cases,
        )
    }

    private val held = setOf(ConflictRule.PREDICTIONS, ConflictRule.PLAYBOOK, ConflictRule.LEDGER, ConflictRule.FEEDBACK, ConflictRule.BRAIN_MARKS, ConflictRule.BRAIN_ARCHIVE)

    private fun rules(a: Asking) {
        val paths = listOf(
            "ai/predictions.json", "ai/playbooks/deck-1.json", "ai/playbooks/deck-1.md", "ai/evidence/deck-1.json", "ai/feedback.jsonl", "ai/brain/deck-1/items.json", "ai/brain/deck-1/archive.json", "ai/brain/deck-1/sleeps/3.json",
            "ai/brain/items.json", "ai/brain/deck-1/myitems.json", "ai/proposals/deck-1.json", "ai/predictions.json.bak", "predictions.json", "ai/ai/predictions.json", "playbooks/deck-1.json", "evidence/deck-1.json", "decks/deck-1.json", "ai/evidence/deck-1.md", "prefs/neue.ui", "",
        )
        a.ask("which rule a path takes", "rule", "of" to paths) { paths.map { p -> Sync.rule(p).takeIf { it in held }?.name } }
    }

    /** Asks [op] of the two sides, both ways round. */
    private fun both(a: Asking, name: String, op: String, base: String?, mine: String, theirs: String, merge: (ByteArray?, ByteArray, ByteArray) -> ByteArray?) {
        sides.getOrPut(op) { ArrayList() } += listOfNotNull(base, mine, theirs)
        for ((way, m, t) in listOf(Triple("", mine, theirs), Triple(", the other way", theirs, mine))) {
            a.ask(name + way, op, "base" to base, "mine" to m, "theirs" to t) { text(merge(bytes(base), m.encodeToByteArray(), t.encodeToByteArray())) }
        }
    }

    private fun play(id: String, body: String, at: Long = 10, check: Check? = null, sources: List<Source> = listOf(Source("ch. 1"))) = Play(id = id, kind = Play.Kind.PRINCIPLE, title = "Entry $id", body = body, sources = sources, updatedAt = at, check = check)
    private fun book(vararg p: Play, next: Int = 4, forwards: Map<String, String> = emptyMap(), deck: String = "deck-1") = plain.encodeToString(Playbook.serializer(), Playbook(deck, p.toList(), next, forwards))
    private fun proved(p: Play) = p.copy(confidence = Play.Confidence.VERIFIED, check = Check(Check.ENGINE, 9, entry = LinePrint.of(p)))

    private fun playbooks(a: Asking) {
        val one = play("p-1", "Go first.")
        val two = play("p-2", "Hold the Snare.")
        val three = play("p-3", "Keep a Fox.")
        val base = book(one, two, three)
        val four = play("p-4", "Mine, new.")
        val five = play("p-5", "Theirs, new.")
        fun ask(name: String, b: String?, m: String, t: String) = both(a, "a playbook: $name", "playbook", b, m, t, SyncMerges::playbook)
        fun sent(b: String, vararg to: Pair<String, String>) = b.trim().removeSuffix("}") + ",\"forwards\":{" + to.joinToString(",") { "\"${it.first}\":\"${it.second}\"" } + "}}"
        val joined = sent(book(one, three), "p-2" to "p-1")
        ask("a merge undone on one side", joined, book(one, two, three), sent(book(one, three, four), "p-2" to "p-1"))
        ask("a merge undone and made again another way", joined, book(one, two, three), sent(book(one, three), "p-2" to "p-3"))
        ask("two merged, each into the other", base, sent(book(one, three), "p-2" to "p-1"), sent(book(two, three), "p-1" to "p-2"))
        ask("two merged, each into the other, one changed since", base, sent(book(one, three), "p-2" to "p-1"), sent(book(two.copy(body = "Changed.", updatedAt = 99), three), "p-1" to "p-2"))
        ask("three merged round", base, sent(book(two), "p-3" to "p-1", "p-1" to "p-2"), sent(book(three), "p-2" to "p-3", "p-1" to "p-3"))
        ask("merged on both sides, no base", null, sent(book(one), "p-2" to "p-1"), sent(book(two), "p-1" to "p-2"))
        ask("forwards that come round on their own", joined, sent(book(three), "p-1" to "p-2", "p-2" to "p-1", "p-4" to "p-1"), sent(book(three), "p-5" to "p-5"))
        ask("each side added one", base, book(one, two, three, four, next = 5), book(one, two, three, five, next = 9))
        val ahead = one.copy(body = "By a clock ahead.", updatedAt = 900)
        ask("one changed on one side alone, by a clock behind", book(ahead, two, three), book(ahead.copy(body = "Edited.", updatedAt = 50), two, three), book(ahead, two, three.copy(updatedAt = 60)))
        ask("one changed on both sides since a clock ahead", book(ahead, two, three), book(ahead.copy(body = "Here.", updatedAt = 50), two, three), book(ahead.copy(body = "There.", updatedAt = 60), two, three))
        ask("a check swept away with no time moved", book(proved(one), two, three), book(one, two, three), book(proved(one), two, three, four))
        ask("a check taken away by a clock behind", book(proved(one), two, three), book(one.copy(updatedAt = 4), two, three), book(proved(one), two, three, four))
        ask("a field an older build dropped, with no time moved", book(one.copy(againstId = "deck-9"), two), book(one, two.copy(updatedAt = 30)), book(one.copy(againstId = "deck-9"), two))
        ask("words and check gone with no time moved", book(proved(one), two, three), book(one.copy(body = "Zebra."), two, three), book(proved(one), two, three, four))
        ask("one removed on one side", base, book(one, three), book(one, two, three.copy(body = "Keep two.", updatedAt = 11)))
        ask("one removed on one side and changed on the other", base, book(one, three), book(one, two.copy(body = "Changed.", updatedAt = 99), three))
        ask("no base, so nothing is known removed", null, book(one, three), book(one, two, three))
        ask("a base that does not read is none", "{", book(one, three), book(one, two, three))
        ask("the newer edit", base, book(one.copy(body = "Go second.", updatedAt = 20), two, three), book(one.copy(body = "Always first.", updatedAt = 30), two, three))
        ask("a tie to the one a run proves", base, book(proved(one), two, three), book(one.copy(body = "Zebra first."), two, three))
        ask("both changed at one moment, one proved", base, book(proved(one.copy(body = "Alpha.")), two, three), book(one.copy(body = "Zebra first."), two, three))
        ask("a check that is of another line proves nothing", base, book(one.copy(confidence = Play.Confidence.VERIFIED, check = Check(Check.ENGINE, 9, entry = "other")), two, three), book(proved(one.copy(body = "A")), two, three))
        ask("a proof taken away since", base, book(proved(one), two, three), book(one.copy(updatedAt = 11), two, three))
        ask("a tie to the larger encoding", base, book(one.copy(body = "Alpha."), two, three), book(one.copy(body = "Beta."), two, three))
        ask("a tie where one left a default out", base, book(one.copy(title = "Entry"), two, three), book(one.copy(title = "Entry", against = "A"), two, three))
        val merged = mapOf("p-2" to "p-1")
        ask("one merged away here, as it was there", base, book(one.copy(body = "Go first, holding the Snare.", updatedAt = 15), three, forwards = merged), book(one, two, three))
        ask("one merged away here, edited there since", base, book(one.copy(updatedAt = 15, sources = listOf(Source("ch. 1"), Source("replay 2"))), three, forwards = merged), book(one, two.copy(body = "Hold two.", updatedAt = 40, sources = listOf(Source(" CH. 1 "), Source("ch. 9"))), three))
        ask("one merged away here, edited there before the merge", base, book(one.copy(updatedAt = 40), three, forwards = merged), book(one, two.copy(body = "Hold two.", updatedAt = 40), three))
        ask("an edit onto a proved successor", base, book(proved(one).copy(updatedAt = 15), three, forwards = merged), book(one, two.copy(body = "Hold two.", updatedAt = 41), three))
        ask("a proved edit onto a successor", base, book(proved(one).copy(updatedAt = 15), three, forwards = merged), book(one, proved(two.copy(body = "Hold two.", updatedAt = 41)), three))
        ask("one merged away here, as it was there, onto an older successor", base, book(one.copy(updatedAt = 5), three, forwards = merged), book(one.copy(updatedAt = 5), two, three))
        ask("two edits onto one successor", book(one, two, three), book(one.copy(updatedAt = 1), forwards = merged + ("p-3" to "p-1")), book(one.copy(updatedAt = 1), two.copy(body = "Hold two.", updatedAt = 50, sources = listOf(Source("replay 5"))), three.copy(body = "Keep two.", updatedAt = 40, sources = listOf(Source("replay 4")))))
        ask("an edit checked later than its successor", base, book(one.copy(updatedAt = 15, check = Check(Check.ENGINE, 9, entry = "aa")), three, forwards = merged), book(one, two.copy(updatedAt = 41, check = Check(Check.ENGINE, 12, entry = "bb")), three))
        ask("a chain of forwards, and one to nothing", base, book(one, forwards = mapOf("p-2" to "p-3", "p-3" to "p-1", "p-9" to "p-8")), book(one, two.copy(updatedAt = 50, body = "Second."), three.copy(updatedAt = 40, body = "Third."), play("p-9", "Lost.", 60)))
        ask("the same id merged into two", base, book(one, forwards = mapOf("p-2" to "p-1", "p-3" to "p-1")), book(one, three, forwards = mapOf("p-2" to "p-3")))
        ask("no base and a forward", null, book(one, forwards = merged), book(one, two.copy(updatedAt = 11)))
        ask("a base ahead of both", book(one, two, three, next = 30), book(one, next = 4), book(one, two, next = 5))
        ask("no deck named here", null, book(one, deck = ""), book(two))
        ask("an empty file", base, "", book(one, two, three))
        ask("a file that does not read", base, "{\"entries\":3}", book(one))
        ask("a newer build's words", base, book(one, two).dropLast(1) + ",\"later\":[1]}", book(one, two, three).replace("\"id\":\"p-1\"", "\"id\":\"p-1\",\"stars\":5"))
        // Two entries under one id, as builds that numbered them on each device alone left them (B400), and every later merge.
        val old = book(one, next = 2)
        val lamp = two.copy(title = "Lamp first", updatedAt = 6)
        val snare = two.copy(title = "Snare first", body = "Hold\u00a0the Snare \ud83e\udd8a.", updatedAt = 5)
        val (here, there) = book(one, lamp) to book(one, snare)
        ask("one id given to two", old, here, there)
        ask("one id given to two, no base", null, here, there)
        ask("one id given to two at one moment", old, book(one, lamp.copy(updatedAt = 5)), there)
        ask("one id, one title and one source, no base", null, here, book(one, lamp.copy(title = "LAMP, first!", body = "Other words.", sources = listOf(Source("ch. 9"), Source(" Ch. 1")), updatedAt = 7)))
        ask("one id and one title, no source in common, no base", null, here, book(one, lamp.copy(body = "Other words.", sources = listOf(Source("ch. 9")))))
        ask("one id and one title, a side with no source, no base", null, here, book(one, lamp.copy(body = "Other words.", sources = emptyList())))
        ask("one id and one title, two kinds, no base", null, here, book(one, lamp.copy(kind = Play.Kind.RULING)))
        ask("one id and one title, new on both", old, here, book(one, lamp.copy(body = "Other words.")))
        ask("the same words learned on both", old, here, book(one, lamp.copy(sources = listOf(Source("ch. 9")), updatedAt = 7, confidence = Play.Confidence.SHOWN)))
        ask("the same id with a print, other words", old, book(one, lamp.copy(id = "p-abcde-2")), book(one, snare.copy(id = "p-abcde-2")))
        val told = SyncMerges.playbook(bytes(old), here.encodeToByteArray(), there.encodeToByteArray())!!.decodeToString()
        val moved = PlaybookCodec.read(told, "")!!.entries.last()
        val more = snare.copy(body = "More words.", updatedAt = 8)
        ask("told apart, and the one that moved as it was", old, told, there)
        ask("told apart, and the one that moved changed since", old, told, book(one, more))
        ask("told apart, and a third", old, told, book(one, three.copy(id = "p-2", updatedAt = 1)))
        ask("told apart, to a device that had the one that moved", there, told, book(one, more, three))
        ask("told apart, to a device that had it and changed nothing", there, told, book(one, snare, three))
        ask("told apart, and taken for one again", told, told, book(one, snare, moved, three))
        ask("told apart, the one that kept the id changed", told, told + " ", book(one, lamp.copy(body = "Other words.", updatedAt = 9), moved))
        ask("told apart, both of one title", old, book(one, lamp, more.copy(id = moved.id, title = "Lamp first")), book(one, lamp.copy(body = "Other words.")))
        ask("one that moved had others merged into it", old, here, book(one, snare, forwards = mapOf("p-7" to "p-2", "p-8" to "p-7")))
        // One both had, taken out or merged away on one side before it met the other of its id; or changed before and after it moved.
        fun without(text: String, id: String) = PlaybookCodec.read(text, "")!!.let { b -> PlaybookCodec.write(b.copy(entries = b.entries.filter { it.id != id })) }
        val since = PlaybookCodec.read(told, "")!!.let { b -> PlaybookCodec.write(b.copy(entries = b.entries.map { if (it.id == moved.id) it.copy(body = "Since.", updatedAt = 9) else it })) }
        val before = snare.copy(body = "Before.", updatedAt = 4)
        ask("taken out before it met the other", there, old, told)
        ask("merged away before it met the other", there, book(one, forwards = mapOf("p-2" to "p-1", "p-7" to "p-2")), told)
        // Merged away, or merged into and taken out, before any other device had it.
        ask("merged away before it ever synced", old, book(one, forwards = mapOf("p-2" to "p-1")), there)
        ask("merged into and taken out before it ever synced", old, book(forwards = mapOf("p-1" to "p-2")), there)
        ask("merged away before it ever synced, and there too", old, book(one, forwards = mapOf("p-2" to "p-1")), book(one, snare, forwards = mapOf("p-2" to "p-1")))
        ask("merged into, and there still", old, book(lamp, forwards = mapOf("p-1" to "p-2")), there)
        ask("taken out here, and changed where it moved", there, old, since)
        ask("taken out here, and dropped by an older build there", there, old, here)
        ask("changed here, and the other taken out there", there, book(one, more), without(told, "p-2"))
        ask("changed before it moved and after", book(one, before), book(one, before.copy(body = "Here.", updatedAt = 8)), since)
        ask("changed before it moved and after, and taken out here", book(one, before), old, since)
        ask("the other on both sides, changed on one", there, book(one, lamp.copy(body = "Other words.", updatedAt = 9), moved), told)
        ask("an older build with the other in its place", there, book(one, lamp.copy(body = "Other words.", updatedAt = 9)), told)
        ask("given a new title and changed there", there, book(one, snare.copy(title = "Snares, always", updatedAt = 9)), since)
        ask("changed on both, to two titles", there, book(one, more), here)
        ask("changed on one, to a new title", there, there, here)
        ask("a title of both, one moved", book(one, lamp), book(one, lamp.copy(body = "Other words.")), book(one, lamp, more.copy(id = moved.id, title = "Lamp first")))
        val here2 = lamp.copy(body = "Other words.", updatedAt = 7)
        val split = SyncMerges.playbook(bytes(old), book(one, here2).encodeToByteArray(), book(one, lamp.copy(body = "Third words.", updatedAt = 8)).encodeToByteArray())!!.decodeToString()
        ask("a title of both, one moved with the words it has here", book(one, lamp), book(one, here2.copy(updatedAt = 12)), split)
        ask("a source added here and new words there", base, book(one, two.copy(sources = two.sources + Source("ch. 9"), updatedAt = 21), three), book(one, two.copy(body = "Changed.", updatedAt = 30), three))
        ask("a source taken away here and new words there", base, book(one, two.copy(sources = emptyList(), updatedAt = 21), three), book(one, two.copy(body = "Changed.", updatedAt = 30, sources = two.sources + Source(" Ch. 9 ")), three))
        ask("one put back as it was, with its old stamp", there, book(one, lamp), book(one, snare, three))
        ask("one changed here with an older stamp", base, book(one, two.copy(body = "Changed.", updatedAt = 1), three), book(one, two.copy(updatedAt = 30), three, four))
        ask("one id twice", base, book(one, one.copy(body = "Again.", updatedAt = 12), two, three), book(one.copy(updatedAt = 11, body = "First."), two, three, three.copy(body = "Twice.", updatedAt = 12)))
    }

    private fun ledgers(a: Asking) {
        val s = ListSerializer(Proven.serializer())
        fun list(vararg p: Proven) = plain.encodeToString(s, p.toList())
        fun proof(tool: String, input: String = "{}", at: Long = 1, excerpt: String = "41.7 %") = Proof(tool, input, excerpt, at, "print")
        val one = Proven("Opens a Fox 41.7 % of hands.", listOf(proof("hand_odds")), checkedAt = 5)
        val two = Proven("Wins 60 %.", listOf(proof("calculate")), Proven.Status.STALE, 6, "the deck changed")
        val base = list(one, two)
        fun ask(name: String, b: String?, m: String, t: String) = both(a, "a ledger: $name", "ledger", b, m, t, SyncMerges::ledger)
        ask("each side's proofs of one entry", base, list(one.copy(proofs = one.proofs + proof("calculate", at = 2)), two), list(one.copy(proofs = listOf(proof("hand_odds", at = 3), one.proofs[0].copy(excerpt = "other words"), proof("hand_odds", "{\"n\":5}")), status = Proven.Status.CONTRADICTED, checkedAt = 9, note = "now 38 %"), two))
        ask("checked at the same moment", base, list(one.copy(status = Proven.Status.STALE), two), list(one.copy(note = "still so"), two))
        ask("checked on one side alone, by a clock behind", base, list(one.copy(status = Proven.Status.STALE, checkedAt = 2, proofs = listOf(proof("calculate"))), two), list(one, two, Proven("New there.")))
        ask("an entry dropped, and one added", base, list(two, Proven("New here.")), list(one, two.copy(checkedAt = 9), Proven("New there.")))
        ask("no base", null, list(two), list(one))
        ask("a base that does not read", "[", list(two), list(one))
        ask("nothing on one side", base, " ", list(one, two))
        ask("nothing on one side, and no base", null, "", list(one, two))
        ask("a side that does not read", base, "{}", list(one))
        ask("a newer build's status and words", null, "[{\"entry\":\"A\",\"status\":\"ADMIRED\",\"stars\":1,\"proofs\":null},{\"entry\":\"B\",\"proofs\":[{\"tool\":\"t\",\"input\":\"i\"}]}]", list(Proven("B", listOf(Proof("t", "i"), Proof("t", "i", at = 1)))))
        ask("one entry twice", base, list(one, one.copy(note = "again", checkedAt = 7), two), list(one.copy(checkedAt = 6, note = "there"), two))
    }

    private fun lists(a: Asking) {
        val p1 = Prediction("p1", 5, target = "d1", chance = 0.7)
        val p2 = Prediction("p2", 5, target = "d2")
        val p3 = Prediction("p3", 3, target = "d3")
        fun ask(name: String, m: String, t: String, b: String? = null) = both(a, "predictions: $name", "predictions", b, m, t, SyncMerges::predictions)
        val settled = p1.copy(happened = true, settled = 900)
        ask("settled otherwise on one side alone", Predictions.write(listOf(settled.copy(happened = false, settled = 50))), Predictions.write(listOf(settled, p2)), Predictions.write(listOf(settled)))
        ask("settled otherwise on both", Predictions.write(listOf(settled.copy(happened = false))), Predictions.write(listOf(settled.copy(settled = 901))), Predictions.write(listOf(settled)))
        ask("still open, and changed on one side alone", Predictions.write(listOf(p1.copy(chance = 0.2))), Predictions.write(listOf(p1, p3)), Predictions.write(listOf(p1)))
        ask("opened again on one side alone", Predictions.write(listOf(p1)), Predictions.write(listOf(settled, p3)), Predictions.write(listOf(settled)))
        ask("one id twice, changed on one side", Predictions.write(listOf(p1, p1.copy(chance = 0.1))), Predictions.write(listOf(p1.copy(chance = 0.3))), Predictions.write(listOf(p1)))
        ask("each side's", Predictions.write(listOf(p1, p2)), Predictions.write(listOf(p3, p1)))
        ask("one settled over one open", Predictions.write(listOf(p1.copy(happened = false, settled = 9), p2)), Predictions.write(listOf(p1, p2.copy(void = "a draw"))))
        ask("both settled, one otherwise", Predictions.write(listOf(p1.copy(happened = false))), Predictions.write(listOf(p1.copy(happened = true))))
        ask("both open, one otherwise", Predictions.write(listOf(p1)), Predictions.write(listOf(p1.copy(chance = 0.6, at = 1), p3)))
        ask("a side that does not read", "{", Predictions.write(listOf(p1)))
        ask("nothing", "", "{}")
        val ts = Tap.serializer()
        val t1 = Tap("a1", 5, "crew:c/1", Feedback.GOOD)
        val t2 = Tap("a2", 5, "crew:c/2", Feedback.NOT_NOW, "phone:x")
        val t3 = Tap("a0", 9, "swarm:s/1", Feedback.NOT_GOOD)
        fun lines(vararg t: Tap) = t.joinToString("") { plain.encodeToString(ts, it) + "\n" }
        fun taps(name: String, m: String, t: String) = both(a, "feedback: $name", "feedback", null, m, t) { _, x, y -> SyncMerges.feedback(x, y) }
        taps("each side's", lines(t3, t2), lines(t1, t2.copy(kind = Feedback.GOOD)))
        taps("a line that does not read", lines(t1) + "torn", lines(t2).replace("not_now", "later") + lines(t3))
        taps("nothing", "", "")
    }

    private fun marks(a: Asking) {
        fun marks(cold: String = "", pinned: String = "", forwards: Map<String, String> = emptyMap()) = plain.encodeToString(
            BrainMarks.serializer(), BrainMarks(cold.split(' ').filter { it.isNotEmpty() }.toSet(), pinned.split(' ').filter { it.isNotEmpty() }.toSet(), forwards),
        )
        fun ask(name: String, b: String?, m: String, t: String) = both(a, "marks: $name", "marks", b, m, t, SyncMerges::brainMarks)
        ask("added on each side", marks("p:b", "p:a"), marks("p:b p:d", "p:a p:C"), marks("p:b p:c", "p:a p:B"))
        ask("taken away on one side", marks("p:b p:c", "p:a p:d"), marks("p:c", "p:d"), marks("p:b p:c", "p:a p:d"))
        ask("pinned here and cold there", marks(), marks("p:c", "p:a"), marks("p:a p:b", ""))
        ask("no base", null, marks("p:c", "p:d"), marks("p:b", "p:a"))
        ask("a base that does not read", "[]", marks("p:c", "p:d"), marks("p:b", "p:a"))
        val b = mapOf("same" to "x", "mine" to "x", "theirs" to "x", "both" to "x", "gone" to "x", "gone-both" to "x", "gone-changed" to "x", "alike" to "x")
        val m = mapOf("same" to "x", "mine" to "a", "theirs" to "x", "both" to "Zed", "gone-changed" to "y", "alike" to "k", "new" to "n", "add" to "m", "gone" to "x")
        val t = mapOf("same" to "x", "mine" to "x", "theirs" to "a", "both" to "apple", "alike" to "k", "add" to "t", "Late" to "l")
        ask("the guide's forwards", marks(forwards = b), marks(forwards = m), marks(forwards = t))
        ask("the guide's forwards with no base", null, marks(forwards = m), marks(forwards = t))
        ask("a side that does not read", marks(), "{\"cold\":3}", marks("p:a"))
        ask("a side with nothing yet", marks("p:a", "p:b"), "", marks("p:a", "p:b"))
        ask("a newer build's words", null, "{\"cold\":[\"p:a\"],\"warm\":{\"b\":1}}", marks("p:b"))
    }

    private fun archives(a: Asking) {
        val s = ListSerializer(Archived.serializer())
        fun list(vararg x: Archived) = plain.encodeToString(s, x.toList())
        val a1 = Archived(play("p-1", "One."), 1, "p-9", 10)
        val a2 = Archived(play("p-2", "Two."), 1, "p-9", 10)
        val a3 = Archived(play("p-1", "One, later."), 2, "p-8", 7)
        fun ask(name: String, b: String?, m: String, t: String) = both(a, "an archive: $name", "archive", b, m, t, SyncMerges::brainArchive)
        ask("archived on each side", list(), list(a2), list(a1, a3))
        ask("an undo on one side", list(a1, a2), list(a2), list(a1, a2, a3))
        ask("no base", null, list(a2), list(a1, a2))
        ask("a base that does not read", "{}", list(a2), list(a1, a2))
        ask("one entry at two times", list(a1), list(a1.copy(at = 12, into = "p-7")), list(a1, a2))
        ask("one entry at one time, held otherwise", null, list(a1.copy(into = "p-7")), list(a1))
        ask("one entry in two sleeps at one time", null, list(a1.copy(sleep = 3)), list(a1))
        ask("a side that does not read", list(), "{}", list(a1))
        ask("nothing yet on one side", list(a1), "", list(a1))
    }
}
