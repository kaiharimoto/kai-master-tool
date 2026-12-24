package com.kaiharimoto.mastertool.studio

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.neue.ai.Question
import com.kaiharimoto.neue.ai.askTune
import com.kaiharimoto.neue.ai.previewTuning
import com.kaiharimoto.neue.platform.Platform
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File

/**
 * A made-up conversation and what stands round it, read from a file (`--ai=talk --ai-step=<file>`): the Rust rewrite's
 * tests read the same files (`fixtures/ui/ai/`), so the panel of both is drawn from one thing. Nothing runs. The keys:
 * `connection` and `session` as they are stored, `draft`, `todos`, `working` (what it is doing), `streaming`, `reasoning`,
 * `activity` (`name`, `summary`, `isError`), `queued`, `midRun`, `served` (the model that answered), `question`
 * (`question`, `options`, `multiple`, `cards` by passcode, `heard`), `confirm` (`title`, `detail`, `action`), `problem`
 * (`message`, `connection`), `notice`, `files` (what the data folder holds, a text by its path, `<deck>` in either the id of
 * the builder's deck, which `--save=true` gives it), and `open`: what is open over it, `context`, `quick`, `history`,
 * `about`, `teach:<mode>` or `demo:<scene>`.
 */
internal object StudioTalk {
    fun show(h: NeueHolders, file: File) {
        val talk = Json.parseToJsonElement(file.readText()).jsonObject
        val ai = h.ai
        val connection = talk["connection"]?.let { Json.decodeFromJsonElement(AiConnection.serializer(), it) }
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOfNotNull(connection), active = connection?.id)) }
        talk["session"]?.let { ai.preview(Json.decodeFromJsonElement(AiSession.serializer(), it)) }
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
        val deck = h.builder.deckId.orEmpty()
        talk["files"]?.jsonObject?.forEach { (path, text) ->
            val file = File(Platform.dataDir, path.replace("<deck>", deck))
            file.parentFile.mkdirs()
            file.writeText(text.jsonPrimitive.content.replace("<deck>", deck))
        }
        val open = talk.word("open")
        val of = open?.substringAfter(':', "").orEmpty()
        when (open?.substringBefore(':')) {
            "context" -> ai.contextOpen = true
            "quick" -> ai.quickOpen = true
            "history" -> ai.historyOpen = true
            "about" -> ai.profileAsk = true
            "teach" -> ai.askTune(of)
            "demo" -> {
                ai.demoStill = of.toInt()
                ai.demoOpen = true
            }
        }
    }

    private fun JsonObject.word(key: String): String? = (this[key] as? JsonPrimitive)?.content

    private fun JsonObject.words(key: String): List<String> = this[key]?.jsonArray.orEmpty().map { it.jsonPrimitive.content }

    private fun JsonObject.yes(key: String): Boolean = word(key) == "true"
}
