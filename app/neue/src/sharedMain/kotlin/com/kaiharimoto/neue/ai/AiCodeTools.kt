package com.kaiharimoto.neue.ai

import kotlinx.serialization.json.put
import kotlinx.serialization.json.buildJsonObject
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.neue.ai.crew.CrewRun
import kotlinx.coroutines.currentCoroutineContext
import com.kaiharimoto.mastertool.core.ai.crew.AgentRole
import com.kaiharimoto.mastertool.core.ai.code.AgentRecipe
import com.kaiharimoto.mastertool.core.ai.CardWords
import com.kaiharimoto.mastertool.core.ai.Resolved
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.ai.MapperTools
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import kotlinx.coroutines.CancellationException
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.Admit
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.code.CodeCritic
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.ai.code.PackageHarness
import com.kaiharimoto.mastertool.core.world.JsRuntime
import com.kaiharimoto.mastertool.core.world.WorldApi
import com.kaiharimoto.mastertool.core.world.WorldHost
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.neue.effects.Effects
import com.kaiharimoto.neue.world.WorldMount
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File

/**
 * A deck's code library (W.4a, `W.md` §5.2): `code_propose` writes a new version of a package and admits it **here**, by
 * running the gates in the World's own sandbox; `code_run` runs an admitted one; `code_list` lists them. The package files
 * sync (`code/<deck>/`); this device's admissions are kept beside the brain's checks (`brain/<deck>/admitted.json`,
 * device-only) by the package file's hash — a record that arrived from elsewhere, or a file changed by a byte, is not
 * admitted here, and the gates run again before it runs.
 */
