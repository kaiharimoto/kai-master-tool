package com.kaiharimoto.neue.pages

import com.kaiharimoto.neue.builder.Asked
import kotlin.test.Test

/**
 * `fixtures/pages/` holds what a person's steps on a page do in Kotlin, the page itself composed and pressed, and the Rust rewrite is
 * held to it (`docs/rust/R3.md`; `rust/crates/neue-pages/tests/siding_asked.rs`). It is written and asked more as [Asked] says.
 */
class PageFixtureTest {
    private val asked = Asked("pages")

    @Test
    fun aDeckSided() = asked.held("siding") { SidingScripts.file(it) }
}
