package com.kaiharimoto.neue.tools

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * `fixtures/tools/` holds what Ai's tools answer in Kotlin, a file a group of them ([play]), and the Rust rewrite is held to it
 * (`docs/rust/R6.md`, R6.7c). As the other fixtures: with no variable set the files must be what Kotlin answers now, byte for
 * byte, and with `NEUE_TOOLS_WRITE=1` they are written.
 */
class ToolsFixtureTest {
    private val folder = File("../../fixtures/tools")

    private fun held(name: String, scenes: () -> String) {
        val file = File(folder, "$name.json")
        val now = scenes()
        if (System.getenv("NEUE_TOOLS_WRITE") == "1") {
            folder.mkdirs()
            file.writeText(now)
            return
        }
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        // Line by line, so that what moved is said and not the whole file.
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "${file.name}, line ${n + 1}, is not what Kotlin answers. $HOW") }
        assertEquals(file.readText().length, now.length, "${file.name} is not what Kotlin answers. $HOW")
    }

    /** Where long texts are written whole beside their sums, when somebody has to see one. */
    private val whole = System.getenv("NEUE_TOOLS_WHOLE")?.let(::File)?.also { it.mkdirs() }

    @Test
    fun theDecksCardsAndTheApp() = held("decks") { play(DeckToolScenes.cards, DeckToolScenes.scenes, whole) }

    @Test
    fun theWebsAndSiding() = held("webs") { play(DeckToolScenes.cards, WebToolScenes.scenes, whole) }

    @Test
    fun theMemoryAndTheGuide() = held("memory") { play(DeckToolScenes.cards, MemoryToolScenes.scenes, whole) }

    @Test
    fun theNumbersTheWebAndTheRules() = held("harness") { play(DeckToolScenes.cards, HarnessToolScenes.scenes, whole) }

    @Test
    fun theMeta() = held("meta") { play(DeckToolScenes.cards, MetaToolScenes.scenes, whole) }

    @Test
    fun thePreparationAndThePredictions() = held("prep") { play(DeckToolScenes.cards, PrepToolScenes.scenes, whole) }

    @Test
    fun theShootout() = held("shootout") { play(DeckToolScenes.cards, ShootoutToolScenes.scenes, whole) }

    @Test
    fun theDuel() = held("duel") { play(DeckToolScenes.cards, DuelToolScenes.scenes, whole) }

    @Test
    fun whatAiLearned() = held("learn") { play(DeckToolScenes.cards, LearnToolScenes.scenes, whole) }

    @Test
    fun theBrain() = held("brain") { play(DeckToolScenes.cards, BrainToolScenes.scenes, whole) }

    @Test
    fun coursesSeminarsAndUsage() = held("study") { play(DeckToolScenes.cards, StudyToolScenes.scenes, whole) }

    @Test
    fun theDeckEditedAndProposedTo() = held("edits") { play(DeckToolScenes.cards, EditToolScenes.scenes, whole) }

    @Test
    fun theDecksAndTheCardsRead() = held("looks") { play(LookToolScenes.cards, LookToolScenes.scenes, whole) }

    @Test
    fun theMetaAtItsLimits() = held("limits") { play(LookToolScenes.cards, MetaMoreScenes.scenes, whole) }

    @Test
    fun moreOfTheDuel() = held("table") { play(DeckToolScenes.cards, DuelMoreScenes.scenes, whole) }

    @Test
    fun whatTheOthersLetBy() = held("closers") { play(DeckToolScenes.cards, CloserScenes.scenes, whole) }

    @Test
    fun aisOwnCode() = held("code") { play(DeckToolScenes.cards, CodeToolScenes.scenes, whole) }

    @Test
    fun theWorld() = held("world") { play(DeckToolScenes.cards, WorldToolScenes.scenes, whole) }

    @Test
    fun theSearchsLadder() = held("ladder") { play(DeckToolScenes.cards, LadderToolScenes.scenes, whole) }

    @Test
    fun theMapper() = held("mapper") { play(MapperToolScenes.cards, MapperToolScenes.scenes, whole) }

    @Test
    fun theTraining() = held("training") { play(DeckToolScenes.cards, TrainToolScenes.scenes, whole) }

    @Test
    fun theMatches() = held("matches") { play(DeckToolScenes.cards, MatchToolScenes.scenes, whole) }

    @Test
    fun theEffects() = held("effects") { play(DeckToolScenes.cards, EffectsToolScenes.scenes, whole) }

    @Test
    fun thePresentations() = held("present") { play(DeckToolScenes.cards, PresentToolScenes.scenes, whole) }

    private companion object {
        const val HOW = "Write it again: cd app && NEUE_TOOLS_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*ToolsFixtureTest' --rerun"
    }
}