internal class CodeLibrary(
    private val read: (String) -> String?,
    private val write: (String, String) -> Unit,
    /** Runs [code] shut in, at most [millis]: what it returned, its error, whether it was stopped. */
    private val runJs: (code: String, millis: Long) -> Admit.Ran,
    private val phone: () -> Boolean,
    private val now: () -> Long,
    /** The critic (W.4c): its gate after the gates pass — a veto only, failing closed. */
    private val critic: suspend (CodePackage, Admission) -> CodeCritic.Verdict,
    private val runMillis: Long = RUN_MS,
    private val gateMillis: Long = GATE_MS,
) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    /** The newest version of [name] written, 0 when none. */
    fun newest(deck: String, name: String): Int {
        var v = 0
        while (read(CodePaths.version(deck, name, v + 1)) != null) v++
        return v
    }

    fun admissions(deck: String): Map<String, Admission> = CodeTools.readAdmitted(read(CodeTools.admittedPath(deck)))

    /** The package file of [name]@[version] and its admission on this device, or null when it is not admitted here. */
    fun admittedHere(deck: String, name: String, version: Int): Admission? =
        read(CodePaths.version(deck, name, version))?.let { CodeTools.admittedHere(admissions(deck), it) }

    /** Runs the gates on [text] here, then the critic when they passed, and keeps the record by its hash. */
    private suspend fun admit(deck: String, p: CodePackage, text: String): Admission {
        val started = now()
        val gates = Admit.admit(p, { code -> runJs(code, gateMillis) }, phone = phone(), now = started, clock = now)
        val a = if (gates.passed) CodeCritic.judged(gates, critic(p, gates), p.model) else gates.copy(author = p.model)
        // One writer of the admissions at a time (the red team): two admissions at once never lose one another's record.
        synchronized(ADMITTING) { write(CodeTools.admittedPath(deck), CodeTools.writeAdmitted(admissions(deck) + (CodeTools.hash(text) to a))) }
        return a
    }

    suspend fun propose(deck: String, name: String, kind: String, summary: String, main: String, tests: String, example: String, author: String = ""): MetaAnswer {
        if (main.isBlank()) return fail("The file is empty: main(args, ygo) is what a package is.")
        // Never admitted past a critic that read only part of it (the red team).
        CodeCritic.tooLong(CodePackage(name, 0, kind, summary, main, tests))?.let { return fail("Not written: $it. Split it into packages.") }
        val version = newest(deck, name) + 1
        val p = CodePackage(name, version, kind, summary, main, tests, example = example.ifBlank { "{}" }, parent = (version - 1).takeIf { it > 0 }, at = now(), model = author)
        CodeCodec.refusal(p, { read(it) != null }, deck)?.let { return fail(it) }
        val text = CodeCodec.write(p)
        write(CodePaths.version(deck, name, version), text)
        val a = admit(deck, p, text)
        val gates = a.gates.joinToString("\n") { (if (it.ok) "Passed: " else "Failed: ") + it.name + if (it.words.isNotBlank()) ": " + it.words else "" }
        val mutants = if (a.mutants > 0) "\nMutants caught: ${a.killed} of ${a.mutants}" + (if (a.survivors.isNotEmpty()) "; missed: " + a.survivors.take(5).joinToString() else "") else ""
        val flags = if (a.flags.isNotEmpty()) "\nNoticed: " + a.flags.joinToString() else ""
        if (!a.passed) {
            return MetaAnswer("$name@$version written, not admitted:\n$gates$mutants$flags\nFix it and propose again (a new version).", "$name@$version not admitted", isError = true)
        }
        val manifest = CodeCodec.manifest(read(CodePaths.manifest(deck))) ?: return fail("The library's manifest could not be read; $name@$version was admitted but is not in use.")
        write(CodePaths.manifest(deck), CodeCodec.write(manifest.copy(inUse = manifest.inUse + (name to version))))
        restale(deck)
        val alone = if (Admit.vouches(a)) "" else "\nIts numbers prove nothing yet: that takes an example it answers with a number, and a test that holds that number to the app's own maths."
        return MetaAnswer("$name@$version admitted and in use${a.sameModelWords}:\n$gates$mutants$flags$alone", "$name@$version admitted${a.sameModelWords}")
    }

    /** A package's run: what it is, its file's "name@v#hash", and its answer — or why not, in words. */
    class Ran(val p: CodePackage, val code: String, val lines: List<String>, val answer: JsonElement?, val words: String, val vouches: Boolean)

    /** [name] in use for [deck]: its version, file and package — or why not. */
    private fun inUse(deck: String, name: String): Triple<Int, String, CodePackage> {
        val manifest = CodeCodec.manifest(read(CodePaths.manifest(deck))) ?: error("The library's manifest could not be read.")
        val version = manifest.inUse[name] ?: error("No package $name is in use for this deck: code_list lists them.")
        val text = read(CodePaths.version(deck, name, version)) ?: error("$name@$version is named in use but its file is missing here (not synced yet?).")
        val p = CodeCodec.read(text) ?: error("$name@$version could not be read.")
        // It goes by the name it is in use by: one that came by sync may say another inside, and what was kept of it would
        // be written over that one's (B718).
        return Triple(version, text, p.copy(name = name, version = version))
    }

    /**
     * Admits [name] in use for [deck] on this device (`code_admit`): the gates here, then the critic — or why not. Already
     * admitted for this exact file is said, never run again.
     */
    suspend fun admitInUse(deck: String, name: String): MetaAnswer {
        val (version, text, p) = runCatching { inUse(deck, name) }.getOrElse { return fail(it.message ?: "It could not be read.") }
        CodeTools.admittedHere(admissions(deck), text)?.let {
            // What a package proved that vouches for nothing now (`Admit.vouches`) is proved no longer.
            restale(deck)
            return MetaAnswer("$name@$version is already admitted on this device${it.sameModelWords}.", "$name@$version admitted")
        }
        val a = admit(deck, p, text)
        if (!a.passed) {
            val failed = a.gates.firstOrNull { !it.ok }
            // One let in before may be refused now (`Admit.onNothing`): what it proved is proved no longer.
            restale(deck)
            return fail("$name@$version is not admitted on this device: ${failed?.name}${failed?.words?.takeIf { it.isNotBlank() }?.let { ": $it" }.orEmpty()}.")
        }
        return MetaAnswer("$name@$version admitted on this device${a.sameModelWords}.", "$name@$version admitted")
    }

    /**
     * Runs [name] in use for [deck] on [args] — only when admitted here for this exact file, a copy's record never counting —
     * or why not. With [admitting] (a crew starting an agent package, itself a write) the gates and the critic run here first.
     */
    suspend fun ran(deck: String, name: String, args: String, admitting: Boolean = false): Result<Ran> = runCatching {
        val (version, text, p) = inUse(deck, name)
        if (CodeTools.admittedHere(admissions(deck), text) == null) {
            // Running is a reading call (the review of 7e31419e): it never runs the gates or spends a critic's turn.
            if (!admitting) error("$name@$version is not admitted on this device: code_admit admits it (the gates here, then a critic).")
            val a = admit(deck, p, text)
            if (!a.passed) {
                val failed = a.gates.firstOrNull { !it.ok }
                error("$name@$version is not admitted on this device: ${failed?.name}${failed?.words?.takeIf { it.isNotBlank() }?.let { ": $it" }.orEmpty()}.")
            }
        }
        val out = runJs(PackageHarness.run(p.main, args.ifBlank { "{}" }), runMillis)
        if (out.timedOut) error("$name@$version was stopped by the World's limits — ${out.err.removePrefix("Stopped: ").ifBlank { "past ${runMillis / 1000} seconds" }} Nothing it computed is kept.")
        if (out.err.isNotEmpty()) error("$name@$version failed: ${out.err.take(800)}")
        val o = out.data as? JsonObject
        val lines = (o?.get("lines") as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.content }
        val answer = o?.get("answer")
        val vouches = CodeTools.vouchesHere(admissions(deck), text)
        val words = buildString {
            // The package as it ran, by its file's hash (W.4d): what a number written from this answer is proved by — and no
            // such line where nothing checked its number, which is said instead.
            append((if (vouches) Evidence.codeLine(name, version, CodeTools.hash(text)) else Admit.ALONE) + "\n")
            append("$name@$version")
            if (lines.isNotEmpty()) append(":\n" + lines.take(MAX_LINES).joinToString("\n"))
            if (lines.size > MAX_LINES) append("\n(${lines.size - MAX_LINES} more lines)")
            append("\nAnswer: " + (answer?.let { show(it) } ?: "none"))
        }
        // Its lines are its own: one that reads as the app's proof line would vouch in another package's name.
        if (!vouches && Evidence.codeOf(words).isNotEmpty()) error("$name@$version printed a line only the app writes, one that names a package as proof. Nothing it computed is kept.")
        Ran(p, "$name@$version#" + CodeTools.hash(text).take(12), lines, answer, words, vouches)
    }

    suspend fun run(deck: String, name: String, args: String): MetaAnswer =
        ran(deck, name, args).fold({ MetaAnswer(it.words, "Ran ${it.p.name}@${it.p.version}" + if (it.vouches) "" else ": not checked a second way") }, { fail(it.message ?: "It did not run.") })

    /** A classifier's run kept as a reading of its own (W.4e), or why not. Never read by the event's odds. */
    suspend fun reading(deck: String, name: String, args: String): MetaAnswer {
        val r = ran(deck, name, args).getOrElse { return fail(it.message ?: "It did not run.") }
        if (r.p.kind != "classifier") return fail("${r.p.name} is a ${r.p.kind}, not a classifier.")
        val reading = (r.answer as? JsonObject)?.let { CodeReading.of(r.p, r.code, it, now()) } ?: return fail("${r.p.name}'s answer is not hands to class names.")
        write(CodeReading.path(deck, r.p.name), CodeReading.write(reading))
        return MetaAnswer("Kept as a reading of its own, shown on Prep: ${reading.words()} It is never part of the event's odds.", "Kept ${r.p.name}'s reading")
    }

    /** The packages in use, admitted here and with their number checked, as proofs name them ("name@v#hash12"): what may still vouch for a number. */
    fun mounted(deck: String): Set<String> {
        val manifest = CodeCodec.manifest(read(CodePaths.manifest(deck))) ?: return emptySet()
        val here = admissions(deck)
        return manifest.inUse.mapNotNull { (name, v) ->
            read(CodePaths.version(deck, name, v))?.takeIf { CodeTools.vouchesHere(here, it) }?.let { "$name@$v#" + CodeTools.hash(it).take(12) }
        }.toSet()
    }

    /** The deck's ledger with the numbers of packages no longer in use made stale (W.4d). */
    fun restale(deck: String) {
        val path = Ledger.path(deck)
        val was = Ledger.read(read(path))
        val next = Evidence.unmounted(was, mounted(deck))
        if (next != was) write(path, Ledger.write(next))
    }

    /** The deck's classifiers in use and admitted on this device for their exact file (2026-12): what Shootout may group by. */
    fun classifiers(deck: String): List<String> {
        val manifest = CodeCodec.manifest(read(CodePaths.manifest(deck))) ?: return emptyList()
        val here = admissions(deck)
        return manifest.inUse.entries.sortedBy { it.key }.mapNotNull { (name, v) ->
            val text = read(CodePaths.version(deck, name, v)) ?: return@mapNotNull null
            name.takeIf { CodeCodec.read(text)?.kind == "classifier" && CodeTools.admittedHere(here, text) != null }
        }
    }

    /**
     * [name]'s classes of [hands] (2026-12, Shootout's patterns): the classifier is shown `{"hands": {key: [passcodes]}}` and
     * answers each key with a class name. Only an admitted classifier runs ([ran]); a key it did not answer has no class.
     */
    suspend fun classify(deck: String, name: String, hands: Map<String, List<Int>>): Result<Map<String, String>> = runCatching {
        val args = buildJsonObject {
            put("hands", buildJsonObject { hands.forEach { (k, ids) -> put(k, JsonArray(ids.map { JsonPrimitive(it) })) } })
        }.toString()
        val r = ran(deck, name, args).getOrThrow()
        if (r.p.kind != "classifier") error("${r.p.name} is a ${r.p.kind}, not a classifier.")
        val answer = r.answer as? JsonObject ?: error("${r.p.name}'s answer is not hands to class names.")
        answer.entries.mapNotNull { (k, v) -> (v as? JsonPrimitive)?.takeIf { it.isString && k in hands }?.let { k to it.content.take(40) } }.toMap()
    }

    fun list(deck: String): MetaAnswer {
        val manifest = CodeCodec.manifest(read(CodePaths.manifest(deck))) ?: return fail("The library's manifest could not be read.")
        if (manifest.inUse.isEmpty()) return MetaAnswer("This deck has no code yet: code_propose admits a package.", "No code yet")
        val here = admissions(deck)
        val rows = manifest.inUse.entries.sortedBy { it.key }.map { (name, v) ->
            val text = read(CodePaths.version(deck, name, v))
            val p = text?.let { CodeCodec.read(it) }
            val state = when {
                text == null -> "file not here yet"
                CodeTools.admittedHere(here, text) != null -> "admitted here" + CodeTools.admittedHere(here, text)!!.sameModelWords
                else -> "not admitted here yet (code_admit admits it)"
            }
            "$name@$v — ${p?.kind ?: "?"}: ${p?.summary.orEmpty()} ($state)"
        }
        return MetaAnswer(rows.joinToString("\n"), "${rows.size} packages")
    }

    private fun show(e: JsonElement): String = e.toString().let { if (it.length > 2_000) it.take(2_000) + "…" else it }

    companion object {
        /** The admissions' one writer. */
        private val ADMITTING = Any()

        /** One run of a package: the World's own default limit. */
        const val RUN_MS = 30_000L

        /** One run of the gates' (tests, a mutant, the example): the admission's whole budget is [Admit]'s. */
        const val GATE_MS = 10_000L

        private const val MAX_LINES = 60
    }
}

