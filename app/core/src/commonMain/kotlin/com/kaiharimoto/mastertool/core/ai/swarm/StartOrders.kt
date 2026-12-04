package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperPick
import com.kaiharimoto.mastertool.core.prefs.AiConnection

/**
 * The start card's two orders (Phase X, `X.md` §9; the provider mix, 2026-12, kai: "claude CLI as advisor/orchestrator/
 * decision maker and agents be deepseek"): **Decides** (the planner and the advisor, the campaign's `keeper` order) and
 * **Writes** (the units, its `worker` order). Each is every connection in order, each on or off, with an optional model.
 * Pure, so the card's arithmetic is tested; the card only draws it.
 */
object StartOrders {
    data class Row(val connection: String, val on: Boolean = true, val model: String = "")

    /** Today's default: the panel's connection first, then the rest, every one on. */
    fun default(connections: List<AiConnection>, panel: String?): List<Row> =
        (connections.filter { it.id == panel } + connections.filter { it.id != panel }).map { Row(it.id) }

    /** [rows] as the campaign keeps them: the ones on, in order, with their models. */
    fun steps(rows: List<Row>): List<RouteStep> = rows.filter { it.on }.map { RouteStep(it.connection, model = it.model.trim()) }

    /** Only [connection] on: one click for "this one alone". */
    fun only(rows: List<Row>, connection: String): List<Row> = rows.map { it.copy(on = it.connection == connection) }

    /** [rows] with the row at [at] moved by [by] places (−1 up, +1 down). */
    fun move(rows: List<Row>, at: Int, by: Int): List<Row> {
        val to = (at + by).coerceIn(0, rows.lastIndex)
        if (at !in rows.indices || to == at) return rows
        val out = rows.toMutableList()
        val r = out.removeAt(at)
        out.add(to, r)
        return out
    }

    /**
     * Whether every connection that may decide is of one maker (`KeeperPick.maker`): then a draft that read outside the app
     * cannot have two advisors of different makers (D2), and waits for the person.
     */
    fun oneMaker(decides: List<RouteStep>, connections: List<AiConnection>): Boolean =
        decides.mapNotNull { s -> connections.firstOrNull { it.id == s.connection }?.let { c -> KeeperPick.maker(c.provider, s.model.ifBlank { c.model }) } }.distinct().size <= 1

    /** Said on the card when [oneMaker]. */
    const val ONE_MAKER = "Every advisor here is of one maker, so a draft written from outside sources waits for you: an outside-sourced draft needs two advisors of different makers."
}
