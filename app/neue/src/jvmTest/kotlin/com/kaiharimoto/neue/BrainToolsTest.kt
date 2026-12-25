package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.Mapper
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxCheck
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.neue.ai.AiBrainTools
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Phase W, W.1b on the real app: the brain read through Ai's tools, its states the stores', never the model's word. */
class BrainToolsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private suspend fun NeueHolders.tool(name: String, input: Map<String, Any>): Part.ToolResult =
        ai.host.run(
            Part.ToolUse(
                "t-" + UUID.randomUUID(), name,
                JsonObject(input.mapValues { (_, v) -> if (v is List<*>) JsonArray(v.map { JsonPrimitive(it.toString()) }) else JsonPrimitive(v.toString()) }),
            ),
        )

    @Test
    fun theBrainSaysWhatIsCheckedAndWhatIsOnlySaid() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "brain-deck"
        val line = Play(
            "line-1", Play.Kind.LINE, "Opener into the boss",
            needs = listOf("Opener"), steps = listOf(Step("Opener", "Normal Summon"), Step("Extender", "Special Summon")), endBoard = "Boss",
        )
        val proven = line.copy(check = Check(Check.ENGINE, at = 1, entry = LinePrint.of(line)))
        val typed = line.copy(id = "line-2", title = "A line it called verified", confidence = Play.Confidence.VERIFIED)
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(proven, typed), 3)))
        h.ai.files.write(AiMemory.path(MemoryKind.GUIDE, deck), "# How it plays\n\n- Game plan: grind with [[Boss]]\n")

        val state = h.tool("brain_state", mapOf("deck_id" to deck))
        assertTrue(!state.isError && "playbook: 1 said, 1 checked" in state.content && "guide: 1 said" in state.content, state.content)

        val said = h.tool("brain_search", mapOf("deck_id" to deck, "state" to "said"))
        assertTrue("p:line-2" in said.content && "no run behind it" in said.content, said.content)
        assertTrue("p:line-1" !in said.content, "the checked line is not said")

        val read = h.tool("brain_read", mapOf("deck_id" to deck, "ids" to listOf("p:line-1", "nope")))
        assertTrue("p:line-1 · playbook line · checked" in read.content && "nope: no such entry" in read.content, read.content)
        assertEquals(false, read.isError)
    }
    /**
     * W.2a: a card entry's role ("our best starter") measured by the Mapper's starter table — one made on this version of
     * the deck and its effects only; another version's table is said, never read.
     */
    @Test
    fun aCardsRoleIsMeasuredByAStarterTableOfThisDeckOnly(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "role-deck-" + UUID.randomUUID()
        val raigeki = 12580477
        val impermanence = 10045474
        val cards = Deck(List(3) { CardId(raigeki) } + List(3) { CardId(impermanence) }, emptyList(), emptyList())
        h.deps.deckRepository.save(deck, "Role deck", cards)
        val claim = Play("c1", Play.Kind.CARD, "Raigeki is our best starter", cards = listOf("Raigeki"), sources = listOf(Source("test")))
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(claim), 2)))
        if (!h.effects.loaded) h.effects.reloadNow()
        val idx = h.builder.index
        val kit = GoldfishKit(h.effects.trust()) { code -> idx.byId(CardId(code)) }
        val print = Ledger.fingerprint(cards, idx::byId)
        val goldfish = GoldfishDeck(cards.main.map { it.value }, emptyList(), deck, print)
        fun table(on: String) = StarterRun(
            deckId = deck, deck = on, library = Mapper.scripts(goldfish, kit),
            rows = listOf(StarterTable.Row(listOf(kit.canonical(raigeki)), listOf("a", "b", "c")), StarterTable.Row(listOf(kit.canonical(impermanence)), listOf("a"))),
        )
        val file = File(File(Platform.dataDir, FxPaths.FOLDER), MapperPaths.starters(deck, true))
        file.parentFile.mkdirs()

        file.writeText(table("another-version").encode())
        val stale = h.tool("brain_check", mapOf("deck_id" to deck, "ids" to listOf("p:c1")))
        assertTrue("c1: shown" in stale.content && "another version" in stale.content, stale.content)

        file.writeText(table(print).encode())
        val fresh = h.tool("brain_check", mapOf("deck_id" to deck, "ids" to listOf("p:c1")))
        assertTrue("c1: measured" in fresh.content && "the most of any one card" in fresh.content, fresh.content)
        val item = h.tool("brain_read", mapOf("deck_id" to deck, "ids" to listOf("p:c1")))
        assertTrue("measured" in item.content && "checked on this device" in item.content, item.content)
        file.delete()
    }

    /** B689: a ruling's position had no clock, where a line has a minute. */
    @Test
    fun aRulingsPositionIsPlayedOnTheLinesClock(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "ruling-deck-" + UUID.randomUUID()
        val raigeki = 12580477
        h.deps.deckRepository.save(deck, "Ruling deck", Deck(List(3) { CardId(raigeki) } + List(9) { CardId(10045474) }, emptyList(), emptyList()))
        val folder = File(Platform.dataDir, FxPaths.FOLDER).apply { mkdirs() }
        val script = CardScript(raigeki, name = "Raigeki")
        val findings = FxCheck.full(script, h.builder.index.byId(CardId(raigeki))).findings
        val written = File(folder, "$raigeki.json").apply { writeText(FxCodec.encode(script)) }
        val review = File(folder, "$raigeki.review.json").apply { writeText(FxReviews.encode(FxReview(card = raigeki, accepted = findings.map { FxReview.Accepted(it.key, "Made up.", 1) }))) }
        try {
            h.effects.reloadNow()
            val ruling = Play("r1", Play.Kind.RULING, "It may be Set", needs = listOf("Raigeki"), steps = listOf(Step("Raigeki", "Set")), endBoard = "a Set Raigeki")
            suspend fun read(clock: () -> Long) = AiBrainTools(h, h.ai, clock) { _, _ -> error("no line is asked for") }.measure(deck, listOf(ruling)).second.single()
            val whole = read { 0 }
            assertEquals("checked", whole.state, whole.why)
            var asked = 0
            val late = read { if (asked++ == 0) 0 else 60_001 }
            assertEquals("said", late.state, late.why)
            assertTrue("too few hands of its position decided to say (0 of 40)" in late.why, late.why)
        } finally {
            written.delete()
            review.delete()
        }
    }

    /** The review of 2aeebc15: held means main, extra and side, by card; a card this version no longer holds is stale. */
    @Test
    fun aSideDeckCardIsHeldAndACutCardIsStale(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "held-deck-" + UUID.randomUUID()
        val cards = Deck(List(3) { CardId(12580477) }, emptyList(), listOf(CardId(27204311)))
        h.deps.deckRepository.save(deck, "Held deck", cards)
        val side = Play("c1", Play.Kind.CARD, "Nibiru against combo", cards = listOf("Nibiru, the Primal Being"), sources = listOf(Source("test")))
        val cut = Play("c2", Play.Kind.CARD, "Pot of Greed draws two", cards = listOf("Pot of Greed"), sources = listOf(Source("test")))
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(side, cut), 3)))
        val r = h.tool("brain_check", mapOf("deck_id" to deck, "ids" to listOf("p:c1", "p:c2")))
        assertTrue("c1: shown" in r.content, r.content)
        assertTrue("c2: stale — Pot of Greed not in this version of the deck" in r.content, r.content)
        assertTrue("contradicted" !in r.content, r.content)
    }
}
