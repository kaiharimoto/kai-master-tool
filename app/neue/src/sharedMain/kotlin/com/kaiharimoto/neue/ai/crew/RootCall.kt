package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.neue.ai.Confirm
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext

/**
 * One tool call of [conversation]'s own run, a crew's root where it has a crew. In a run that uses its whole budget unattended what
 * such a call asks the person stands no longer than it may (`AiState.stands`). Whatever else asks beside it, another swarm's
 * budget, a schedule, a course's study, has none, and stands until the person comes.
 */
internal class RootCall(val conversation: String?) : AbstractCoroutineContextElement(Key) {
    /** The card of this call's that nobody answered in the time it had: it was taken for no. */
    var lapsed: Confirm? = null

    companion object Key : CoroutineContext.Key<RootCall>
}
