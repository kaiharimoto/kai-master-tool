package com.kaiharimoto.mastertool.core.compat

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypotheses
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.PageSnapshots
import com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.lab.HarnessVariant
import com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.measure.GateLedger
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.backup.BackupManifest
import com.kaiharimoto.mastertool.core.backup.Backups
import com.kaiharimoto.mastertool.core.cards.BanlistCodec
import com.kaiharimoto.mastertool.core.cards.RegionDoc
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.data.PoolRecord
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.DeckVersionCodec
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.HouseRulingCodec
import com.kaiharimoto.mastertool.core.duel.ai.ComboCodec
import com.kaiharimoto.mastertool.core.duel.coach.ReviewCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxAsks
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxMarks
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPresets
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzles
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSuite
import com.kaiharimoto.mastertool.core.duel.mapper.train.GateSet
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainLadder
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainState
import com.kaiharimoto.mastertool.core.duel.match.series.PlaybookSeriesRecord
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesCodec
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderCodec
import com.kaiharimoto.mastertool.core.operator.OperatorAlive
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.record.TakeCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriorsCodec
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeAblation
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.mastertool.core.sync.Manifest
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.mastertool.core.world.apps.AppCodec
import com.kaiharimoto.mastertool.core.world.desk.DeskCodec
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import com.kaiharimoto.mastertool.core.operator.OperatorReader
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import java.io.File
import kotlin.test.Test
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * This build asked by a newer one what it reads: `cargo xtask older <tag>` puts this file into the tag's own tests, with `NEUE_OLDER`
 * naming the folder its documents are in (`rust/crates/xtask/src/older.rs`). It reads each and writes it again, and judges nothing.
 * Run without the folder it has nothing to do, so it stands aside in this tree and compiles, which is what keeps it in step.
 */
class OlderReadsTest {
    private val plain = Json { ignoreUnknownKeys = true }
    private val settings = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    private fun <T> typed(of: KSerializer<T>, json: Json, clean: (T) -> T = { it }): (String) -> String? =
        { text -> runCatching { json.decodeFromString(of, text) }.getOrNull()?.let { json.encodeToString(of, clean(it)) } }

    /** An app is named by its folder, whose name it holds too. */
    private fun slug(text: String) = runCatching { plain.parseToJsonElement(text).jsonObject["slug"]?.jsonPrimitive?.contentOrNull }.getOrNull() ?: "app"

    private fun payload(text: String): String? {
        val was = runCatching { plain.parseToJsonElement(text).jsonObject }.getOrNull() ?: return null
        val grouped = DeckGroupsCodec.write(was, DeckGroupsCodec.read(was)) ?: return null
        return SidingCodec.write(grouped, SidingCodec.read(grouped))?.toString()
    }

