package com.kaiharimoto.neue.stores

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypothesis
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Archived
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainMarks
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.PageSnapshot
import com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.eval.EvalRun
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.mastertool.core.ai.lab.LabKept
import com.kaiharimoto.mastertool.core.ai.lab.LabEvent
import com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.predict.PredictionLog
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalBook
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.measure.GateEntry
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.cards.RegionDoc
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PoolRecord
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.HouseRulingBook
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.ComboBook
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxAsked
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxPlayed
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.duel.lounge.AiSpend
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeDecks
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPresets
import com.kaiharimoto.mastertool.core.duel.mapper.MapperRun
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzle
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSuite
import com.kaiharimoto.mastertool.core.duel.mapper.train.GateSet
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainLadder
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainState
import com.kaiharimoto.mastertool.core.duel.match.series.PlaybookSeriesRecord
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesRun
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.search.SearchVersion
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderBook
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorReader
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutLog
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeAblation
import com.kaiharimoto.mastertool.core.site.SiteState
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.apps.AppManifest
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.neue.ai.SecretFileStore
import com.kaiharimoto.neue.companion.CompanionFile
import com.kaiharimoto.neue.companion.CompanionSession
import com.kaiharimoto.neue.stores.Samples.Companion.AT
import com.kaiharimoto.neue.stores.Samples.Companion.CARD
import com.kaiharimoto.neue.stores.Samples.Companion.DECK
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.descriptors.PolymorphicKind
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.descriptors.SerialKind
import kotlinx.serialization.descriptors.elementDescriptors
import kotlinx.serialization.json.JsonClassDiscriminator
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.descriptors.StructureKind
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Base64
import java.util.Properties

/**
 * A made-up data folder holding every store of `docs/release/STORES.md`, as this app writes each: by its own holder where one
 * can be had without a window, else by `:core`'s serializer, with a key in each document that no build knows. Made-up cards,
 * decks and words only.
 */
@OptIn(ExperimentalSerializationApi::class)
internal object EveryStore {
    /** The key no build knows. */
    const val UNKNOWN = "aLaterBuildsKey"

    /** Of a document that is a list or a table by name, and so has no place at its top for a key. */
    private fun bare(e: JsonElement) = e is JsonArray

    private val plain = Json { ignoreUnknownKeys = true; coerceInputValues = true; encodeDefaults = true }
    private val moves = DuelCodec.json

    /**
     * A document as this app reads it, with what it leaves out by default written in, by path; none where it does not read.
     * Filled as they are written.
     */
    val READS: MutableMap<String, (String) -> JsonElement?> = sortedMapOf()

    /** What was written, by path: who wrote it; and where in it a word stands that is one of a set the app knows (an enum's, a kind's), by the way down to it. */
    class Written(val by: Map<String, String>, val words: Map<String, List<String>>)

    /** [later]: a key no build knows in each document, as a newer version would leave one. */
    private class Writer(val root: File, val later: Boolean) {
        val by = sortedMapOf<String, String>()
        val words = sortedMapOf<String, List<String>>()

        /** The documents that could not be made, all said at once. */
        val wrong = mutableListOf<String>()

        fun put(path: String, text: String, who: String) = put(path, text.toByteArray(), who)

        fun put(path: String, bytes: ByteArray, who: String) {
            File(root, path).apply { parentFile.mkdirs() }.writeBytes(bytes)
            by[path] = who
        }

