package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * Ai's code as tools (W.4a; `W.md` §5.2): propose a workbench file and its tests for admission, run an admitted package,
 * list a deck's packages. A package syncs as a file; **its admission is each device's own** (the review of 8c2553f6): kept
 * on this device by the package file's hash, so a file changed by a byte, or a record copied from another device, never
 * counts as admitted here.
 */
object CodeTools {
    private const val DECK = "A deck's id, or 'open' for the builder's deck (the default)"

    val propose = ToolSpec(
        "code_propose",
        "Asks the app to admit a workbench file of the open world as a package of the deck's code library: `path` holds " +
            "`function main(args, ygo)` answering {lines, answer, claims}, and `<path without .js>.test.js` its tests " +
            "(ygo.test.case / eq / near / throws / seeded). The app runs the gates itself — the tests twice, real tests " +
            "against the app's own maths, mutants, a number checked a second way, the output's shape — then a critic reads it and may " +
            "veto it; the app says which passed. " +
            "A new version each time; an admitted one is used by code_run and mounted in the deck's worlds.",
        schema {
            string("deck_id", DECK)
            string("path", "The workbench file: its main", required = true)
            string("name", "The package's name: letters, digits and _, starting with a letter", required = true)
            enum("kind", "What it answers", CodePackage.KINDS.toList(), required = true)
            string("summary", "What it answers, in one sentence", required = true)
            string("example", "Arguments main takes, as JSON, for the gates that need an answer; default {}")
        },
        ToolGroup.META,
        phase = 3,
    )

    val run = ToolSpec(
        "code_run",
        "Runs an admitted package of the deck's code library on `args` (JSON), shut in and deterministic, within the " +
            "World's time limit: its lines and answer. Only a package admitted on this device runs: code_admit admits one " +
            "that arrived from another device.",
        schema {
            string("deck_id", DECK)
            string("name", "The package", required = true)
            string("args", "Its arguments as JSON; default {}")
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    /**
     * The review of 7e31419e: admitting is a write of its own — the gates and a critic, on the calling agent's own connection —
     * so running stays a reading call, and a reading call never spends a model's turn.
     */
    val admit = ToolSpec(
        "code_admit",
        "Admits the deck's package in use on this device — one that arrived from another device, or whose admission here " +
            "was lost: the app runs the gates here, then a critic reads it and may veto it. Nothing changes but this device's record.",
        schema {
            string("deck_id", DECK)
            string("name", "The package", required = true)
        },
        ToolGroup.META,
        phase = 3,
    )

    val list = ToolSpec(
        "code_list",
        "The deck's code library: each package, its version in use, its kind and summary, and whether it is admitted on this device.",
        schema { string("deck_id", DECK) },
        ToolGroup.LOOK,
        phase = 3,
    )

    val apply = ToolSpec(
        "code_apply",
        "Puts an admitted package's answer where it belongs (W.4e), marked as Ai's code: a target's end board into the " +
            "goldfish's targets and its preset into the Mapper's (yours, beside the person's); a classifier's classes kept as a " +
            "reading of its own, shown on Prep labelled Ai's code — never in the event's odds or the practice record.",
        schema {
            string("deck_id", DECK)
            string("name", "The package: a target or a classifier", required = true)
            string("args", "Its arguments as JSON; default {}")
        },
        ToolGroup.META,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(propose, run, admit, list, apply)
    val names: Set<String> = all.map { it.name }.toSet()

    /** The tools that only look: running an admitted package writes nothing. */
    val reading: Set<String> = setOf(run.name, list.name)

    /** This device's admissions of [deck]'s packages, by the package file's hash: device-only, beside the brain's checks. */
    fun admittedPath(deck: String) = "brain/${AiMemory.safeId(deck)}/admitted.json"

    fun hash(packageFile: String): String = Sha256.hex(packageFile)

    private val json = Json { ignoreUnknownKeys = true; prettyPrint = true }
    private val mapSer = MapSerializer(String.serializer(), Admission.serializer())

    fun readAdmitted(text: String?): Map<String, Admission> =
        if (text.isNullOrBlank()) emptyMap() else runCatching { json.decodeFromString(mapSer, text) }.getOrDefault(emptyMap())

    fun writeAdmitted(m: Map<String, Admission>): String = json.encodeToString(mapSer, m)

    /**
     * The admission that holds for [packageFile] on this device: one recorded for its exact text, and passed; and not one made
     * on nothing before that was refused ([Admit.onNothing]), whose package `code_admit` judges again.
     */
    fun admittedHere(records: Map<String, Admission>, packageFile: String): Admission? =
        records[hash(packageFile)]?.takeIf { it.passed && !Admit.onNothing(it, CodeCodec.read(packageFile)?.kind) }

    /** Whether a number [packageFile] answers may prove anything on this device: admitted here, and its own number checked. */
    fun vouchesHere(records: Map<String, Admission>, packageFile: String): Boolean =
        admittedHere(records, packageFile)?.let(Admit::vouches) == true
}
