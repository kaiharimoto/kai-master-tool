package com.kaiharimoto.mastertool.core.ai

/**
 * What Ai's runs have used (Phase O, O.2; `docs/phases/O.md` §7.5): an API connection's dollars at list prices and a
 * plan's use as the app counted it — so Ai can plan its work around the person's budget. Reading only.
 */
object UsageTools {
    val status = ToolSpec(
        "usage_status",
        "What your runs have used, by connection: an API's dollars at list prices (dated, '≈'; a model with no price in " +
            "tokens only) today and this week, and a plan's use as the app counted it over five hours and the week — an " +
            "estimate, not the plan's own meter, which the app cannot read yet. With a crew running, its budget and how " +
            "much of it is used. Read it before starting work that will take long.",
        schema { },
        ToolGroup.LOOK,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(status)

    val names: Set<String> = all.map { it.name }.toSet()
}