        /** A document of [of], every field of it filled, read and written by the serializer the app keeps it with. */
        fun <T> doc(path: String, of: KSerializer<T>, json: Json = plain, kind: String = "type", named: Map<String, JsonElement> = emptyMap(), line: Boolean = false, given: JsonElement? = null) {
            val made = given ?: Samples(named, kind).of(of.descriptor)
            val stored = runCatching { json.encodeToJsonElement(of, json.decodeFromJsonElement(of, made)) }
                .getOrElse {
                    wrong += "$path: ${it.message?.take(300)}"
                    return
                }
            // A table by name has no place of its own for a key: each of what it names does.
            val table = of.descriptor.kind == StructureKind.MAP
            val kept = if (!later) stored else if (table) JsonObject((stored as JsonObject).mapValues { marked(it.value) }) else marked(stored)
            put(path, kept.toString() + if (line) "\n" else "", "the core's serializer")
            words[path] = spots(of.descriptor, stored, if (line) "/0" else "", kind)
            val whole = Json(json) { encodeDefaults = true }
            fun again(one: String) = runCatching { whole.encodeToJsonElement(of, whole.decodeFromString(of, one)) }.getOrNull()
            READS[path] = { text ->
                if (!line) again(text)
                else text.lines().filter { it.isNotBlank() }.map(::again).let { all -> if (null in all) null else JsonArray(all.filterNotNull()) }
            }
        }
    }

    /** Where in [e], a document of [d] at [at], a word of a set stands: a newer version may write one there that this one does not know. */
    private fun spots(d: SerialDescriptor, e: JsonElement, at: String, kind: String): List<String> = when {
        d.isInline -> spots(d.getElementDescriptor(0), e, at, kind)
        d.kind == SerialKind.ENUM -> if (e is JsonPrimitive && e.isString) listOf(at) else emptyList()
        d.kind == StructureKind.LIST -> (e as? JsonArray).orEmpty().flatMapIndexed { i, one -> spots(d.getElementDescriptor(0), one, "$at/$i", kind) }
        d.kind == StructureKind.MAP -> (e as? JsonObject).orEmpty().flatMap { (k, one) -> spots(d.getElementDescriptor(1), one, "$at/$k", kind) }
        d.kind == StructureKind.CLASS -> (e as? JsonObject).orEmpty().flatMap { (k, one) ->
            d.getElementIndex(k).takeIf { it >= 0 }?.let { spots(d.getElementDescriptor(it), one, "$at/$k", kind) }.orEmpty()
        }
        d.kind == PolymorphicKind.SEALED && e is JsonObject -> {
            val word = (d.annotations.firstOrNull { it is JsonClassDiscriminator } as? JsonClassDiscriminator)?.discriminator ?: kind
            val own = d.getElementDescriptor(1).elementDescriptors.firstOrNull { it.serialName == (e[word] as? JsonPrimitive)?.content }
            if (own == null) emptyList() else listOf("$at/$word") + spots(own, e, at, kind)
        }
        else -> emptyList()
    }

    /** [e] with the key nobody knows, in a list's each. */
    private fun marked(e: JsonElement): JsonElement = when {
        bare(e) -> JsonArray((e as JsonArray).map(::marked))
        e is JsonObject -> JsonObject(e + (UNKNOWN to JsonPrimitive("kept")))
        else -> e
    }

    private fun s(text: String) = JsonPrimitive(text)

    private val picture: ByteArray = Base64.getDecoder()
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")

    fun deck() = Deck(
        main = List(40) { CardId(CARD + it / 3) },
        extra = List(3) { CardId(CARD + 20 + it) },
        side = List(3) { CardId(CARD + 30 + it) },
    )

    /** Two seconds that are not silence, at 16 kHz. */
    private fun sound(): ByteArray {
        val samples = ShortArray(32_000) { if (it / 40 % 2 == 0) 8_000 else -8_000 }
        val out = ByteBuffer.allocate(44 + samples.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        out.put("RIFF".toByteArray()).putInt(36 + samples.size * 2).put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1)
        out.putInt(16_000).putInt(32_000).putShort(2).putShort(16).put("data".toByteArray()).putInt(samples.size * 2)
        samples.forEach(out::putShort)
        return out.array()
    }

    private fun game(id: String, seed: Long): DuelGame {
        val d = deck()
        val seat = { name: String -> SeatSetup(name, d.main.map { it.value }, d.extra.map { it.value }, DECK, "Example Lanterns") }
        val begun = DuelGame.start(DuelHeader(id, seed, listOf(seat("One"), seat("Two")), created = AT), AT)
        return begun.act(DuelAction.Note("A made-up word"), 0, AT + 1).game
    }

