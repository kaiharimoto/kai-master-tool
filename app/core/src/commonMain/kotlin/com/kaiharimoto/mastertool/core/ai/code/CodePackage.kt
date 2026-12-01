package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Ai's own code for a deck (Phase W, W.4a; `docs/phases/W.md` §5.1): a JavaScript package — `function main(args, ygo)`
 * answering `{ lines, answer, claims }` — with its tests, kept **one immutable file a version** so newer-wins sync can never
 * tear a package into one device's main and another's tests. A manifest names the version in use. Only an admitted package
 * ([admitted]) is mounted; a draft never is.
 */
@Serializable
data class CodePackage(
    val name: String,
    val version: Int,
    /** instrument | evaluator | classifier | prior | target | agent */
    val kind: String,
    val summary: String,
    val main: String,
    val tests: String,
    /** A sample of the arguments `main` takes, run by the gates that need an answer to check. */
    val example: String = "{}",
    val deckPrint: String = "",
    val library: String = "",
    val admitted: Admission? = null,
    val parent: Int? = null,
    val why: String = "",
    val by: String = "ai",
    /** The model that wrote it (the review of W.4c): from the `code_propose` call's connection; empty when not known. */
    val model: String = "",
    val at: Long = 0,
) {
    companion object {
        val KINDS = setOf("instrument", "evaluator", "classifier", "prior", "target", "agent")

        /** A package's name: what `ygo.deck.<name>` and `code_run` call it — letters, digits and _, starting with a letter. */
        fun validName(n: String): Boolean = n.isNotEmpty() && n.length <= 40 && n[0].isLetter() && n.all { it.isLetterOrDigit() || it == '_' }
    }
}

/** Which version of each package is in use. */
@Serializable
data class CodeManifest(val inUse: Map<String, Int> = emptyMap())

object CodePaths {
    const val FOLDER = "code"
    fun dir(deck: String) = "$FOLDER/${AiMemory.safeId(deck)}"
    fun version(deck: String, name: String, version: Int) = "${dir(deck)}/$name@$version.json"
    fun manifest(deck: String) = "${dir(deck)}/manifest.json"
}

object CodeCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; prettyPrint = true }

    fun read(text: String?): CodePackage? = text?.let { runCatching { json.decodeFromString(CodePackage.serializer(), it) }.getOrNull() }
    fun write(p: CodePackage): String = json.encodeToString(CodePackage.serializer(), p)
    fun manifest(text: String?): CodeManifest? = if (text.isNullOrBlank()) CodeManifest() else runCatching { json.decodeFromString(CodeManifest.serializer(), text) }.getOrNull()
    fun write(m: CodeManifest): String = json.encodeToString(CodeManifest.serializer(), m)

    /**
     * Whether [p] may be written: a new version only, never over one that exists ([exists]) — a version, once written, is
     * the same everywhere for good.
     */
    fun refusal(p: CodePackage, exists: (String) -> Boolean, deck: String): String? = when {
        !CodePackage.validName(p.name) -> "A package's name is letters, digits and _, starting with a letter."
        p.kind !in CodePackage.KINDS -> "A package is one of ${CodePackage.KINDS.joinToString()}."
        exists(CodePaths.version(deck, p.name, p.version)) -> "${p.name}@${p.version} exists already: a version is never written over. Propose ${p.version + 1}."
        else -> null
    }
}
