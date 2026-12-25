package com.kaiharimoto.neue.pages

import com.kaiharimoto.neue.builder.Asked
import kotlin.test.Test

/**
 * `fixtures/pages/` holds what a person's steps on a page do in Kotlin, the page itself composed and pressed, and the Rust rewrite is
 * held to it (`docs/rust/R3.md`; `siding_asked.rs`, `prep_asked.rs` and `format_asked.rs` in `rust/crates/neue-pages/tests/`). It is written and asked more as [Asked] says.
 */
class PageFixtureTest {
    private val asked = Asked("pages")

    @Test
    fun aDeckSided() = asked.held("siding") { SidingScripts.file(it) }

    @Test
    fun anEventPreparedFor() = asked.held("prep", 43) { PrepScripts.file(it) }

    @Test
    fun aFieldKept() = asked.held("format") { FormatScripts.file(it) }
}
