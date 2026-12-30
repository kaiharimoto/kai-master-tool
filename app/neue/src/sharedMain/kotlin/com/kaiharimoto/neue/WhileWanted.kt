package com.kaiharimoto.neue

import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/**
 * What [read] answered, or why it could not. A reading let go meanwhile (its deck or its document changed, and another was begun)
 * ends here and says nothing: `runCatching` alone takes that end for a failure, and the page would write its "nothing" over
 * what the reading after it had already found.
 */
internal suspend fun <T> whileWanted(read: suspend () -> T): Result<T> {
    val answer = runCatching { read() }
    currentCoroutineContext().ensureActive()
    return answer
}