    fun write(root: File, later: Boolean = true): Written {
        val w = Writer(root, later)
        with(w) {
            database(root, later)
            by["kai_master_tool.db"] = "DeckRepository, and the core's serializers for its documents"
            words()
            UnderWay.write { path, text -> put(path, text, "the core's own codec") }
            ai()
            duel()
            pages()
            device()
        }
        check(w.wrong.isEmpty()) { w.wrong.joinToString("\n", "not made:\n") }
        return Written(w.by, w.words)
    }

    private fun database(root: File, later: Boolean) {
        root.mkdirs()
        val file = File(root, "kai_master_tool.db")
        val driver = JdbcSqliteDriver("jdbc:sqlite:${file.path}", Properties(), MasterToolDatabase.Schema)
        val database = DatabaseFactory.create { driver }
        database.transaction {
            repeat(40) { i ->
                val spell = i % 5 == 4
                database.cardQueries.insert(
                    id = (CARD + i).toLong(), name = "Example Lantern ${i + 1}", type = if (spell) "Spell Card" else if (i in 20..29) "Link Monster" else "Effect Monster",
                    frameType = if (spell) "spell" else if (i in 20..29) "link" else "effect", description = "A made-up card, number ${i + 1}.",
                    race = if (spell) "Normal" else "Fairy", attribute = "LIGHT", atk = 1000L, def = 1000L, level = if (i in 20..29) null else 4L,
                    linkValue = if (i in 20..29) 2L else null, linkMarkers = "", pendulumScale = null, archetype = "Lantern", imageUrl = null, imageUrlSmall = null,
                    tcgBanStatus = "UNLIMITED", ocgBanStatus = "UNLIMITED", alternateIds = "${CARD + i}", konamiId = null, tcgDate = null, ocgDate = null,
                    formats = "", genesysPoints = null,
                )
            }
        }
        val decks = DeckRepository(database = database, clock = { AT }, ioDispatcher = Dispatchers.IO)
        val extended = JsonObject(mapOf(UNKNOWN to JsonObject(mapOf("n" to JsonPrimitive(1)))))
        runBlocking {
            decks.save(DECK, "Example Lanterns", deck(), extended, notes = "Made-up notes")
            decks.save("example-kites", "Example Kites", deck(), null, notes = "")
        }
        fun <T> row(key: String, of: KSerializer<T>, named: Map<String, JsonElement> = emptyMap(), sound: (T) -> T = { it }) {
            val made = plain.encodeToJsonElement(of, sound(plain.decodeFromJsonElement(of, Samples(named).of(of.descriptor))))
            database.preferenceQueries.upsert(key, (if (later) marked(made) else made).toString())
        }
        // Made sound as each is saved (`PreferencesRepository`); Genesys is played by the TCG's region alone.
        row(NeuePreferences.KEY, NeuePreferences.serializer(), mapOf("genesys" to JsonPrimitive(false))) { it.sanitised() }
        row(com.kaiharimoto.mastertool.core.data.PreferencesRepository.KEY, UiPreferences.serializer()) { it.sanitised() }
        row(WebLibrary.KEY, WebLibrary.serializer(), mapOf("DeckWeb.id" to s("made-up")))
        row(PrepDoc.KEY, PrepDoc.serializer())
        row(PoolRecord.KEY, PoolRecord.serializer())
        driver.close()
    }

