package com.kaiharimoto.neue.builder

import kotlin.test.Test

/**
 * `fixtures/builder/` holds what the builder does with the deck in Kotlin, a file a part of it, and the Rust rewrite is held to it
 * (`docs/rust/R3.md`; `rust/crates/neue-pages/src/builder_asked.rs`). Each is some scripts played through the app's own holders,
 * with everything a step left. They are written, and more of them asked, as [Asked] says.
 */
class BuilderFixtureTest {
    private val asked = Asked("builder")

    private fun held(name: String, vararg more: Int, scripts: (List<Int>) -> String) = asked.held(name, *more, scripts = scripts)

    @Test
    fun theDecksEdits() = held("edits", 148) { BuilderScripts.file(it, ::BuilderEdits) }

    @Test
    fun aCardCarriedAndLetGo() = held("drops", 105, 671) { BuilderScripts.file(it, ::BuilderDrops) }

    @Test
    fun whatAPressAMenuAndAKeyDo() = held("hands", 150, 158) { BuilderScripts.file(it, ::BuilderHands) }

    @Test
    fun whatIsKeptBeforeAnotherComes() = held("kept") { BuilderScripts.file(it, ::BuilderKept) }

    @Test
    fun whatItSaysOfTheDeckAndHowItsGroupsStand() = held("words", 151, 340) { BuilderScripts.file(it, ::BuilderWords) }
}
