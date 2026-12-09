package com.kaiharimoto.mastertool.core.input

/** The soft keyboard as the window sees it: settled up, settled down, or sliding between (a show that may yet fail). */
enum class KeyboardState { SHOWN, HIDDEN, MOVING }

/**
 * When the soft keyboard put away lets go of the text field it served (touch swarm, rec 10: "typing is over, so the field
 * lets go too"). Only a keyboard that was settled up and is put away lets go, and only of the typing it served.
 *
 * The rule it replaces read any fall of the keyboard as the person putting it away (2026-12-09, the tablet and phone walks'
 * focus trace): a show that failed and was tried again let go of the field it was opening for, and a close seen late (an
 * effect a frame or more behind) let go of a field taken after it. Here the keyboard serves the typing session in force while
 * it stands up (a field switched to with the keyboard up is served too); a close lets go only if that same session still
 * holds; a slide changes nothing; and a close with nothing served, or with another session now, lets go of nothing.
 *
 * A keyboard seen standing while no field of the app's has the typing is not the app's (the system's PIN prompt, the phone
 * walk of f554866: a field tapped as that keyboard's inset was still going down was let go of 0.8 s later), or is left over
 * from typing that ended. It serves nobody until it has gone down: only a keyboard that stands up again serves a field.
 *
 * [session] is the text-focus session in force, from the app's registry of text fields: a number each new focus takes,
 * null while no field has focus.
 */
class KeyboardLetGo {
    private var served: Long? = null

    /** A keyboard seen standing with no typing of the app's: it serves nobody until it has gone down. */
    private var foreign = false

    /** The keyboard is [state] and [session] is in force: true when the field should let go now. */
    fun next(state: KeyboardState, session: Long?): Boolean = when (state) {
        KeyboardState.SHOWN -> {
            if (session == null) foreign = true
            served = if (foreign) null else session
            false
        }
        KeyboardState.HIDDEN -> {
            val letGo = served != null && served == session
            served = null
            foreign = false
            letGo
        }
        KeyboardState.MOVING -> false
    }

    /** What the rule holds, for the focus trace: the session served, or why none. */
    fun words(): String = when {
        foreign -> "serves nobody (it stood with no typing)"
        served != null -> "serves typing $served"
        else -> "serves nobody"
    }
}