    /** What is not a document. */
    private fun Writer.words() {
        val hand = "by hand, in the app's own shape"
        put("ai/MEMORY.md", "- [2026-12-01] A made-up entry.\n", hand)
        put("ai/USER.md", "- [2026-12-01] Likes made-up lanterns.\n", hand)
        put("ai/SOUL.md", "A made-up voice.\n", hand)
        put("ai/decks/$DECK.md", "- [2026-12-01] Opens on two lanterns.\n", hand)
        put("ai/webs/made-up.md", "- [2026-12-01] A made-up field.\n", hand)
        put("ai/guides/$DECK.md", "- [2026-12-01] A made-up guide.\n", hand)
        put("ai/skills/made-up/SKILL.md", "---\nname: made-up\ndescription: A made-up skill\n---\nMade-up words.\n", hand)
        put("ai/images/made-up/one.png", picture, hand)
        put("ai/playbooks/$DECK.md", "# Made-up plays\n", hand)
        put("ai/courses/pace.txt", "20808 3", hand)
        put("ai/courses/made-up/pages/one.md", "A made-up page.\n", hand)
        put("ai/courses/made-up/notes/one.md", "Made-up notes.\n", hand)
        // Two the person added: one of them is taken out again.
        for (n in 1..2) {
            put("ai/replays/100-$n.json", """{"player1":{"username":"Reed"},"player2":{"username":"Rowan"},"plays":[{"play":"End turn","username":"Reed"}]}""", hand)
            put("ai/replays/100-$n.md", "A made-up replay.\n", hand)
        }
        put("ai/swarm/desk.lock", "", hand)
        put("ai/remote/mail-seq.txt", "3", hand)
        put("ai/cache/made-up.txt", "A made-up page.\n", hand)
        put("cli-run/made-up.txt", "made up", hand)
        put("browser/made-up.txt", "made up", hand)
        put("duel/logged.txt", "duel-one", hand)
        put("duel/lines.txt", "0\tdraw\n0\ts h2 m3", hand)
        put("duel/net/seat-made-up.txt", "a-made-up-seat", hand)
        put("effects/$CARD.js", "// A made-up effect.\n", hand)
        put("fxcache/made-up.txt", "made up", hand)
        put("effects/mapper/$DECK/train/net-1.onnx", byteArrayOf(1, 2, 3), hand)
        put("shootout/$DECK/alone.rubric.md", "- Two lanterns are good.\n", hand)
        put("custom-art/$CARD/1.png", picture, hand)
        put("guide-art/$DECK.zip", byteArrayOf(80, 75, 5, 6) + ByteArray(18), hand)
        put("present/media/made-up.png", picture, hand)
        put("present/made-up/takes/one/audio.wav", ByteArray(44), hand)
        put("world/made-up/files/one.js", "print('made up')\n", hand)
        put("seminar-audio/$DECK/one.wav", sound(), hand)
        put("backups/last-version.txt", "1.3.3", hand)
        put("backups/unread/neue.webs-1.json", "{\"webs\":", hand)
        put("sync/place.txt", "folder:/made/up", hand)
        put("sync/kept/ai/MEMORY (from Made up) 1a2b3c4d.md", "- A made-up memory.\n", hand)
        put("recovered/Example Lanterns.ydkx", "#created by made-up\n#main\n$CARD\n#extra\n!side\n", hand)
        put("card-art/made-up.png", picture, hand)
        put("card-art-hd/made-up.png", picture, hand)
        put("voice/ggml-made-up.bin", byteArrayOf(1), hand)
        put("logs/neue.log", "2026-12-01 10:00:00 opened 1.3.3\n2026-12-01 10:05:00 closed\n", hand)
        put("last-crash.txt", "A made-up crash\n", hand)
        put("updates/neue-master-tool-1.3.3.deb", byteArrayOf(1), hand)
        put("updates/class-archive-off", "", hand)
        put("operator/update.log", "2026-12-01 a made-up update\n", hand)
        put("operator/keep-running.xml", "<made-up/>", hand)
        put("operator/tunnel.txt", "999999999\n2026-12-01T10:00:00Z\n/made/up/cloudflared", hand)
        put("neue.lock", "", hand)
    }

