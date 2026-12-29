package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.ai.code.AgentRecipe
import com.kaiharimoto.mastertool.core.ai.crew.KnowledgeReach
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.Assumptions
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.crew.ClaimScope
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalScore
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesExpect
import com.kaiharimoto.mastertool.core.ai.proposals.Expect
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.proposals.Proposals
import com.kaiharimoto.mastertool.core.deck.DeckDependents
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.world.Instruments
import com.kaiharimoto.mastertool.core.world.WorldCodec
import androidx.compose.runtime.snapshotFlow
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.resume
import kotlinx.coroutines.flow.first
import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.neue.prep.ledgerWords
import com.kaiharimoto.mastertool.core.search.CardLikeness
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.CardWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Resolved
import com.kaiharimoto.mastertool.core.ai.LearnTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.neue.ai.crew.AiScheduleTools
import com.kaiharimoto.mastertool.core.ai.ScheduleTools
import com.kaiharimoto.mastertool.core.ai.crew.ReviewTargets
import com.kaiharimoto.mastertool.core.ai.crew.ScopeTargets
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.avatar.MoodTracker
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryScope
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiStream
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckEdit
import com.kaiharimoto.mastertool.core.deck.DeckEditor
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.DeckValidator
import com.kaiharimoto.mastertool.core.deck.Legality
import com.kaiharimoto.mastertool.core.deck.PlayChoice
import com.kaiharimoto.mastertool.core.deck.RejectionReason
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.ai.Secrets
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.CardSort
import com.kaiharimoto.mastertool.core.search.EffectKind
import com.kaiharimoto.mastertool.core.search.EffectKinds
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.ydk.DeckCodes
import com.kaiharimoto.mastertool.core.ydk.DeckExportFormat
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.ai.crew.AiCrewTools
import com.kaiharimoto.neue.ai.crew.BookWrite
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.crew.RootCall
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.kaiharimoto.neue.builder.CardActions
import com.kaiharimoto.neue.run
import java.time.LocalDate
import java.time.format.TextStyle
import java.util.Locale
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * What each of Ai's tools does in the app: one method a tool, over the same state the
 * person's own clicks change ([NeueHolders]) — so an edit Ai makes lands on the same
 * undo, saves the same way and shows on the same page. Runs on the main thread (the
 * state is Compose's). A destructive tool asks the person first, in the chat.
 *
 * Every answer is short text or compact JSON for the model, and a line in words for
 * the chat ([Part.ToolResult.summary]).
 */
class AiHost(private val h: NeueHolders, private val ai: AiState) {
    private val state get() = h.builder
    private val neue get() = h.neue
    private val webs get() = h.webs
    private val index get() = state.index

    private data class Answer(val content: String, val summary: String, val isError: Boolean = false, val pictures: List<Part.Image> = emptyList(), val outside: Boolean = false)

    private fun ok(content: String, summary: String) = Answer(content, summary)
    private fun ok(content: JsonElement, summary: String) = Answer(content.toString(), summary)
    private fun fail(message: String) = Answer(message, message, isError = true)

    suspend fun run(call: Part.ToolUse): Part.ToolResult {
        val spec = AiTools.named(call.name)?.takeIf { it in ai.tools }
            ?: return result(call, fail("There is no tool ${call.name} in this version of the app."))
        // Claude at kai's desk (Phase K, K.2, `K.md` §3 desk_ai_tool): answered as the person — no ask-first card, the person's
        // tiers read as Allow for this call — outside any conversation's mode, crew or study. Every handler's own refusal holds
        // (budgets, the Keep gates, blind work). Only the operator's package makes an OperatorRun (OperatorLawTest).
        // Bound to the one call (the review): a loop a handler runs inside it gets ids of its own, and the person's ordinary path.
        if (currentCoroutineContext()[OperatorRun]?.callId == call.id) {
            if (OpenAiStream.BROKEN_ARGS in call.input) return result(call, fail("The input for ${spec.name} was not JSON."))
            ToolArgs.problem(spec, call.input)?.let { return result(call, fail(it)) }
            val answer = try {
                dispatch(spec, call.input, asPerson = true)
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                fail("${spec.name} failed: ${t.message ?: t::class.simpleName}")
            }
            return result(call, answer)
        }
        // An agent of a crew (Phase O, O.1) works in a context of its own: its role's tools alone, whatever the panel's
        // conversation is doing, and none of the panel's status, face or Chessy's copies.
        // A study running as a crew's task (O.2c, D) takes the study's path below, clamped there by its crew's profile.
        currentCoroutineContext()[CrewRun]?.takeIf { currentCoroutineContext()[StudyRun] == null }?.let { agent ->
            if (spec.name !in agent.role.tools) return result(call, fail("${spec.name} is not one of a ${agent.role.name}'s tools."))
            // One deck for the checks and the tool alike (the red team): a write naming none, or "open", is given the deck the
            // claims are judged on, so a pinned session and the builder's deck can never part them.
            val input = withDeck(spec, call.input, agent)
            // An agent of Ai's code (W.4f) runs only the packages its recipe names, of the open deck.
            if (agent.role.name.startsWith(AgentRecipe.PREFIX) && spec.name == "code_run") {
                if (ToolArgs.string(input, "name")?.trim() !in agent.role.packages) {
                    return result(call, fail("This agent runs only the packages its recipe names: ${agent.role.packages.sorted().joinToString().ifEmpty { "none" }}."))
                }
                if (ToolArgs.string(input, "deck_id")?.trim()?.takeIf { it.isNotEmpty() && it != "open" }?.let { it != state.deckId } == true) {
                    return result(call, fail("This agent runs the open deck's packages only."))
                }
            }
            // Headless (O.4b): the screen is the conversation's; a deck is read through the library.
            if (spec.name in ClaimScope.HEADLESS) return result(call, fail("${spec.name} moves the screen, which is the conversation's alone: an agent works without it."))
            // A worker writes only inside what it claimed at its start (and its starter's claim, one line of work).
            val writes = !agent.role.looksOnly && ToolTiers.tiersOf(spec, input).any { it == ToolTier.WRITE || it == ToolTier.DESTRUCTIVE }
            // Heavy Swarm (Phase X, `X.md` §5.2): a unit's writes are drafts, and only the playbook's are drafted in this
            // version — every other write of a swarm crew is refused, so nothing it does reaches a store before the Keep.
            if (writes && agent.crew.startsWith(Swarms.PREFIX) && spec.name !in Swarms.DRAFTED) {
                return result(call, fail("${spec.name} is not drafted in a Heavy Swarm unit: write to the playbook with playbook_write."))
            }
            // A unit's drafted writes go into its own draft, never a store: it claims nothing, and they are not the crew's
            // writes to review (the draft is the advisor's to judge), so they are neither claimed nor recorded here.
            val drafted = writes && agent.crew.startsWith(Swarms.PREFIX)
            val needs = if (writes && !drafted) claimNeeds(spec.name, input) else null
            if (writes && !drafted) ClaimScope.writeRefusal(spec.name, needs, claimsOf(agent))?.let { return result(call, fail(it)) }
            AiTools.barredWhy(AiSession.MODE_AGENT, spec.name)?.let { return result(call, fail(it)) }
            // And what the conversation that started its crew may not touch (O.1's review: first principles' bars).
            AiTools.barredWhy(agent.mode, spec.name)?.let { return result(call, fail(it)) }
            if (OpenAiStream.BROKEN_ARGS in input) return result(call, fail("The input for ${spec.name} arrived cut short or was not JSON. Send it again, whole."))
            ToolArgs.problem(spec, input)?.let { return result(call, fail(it)) }
            // The memory tool's file is pinned to what the claim and scope were judged on (the review of 7e31419e): a deck
            // opened while the call waits in the tray never becomes the one written.
            val pinned = if (writes && spec.name == "memory" && needs?.size == 1) JsonObject(input + (ClaimScope.PINNED to JsonPrimitive(needs.single()))) else input
            // Each write kept with its undo for the crew-wide review (O.4c): its files read just before the tool runs — after
            // any asking, so nothing the person did while it waited is put down to the agent (the red team).
            var before: Map<String, String?> = emptyMap()
            val reviewed: (suspend () -> Unit)? = if (writes && !needs.isNullOrEmpty()) {
                { before = withContext(Dispatchers.IO) { ai.crews.reviews.snapshot(spec.name, needs) } }
            } else null
            val book = if (spec.name == "reader_guide") bookWrite(needs.takeIf { reviewed != null }) else null
            val answer = try {
                keeping(book) { dispatch(spec, pinned, agent = agent, beforeRun = reviewed) }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                fail("${spec.name} failed: ${t.message ?: t::class.simpleName}")
            }
            var waits = ""
            // A program's output is outside words whether or not it ended well.
            if (answer.outside) withContext(Dispatchers.IO) { ai.crews.reviews.taint(agent.crew, agent.task, listOf(Taint.source(spec.name, input))) }
            if (!answer.isError) withContext(Dispatchers.IO) {
                val reviews = ai.crews.reviews
                // O.4d: what it read from outside, the reports it read of agents that did, and knowledge a tainted write left
                // waiting — each taints what it writes after.
                if (Taint.readsOutside(spec.name)) reviews.taint(agent.crew, agent.task, listOf(Taint.source(spec.name, input)))
                if (spec.name in REPORTS) {
                    reviews.inherit(agent.crew, agent.task, ai.crews.of(agent.crew).snapshot().children(agent.task).map { it.id })
                }
                reach(spec.name, input, agent.crew)?.let { waits = reviews.launder(agent.crew, agent.task, it) }
                if (before.isNotEmpty()) reviews.wrote(agent, spec.name, answer.summary, before, book)
            }
            return result(call, answer.copy(content = waits + answer.content))
        }
        // At the duel table only the table's tools answer — over a CLI too, whose MCP list is the whole catalogue (1.0.85).
        // A course study's calls are not the panel's: one at work while the person duels keeps its own (B454).
        if (ai.session?.mode == AiSession.MODE_DUEL && spec.name !in AiTools.DUEL && currentCoroutineContext()[StudyRun] == null) {
            return result(call, fail("${spec.name} is not used at the duel table."))
        }
        if (OpenAiStream.BROKEN_ARGS in call.input) {
            return result(call, fail("The input for ${spec.name} arrived cut short or was not JSON. Send it again, whole."))
        }
        ToolArgs.problem(spec, call.input)?.let { return result(call, fail(it)) }
        // Across the table from the person, what is kept of a deck is read of its own seat's alone (B453).
        if (playsAcross && spec.name in OF_A_DECK && currentCoroutineContext()[StudyRun] == null) {
            val named = ToolArgs.string(call.input, "deck_id")?.trim()?.takeIf { it.isNotEmpty() }
            val own = h.duel.game?.header?.seats?.getOrNull(neue.prefs.duel.aiSeat)?.deckId
            // Every other id is answered alike, or the answer would tell which is the person's.
            if (named != null && named != own) return result(call, fail("At this table you read your own seat's deck alone: omit deck_id."))
            if (own == null) return result(call, fail("Your seat plays no saved deck, so there is nothing kept of it to read."))
            // Said by its id: left out, hand_odds would read the builder's deck, which is mostly the person's.
            if (named == null) return run(call.copy(input = JsonObject(call.input + ("deck_id" to JsonPrimitive(own)))))
        }
        // What the mode closes, whatever the model tries — over a CLI too, whose MCP list is the whole catalogue: the decks
        // while Ai learns one or the person, and from first principles (1.0.54) the web and the community's lists.
        // A course study's step runs in a context of its own (StudyRun): its mode, deck and turns, never the panel's.
        val study = currentCoroutineContext()[StudyRun]
        (if (study != null) AiSession.MODE_COURSE else ai.session?.mode)?.let { mode -> AiTools.barredWhy(mode, spec.name) }?.let { return result(call, fail(it)) }
        // A study run as a crew's task (h2) is held to its crew's mode too: first principles' bars hold inside the crew.
        if (study != null) currentCoroutineContext()[CrewRun]?.let { c -> AiTools.barredWhy(c.mode, spec.name) }?.let { return result(call, fail(it)) }
        // Unattended, a study's tools never touch the panel: its status line, the face and Chessy's copies are the person's conversation's.
        if (study != null) {
            val answer = try {
                dispatch(spec, call.input, study)
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                fail("${spec.name} failed: ${t.message ?: t::class.simpleName}")
            }
            return result(call, answer)
        }
        // The crew's root, under a budget (O.2): it waits while the person is asked, and stops reaching for tools once spent.
        ai.session?.id?.let { ai.crews.budgeted(it) }?.beforeRootTool()?.let { return result(call, fail("$it Write your answer now, with what the swarm found: no more tools.")) }
        val line = doing(spec, call.input)
        ai.working(line)
        ai.tool = spec.name
        // Chessy, busy: a copy of her blinks in beside what this tool touches and says what she is doing (kai, 2026-10)
        val copy = if (ai.prefs.persona == AiPrefs.PERSONA_CHESSY) ai.crew.act(spec.name, call.input, line) else null
        // A profiled crew's root writes into its crew's review (kai, 2026-12-08: "I want it all to be autonomous"), as an
        // agent's writes do: the files' text before, then what changed with its undo, as the task "root" — a Keep or Undo row,
        // and a write after the root read outside waits for a Keep. Only where the crew's profile judges the call (the same
        // test as dispatch's), never a conversation with no crew, and never Claude's own call through desk_ai_tool.
        val conversation = ai.session?.id
        val rootNeeds = if (conversation != null && currentCoroutineContext()[OperatorRun] == null && spec.name !in RunProfile.PROOF_TOOLS &&
            ai.crews.profileOf(conversation) != null && ToolTiers.tiersOf(spec, call.input).any { it == ToolTier.WRITE || it == ToolTier.DESTRUCTIVE }
        ) ReviewTargets.resources(spec.name, call.input, claimNeeds(spec.name, call.input)) else null
        var before = emptyMap<String, String?>()
        val reviewed: (suspend () -> Unit)? = if (!rootNeeds.isNullOrEmpty()) {
            { before = withContext(Dispatchers.IO) { ai.crews.reviews.snapshot(spec.name, rootNeeds) } }
        } else null
        val book = if (spec.name == "reader_guide") bookWrite(rootNeeds.takeIf { reviewed != null }) else null
        var said: Answer? = null
        val own = RootCall(conversation)
        val answer = try {
            val came = withContext(own) { keeping(book) { dispatch(spec, call.input, beforeRun = reviewed) } }
            // A card nobody was there to answer is no "no" of the person's: said as an agent of the run is told it.
            val lapsed = own.lapsed?.takeIf { came.isError }
            (if (lapsed == null) came else Answer(Assumptions.assumedNo(spec.name, lapsed.title), Assumptions.unanswered(lapsed.title), isError = true)).also { said = it }
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            fail("${spec.name} failed: ${t.message ?: t::class.simpleName}").also { said = it }
        } finally {
            ai.working(null)
            ai.tool = null
            copy?.let { id -> said.let { a -> ai.crew.done(id, a?.let { cameOf(it.summary, it.isError) } ?: "Stopped", a?.isError ?: true) } }
        }
        // Something found: the face lights up for a moment.
        if (!answer.isError && spec.name in MoodTracker.finding && !answer.summary.startsWith("No ")) ai.mood.found(ai.clock())
        ai.activity(Part.Activity(spec.name, answer.summary, answer.isError))
        // What a call the operator made reads (inside desk_ai_tool, a helper it ran) goes to Claude, never into the panel's
        // conversation: it taints nothing there (the review of S5).
        val waits = if ((!answer.isError || answer.outside) && currentCoroutineContext()[OperatorRun] == null) {
            ai.session?.id?.let { rootRead(it, spec.name, call.input, answer.outside) }.orEmpty()
        } else ""
        if (!answer.isError && before.isNotEmpty() && conversation != null) {
            withContext(Dispatchers.IO) { ai.crews.reviews.wroteRoot(conversation, spec.name, answer.summary, before, book) }
        }
        return result(call, answer.copy(content = waits + answer.content))
    }

    /** Where `reader_guide` leaves what it wrote, for the review of a write on [needs]; null for a call that is not reviewed. */
    private fun bookWrite(needs: List<String>?): BookWrite? = needs?.singleOrNull()?.takeIf { it.startsWith("deck:") }?.let { BookWrite(it.substringAfter(':')) }

    private suspend fun keeping(book: BookWrite?, call: suspend () -> Answer): Answer = if (book == null) call() else withContext(book) { call() }

    /**
     * The root's taint (REDTEAM X2, S5): the panel's conversation is a crew's root, a task like its agents — tainted by what it
     * read from outside, by the reports of agents it read, and by knowledge a tainted write left waiting. What it starts, the
     * notes it sends and its word to Claude carry those sources. Kept beside its crew's (`outside.json`, under "root"). What
     * the answer is to say of a write it read that waits, or nothing.
     */
    private suspend fun rootRead(conversation: String, tool: String, input: JsonObject, outside: Boolean): String {
        if (!ai.crews.here) return ""
        val reach = reach(tool, input, conversation)
        return withContext(Dispatchers.IO) {
            val reviews = ai.crews.reviews
            if (outside || Taint.readsOutside(tool)) reviews.taint(conversation, CrewEntry.ROOT, listOf(Taint.source(tool, input)))
            if (tool in REPORTS && ai.crews.has(conversation)) {
                reviews.inherit(conversation, CrewEntry.ROOT, ai.crews.of(conversation).snapshot().children(CrewEntry.ROOT).map { it.id })
            }
            reach?.let { reviews.launder(conversation, CrewEntry.ROOT, it) }.orEmpty()
        }
    }

    /** What of Ai's knowledge [tool] gave, or null: a deck not named may be the conversation's, the builder's or the one Ai plays, a swarm unit's any. */
    private fun reach(tool: String, input: JsonObject, conversation: String): KnowledgeReach? {
        val decks = if (conversation.startsWith(Swarms.PREFIX)) emptySet() else setOfNotNull(pinned?.deckId, state.deckId, learningDeck(null))
        val web = scope()?.takeIf { it.kind == MemoryKind.WEB }?.id
        return KnowledgeReach.of(tool, input, decks, web)
    }

    private fun result(call: Part.ToolUse, a: Answer) = Part.ToolResult(call.id, call.name, a.content, a.isError, a.summary, pictures = a.pictures)

    /** What a tool is doing, while it does it. */
    private fun describe(spec: ToolSpec, input: JsonObject): String = when (spec.name) {
        "search_cards" -> "Searching cards" + (ToolArgs.string(input, "query")?.let { " for “$it”" } ?: "")
        "new_deck" -> "Building ${ToolArgs.string(input, "name") ?: "a deck"}"
        "edit_deck" -> "Editing the deck"
        "resolve_cards" -> "Reading the cards off the picture"
        "watch_video" -> "Watching the video with Gemini"
        "context_status" -> "Checking how full its memory is"
        "banlist" -> "Reading the banlist" + (ToolArgs.string(input, "date")?.let { " of $it" } ?: "")
        "recall" -> "Remembering" + (ToolArgs.string(input, "query")?.let { " “$it”" } ?: "")
        "present_state" -> "Reading the presentation"
        "present_edit" -> "Building the slides"
        "present_view" -> "Looking at slide " + (ToolArgs.element(input, "slide")?.toString()?.trim('"') ?: "")
        else -> spec.name.replace('_', ' ').replaceFirstChar(Char::titlecase)
    }

    /**
     * Whether what Ai asks of a tool and what it found are its own to know: at its own table either may name a card of its hand,
     * which the log shows only where its thinking is shown.
     */
    private val keepsToItself: Boolean
        get() = ai.session?.mode == AiSession.MODE_DUEL && !neue.prefs.duel.aiThinking &&
            h.duel.role == null && h.duel.game?.state?.solo == false

    /** What a tool is doing, as the screen and a phone's notification say it. */
    internal fun doing(spec: ToolSpec, input: JsonObject): String = describe(spec, if (keepsToItself) JsonObject(emptyMap()) else input)

    /** What came of it, as Chessy's copy beside its work says it. */
    internal fun cameOf(summary: String, isError: Boolean): String = if (!keepsToItself) summary else if (isError) "Not done" else "Done"

    private suspend fun dispatch(
        spec: ToolSpec,
        i: JsonObject,
        study: StudyRun? = null,
        agent: CrewRun? = null,
        /** Run once every check and question has passed, right before the tool itself: the review's snapshot (O.4c). */
        beforeRun: (suspend () -> Unit)? = null,
        /** Claude at the person's desk, as the person (Phase K): no tier asks, no crew's profile; the handlers' refusals hold. */
        asPerson: Boolean = false,
    ): Answer {
        if (asPerson) {
            for (handler in handlers) handler(spec.name, i, null)?.let { return Answer(it.content, it.summary, it.isError, it.pictures, it.outside) }
            return fail("${spec.name} is not in this version of the app yet.")
        }
        // What Ai may do, by tier (H.4): the person's conversations. A course study is the person's own start, under its
        // own guards, and keeps asking before it deletes as it always has.
        // A connection's own ceiling only lowers it — the connection the run began on, whatever Ai has switched to since.
        // Judged per call where the reach depends on what is asked (the red team, 2026-10): a Python run reaches outside too,
        // a deck imported is a change too, an app of the World deleted is Deleting — the strictest tier winning.
        // An agent on a route's connection is judged on the stricter of that connection's ceiling and its run's (O.3c's review).
        // Each is read with its limit as it is now too, so one the person lowers while a run goes on holds from then.
        val agentBegan = (agent ?: currentCoroutineContext()[CrewRun])?.connection
        fun on(): AiConnection? {
            val runOn = (ai.runConnection ?: ai.prefs.connection)?.heldNow(ai.prefs)
            val agentOn = agentBegan?.heldNow(ai.prefs)
            return when {
                agentOn == null -> runOn
                runOn == null -> agentOn
                else -> runOn.copy(ceiling = runOn.ceiling.with(agentOn.ceiling))
            }
        }
        val deletes = ToolTiers.deletes(spec, i)
        fun person(): String = if (study == null) ToolTiers.policyFor(spec, i, ai.prefs, on()) else if (deletes && !ai.prefs.alwaysAllow) TierPrefs.ASK else TierPrefs.ALLOW
        // A crew the person started runs under its profile (O.2): stricter than the person's settings, never looser. A study
        // running as a crew's task is clamped by that crew's profile too — the study's own rule is no exemption from it
        // (the review of O.2b's plan, D); the panel's own course study, outside any crew, keeps its rule as it was.
        val studyCrew = if (study != null) currentCoroutineContext()[CrewRun] else null
        val profile = when {
            // A proof the app computes is never a profile's to block (W.2): the person's tiers still are.
            spec.name in RunProfile.PROOF_TOOLS -> null
            study == null -> ai.crews.profileOf(agent?.crew ?: ai.session?.id)
            studyCrew != null -> ai.crews.profileOf(studyCrew.crew)
            else -> null
        }
        fun policy(): String = profile?.let { p -> ToolTiers.tiersOf(spec, i).fold(person()) { a, t -> TierCeiling.stricter(a, p.policy(t, ai.prefs, on())) } } ?: person()
        val policy = policy()
        // Nothing from outside the app (IMPROVEMENTS #74): a crew started so reads nothing that brings outside words in — the
        // course's kept pages and replays too, which no tier names.
        if (profile != null && profile.barsOutside(spec.name)) return fail(RunProfile.INSIDE_ONLY_REFUSAL)
        if (profile?.insideOnly == true && worldTools.readsOutside(spec.name, i)) return fail(RunProfile.INSIDE_ONLY_REFUSAL)
        // Under a crew a change to a deck's cards is the person's to apply (O.4b, G.9): the conversation's own included.
        if (profile != null && spec.name in ClaimScope.DECK_CARDS) return fail(ClaimScope.PROPOSE)
        // Undo, redo and the app's own actions move cards too: under a crew they are the person's (the red team).
        if (profile != null && spec.name in ClaimScope.PERSONS_UNDER_A_CREW) return fail("Under a swarm, ${spec.name} is the person's: say in your report what you would do.")
        // And only within its scope: a change to another deck or web than the profile names is refused (O.2a's review, 6).
        if (profile != null && ToolTiers.tiersOf(spec, i).any { it == ToolTier.WRITE || it == ToolTier.DESTRUCTIVE }) {
            profile.scopeRefusal(scopeTargets(spec.name, i))?.let { return fail(it) }
        }
        // What can neither wait for a Keep nor be taken back is refused once this task has read outside the app. Read here, before
        // anyone is asked, and again as the tool is about to run: a read that came in meanwhile counts.
        suspend fun outsideRefusal(): String? {
            if (profile == null || spec.name !in ReviewTargets.NOT_AFTER_OUTSIDE) return null
            val by = agent ?: studyCrew
            val crew = by?.crew ?: ai.session?.id ?: return null
            return ReviewTargets.outsideRefusal(spec.name, withContext(Dispatchers.IO) { ai.crews.reviews.outsideOf(crew, by?.task ?: CrewEntry.ROOT) })
        }
        outsideRefusal()?.let { return fail(it) }
        if (policy == TierPrefs.OFF) return fail(ToolTiers.offWords(spec, ai.prefs, on(), i))
        // A schedule shows its own whole card every time (O.2c): never a second, shorter one before it.
        if (policy == TierPrefs.ASK && spec.name !in ScheduleTools.names) {
            val (title, detail) = if (deletes) consequence(spec, i) else asking(spec, i, ToolTiers.asking(spec, i, ai.prefs, on()))
            val still = stillAbout(spec, i)
            // An agent never takes the panel's one card (O.1's review): under its crew's profile it waits in the Questions tray,
            // assumes no, or tells the agent that started it (O.2b). A yes comes from the person alone, never an agent's word.
            // A study run as a crew's task (h2) asks as its crew says, as an agent does — never the panel's card.
            val asker = agent ?: studyCrew
            if (asker != null) {
                ai.crews.ask(asker, spec.name, title, detail)?.let { return fail(it) }
            } else if (!ai.ask(Confirm(title, detail, action = spec.name))) {
                return fail(ToolTiers.DENIED)
            }
            // The answer is to what was asked: judged again on the settings as they are now, and on what was in view then.
            if (policy() == TierPrefs.OFF) return fail(ToolTiers.offWords(spec, ai.prefs, on(), i))
            if (!still()) return fail(MOVED_ON)
        }
        // Where the outside is not allowed, a call judged to reach nothing reads what is kept here alone ([KeptLists]). A dated
        // check whose lists are due may ask for them; a no, or no one to ask, and it reads the ones kept and says so.
        fun outside(): String = ToolTiers.policy(ToolTier.OUTWARD, ai.prefs, on()).let { p -> profile?.let { TierCeiling.stricter(p, it.policy(ToolTier.OUTWARD, ai.prefs, on())) } ?: p }
        val own = study != null && studyCrew == null
        val kept = !own && ToolTier.OUTWARD !in ToolTiers.tiersOf(spec, i) && when (outside()) {
            TierPrefs.ALLOW -> false
            TierPrefs.ASK -> !banTools.wouldRead(spec.name, i) || run {
                val (title, detail) = asking(spec, i, setOf(ToolTier.OUTWARD))
                val asker = agent ?: studyCrew
                val yes = if (asker != null) ai.crews.ask(asker, spec.name, title, detail) == null else ai.ask(Confirm(title, detail, action = spec.name))
                !yes || outside() == TierPrefs.OFF
            }
            else -> true
        }
        // Every handler in turn, the deck's and the app's own first: one list, so a new group is one more line (I.5).
        outsideRefusal()?.let { return fail(it) }
        beforeRun?.invoke()
        var context: CoroutineContext = if (kept) KeptLists else EmptyCoroutineContext
        if (study == null && (spec.name in AiWorld.CHANGES || spec.name == "world_new")) {
            // A task that read outside marks the world it changes or makes ([AiWorld.run]).
            val task = agent?.let { it.crew to it.task } ?: ai.session?.id?.let { it to CrewEntry.ROOT }
            if (task != null && withContext(Dispatchers.IO) { ai.crews.reviews.outsideOf(task.first, task.second) }.isNotEmpty()) {
                context += ReadOutside(inCrew = agent != null || profile != null)
            }
        }
        return withContext(context) { answered(spec, i, study) }
    }

    private suspend fun answered(spec: ToolSpec, i: JsonObject, study: StudyRun?): Answer {
        for (handler in handlers) handler(spec.name, i, study)?.let { return Answer(it.content, it.summary, it.isError, it.pictures, it.outside) }
        return fail("${spec.name} is not in this version of the app yet.")
    }

    /** The deck's and the app's own tools (I.5: answered here until then). */
    private val deckTools by lazy { AiDeckTools(h, ai, banTools) }

    /**
     * Who answers a tool, in the order they are asked (Phase I, I.5): each group answers its own tools and passes on the rest
     * (null). `ArchitectureLawTest` holds every tool offered to an answer here.
     */
    private val handlers: List<suspend (String, JsonObject, StudyRun?) -> MetaAnswer?> by lazy {
        listOf(
            { n, i, _ -> deckTools.run(n, i) },
            { n, i, s ->
                // An agent's sources are its own transcript (the review of 7e31419e), never the panel's conversation.
                val agent = ownProofTurns()
                learn.run(n, i, learningDeck(s), { Evidence.sources(s?.evidence() ?: agent ?: ai.session?.turns.orEmpty()) })
            },
            { n, i, s -> ai.courses.tool(n, i, s) },
            { n, i, _ -> harness.run(n, i) },
            { n, i, _ -> banTools.run(n, i) },
            { n, i, _ -> prepTools.run(n, i) },
            { n, i, _ -> predictTools.run(n, i) },
            { n, i, _ -> presentTools.run(n, i) },
            { n, i, _ -> duelTools.run(n, i) },
            { n, i, _ -> worldTools.run(n, i) },
            { n, i, _ -> shootoutTools.run(n, i) },
            { n, i, _ -> effectsTools.run(n, i) },
            { n, i, _ -> mapperTools.run(n, i) },
            { n, i, _ -> trainTools.run(n, i) },
            { n, i, _ -> webTools.run(n, i) },
            { n, i, s -> memoryTools.run(n, i, s) },
            // Seminars (2026-12): what the person said and did while teaching a deck, read and searched.
            { n, i, s -> seminarTools.run(n, i, learningDeck(s)) },
            { n, i, _ -> meta.run(n, i) },
            { n, i, _ -> crewTools.run(n, i) },
            { n, i, _ -> brainTools.run(n, i) },
            { n, i, _ -> codeTools.run(n, i) },
            { n, i, _ -> usageTools.run(n, i) },
            { n, i, _ -> scheduleTools.run(n, i) },
            // Ai's word to Claude at the desk (S5): the envelope stamped here, judged by the operator's governor.
            { n, i, _ -> claudeTools.run(n, i) },
        )
    }

    /** Ai's word to Claude (`docs/operator/REDTEAM.md` S5). */
    private val claudeTools = AiClaudeTools(ai)

    /** The deck a Fine Tuning run is about to its end, whatever the builder shows meanwhile ([AiMemoryTools.pinned]). */
    private val pinned: AiSession? get() = ai.session?.takeIf { it.pinsGuide }

    /** A proposal applied (the proposal card's Apply): the deck's tools do it. */
    suspend fun applyProposal(p: Proposal): String = deckTools.applyProposal(p)

    /** The deck's brain read (Phase W, W.1b): what Ai knows of it, and how. */
    private val codeTools by lazy { AiCodeTools(h, ai) }
    private val brainTools = AiBrainTools(h, ai) { deck, ids -> learn.check(deck, ids) }

    /** What the runs used (Phase O, O.2). */
    private val usageTools = AiUsageTools(ai)

    /** Standing schedules (Phase O, O.2c): its card is its own, shown whatever the tier. */
    private val scheduleTools = AiScheduleTools(ai)

    /** Ai's crew (Phase O, O.1): agents started, waited for and talked with. */
    private val crewTools = AiCrewTools(ai)

    /** Memory, skills, sessions and the reader's guide: what Ai keeps and writes. */
    private val memoryTools = AiMemoryTools(h, ai, this)

    /** Webs of decks and siding: reading, building and planning them. */
    private val webTools = AiWebs(h, ai)

    /** The meta's tools: YGOPRODeck, the field, a deck's numbers (phase 2). */
    private val meta = AiMeta(h, ai)

    /** The harness's own: numbers, a plan, the web, the rules, a helper (1.0.47). */
    private val harness = AiHarness(h, ai)

    /** Every banlist by date (1.1.1): the list on a day, a card's history, what moved; `validate_deck`'s `as_of`. */
    private val banTools = AiBanlist(h)

    /** Tournament prep's (1.0.50): the event, the test games, the numbers, the drills. */
    private val prepTools = AiPrep(h)
    private val predictTools = AiPredict(h, ai)
    private val learn = AiLearn(h, ai) { deck -> aiSeat()?.takeIf { it.deckId == deck } }
    private val seminarTools = AiSeminarTools(h)

    /**
     * The deck the learning tools are about when none is named: a study's, the one Ai plays at the table, else the
     * builder's open deck.
     */
    private fun learningDeck(study: StudyRun?): String? {
        study?.let { return it.deckId }
        if (ai.session?.mode == AiSession.MODE_DUEL) {
            aiSeat()?.deckId?.let { return it }
            // Its seat plays no saved deck: the builder's is the person's, whom it plays against (B449).
            if (acrossTheTable) return null
        }
        return state.deckId
    }

    /** What Ai's seat was dealt at the table its conversation is about; null in any other conversation. */
    private fun aiSeat(): SeatSetup? {
        if (ai.session?.mode != AiSession.MODE_DUEL) return null
        val g = h.duel.game ?: return null
        return g.header.seats.getOrNull(if (g.state.solo) 0 else neue.prefs.duel.aiSeat)
    }

    /** Present's (1.0.71): the outline, the edits, a look at a slide. */
    private val presentTools = AiPresent(h)

    /** Duel's (1.0.76): the table, moves played out, a logged peek, the log, a new duel, combos. */
    private val duelTools = AiDuel(h)

    /** Ai World (1.0.97): its own computer, watched. */
    private val worldTools = AiWorld(h)

    /** Shootout's (Phase S stage 3): the matchup and how far Ai is trusted on it, and its rubric. */
    private val shootoutTools = AiShootoutTools(h, ai)

    /** Effects as code (Phase D step 2): the library read, a card's script compiled and checked. */
    private val effectsTools = AiEffects(h)

    /** Gameplay Mapper (Phase M step M1): the board library read, the starter table and dealt hands mapped, Ai's presets. */
    private val mapperTools = AiMapper(h)

    /** Gameplay Mapper's training (I.10): the run read, started, paused, tuned in bounds, the gate, the held-out aggregates. */
    private val trainTools = AiTrain(h)

    /** What a destructive tool will do, for the confirm card. */
    private suspend fun consequence(spec: ToolSpec, i: JsonObject): Pair<String, String> = when (spec.name) {
        "delete_deck" -> {
            val name = h.deps.deckRepository.byId(ToolArgs.string(i, "deck_id")!!)?.entry?.name ?: "this deck"
            "Delete “$name”?" to "It will be removed from the library for good. This cannot be undone."
        }
        "delete_web" -> {
            val web = webs.library.byId(ToolArgs.string(i, "web_id"))
            "Delete the web “${web?.name ?: "?"}”?" to "The web and its ${web?.entries?.size ?: 0} decks will be deleted. This cannot be undone."
        }
        "remove_from_web" -> {
            val web = webs.library.byId(ToolArgs.string(i, "web_id"))
            val name = h.deps.deckRepository.byId(ToolArgs.string(i, "deck_id")!!)?.entry?.name ?: "this deck"
            "Remove “$name” from “${web?.name ?: "the web"}”?" to "The web's copy of the deck is deleted with it."
        }
        // An app of Ai World (the red team, 2026-10): asked here, by the Deleting tier, as every deletion is.
        "world_app" -> {
            val slug = ToolArgs.string(i, "slug")?.trim()?.lowercase().orEmpty()
            val title = h.world.open?.let { h.world.apps.manifest(slug)?.title } ?: slug
            "Delete the app “$title”?" to "Its code, its earlier versions and everything kept in it go. This cannot be undone."
        }
        else -> "${spec.name}?" to spec.description
    }

    /**
     * Whether what a call is about is still what it was when the person was asked: the deck or web it touches
     * ([scopeTargets]), and the open deck itself for the app's own actions, which work on whatever is open. A deck with no id
     * yet that was saved meanwhile is the same deck.
     */
    private suspend fun stillAbout(spec: ToolSpec, i: JsonObject): suspend () -> Boolean {
        val (about, id, name) = Triple(scopeTargets(spec.name, i), state.deckId, state.deckName)
        val open = spec.name == "run_action" || about?.contains("deck:" + id.orEmpty()) == true
        val was = place(spec.name, about)
        return {
            val now = scopeTargets(spec.name, i)
            if (place(spec.name, about) != was) false
            else if (id == null && open) state.deckName == name && (now == about || now == listOf("deck:" + state.deckId.orEmpty()))
            else now == about && (spec.name != "run_action" || state.deckId == id)
        }
    }

    /** The world, presentation or duel that is open, for a call that works in whichever is ([ScopeTargets] names the area alone). */
    private fun place(tool: String, about: List<String>?): List<String?> {
        fun on(area: String) = tool == "run_action" || (about?.contains(area) == true && tool != "world_new")
        return listOf(
            if (on(ScopeTargets.WORLD) && h.worldStarted) h.world.open?.id else null,
            if (on(ScopeTargets.PRESENT) && h.presentStarted) h.present.open?.id else null,
            if (on(ScopeTargets.DUEL) && h.duelStarted) h.duel.game?.header?.id else null,
        )
    }

    /** The deck a change is about, by name, for the card that asks: the call names none and it is the open one, or it names it. */
    private suspend fun deckAsked(spec: ToolSpec, i: JsonObject): String? {
        val id = scopeTargets(spec.name, i)?.singleOrNull()?.takeIf { it.startsWith("deck:") }?.removePrefix("deck:") ?: return null
        return if (id.isEmpty() || id == state.deckId) state.deckName else h.deps.deckRepository.byId(id)?.entry?.name
    }

    /** What the person is asked before a change or a reach outside the app, when they asked to be (H.4): [tiers] are the ones asking. */
    private suspend fun asking(spec: ToolSpec, i: JsonObject, tiers: Set<ToolTier>): Pair<String, String> {
        val doing = describe(spec, i)
        val what = when {
            ToolTier.OUTWARD in tiers && ToolTiers.runsPython(spec, i) -> "This runs Python, a program on this computer that can reach the network (${spec.name})"
            ToolTier.OUTWARD in tiers && ToolTier.WRITE in tiers -> "This reaches outside the app and keeps what it brings (${spec.name})"
            ToolTier.OUTWARD in tiers -> "This reaches outside the app (${spec.name})"
            else -> "This changes something of yours (${spec.name})"
        }
        val deck = deckAsked(spec, i)?.let { " The deck is “$it”." }.orEmpty()
        return "Let ${ai.name} go ahead? $doing" to "$what.$deck You asked to be asked first: Settings › Ai."
    }

    // ---- where the person is ---------------------------------------------------

    /** The memory scope now: the open deck's (or its web's), or the web on Format. */
    fun scope(): MemoryScope? = MemoryScope.of(
        neue.page.name,
        // On Present, the deck the open presentation profiles (1.0.71).
        presentDeck()?.deckId ?: state.deckId,
        presentDeck()?.name ?: state.deckName,
        // On Prep, the web in view is the event's field (1.0.50).
        if (neue.page == Page.PREP) h.prep.active?.webId ?: webs.selected?.id else webs.selected?.id,
        webs.library,
    )

    /**
     * What a change touches, for a crew's scope (O.2a's review): the tool's declaration (`ScopeTargets`), with the memory
     * tool's deck and web resolved as it resolves them — a deck in a web keeps its notes in the web's file, and the guide is
     * the deck a deck session is pinned to.
     */
    /** What a write by [name] needs a write claim on (O.4b): the memory tool's "deck" is the web's notes for a deck in a web. */
    private fun claimNeeds(name: String, i: JsonObject): List<String>? {
        val web = scope()?.takeIf { it.kind == MemoryKind.WEB }?.id ?: webs.selected?.id
        if (name == "memory" && ToolArgs.string(i, "scope")?.trim() == "deck") {
            // The deck's own notes file, or its web's for a deck in a web (`MemoryScope`): what the memory tool writes.
            val sc = scope() ?: return null
            return listOf(if (sc.kind == MemoryKind.WEB) "web:${sc.id}" else "notes:${sc.id}")
        }
        return ClaimScope.needed(name, i, claimDeck(name), web, if (h.worldStarted) h.world.open?.id else null)
    }

    /** Match the guide tools' actual target. A prose run does not redirect unrelated builder actions. */
    private fun claimDeck(name: String): String? = pinned?.takeIf {
        it.mode in AiSession.DECK_MODES || name == "reader_guide" || name == "memory" || name == "session_report"
    }?.deckId ?: state.deckId

    /**
     * [i] with the deck the claims are judged on put in as `deck_id`, for a write that takes one and was given none or "open".
     * A Heavy Swarm unit's is its campaign's for every tool that takes one, whatever deck is open (B811): it studies one deck all
     * night, and the builder's put in its place had every write refused.
     */
    private fun withDeck(spec: ToolSpec, i: JsonObject, agent: CrewRun): JsonObject {
        val unit = if (agent.crew.startsWith(Swarms.PREFIX) && ai.prefs.heavySwarm && h.swarmStarted) h.swarm.unitOf(agent.crew) else null
        val takes = if (unit != null) "deck_id" in (spec.schema["properties"] as? JsonObject).orEmpty() else spec.name in ClaimScope.DECK_WRITES
        if (!takes) return i
        val given = ToolArgs.string(i, "deck_id")?.trim()
        if (!given.isNullOrEmpty() && given != "open") return i
        val deck = unit?.deck ?: claimDeck(spec.name) ?: return i
        return JsonObject(i + ("deck_id" to JsonPrimitive(deck)))
    }

    /** [agent]'s write claims and its starter's, as granted at their spawns (the starter's is shared: one line of work). */
    private fun claimsOf(agent: CrewRun): List<Claim> {
        val crew = ai.crews.of(agent.crew).snapshot()
        val me = crew.task(agent.task)
        val starter = me?.parent?.let { crew.task(it) }
        return (me?.claims.orEmpty() + starter?.claims.orEmpty()).mapNotNull { Claim.parse(it) }
    }

    private suspend fun scopeTargets(name: String, i: JsonObject): List<String>? {
        // An agent's pinned memory write is judged on its pinned resource, never on what is open now.
        ToolArgs.string(i, ClaimScope.PINNED)?.let { r -> return listOfNotNull(ClaimScope.target(r)) }
        // A study's step (h2): its own deck and its own course, never what is open, and never another course.
        currentCoroutineContext()[StudyRun]?.let { s ->
            val open = s.deckId.takeIf { it.isNotBlank() }
            if (name == "memory") when (ToolArgs.string(i, "scope")?.trim()) {
                "deck", "guide" -> return listOf("deck:" + open.orEmpty())
            }
            return ScopeTargets.of(name, i, open, null)?.map { if (it == ScopeTargets.COURSE) ScopeTargets.course(s.courseId) else it }
        }
        val targetDeck = claimDeck(name)
        val web = scope()?.takeIf { it.kind == MemoryKind.WEB }?.id ?: webs.selected?.id
        if (name == "memory") when (ToolArgs.string(i, "scope")?.trim()) {
            "deck" -> return listOf(scope()?.let { if (it.kind == MemoryKind.WEB) ScopeTargets.notes(it.id) else "deck:" + it.id } ?: "deck:")
            "guide" -> return listOf("deck:" + targetDeck.orEmpty())
        }
        return ScopeTargets.of(name, i, targetDeck, web)
    }

    private fun presentDeck() = if (neue.page == Page.PRESENT) h.present.open?.deck?.takeIf { it.deckId != null } else null

    /**
     * The scope's notes as the prompt holds them (1.1.11): the whole file when it fits its room on the model in use, else
     * the entries most relevant to [query] and the scope, with the index line for the rest.
     */
    fun notes(scope: MemoryScope, query: String = ""): String =
        ai.promptMemory(scope.kind, scope.id, if (scope.kind == MemoryKind.WEB) "web" else "deck", query)

    /** Whether Ai sits across a table from the person and is to know its own seat's cards alone. */
    internal val acrossTheTable: Boolean
        get() = h.duel.game?.state?.solo == false && h.duel.role == null && neue.prefs.duel.aiKnowledge != DuelBrief.FULL

    /** The same, in the duel's own conversation: what is asked in another is the person's to have answered whole. */
    internal val playsAcross: Boolean get() = ai.session?.mode == AiSession.MODE_DUEL && acrossTheTable

    /** [text] of the duel's own conversation as the person may hear it: its hidden cards "a card", as the log writes them. */
    internal fun asTheLogSays(text: String): String {
        val g = h.duel.game?.takeIf { ai.session?.mode == AiSession.MODE_DUEL && h.duel.role == null && !it.state.solo } ?: return text
        val seat = neue.prefs.duel.aiSeat
        h.duel.useIndex(h.builder.index)
        return Secrets.redact(text, g.state, 1 - seat, seat, h.duel.catalog).text
    }

    /** An answer's first line for what stands outside the conversation, a phone's notification: no more than the log writes of it. */
    internal fun firstLineOf(answer: String): String =
        // Any other conversation never opens the duel's table for it.
        AiState.firstLine(if (ai.session?.mode == AiSession.MODE_DUEL) asTheLogSays(answer) else answer)

    /**
     * What <app_context> says: the date, the device, the page, the open deck, the selection. In a duel's cue ([duel]) to a seat
     * that knows its own cards alone, never the builder's deck nor the card chosen there: they are mostly the person's own, whom
     * Ai plays against (B449).
     */
    fun situation(duel: Boolean = false): List<String> = buildList {
        val secret = duel && acrossTheTable
        val today = LocalDate.now()
        add("Date: $today (${today.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.ENGLISH)})")
        add("Device: ${if (neue.phone) "phone" else if (neue.touchFirst) "tablet" else "desktop"}; format ${state.format.name}")
        add("Page: ${neue.page.title}")
        val v = state.validation
        val web = webs.webOf(state.deckId)
        if (!secret) add(
            "Open deck: “${state.deckName}” (${state.deckId?.let { "id $it" } ?: "never saved"}${if (state.dirty) ", unsaved changes" else ""}) — " +
                "main ${state.deck.main.size}, extra ${state.deck.extra.size}, side ${state.deck.side.size}; " +
                (state.unjudged?.let { "not checked yet: $it" } ?: if (v.isLegal) "legal in ${state.rulesInForce.words()}" else "${v.errors.size} rule problems in ${state.rulesInForce.words()}") +
                (web?.let { "; in the web “${it.name}” (id ${it.id})" } ?: ""),
        )
        pinned?.takeIf { it.deckId != state.deckId }?.let {
            add("This run writes the guide and report for “${it.deckName}” (id ${it.deckId}). Use get_deck with deck_id ${it.deckId} and only that guide's writing style.")
        }
        if (!secret) neue.selection?.let { add("Selected card: ${it.card.name}") }
        if (neue.page == Page.FORMAT || neue.page == Page.SIDING) webs.selected?.let { add("Web on screen: “${it.name}” (id ${it.id}), ${it.entries.size} decks") }
        if (neue.page == Page.PREP) h.prep.active?.let { e -> add("Event being prepared for: “${e.name}” (id ${e.id}) on ${e.date}, tab ${h.prep.tab.title}; prep_state has the rest") }
        // At a table of two people it neither reads nor sits: the duel in play here is not the one shown, or not its own.
        if (neue.page == Page.DUEL && h.duel.role == null) h.duel.game?.let { g ->
            val d = neue.prefs.duel
            add("Duel on the table: turn ${g.state.turn}, ${g.state.phase.label} Phase, ${if (g.state.solo) "one player's table" else "two seats"}; you play seat ${d.aiSeat} with ${d.aiKnowledge} knowledge; duel_state reads it")
        }
        if (neue.page == Page.PRESENT) h.present.open?.let { p ->
            add("Presentation open: “${p.name}” (id ${p.id}), ${p.slides.size} slides, on slide ${h.present.slideIndex + 1}${p.deck?.let { d -> "; profiles the deck “${d.name}”" } ?: ""}; present_state has the outline")
        }
        if (neue.page == Page.WORLD) {
            val w = h.world.open
            add(
                if (w == null) "On Ai World, with no world open: world_new makes one."
                else "On Ai World: “${w.title}” (id ${w.id}) is open, ${h.world.files.size} files, ${w.boards.size} boards" +
                    (h.world.editorPath?.let { "; the editor shows $it" } ?: "") + "; world_state has the rest",
            )
        }
    }

    internal companion object {
        /** The tools an agent's report comes back through: what the agent read from outside comes with it. */
        val REPORTS = setOf("agent_wait", "agent_inbox", "consult", "delegate")

        /** What the duel table's tools read of a deck, whichever `deck_id` names: held to Ai's own seat's there (B453). */
        val OF_A_DECK = LearnTools.reading + "hand_odds"

        /** What Ai is told when another deck or web came into view while the person was asked: their yes was to the one before. */
        const val MOVED_ON = "Another deck, web, world, presentation or duel was opened while the person was asked, so this was not done: look at what is open now, and ask again if it is still wanted."
    }
}

/**
 * This connection with its limit no looser than the one the person has set on it by now ([prefs]): a run judges by the
 * connection it began on, and a limit lowered since holds for the rest of it. One no longer kept stays as it was.
 */
internal fun AiConnection.heldNow(prefs: AiPrefs): AiConnection =
    prefs.connections.firstOrNull { it.id == id }?.let { copy(ceiling = ceiling.with(it.ceiling)) } ?: this