    /** What reads and writes each kind, by the name `older_kinds.rs` calls it. */
    private val kinds: Map<String, (String) -> String?> = mapOf(
        "ai/sessions/*.json" to { t -> typed(AiSession.serializer(), settings)(t) },
        "ai/guides/*.book.json" to { t -> GuideBook.read(t)?.let(GuideBook::write) },
        "ai/guides/*.notes.json" to { t -> BookNotes.read(t).let(BookNotes::write) },
        "ai/guides/*.suggestions.json" to { t -> BookSuggestions.read(t).let(BookSuggestions::write) },
        "ai/reports/*.json" to { t -> ReportLog.read(t).let(ReportLog::write) },
        "ai/evidence/*.json" to { t -> Ledger.read(t).let(Ledger::write) },
        "ai/playbooks/*.json" to { t -> PlaybookCodec.read(t, "")?.let(PlaybookCodec::write) },
        "ai/exams/*.sitting.json" to { t -> ExamLog.readSitting(t)?.let(ExamLog::writeSitting) },
        "ai/exams/*.json" to { t -> ExamLog.read(t).let(ExamLog::write) },
        "ai/proposals/*.json" to { t -> ProposalCodec.decode(t).let(ProposalCodec::encode) },
        "ai/predictions.json" to { t -> Predictions.read(t).let(Predictions::write) },
        "ai/feedback.jsonl" to { t -> Feedback.read(t).let(Feedback::write) },
        "ai/traces/*.jsonl" to { t -> TraceBook.read(t).firstOrNull()?.let(TraceBook::line) },
        "ai/brain/*.checks.json" to { t -> BrainChecks.read(t).let(BrainChecks::write) },
        "ai/brain/*/items.json" to { t -> SleepCodec.marks(t)?.let { SleepCodec.write(it) } },
        "ai/brain/*/archive.json" to { t -> SleepCodec.archive(t)?.let { SleepCodec.writeArchive(it) } },
        "ai/brain/*/sleep/*.json" to { t -> SleepCodec.record(t)?.let { SleepCodec.write(it) } },
        "ai/brain/*/hypotheses.json" to { t -> Hypotheses.read(t).let(Hypotheses::write) },
        "ai/brain/*/admitted.json" to { t -> CodeTools.readAdmitted(t).let(CodeTools::writeAdmitted) },
        "ai/brain/*/playbook-series.json" to { t -> PlaybookSeriesRecord.read(t)?.let(PlaybookSeriesRecord::write) },
        "ai/code/*/manifest.json" to { t -> CodeCodec.manifest(t)?.let { CodeCodec.write(it) } },
        "ai/code/*/readings/*.json" to { t -> CodeReading.read(t)?.let(CodeReading::write) },
        "ai/code/*/*.json" to { t -> CodeCodec.read(t)?.let { CodeCodec.write(it) } },
        "ai/courses/*/course.json" to { t -> CourseCodec.read(t)?.let(CourseCodec::write) },
        "ai/courses/*/pages/*.page.json" to { t -> PageSnapshots.read(t)?.let(PageSnapshots::write) },
        "ai/replays/library.json" to { t -> ReplayLibrary.readIndex(t).let(ReplayLibrary::writeIndex) },
        "ai/seminars/*/*.json" to { t -> SeminarCodec.read(t)?.let(SeminarCodec::write) },
        "ai/crews/*/log-*.jsonl" to { t -> CrewLog.read(t).firstOrNull()?.let(CrewLog::line) },
        "ai/crews/*/wrote.json" to { t -> CrewReview.read(t).let(CrewReview::write) },
        "ai/crewhistory/*/*.json" to { t -> CrewHistory.read(t)?.let(CrewHistory::write) },
        "ai/schedules.json" to { t -> Schedules.read(t).let(Schedules::write) },
        "ai/run/confirmed.json" to { t -> Schedules.readConfirmed(t).let(Schedules::writeConfirmed) },
        "ai/run/routes-seen.json" to { t -> Routes.readSeen(t).let(Routes::writeSeen) },
        "ai/swarm/*/campaign.json" to { t -> CampaignCodec.read(t)?.let(CampaignCodec::write) },
        "ai/swarm/*/log.jsonl" to { t -> CampaignLog.read(t).firstOrNull()?.let(CampaignLog::line) },
        "ai/swarm/*/journal.jsonl" to { t -> KeepJournal.read(t).firstOrNull()?.let(KeepJournal::line) },
        "ai/swarm/*/gates.jsonl" to { t -> GateLedger.read(t).firstOrNull()?.let(GateLedger::line) },
        "ai/swarm/*/drafts/*.json" to { t -> DraftCodec.read(t)?.let(DraftCodec::write) },
        "ai/remote/devices.json" to { t -> RemoteDevices.read(t).let(RemoteDevices::write) },
        "duel/current.json" to { t -> DuelCodec.decode(t)?.let(DuelCodec::encode) },
        "duel/replays/*.json" to { t -> DuelCodec.decode(t)?.let(DuelCodec::encode) },
        "duel/rulings.json" to { t -> HouseRulingCodec.read(t)?.let(HouseRulingCodec::encode) },
        "duel/records/*.json" to { t -> DuelResultCodec.decode(t)?.let(DuelResultCodec::encode) },
        "duel/coach/*.json" to { t -> ReviewCodec.decode(t)?.let(ReviewCodec::encode) },
        "duel/series/*.json" to { t -> SeriesCodec.decode(t)?.let(SeriesCodec::encode) },
        "duel/search/value-*.json" to { t -> SearchVersions.decode(t)?.let(SearchVersions::encode) },
        "effects/asked.json" to { t -> FxAsks.read(t)?.let(FxAsks::encode) },
        "effects/goldfish/*.json" to { t -> GoldfishCodec.read(t)?.let(GoldfishCodec::encode) },
        "effects/mapper/*/presets.json" to { t -> MapperPresets.decode(t)?.encode() },
        "effects/*.review.json" to { t -> FxReviews.decode(t)?.let(FxReviews::encode) },
        "effects/played.json" to { t -> FxMarks.read(t)?.let(FxMarks::encode) },
        "effects/*.json" to { t -> FxCodec.decode(t)?.let(FxCodec::encode) },
        "shootout/*/*.priors.json" to { t -> ShootoutPriorsCodec.decode(t)?.let(ShootoutPriorsCodec::encode) },
        "shootout/*/*.ablation.json" to { t -> JudgeAblation.decode(t)?.let(JudgeAblation::encode) },
        "shootout/*/versus/*.json" to { t -> ShootoutCodec.decode(t)?.let(ShootoutCodec::encode) },
        "shootout/*/*.json" to { t -> ShootoutCodec.decode(t)?.let(ShootoutCodec::encode) },
        "deckversions/*/*.json" to { t -> DeckVersionCodec.decode(t)?.let(DeckVersionCodec::encode) },
        "present/*/takes/*/take.json" to { t -> TakeCodec.decode(t)?.let(TakeCodec::encode) },
        "present/*/takes/*/presentation.json" to { t -> PresentCodec.decode(t)?.let(PresentCodec::encode) },
        "present/*.json" to { t -> PresentCodec.decode(t)?.let(PresentCodec::encode) },
        "world/*/world.json" to { t -> WorldCodec.decode(t)?.let(WorldCodec::encode) },
        "world/*/desk.json" to { t -> DeskCodec.decode(t).let(DeskCodec::encode) },
        "world/*/log.jsonl" to { t -> WorldCodec.events(t).firstOrNull()?.let(WorldCodec::line) },
        "world/*/apps/*/app.json" to { t -> AppCodec.decode(t, slug(t))?.let(AppCodec::encode) },
        "site/site.json" to { t -> SitePublish.read(t).let(SitePublish::write) },
        "crashes/*.json" to { t -> CrashJournal.decode(t)?.let(CrashJournal::encode) },
        "NeuePreferences" to { t -> typed(NeuePreferences.serializer(), settings) { it.sanitised() }(t) },
        "WebLibrary" to { t -> typed(WebLibrary.serializer(), plain)(t) },
        "PrepCodec.decode" to { t -> PrepCodec.read(t)?.let(PrepCodec::encode) },
        "PoolRecord" to { t -> typed(PoolRecord.serializer(), plain)(t) },
        "DeckPayload" to { t -> payload(t) },
        "BanlistCodec.decode" to { t -> BanlistCodec.decode(t)?.let(BanlistCodec::encode) },
        "RegionCheck.decode" to { t -> RegionDoc.decode(t)?.let(RegionDoc::encode) },
        "BoardLibrary.decode" to { t -> BoardLibrary.decode(t)?.encode() },
        "FieldStore.decode" to { t -> FieldSnapshot.decode(t)?.let(FieldSnapshot::encode) },
        "ComboCodec.decode" to { t -> ComboCodec.read(t)?.let(ComboCodec::encode) },
        "GuideHome.parse" to { t -> GuideHome.parse(t)?.let(GuideHome::write) },
        "HarnessVariant" to { t -> HarnessVariant.read(t).getOrNull()?.let(HarnessVariant::write) },
        "Rating.list" to { t -> typed(ListSerializer(Rating.serializer()), plain)(t) },
        "OperatorReader.read" to { t -> OperatorReader.read(t).takeIf { it.isNotEmpty() }?.let(OperatorReader::write) },
        "UiPreferences" to { t -> typed(UiPreferences.serializer(), plain)(t) },
        "EvalLog.read" to { t -> EvalLog.read(t).let(EvalLog::write) },
        "StressSuite.decode" to { t -> StressSuite.decode(t)?.encode() },
        "TrainLadder.decode" to { t -> TrainLadder.decode(t)?.encode() },
        "TrainState.decode" to { t -> TrainState.decode(t)?.encode() },
        "GateSet.decode" to { t -> GateSet.decode(t)?.encode() },
        "LadderCodec.decode" to { t -> LadderCodec.read(t)?.let(LadderCodec::encode) },
        "MapPuzzles.decode" to { t -> MapPuzzles.decode(t)?.let(MapPuzzles::encode) },
        "OperatorLog.read" to { t -> OperatorLog.read(t).firstOrNull()?.let(OperatorLog::line) },
        "OperatorAlive.decode" to { t -> OperatorAlive.decode(t)?.let(OperatorAlive::encode) },
        "InboxMessage.ai" to { t -> OperatorInbox.decodeAi(t).let(OperatorInbox::encodeAi) },
        "BackupManifest" to { t -> typed(BackupManifest.serializer(), Backups.json)(t) },
        "Manifest" to { t -> typed(Manifest.serializer(), Sync.json)(t) },
        "RemoteFeed.decode" to { t -> RemoteFeed.decode(t)?.let(RemoteFeed::encode) },
        "RemoteMessages.decode" to { t -> RemoteMessages.decode(t)?.let(RemoteMessages::encode) },
    )

    @Test
    fun whatANewerBuildWritesIsReadAndWrittenAgain() {
        val folder = System.getenv("NEUE_OLDER")?.let(::File) ?: return
        val asked = plain.parseToJsonElement(File(folder, "asked.json").readText()).jsonArray.map { it.jsonObject }
        val answers = buildJsonArray {
            asked.forEach { one ->
                val again = kinds[one.getValue("name").jsonPrimitive.content]
                val text = again?.let { runCatching { it(one.getValue("text").jsonPrimitive.content) }.getOrNull() }
                add(buildJsonObject { if (again == null) put("unknown", true) else if (text == null) put("refused", true) else put("text", text) })
            }
        }
        File(folder, "answered.json").writeText(answers.toString())
    }
}
