package com.kaiharimoto.mastertool.core.ai

/**
 * A standing schedule (Phase O, O.2c): a crew on a rhythm. A change of the person's — the WRITE tier — and, whatever that
 * tier, never made without the person's yes on its card (`O.md` §8.4). Desk only, as crews are.
 */
object ScheduleTools {
    val run = ToolSpec(
        "schedule_run",
        "Set a crew to run on a rhythm, when the person asked for that: what it should do, a preset (look-only, study, " +
            "free-hand), a budget per run in minutes, and how often ('daily', 'weekly', 'every N hours'). The person sees " +
            "it all on a card and says yes or no, every time; it runs only on this computer, while the app is open, each run " +
            "a new conversation.",
        schema {
            string("brief", "What each run should do", required = true)
            enum("preset", "Where each run starts from", listOf("look-only", "study", "free-hand"))
            integer("minutes", "Each run's budget in minutes", min = 1, max = 24 * 60)
            string("every", "How often: 'daily', 'weekly' or 'every N hours'", required = true)
        },
        ToolGroup.META,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(run)

    val names: Set<String> = all.map { it.name }.toSet()
}
