package com.kaiharimoto.neue.present.record

import com.kaiharimoto.mastertool.core.present.record.TakeNames
import com.kaiharimoto.neue.platform.DiagnosticLog

/** A fault of a take's camera or microphone (B1245): the error itself goes to the log, and what it says, or that it gave no reason, to the person. */
internal object TakeFault {
    @Volatile private var logged = ""

    /** "[what]: " and why. One that comes again at every picture is in the log once. */
    fun of(what: String, e: Throwable): String {
        val line = "$what: $e"
        if (line != logged) DiagnosticLog.event("a take: $line")
        logged = line
        return "$what: ${TakeNames.why(e)}"
    }
}