/** The tools' door (`AiHost.handlers`), on the app's files and the World's sandbox. */
internal class AiCodeTools(private val h: NeueHolders, private val ai: AiState) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    private fun library(host: WorldHost) = libraryFor(h, ai, host)

    /**
     * What a package reads of the app (the red team of W.4): cards, decks, their groups and the banlists — never a world's
     * files or what Ai knows, which can change after admission and would make a pinned file prove any number.
     */
    private suspend fun packageHost(): WorldHost = cardsAndDecks(h.world.host())

    /** The deck's admitted classifiers, for Shootout's patterns (2026-12). */
    suspend fun classifiers(deck: String): List<String> = withContext(Dispatchers.IO) { library(packageHost()).classifiers(deck) }

    /** [name]'s classes of [hands], for Shootout's patterns (2026-12): only an admitted classifier runs. */
    suspend fun classify(deck: String, name: String, hands: Map<String, List<Int>>): Result<Map<String, String>> =
        // Off the frame thread (the review of the brain's finish): Rhino runs up to its budget over thousands of hands.
        withContext(Dispatchers.IO) { library(packageHost()).classify(deck, name, hands) }

    suspend fun run(name: String, i: JsonObject): MetaAnswer? {
        if (name !in CodeTools.names) return null
        val deck = ToolArgs.string(i, "deck_id")?.takeIf { it.isNotBlank() && it != "open" } ?: h.builder.deckId
            ?: return fail("The builder's deck is not saved yet: a code library belongs to a saved deck.")
        return withContext(Dispatchers.IO) {
            when (name) {
                "code_list" -> library(NO_APP).list(deck)
                "code_run" -> library(packageHost()).run(deck, ToolArgs.string(i, "name").orEmpty(), ToolArgs.string(i, "args").orEmpty())
                "code_admit" -> library(packageHost()).admitInUse(deck, ToolArgs.string(i, "name").orEmpty())
                "code_apply" -> apply(deck, ToolArgs.string(i, "name").orEmpty(), ToolArgs.string(i, "args").orEmpty())
                "code_propose" -> {
                    val path = ToolArgs.string(i, "path").orEmpty()
                    val main = h.world.read(path) ?: return@withContext fail("No file $path in the open world: world_write it first.")
                    val tests = h.world.read(path.removeSuffix(".js") + ".test.js").orEmpty()
                    val pkgName = ToolArgs.string(i, "name").orEmpty()
                    if (!CodePackage.validName(pkgName)) return@withContext fail("A package's name is letters, digits and _, starting with a letter.")
                    library(packageHost()).propose(
                        deck, pkgName, ToolArgs.string(i, "kind").orEmpty(), ToolArgs.string(i, "summary").orEmpty(), main, tests,
                        ToolArgs.string(i, "example").orEmpty(),
                        // Who wrote it (the review of W.4c): the model of the connection this call came on — an agent's own.
                        author = (currentCoroutineContext()[CrewRun]?.connection ?: ai.runConnection ?: ai.prefs.connection)?.model.orEmpty(),
                    )
                }
                else -> null
            }
        }
    }

    /**
     * `code_apply` (W.4e): a classifier's answer kept as a reading of its own; a target's end board into the goldfish's
     * targets and its preset into the Mapper's — Ai's, named after the package, beside the person's and never over them.
     */
    private suspend fun apply(deck: String, name: String, args: String): MetaAnswer {
        val lib = library(packageHost())
        val r = lib.ran(deck, name, args).getOrElse { return fail(it.message ?: "It did not run.") }
        if (r.p.kind == "classifier") return lib.reading(deck, name, args)
        if (r.p.kind != "target") return fail("${r.p.name} is a ${r.p.kind}: code_apply puts a target or a classifier where it belongs; code_run runs the rest.")
        val o = r.answer as? JsonObject ?: return fail("${r.p.name}'s answer is not a target.")
        val label = (ToolArgs.string(o, "name") ?: r.p.name) + " (Ai's code ${r.p.name}@${r.p.version})"
        val said = ArrayList<String>()
        val now = System.currentTimeMillis()
        o["goldfish"]?.let { all ->
            val fx = h.effects
            if (!fx.loaded) fx.reloadNow()
            val doc = fx.goldfish(deck)
            val same = doc.targets.firstOrNull { it.name.equals(label, ignoreCase = true) }
            if (same != null && same.by != EndBoard.AI) return fail("“$label” is the person's target: name the package's differently.")
            val t = runCatching { GoldfishCodec.target(same?.id .orEmpty(), label, deck, all, EndBoard.AI, now) }.getOrElse { return fail("Not kept: ${it.message}") }
            fx.putTarget(deck, t, fresh = same == null) ?: return fail(Effects.GOLDFISH_HELD)
            said += "the goldfish's targets as “$label”"
        }
        (o["mapper"] as? JsonObject)?.let { fields ->
            val m = h.mapper
            withContext(Dispatchers.Main) { m.open(deck) }?.join()
            if (m.deckId != deck || !m.loaded) return fail("The deck's boards could not be read for its Mapper preset.")
            val same = m.presets.presets.firstOrNull { it.name.equals(label, ignoreCase = true) }
            if (same != null && same.by != BoardPreset.AI) return fail("“$label” is the person's preset: name the package's differently.")
            val (query, problems) = MapperTools.query(fields, BoardPreset()) { w -> (CardWords.resolve(w, h.builder.index) as? Resolved.Found)?.card?.id?.value }
            if (problems.isNotEmpty()) return fail("Its Mapper preset does not read: " + problems.joinToString("; "))
            val made = query.copy(id = same?.id ?: "", name = label, why = "Ai's code ${r.p.name}@${r.p.version}: ${r.p.summary}".take(200))
            m.putAiPreset(made)?.join()
            if (m.presets.presets.none { it.copy(id = "") == made.copy(id = "", by = BoardPreset.AI) }) return fail(m.said ?: "The Mapper's preset could not be kept.")
            said += "the Mapper's presets as “$label”"
        }
        if (said.isEmpty()) return fail("${r.p.name}'s answer names neither a goldfish end board nor a Mapper preset.")
        return MetaAnswer("Put into ${said.joinToString(" and ")}, marked as Ai's code.", "Applied ${r.p.name}@${r.p.version}")
    }

    companion object {
        const val MOUNT = "lib/deck/"

        /**
         * The builder's deck's code library, read-only at `lib/deck/` in every world: its package files, read where the app
         * keeps them (`<data>/ai/code/<deck>/`) — never written through a world: code_propose makes a new version.
         */
        fun mount(h: NeueHolders): WorldMount = object : WorldMount {
            private val ai = File(Platform.dataDir, "ai")
            private fun deck() = h.builder.deckId
            override val prefix: String = MOUNT
            override val dir: File get() = File(ai, deck()?.let { CodePaths.dir(it) } ?: (CodePaths.FOLDER + "/none"))

            /** Only a version admitted on this device, for its exact file: what arrived and was never admitted here is not shown. */
            override fun readable(rel: String): Boolean {
                if ('/' in rel || !rel.endsWith(".json") || '@' !in rel) return false
                val d = deck() ?: return false
                val text = File(dir, rel).takeIf { it.isFile }?.readText() ?: return false
                val records = CodeTools.readAdmitted(File(ai, CodeTools.admittedPath(d)).takeIf { it.isFile }?.readText())
                return CodeTools.admittedHere(records, text) != null
            }

            override fun writable(rel: String): Boolean = false
            override fun refuse(rel: String, by: String): String = "lib/deck/ is the deck's admitted code, read-only: code_propose makes a new version."
            override fun listed(): List<String> = dir.listFiles().orEmpty().filter { it.isFile && readable(it.name) }.map { prefix + it.name }.sorted()
        }

        /**
         * Whether a `code_run` answer's package — its "code name@v #hash" line — is admitted on this device for that exact
         * file of [deck]'s library (W.4d), and its number checked a second way ([Admit.vouches]): a record that arrived from elsewhere, or a file changed by a byte, is not.
         */
        fun admittedSource(read: (String) -> String?, deck: String, content: String): Boolean {
            val code = Evidence.codeOf(content).ifEmpty { return false }
            val name = code.substringBefore('@')
            val version = code.substringAfter('@').substringBefore('#').toIntOrNull() ?: return false
            val text = read(CodePaths.version(deck, name, version)) ?: return false
            if (CodeTools.hash(text).take(12) != code.substringAfter('#')) return false
            return CodeTools.vouchesHere(CodeTools.readAdmitted(read(CodeTools.admittedPath(deck))), text)
        }

        internal fun libraryFor(h: NeueHolders, ai: AiState, host: WorldHost) = CodeLibrary(
            read = ai.files::read,
            write = ai.files::write,
            runJs = { code, millis -> sandboxed(host, code, millis) },
            phone = { h.neue.form == FormFactor.PHONE },
            now = System::currentTimeMillis,
            critic = { p, a -> ai.critique(p, a) },
        )

        /**
         * The role an `agent` package of [deck]'s library is (W.4f): its recipe read from its admitted file's answer — the
         * gates and the critic run here first if it arrived — or why not. "agent:<name>" starts it.
         */
        internal suspend fun agentRole(h: NeueHolders, ai: AiState, deck: String, role: String): Result<AgentRole> = runCatching {
            val name = role.removePrefix(AgentRecipe.PREFIX).trim()
            val r = libraryFor(h, ai, cardsAndDecks(h.world.host())).ran(deck, name, "{}", admitting = true).getOrThrow()
            require(r.p.kind == "agent") { "${r.p.name} is a ${r.p.kind}, not an agent." }
            AgentRecipe.read(r.answer).getOrThrow().role(r.p.name, r.p.summary)
        }

        /** [base] cut to cards, decks, groups and banlists: no files, games, combos, field or knowledge. */
        internal fun cardsAndDecks(base: WorldHost): WorldHost = object : WorldHost {
            override fun cardById(id: Int) = base.cardById(id)
            override fun cardNamed(name: String) = base.cardNamed(name)
            override fun search(query: String, limit: Int) = base.search(query, limit)
            override fun deck(id: String?) = base.deck(id)
            override fun decks() = base.decks()
            override fun groups(deckId: String) = base.groups(deckId)
            override fun banlists(region: Format) = base.banlists(region)
        }

        /** [deck]'s ledger made stale where a package left use (W.4d): after the review puts a manifest back. */
        internal fun restale(ai: AiState, deck: String) =
            CodeLibrary(ai.files::read, ai.files::write, { _, _ -> Admit.Ran(null, "not run") }, { false }, System::currentTimeMillis, { _, _ -> CodeCritic.Verdict(CodeCritic.closed("not asked")) })
                .restale(deck)

        /** Listing reads no cards. */
        private val NO_APP = object : WorldHost {
            override fun cardById(id: Int) = null
            override fun cardNamed(name: String) = null
            override fun search(query: String, limit: Int) = emptyList<com.kaiharimoto.mastertool.core.model.Card>()
            override fun deck(id: String?) = null
            override fun decks() = emptyList<DeckEntry>()
            override fun file(path: String): String? = null
        }

        /** [code] in the World's sandbox ([JsRuntime]: its instruction, time and memory limits, no host access). */
        fun sandboxed(host: WorldHost, code: String, millis: Long): Admit.Ran {
            val r = JsRuntime(JsRuntime.Limits(millis = millis)).run(code, "package.js", WorldApi(host), data = true)
            return Admit.Ran(r.data, if (r.ok) "" else r.err, timedOut = !r.ok && r.err.startsWith("Stopped"))
        }
    }
}