    private fun Writer.ai() {
        val id = mapOf("id" to s("made-up"))
        doc("ai/sessions/made-up.json", AiSession.serializer(), named = id)
        doc("ai/guides/$DECK.book.json", GuideBook.serializer())
        doc("ai/guides/$DECK.notes.json", BookNotes.serializer())
        doc("ai/guides/$DECK.suggestions.json", BookSuggestions.serializer())
        doc("ai/reports/$DECK.json", ListSerializer(SessionReport.serializer()))
        // Of an entry the guide holds: the proof of one it does not goes at the next write (`Ledger.prune`).
        doc("ai/evidence/$DECK.json", ListSerializer(Proven.serializer()), named = mapOf("entry" to s("[2026-12-01] A made-up guide.")))
        doc("ai/evals/made-up.json", ListSerializer(EvalRun.serializer()))
        doc("ai/playbooks/$DECK.json", Playbook.serializer())
        doc("ai/exams/$DECK.json", ListSerializer(ExamRun.serializer()))
        doc("ai/exams/$DECK.sitting.json", ExamRun.serializer())
        doc("ai/proposals/$DECK.json", ProposalBook.serializer())
        doc("ai/predictions.json", PredictionLog.serializer())
        doc("ai/feedback.jsonl", Tap.serializer(), line = true)
        doc("ai/traces/2026-12-01.jsonl", RunTrace.serializer(), line = true)
        doc("ai/brain/$DECK.checks.json", ListSerializer(BrainCheck.serializer()))
        doc("ai/brain/$DECK/items.json", BrainMarks.serializer())
        doc("ai/brain/$DECK/archive.json", ListSerializer(Archived.serializer()))
        doc("ai/brain/$DECK/sleep/one.json", SleepRecord.serializer())
        doc("ai/brain/$DECK/hypotheses.json", ListSerializer(Hypothesis.serializer()))
        doc("ai/brain/$DECK/admitted.json", MapSerializer(String.serializer(), Admission.serializer()))
        doc("ai/brain/$DECK/playbook-series.json", PlaybookSeriesRecord.serializer())
        doc("ai/code/$DECK/manifest.json", CodeManifest.serializer())
        doc("ai/code/$DECK/made-up@1.json", CodePackage.serializer(), named = id)
        doc("ai/code/$DECK/readings/made-up.json", CodeReading.serializer())
        doc("ai/courses/made-up/course.json", Course.serializer(), named = id)
        doc("ai/courses/made-up/pages/one.page.json", PageSnapshot.serializer())
        val added = List(2) { ReplayLibrary.Added("100-${it + 1}", "https://www.duelingbook.com/replay?id=100-${it + 1}", "Reed vs Rowan", 1, AT, "A made-up note") }
        doc("ai/replays/library.json", ListSerializer(ReplayLibrary.Added.serializer()), given = plain.encodeToJsonElement(ListSerializer(ReplayLibrary.Added.serializer()), added))
        doc("ai/seminars/$DECK/one.json", Seminar.serializer(), named = mapOf("id" to s("one"), "upToMs" to JsonPrimitive(0), "soundFrom" to JsonPrimitive(0)))
        doc("ai/crews/made-up/log-$AT.jsonl", CrewEntry.serializer(), line = true)
        doc("ai/crews/made-up/wrote.json", ListSerializer(CrewWrite.serializer()), named = mapOf("state" to s(CrewWrite.PENDING)))
        doc("ai/crewhistory/made-up/one.json", CrewHistory.serializer())
        // One the app may have written: what is no choice of its is read as the strictest there is.
        doc(
            "ai/schedules.json", ListSerializer(Schedule.serializer()),
            named = mapOf(
                "write" to s("ask"), "outward" to s("off"), "destructive" to s("ask"), "writeEffects" to s("ask"), "asks" to s("wait"),
                "kind" to s("clock"), "minutes" to JsonPrimitive(60), "planPercent" to JsonPrimitive(0), "dollars" to JsonPrimitive(0.0), "everyMinutes" to JsonPrimitive(120),
            ),
        )
        put("ai/run/confirmed.json", """{"made-up":"up"}""", "the core's serializer")
        put("ai/run/routes-seen.json", """{"made-up":{"scout":"up"}}""", "the core's serializer")
        doc("ai/swarm/made-up/campaign.json", Campaign.serializer(), named = id)
        doc("ai/swarm/made-up/log.jsonl", CampaignEntry.serializer(), line = true)
        doc("ai/swarm/made-up/journal.jsonl", JournalEntry.serializer(), line = true, named = mapOf("campaign" to s("made-up"), "agrees" to JsonNull, "reverses" to JsonNull))
        doc("ai/swarm/made-up/gates.jsonl", GateEntry.serializer(), line = true)
        doc("ai/swarm/made-up/drafts/one.json", Draft.serializer())
        doc("ai/remote/devices.json", ListSerializer(RemoteDevice.serializer()))
        doc("lab/kept.jsonl", LabKept.serializer(), line = true)
        doc("lab/log.jsonl", LabEvent.serializer(), line = true)
        SecretFileStore(File(root, "secrets/credentials.json")).put("site:made-up", "not-a-key").getOrThrow()
        by["secrets/credentials.json"] = "SecretFileStore"
    }

