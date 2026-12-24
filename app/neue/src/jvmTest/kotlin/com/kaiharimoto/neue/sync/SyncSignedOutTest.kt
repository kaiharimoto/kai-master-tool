package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.CloudTokens
import com.kaiharimoto.mastertool.core.sync.SyncException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** B701: a token that arrives after the person signed out, or in to another account, is let go of. */
class SyncSignedOutTest {
    private val was = CloudTokens(refresh = "first", access = "", expiresAt = 0)
    private val fresh = CloudTokens(refresh = "first", access = "new", expiresAt = 9)

    @Test fun aTokenIsKeptForTheSignInItWasAskedForWith() {
        var kept: CloudTokens? = was
        assertEquals("new", SyncCenter.keptIfSame(was, fresh, { kept }) { kept = it })
        assertEquals(fresh, kept)
    }

    @Test fun aTokenThatComesAfterASignOutIsNotBroughtBack() {
        for (now in listOf(null, CloudTokens(refresh = "second", access = "theirs", expiresAt = 9))) {
            var kept = now
            val said = assertFailsWith<SyncException> { SyncCenter.keptIfSame(was, fresh, { kept }) { kept = it } }
            assertEquals("The sync account changed. Sync again.", said.message)
            assertEquals(now, kept)
        }
    }
}