/**
 * The critic's reading of [p] (W.4c): on the run's connection, with one tool — its verdict — served by a tool server of
 * its own on a plan's app. Fails closed: no connection, Codex, an error or no verdict is a veto.
 */
internal suspend fun AiState.critique(p: CodePackage, a: Admission): CodeCritic.Verdict {
    // The calling agent's own connection (the review of 7e31419e), else the run's, else the panel's.
    val connection = currentCoroutineContext()[CrewRun]?.connection ?: runConnection ?: prefs.connection
        ?: return CodeCritic.Verdict(CodeCritic.closed("no connection is set up"))
    if (Providers.byId(connection.provider)?.wire == Wire.CODEX_CLI) return CodeCritic.Verdict(CodeCritic.closed("the critic never runs on Codex, which can run what it reads"))
    CodeCritic.tooLong(p)?.let { return CodeCritic.Verdict(CodeCritic.closed(it)) }
    var got: JsonObject? = null
    val take: suspend (Part.ToolUse) -> Part.ToolResult = { call ->
        if (call.name.removePrefix("mcp__neue__") == CodeCritic.TOOL && got == null) {
            got = call.input
            Part.ToolResult(call.id, call.name, "Noted.")
        } else Part.ToolResult(call.id, call.name, "One verdict, with ${CodeCritic.TOOL} alone.", isError = true)
    }
    val served = if (runsAsCli(connection)) ownMcp(listOf(CodeCritic.SPEC), take) ?: return CodeCritic.Verdict(CodeCritic.closed("the critic's tool could not be opened")) else null
    val model = if (served != null) newBackend(connection, served) else newBackend(connection)
    return try {
        AgentLoop(model, ToolRunner { call -> take(call) }, maxSteps = Roles.CRITIC.steps, now = System::currentTimeMillis, budget = budgetFor(connection))
            .run(TurnRequest(CodeCritic.SYSTEM, listOf(ChatTurn.user(CodeCritic.brief(p, a))), listOf(CodeCritic.SPEC), connection.model, Roles.CRITIC.effort))
            .tracedFor(this, Roles.CRITIC.name, "critic-${p.name}@${p.version}", connection).collect { e ->
                if (e is AgentEvent.Failed) error(e.message)
            }
        CodeCritic.Verdict(CodeCritic.read(got), connection.model)
    } catch (c: CancellationException) {
        throw c
    } catch (t: Throwable) {
        CodeCritic.Verdict(CodeCritic.closed(t.message ?: "the critic failed"), connection.model)
    } finally {
        closeBackend(model)
        served?.stop()
    }
}
