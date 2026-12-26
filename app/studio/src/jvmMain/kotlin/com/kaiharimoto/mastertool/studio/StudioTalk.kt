package com.kaiharimoto.mastertool.studio

import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.previewVoice
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.neue.ai.LivingDoc
import com.kaiharimoto.neue.ai.Question
import com.kaiharimoto.neue.ai.askTune
import com.kaiharimoto.neue.ai.crew.CrewProposal
import com.kaiharimoto.neue.ai.lab.LabPickDialog
import com.kaiharimoto.neue.ai.previewTuning
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.remote.PhoneRemote
import com.kaiharimoto.neue.remote.RemoteKeys
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import javax.net.ssl.SSLContext

/**
 * A made-up conversation and what stands round it, read from a file (`--ai=talk --ai-step=<file>`): the Rust rewrite's
 * tests read the same files (`fixtures/ui/ai/`), so the panel of both is drawn from one thing. Nothing runs. The keys:
 * `connection` and `session` as they are stored, `draft`, `todos`, `working` (what it is doing), `streaming`, `reasoning`,
 * `activity` (`name`, `summary`, `isError`), `queued`, `midRun`, `served` (the model that answered), `question`
 * (`question`, `options`, `multiple`, `cards` by passcode, `heard`), `confirm` (`title`, `detail`, `action`), `problem`
 * (`message`, `connection`), `notice`, `files` (what the data folder holds, a text by its path, `<deck>` in either the id of
 * the builder's deck, which `--save=true` gives it), `study` (what a study has done while it was watched: `calls`, each its
 * `name`, `input`, `content`, `summary` and `isError`, and `thinking`), and `open`: what is open over it, `context`, `quick`, `history`,
 * `about`, `teach:<mode>`, `demo:<scene>`,
 * `watch`, `replays`, `crew`, `campaign`, `journal`, `lab:<trial>`, `seminar`, `brain:<file>`, `notes`, `profile`,
 * `forget`, `voice`, `trust:<sets>`, `seminars`, `seminars:<id>` or `desk` (the desk a phone sees, `desk`: its `feed`, `note` and `connected`); and `ai`, more of Ai's settings as they are stored, over the connection's.
 */
internal object StudioTalk {
    /** What stands over the whole window, for a dialog no holder opens. */
    var over by mutableStateOf<(@Composable () -> Unit)?>(null)
        private set

