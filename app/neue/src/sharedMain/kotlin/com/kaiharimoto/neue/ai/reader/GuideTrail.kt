package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** Only an explicit "Continue here" moves the book. Each branch owns its own scroll position. */
internal class GuideTrail {
    class Visit(val id: String, val list: LazyListState = LazyListState())
    data class Place(val row: String, val offset: Int, val title: String)

    private var visits by mutableStateOf(emptyList<Visit>())
    private var returns by mutableStateOf(emptyList<Place>())
    val current get() = visits.lastOrNull()
    val nested get() = visits.size > 1
    val previous get() = returns.lastOrNull()

    fun open(id: String) {
        val existing = visits.indexOfFirst { it.id == id }
        visits = if (existing < 0) (visits + Visit(id)).takeLast(16) else visits.take(existing + 1)
    }

    fun back(): Boolean {
        if (visits.isEmpty()) return false
        visits = visits.dropLast(1)
        return true
    }

    fun close() { visits = emptyList() }

    fun follow(from: Place) {
        returns = (returns + from).takeLast(16)
        close()
    }

    fun takePrevious(): Place? = previous?.also { returns = returns.dropLast(1) }
}
