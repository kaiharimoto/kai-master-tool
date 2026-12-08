package com.kaiharimoto.neue.world

import com.kaiharimoto.neue.world.system.tree
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The Files app's tree names each folder once, whatever order the world's files come in (2026-12-08: the studio's desktop,
 * with a mount's `lib/effects/` files beside the world's own, named `lib/` twice, and the list's keys crashed the desktop).
 */
class FilesTreeTest {
    @Test
    fun aFolderIsNamedOnceHoweverTheFilesCome() {
        val rows = tree(listOf("lib/effects/a.js", "notes.md", "lib/effects/b.js", "lib/c.py", "notes.md"))
        val keys = rows.map { it.path }
        assertEquals(keys.distinct(), keys, "every row's key is its own: $keys")
        assertEquals(listOf("lib/", "lib/c.py", "lib/effects/", "lib/effects/a.js", "lib/effects/b.js", "notes.md"), keys)
    }
}