    fun show(h: NeueHolders, file: File) {
        val talk = Json.parseToJsonElement(file.readText()).jsonObject
        val ai = h.ai
        val connection = talk["connection"]?.let { Json.decodeFromJsonElement(AiConnection.serializer(), it) }
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOfNotNull(connection), active = connection?.id)) }
        talk["ai"]?.jsonObject?.let { more ->
            val kept = Json.encodeToJsonElement(AiPrefs.serializer(), h.neue.prefs.ai).jsonObject
            h.neue.update { it.copy(ai = Json.decodeFromJsonElement(AiPrefs.serializer(), JsonObject(kept + more))) }
        }
        talk["session"]?.let {
            val session = Json.decodeFromJsonElement(AiSession.serializer(), it)
            // Held since the app was opened, or one that ends on a tool's card would be said to have broken off (`Unanswered`).
            ai.preview(session.copy(turns = session.turns.dropLast(1) + listOfNotNull(session.turns.lastOrNull()?.copy(at = System.currentTimeMillis()))))
        }
        ai.todos = talk.words("todos")
        talk["question"]?.jsonObject?.let { q ->
            val cards = q.words("cards").mapNotNull { h.builder.index.byId(CardId(it.toInt())) }
            ai.previewTuning(Question(q.word("question").orEmpty(), q.words("options"), q.yes("multiple"), cards, q.words("heard")), null)
        }
        talk.word("working")?.let(ai::pretendWorking)
        ai.pretendMidway(
            talk.word("streaming").orEmpty(),
            talk.word("reasoning").orEmpty(),
            talk["activity"]?.jsonArray.orEmpty().map { it.jsonObject }.map { Part.Activity(it.word("name").orEmpty(), it.word("summary").orEmpty(), it.yes("isError")) },
            talk["confirm"]?.jsonObject?.let { Confirm(it.word("title").orEmpty(), it.word("detail").orEmpty(), it.word("action").orEmpty()) },
            talk["problem"]?.jsonObject?.let { it.word("message").orEmpty() to it.yes("connection") },
        )
        val queued = talk.words("queued")
        val served = talk.word("served")
        if (queued.isNotEmpty() || served != null) ai.pretendQueued(queued, midRun = talk.word("midRun") != "false", answered = served)
        ai.notice = talk.word("notice")
        talk.word("draft")?.let { ai.draft = it }
        // Speaking to it: the microphone open at a level, talk mode, an answer being read aloud.
        talk["heard"]?.jsonObject?.let { ai.previewVoice(it.yes("listening"), it.word("level")?.toFloat() ?: 0f, it.yes("talk"), it.yes("aloud")) }
        val deck = h.builder.deckId.orEmpty()
        talk["files"]?.jsonObject?.forEach { (path, text) ->
            val file = File(Platform.dataDir, path.replace("<deck>", deck))
            file.parentFile.mkdirs()
            file.writeText(text.jsonPrimitive.content.replace("<deck>", deck))
        }
        // The courses the files say, read as the app reads them when it opens.
        if (talk["files"]?.jsonObject?.keys?.any { it.startsWith("ai/courses/") } == true) ai.courses.reopen()
        talk["study"]?.jsonObject?.let { study ->
            val monitor = ai.courses.monitor
            study["calls"]?.jsonArray.orEmpty().map { it.jsonObject }.forEach {
                val name = it.word("name").orEmpty()
                monitor.saw(
                    Part.ToolUse("c", name, it["input"]?.jsonObject ?: JsonObject(emptyMap())),
                    Part.ToolResult("c", name, it.word("content").orEmpty(), isError = it.yes("isError"), summary = it.word("summary").orEmpty()),
                )
            }
            monitor.thought(study.word("thinking").orEmpty())
        }
        val open = talk.word("open")
        val of = open?.substringAfter(':', "").orEmpty()
        when (open?.substringBefore(':')) {
            "context" -> ai.contextOpen = true
            "quick" -> ai.quickOpen = true
            "history" -> ai.historyOpen = true
            "about" -> ai.profileAsk = true
            "watch" -> ai.courses.monitor.open = true
            "replays" -> ai.replays.open = true
            "crew" -> {
                talk["proposal"]?.jsonObject?.let { p ->
                    ai.crewProposal = CrewProposal(p.word("brief").orEmpty(), p.word("preset").orEmpty(), p.word("minutes")?.toInt(), p.word("dollars")?.toDouble())
                }
                ai.crewStartOpen = true
            }
            "campaign" -> h.swarm.startDeck = deck
            "journal" -> h.swarm.journalOpen = true
            "seminar" -> h.seminars.asking = true
            "desk" -> {
                paired(ai, talk["desk"]!!.jsonObject)
                ai.remoteOpen = true
            }
            "seminars" -> {
                h.seminars.listOpen = true
                // The one to be read, by its id.
                if (of.isNotEmpty()) {
                    val kept = File(Platform.dataDir, "ai/" + SeminarPaths.path(deck, of))
                    h.seminars.reading = SeminarCodec.read(kept.readText())
                }
            }
            // Opened from a row of Settings, which holds it: here it stands over the page by itself.
            "lab" -> over = { NuTheme(NuLook.LIGHT) { LabPickDialog(h.lab, of) {} } }
            "teach" -> ai.askTune(of)
            // What Ai keeps, from the files above: its brain on one of them, a deck's notes, the profile, and Test scores with
            // the sets named after it opened out (`trust:hand-odds,puzzles`).
            "brain" -> ai.memoryOpen = of.replace("<deck>", deck)
            "notes" -> {
                ai.docOpen = LivingDoc.Guide(deck, h.builder.deckName)
                System.getenv("NEUE_TALK_PDFS")?.let { papers(h, deck, File(it)) }
            }
            "profile" -> ai.docOpen = LivingDoc.Profile
            "forget" -> ai.forgetAsked = true
            "voice" -> ai.voiceAsk = true
            "trust" -> {
                ai.trustExpanded = of.split(',').filter(String::isNotEmpty).toSet()
                ai.trustOpen = true
            }
            "demo" -> {
                ai.demoStill = of.toInt()
                ai.demoOpen = true
            }
        }
    }

    /** The notes and the last session's report as the documents to keep they make, written to [out] (`NEUE_TALK_PDFS=<folder>`). */
    private fun papers(h: NeueHolders, deck: String, out: File) = runBlocking {
        out.mkdirs()
        File(out, "notes.pdf").writeBytes(AiDocs.guideBytes(h, deck, h.builder.deckName))
        h.ai.files.reports(deck).lastOrNull()?.let { File(out, "report.pdf").writeBytes(AiDocs.reportBytes(h, it)) }
    }

    /**
     * This device as a phone whose line to a desk is open: the desk's word is [desk]'s `feed`, and what it did last its `note`.
     * The desk itself is never the remote, so the panel's own phone is put in its place by hand; it signs and sends nothing.
     */
    private fun paired(ai: AiState, desk: JsonObject) {
        val keys = object : RemoteKeys {
            override fun plan() = ApprovalKeyPlan.REFUSE
            override fun make(): String? = null
            override fun approvalPublic(): String? = null
            override fun certFingerprint(): String? = null
            override fun tls(deskFingerprint: String): SSLContext = error("made up")
            override suspend fun sign(words: String, data: ByteArray): Result<ByteArray> = error("made up")
            override fun forget() = Unit
        }
        val phone = PhoneRemote(keys, { null }, { _, _ -> })
        fun set(name: String, value: Any?) {
            val field = PhoneRemote::class.java.getDeclaredField("$name\$delegate").apply { isAccessible = true }
            @Suppress("UNCHECKED_CAST")
            (field.get(phone) as MutableState<Any?>).value = value
        }
        set("feed", desk["feed"]?.let { requireNotNull(RemoteFeed.decode(it.toString())) })
        set("connected", desk.word("connected") != "false")
        phone.note = desk.word("note")
        val held = AiState::class.java.getDeclaredField("phoneRemote\$delegate").apply { isAccessible = true }
        held.set(ai, lazyOf<PhoneRemote?>(phone))
    }

    private fun JsonObject.word(key: String): String? = (this[key] as? JsonPrimitive)?.content

    private fun JsonObject.words(key: String): List<String> = this[key]?.jsonArray.orEmpty().map { it.jsonPrimitive.content }

    private fun JsonObject.yes(key: String): Boolean = word(key) == "true"
}
