package com.kaiharimoto.neue.pages

import com.kaiharimoto.neue.builder.Asked
import kotlin.test.Test

/**
 * `fixtures/pages/` holds what a person's steps on a page do in Kotlin, the page itself composed and pressed, and the Rust rewrite is
 * held to it (`docs/rust/R3.md`; `siding_asked.rs`, `prep_asked.rs`, `format_asked.rs`, `decks_asked.rs`, `shootout_asked.rs` and `present_page_asked.rs` in `rust/crates/neue-pages/tests/`). It is written and asked more as [Asked] says.
 */
class PageFixtureTest {
    private val asked = Asked("pages")

    @Test
    fun aDeckSided() = asked.held("siding") { SidingScripts.file(it) }

    @Test
    fun anEventPreparedFor() = asked.held("prep", 43, 170, 179, 205) { PrepScripts.file(it) }

    @Test
    fun aFieldKept() = asked.held("format", 112) { FormatScripts.file(it) }

    @Test
    fun aLibraryKept() = asked.held("decks") { DecksScripts.file(it) }

    @Test
    fun handsJudged() = asked.held("shootout", few = 0..9) { ShootoutScripts.file(it) }

    @Test
    fun aTalkMade() = asked.held("present", 100, few = 0..9) { PresentScripts.file(it) }
}
