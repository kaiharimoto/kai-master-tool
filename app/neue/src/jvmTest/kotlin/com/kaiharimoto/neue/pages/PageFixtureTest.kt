package com.kaiharimoto.neue.pages

import com.kaiharimoto.neue.builder.Asked
import kotlin.test.Test

/**
 * `fixtures/pages/` holds what a person's steps on a page do in Kotlin, the page itself composed and pressed, and the Rust rewrite is
 * held to it (`docs/rust/R3.md`; `siding_asked.rs`, `prep_asked.rs`, `format_asked.rs`, `decks_asked.rs`, `shootout_asked.rs`, `present_page_asked.rs` and `world_asked.rs` in `rust/crates/neue-pages/tests/`). It is written and asked more as [Asked] says.
 */
class PageFixtureTest {
    private val asked = Asked("pages")

    /** The first [few] scripts on a phone. */
    private fun phones(few: Int) = IntArray(few) { PHONES + it }

    @Test
    fun aDeckSided() = asked.held("siding", *phones(3)) { SidingScripts.file(it) }

    @Test
    fun anEventPreparedFor() = asked.held("prep", 43, 170, 179, 205, *phones(3)) { PrepScripts.file(it) }

    @Test
    fun aFieldKept() = asked.held("format", 112, *phones(3)) { FormatScripts.file(it) }

    @Test
    fun aLibraryKept() = asked.held("decks", *phones(3)) { DecksScripts.file(it) }

    @Test
    fun handsJudged() = asked.held("shootout", 18, 30, *phones(3), few = 0..9) { ShootoutScripts.file(it) }

    @Test
    fun aTalkMade() = asked.held("present", 100, *phones(3), few = 0..9) { PresentScripts.file(it) }

    @Test
    fun aWorldLookedInto() = asked.held("world", 41, few = 0..9) { WorldScripts.file(it) }
}