    private fun Writer.duel() {
        fun record(path: String, g: DuelGame, name: String, saved: Long) {
            val stored = moves.encodeToJsonElement(DuelRecord.serializer(), g.record(name, saved = saved))
            put(path, (if (later) marked(stored) else stored).toString(), "DuelGame")
            words[path] = spots(DuelRecord.serializer().descriptor, stored, "", "t")
        }
        record("duel/current.json", game("duel-now", 7), "", 0L)
        record("duel/replays/duel-one.json", game("duel-one", 8), "A made-up replay", AT)
        doc("duel/rulings.json", HouseRulingBook.serializer())
        doc("duel/records/duel-one.json", DuelResult.serializer(), named = mapOf("id" to s("duel-one"), "winner" to JsonPrimitive(0)))
        doc("duel/combos/$DECK.json", ComboBook.serializer(), moves, "t")
        doc("duel/coach/duel-one.json", ReviewBook.serializer(), moves, "t", mapOf("replay" to s("duel-one")))
        doc("duel/series/one.json", SeriesRun.serializer(), moves, "t", mapOf("id" to s("one")))
        doc("duel/search/value-2.json", SearchVersion.serializer())
        doc("duel/ladder.json", LadderBook.serializer())
        val at = moves.encodeToJsonElement(DuelRecord.serializer(), game("puzzle", 9).record("", saved = AT))
        doc("duel/puzzles/one.json", MapPuzzle.serializer(), moves, "t", mapOf("record" to at, "id" to s("one"), "seat" to JsonPrimitive(0)))
        doc("effects/$CARD.json", CardScript.serializer(), named = mapOf("card" to JsonPrimitive(CARD)))
        // One that does what it says, so that the Mapper and the goldfish have a card to play.
        val source = "fx.card(${CARD + 1}, {\n  effects: [\n    fx.ignition('e1', { label: 'Draw', from: 'monsters', opt: fx.opt.perCopy(), does: [ fx.draw(1) ] }),\n  ],\n})\n"
        val made = requireNotNull(
            FxCodec.decode("""{"card":${CARD + 1},"vocab":1,"name":"Example Lantern 2","effects":[{"id":"e1","label":"Draw","kind":"IGNITION","from":["MONSTER_ZONE"],"opt":{"t":"copy"},"does":[{"op":{"t":"draw"}}]}]}"""),
        )
        put("effects/${CARD + 1}.js", source, "FxCodec")
        put("effects/${CARD + 1}.json", FxCodec.encode(made.copy(text = FxCodec.short("A made-up card, number 2."), source = FxCodec.short(source))), "FxCodec")
        doc("effects/$CARD.review.json", FxReview.serializer())
        doc("effects/asked.json", FxAsked.serializer())
        doc("effects/played.json", FxPlayed.serializer())
        doc("effects/goldfish/$DECK.json", GoldfishDoc.serializer())
        doc("effects/mapper/$DECK/presets.json", MapperPresets.serializer())
        doc("effects/mapper/$DECK/suite.json", StressSuite.serializer())
        doc("effects/mapper/$DECK/library.json", BoardLibrary.serializer(), moves, "t")
        doc("effects/mapper/$DECK/run.json", MapperRun.serializer(), moves, "t")
        doc("effects/mapper/$DECK/starters.json", StarterRun.serializer(), moves, "t")
        doc("effects/mapper/$DECK/train/loop.json", TrainState.serializer())
        doc("effects/mapper/$DECK/train/gate.json", GateSet.serializer())
        doc("effects/mapper/$DECK/train/ladder.json", TrainLadder.serializer())
    }

