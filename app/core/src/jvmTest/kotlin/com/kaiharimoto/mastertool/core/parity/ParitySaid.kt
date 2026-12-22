package com.kaiharimoto.mastertool.core.parity

/**
 * Every way a thing is said, for `duel-speech` and the lines beside it: a template's groups in braces, each way of each
 * group heard once beside the first way of the rest, and the whole with a word before it and a word after.
 */
internal object ParitySaid {
    /** [template] with each way of each group once, the first of the rest beside it, and then the last of them all. */
    fun ways(template: String): List<String> {
        val parts = Regex("\\{([^{}]*)\\}").findAll(template).toList()
        val groups = parts.map { it.groupValues[1].split('|') }
        fun with(pick: List<Int>): String {
            var at = 0
            return buildString {
                parts.forEachIndexed { i, m -> append(template, at, m.range.first); append(groups[i][pick[i]]); at = m.range.last + 1 }
                append(template, at, template.length)
            }
        }
        val first = groups.map { 0 }
        val picks = listOf(first) + groups.flatMapIndexed { i, g -> (1 until g.size).map { k -> first.mapIndexed { j, z -> if (i == j) k else z } } } + listOf(groups.map { it.size - 1 }, groups.map { (it.size - 1).coerceAtMost(1) })
        return picks.map { with(it) }.distinct()
    }
}