    private fun Writer.pages() {
        doc("shootout/$DECK/alone.json", ShootoutLog.serializer(), named = mapOf("ShootoutLog.opponent" to JsonNull, "ShootoutLog.opponentName" to JsonNull))
        doc("shootout/$DECK/versus/one.json", ShootoutLog.serializer())
        doc("shootout/$DECK/alone.priors.json", ShootoutPriors.serializer())
        doc("shootout/$DECK/alone.ablation.json", JudgeAblation.Log.serializer())
        doc("deckversions/$DECK/one.json", DeckVersion.serializer(), named = mapOf("print" to s("one")))
        // An older list of the other deck, to be put back.
        val older = DeckVersion("example-kites", "older", "Example Kites", AT, main = List(40) { CARD + 10 + it / 3 }, extra = listOf(CARD + 25), side = listOf(CARD + 31), label = "Made up")
        doc("deckversions/example-kites/older.json", DeckVersion.serializer(), given = plain.encodeToJsonElement(DeckVersion.serializer(), older))
        doc("present/made-up.json", Presentation.serializer(), named = mapOf("Presentation.id" to s("made-up")))
        doc("present/made-up/takes/one/take.json", Take.serializer(), named = mapOf("Take.id" to s("one"), "Take.presentationId" to s("made-up")))
        doc("world/made-up/world.json", World.serializer(), named = mapOf("World.id" to s("made-up")))
        doc("world/made-up/desk.json", Desk.serializer(), named = mapOf("app" to s("files")))
        doc("world/made-up/log.jsonl", WorldEvent.serializer(), line = true)
        doc("world/made-up/apps/one/app.json", AppManifest.serializer(), named = mapOf("id" to s("one")))
        // It takes no key it does not know: a file with one is left, and said (`CompanionFile.read`).
        val match = plain.decodeFromJsonElement(CompanionSession.serializer(), Samples().of(CompanionSession.serializer().descriptor))
        CompanionFile(File(root, "companion/match.json")).write(match)
        by["companion/match.json"] = "CompanionFile"
        doc("lounge/ai-spend.json", AiSpend.serializer())
        // A friend who may come back by the token their browser kept, of which the file has the hash alone.
        doc("lounge/decks/friend1/one.json", LoungeDecks.Kept.serializer(), named = mapOf("id" to s("one"), "text" to s("#main\n$CARD\n#extra\n!side\n")))
        put("lounge/members.json", """[{"id":"friend1","nick":"Made up","token":"${Sha256.hex("not-a-token".encodeToByteArray())}"${if (later) ",\"$UNKNOWN\":\"kept\"" else ""}}]""", "by hand, in the app's own shape")
        // A repository as a person writes one, so that it can be put up again (a stand-in answers for GitHub).
        doc("site/site.json", SiteState.serializer(), named = mapOf("repo" to s("rowan/reeds"), "branch" to s("main"), "address" to s("reeds.example")))
    }

    private fun Writer.device() {
        doc("sync/state.json", SyncState.serializer())
        put("sync/seen.json", """{"made-up":{"hash":"made-up","at":1797800000000,"size":-1,"modified":-1}}""", "by hand, in the app's own shape")
        doc("banlists/tcg.json", BanlistDoc.serializer())
        doc("banlists/regions.json", RegionDoc.serializer())
        doc("field/latest.json", FieldSnapshot.serializer())
        doc("crashes/made-up.json", CrashEntry.serializer(), named = mapOf("id" to s("made-up")))
        put("updates/notes.json", """{"1.3.3":"Made-up notes"}""", "the core's serializer")
        put("updates/class-archive.json", """{"unwritable":[]}""", "the core's serializer")
        doc("operator/log.jsonl", OperatorCall.serializer(), line = true)
        doc("operator/readers.json", MapSerializer(String.serializer(), OperatorReader.serializer()))
    }
}
