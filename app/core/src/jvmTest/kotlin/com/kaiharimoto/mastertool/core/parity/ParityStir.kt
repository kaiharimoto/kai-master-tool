package com.kaiharimoto.mastertool.core.parity

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * Inputs nobody thought of: a lane's own texts and documents shaken by a seeded source, pieces cut, doubled, moved, joined
 * to another's or put in from the words the code looks for. For what reads other people's words: a page, a replay, a wiki.
 *
 * None is in the committed fixtures. `NEUE_PARITY_STIR=<first>-<last>` beside `NEUE_PARITY_OUT=<folder>` writes those of
 * every group, in the lanes that ask for any and no others, and a port is held to them with `cargo xtask parity --stirred`.
 */
internal object ParityStir {
    /** Which of each group a stirred run asks for, as `ParityFixturesTest` was asked; none in an ordinary one. */
    var many: IntRange? = null

    /** What `neue-parity` would refuse as somebody's e-mail address. */
    private val address = Regex("[\\p{L}\\p{N}]@[\\p{L}\\p{N}.-]*\\.\\p{L}{2}")

    /**
     * The lanes that ask for any. Left out are the cases no fixture may hold: half an emoji, what
     * reads as an address, a decimal outside a text.
     */
    fun lanes(): Sequence<ParityLane> = sequenceOf<() -> List<ParityLane>>(
        ParityLanes::exchanged, ParitySearch::lanes, { listOf(ParityBackup.lane()) }, { listOf(ParitySyncMerges.lane()) }, ParitySync::lanes, ParitySyncEngine::lanes, ParitySyncCloud::lanes, ParitySite::lanes, ParityTrain::lanes, ParityStored::lanes, ParityCrash::lanes, { listOf(ParityKeyScrub.lane()) }, { listOf(ParityDollars.lane()) },
        { ParityDuel.lanes() + ParityDuelLog.lanes() + ParityTables.light(ParityDuelVerbs.lanes().take(1)) }, { ParityEffects.lanes().filter { it.name in setOf("fx-codec", "fx-moves") } }, { ParityDuelSearch.lanes().take(4) }, { ParityMapper.lanes().filter { it.name in setOf("mapper-run", "mapper-stress", "mapper-puzzle") } }, { ParityAiSession.lanes().take(1) }, ParityAiWire::lanes, { ParityAiTrace.lanes().take(1) }, ParityAiSeminar::lanes, ParityAiLab::lanes,
        ParityAiText::lanes, ParityAiMemory::lanes, ParityAiEvidence::lanes, ParityAiCourse::lanes, ParityAiCourseStudy::lanes, ParityAiExam::lanes,
        { listOf(ParityAiRules.lane(), ParityAiLineRead.lane(), ParityAiPlaybook.lane(), ParityAiSleep.lane()) },
        { listOf(ParityAiCode.lane(), ParityAiSkills.lane(), ParityAiPredict.lane(), ParityAiProposals.lane(), ParityAiBrain.lane(), ParityAiInsight.lane()) },
        ParityGuide::lanes, ParityGuideFlow::lanes, ParityGuideExport::lanes, ParityGuideStyle::lanes, ParityGuideWriter::lanes, ParityGuideReview::lanes, ParityGuideSuggestions::lanes,
        ParityCrewEngine::lanes, ParityCrew::lanes, ParitySwarm::lanes, ParitySwarmKeep::lanes, ParityRemote::lanes,
        ParityEffectsLibrary::lanes, ParityGoldfish::kept,
        ParityPresent::lanes, ParityPresentMade::lanes, ParityProfiles::lanes, ParityPrep::lanes, ParityShootoutBench::lanes, ParityShootoutTeach::lanes, ParityTakes::lanes, { ParityTables.light(ParityDuelText.lanes()) }, ParityField::stirred, ParitySiding::stirred, ParityPrepKept::lanes, ParitySettings::stirred,
        { ParityTables.light(ParityDuelTable.lanes()) }, { ParityTables.light(ParityDuelDice.lanes()) },
        { ParityTables.light(ParityDuelAi.lanes() + ParityDuelMatch.lanes() + ParityDuelSeries.lanes() + ParityCoach.lanes()) },
        { ParityTables.light(ParityDuelNet.lanes() + ParityLounge.lanes()) },
        ParityWorldDesk::lanes, ParityWorldAvatar::lanes, ParityWorldPages::lanes, ParityWorldStudy::lanes,
        ParityAiOutside::lanes, ParityFieldWords::lanes, ParityAiServers::lanes, ParityEval::lanes,
        ParityDuelStores::lanes,
        ParityVoice::lanes, ParityLadderBook::lanes,
        ParityOperatorDesk::lanes, ParityOperator::lanes,
        ParityAiReach::lanes, ParityAnthropic::lanes,
        ParityFace::stirred, ParityChessy::stirred, ParityPetting::stirred,
    ).flatMap { it() }.map(::cleaned)

    /** A lane less the cases no fixture may hold. */
    fun cleaned(l: ParityLane) = ParityLane(l.name, l.kotlin, l.cases.filter { whole(it.input) && whole(it.expect) }.distinctBy { it.name })

    /** As many of a group as a stirred run asks for, each made from a source of its own; none in an ordinary run. */
    fun drawn(group: String, make: (SplitMix) -> String): List<String> =
        (many ?: IntRange.EMPTY).map { i -> make(SplitMix(group.hashCode() * 1_000_003L + i)) }.distinct()

    /**
     * What a source of its own makes of each number a stirred run asks for, one number in [every]; none in an ordinary run.
     * One that throws is left out: a made-up value too near a rounding to be asked for its words.
     */
    fun <T> made(group: String, every: Int = 1, make: (Int, SplitMix) -> List<T>): List<T> =
        (many ?: IntRange.EMPTY).filter { it % every == 0 }.flatMap { i -> runCatching { make(i, SplitMix(group.hashCode() * 1_000_003L + i)) }.getOrDefault(emptyList()) }

    /** [seeds] shaken, with [words] put in. */
    fun texts(group: String, seeds: List<String>, words: List<String>): List<String> = drawn(group) { shaken(it, seeds, words) }

    /** [seeds] shaken as the JSON they are, keys and values and what holds them. */
    fun documents(group: String, seeds: List<String>): List<String> = drawn(group) { document(it, seeds[it.below(seeds.size)], 1 + it.below(4)) }

    private fun halves(t: String): Boolean = t.indices.any { i -> if (t[i].isHighSurrogate()) i + 1 == t.length || !t[i + 1].isLowSurrogate() else t[i].isLowSurrogate() && (i == 0 || !t[i - 1].isHighSurrogate()) }

    private fun whole(e: JsonElement): Boolean = when (e) {
        is JsonPrimitive -> !halves(e.content) && !address.containsMatchIn(e.content) && (e.isString || e is JsonNull || e.content in listOf("true", "false") || e.content.toLongOrNull()?.toString() == e.content)
        is JsonArray -> e.all(::whole)
        is JsonObject -> e.values.all(::whole)
    }

    private fun <T> SplitMix.pick(xs: List<T>): T = xs[below(xs.size)]

    /** A place in [t] that cuts no pair of surrogates, half the time at the edge of a word. */
    private fun SplitMix.place(t: String): Int {
        var at = below(t.length + 1)
        if (below(2) == 0) while (at < t.length && (t[at].isLetterOrDigit() && (at == 0 || t[at - 1].isLetterOrDigit()))) at++
        return if (at in 1 until t.length && t[at].isLowSurrogate() && t[at - 1].isHighSurrogate()) at + 1 else at
    }

    private fun shaken(r: SplitMix, seeds: List<String>, words: List<String>): String {
        var t = r.pick(seeds)
        // A long text is cut to a window first, so that what is shaken is most of what is read.
        if (t.length > 700) { val at = r.place(t.take(t.length - 600)); t = t.substring(at, r.place(t.substring(at).take(700)) + at) }
        repeat(1 + r.below(5)) {
            val a = r.place(t)
            val b = a + r.place(t.substring(a).take(1 + r.below(24)))
            t = when (r.below(9)) {
                0 -> t.removeRange(a, b)
                1 -> { val c = r.place(t); t.substring(0, c) + t.substring(a, b) + t.substring(c) }
                2, 3, 4 -> t.substring(0, a) + r.pick(words) + t.substring(a)
                5 -> t.substring(0, a) + r.pick(words) + t.substring(b)
                6 -> { val o = r.pick(seeds).take(400); t.substring(0, a) + o.substring(r.place(o)) }
                7 -> t.substring(0, a) + (if (r.below(2) == 0) t.substring(a, b).uppercase() else t.substring(a, b).lowercase()) + t.substring(b)
                else -> t.substring(0, a) + r.pick(listOf(" ", "  ", "\n", "\n\n", "\t", "\u00a0", ".", ",", "0", "7", "12", "-", "x", "\u00e9", "\ud83c\udccf", "\u2003", "\r\n", "\"")) + t.substring(a)
            }
        }
        return if (halves(t)) t.filter { !it.isSurrogate() } else t
    }

    private val odd = listOf("null", "true", "false", "\"\"", "\" \"", "\"x\"", "0", "-1", "1", "1.5", "2147483647", "2147483648", "-99999999999", "\"7\"", "\" 8 \"", "\"1.5\"", "\"1e3\"", "\"true\"", "[]", "{}", "[1]", "{\"x\":1}").map(Json::parseToJsonElement)

    /**
     * [text], when it is JSON, changed in [times] places; as it is when it is none. No text is made to begin with a
     * quote mark: kotlinx runs past the end of `"7` where a number is asked for, and the port says it is no number.
     */
    fun document(r: SplitMix, text: String, times: Int, words: List<String> = listOf(" ", "\n", "2", "a card", "from hand")): String {
        var e = runCatching { Json.parseToJsonElement(text) }.getOrNull()?.takeIf { it is JsonObject || it is JsonArray } ?: return text
        repeat(times) {
            val places = ArrayList<List<Any>>().also { places(e, emptyList(), it) }
            if (places.isEmpty()) return e.toString()
            val at = r.pick(places)
            e = when (r.below(8)) {
                0 -> edit(e, at) { null }
                1, 2 -> { val other = r.pick(places); val v = find(e, other); edit(e, at) { v } }
                3 -> { val v = r.pick(odd); edit(e, at) { v } }
                4 -> edit(e, at) { v -> if (v is JsonPrimitive && v.isString) JsonPrimitive(shaken(r, listOf(v.content), words).trimStart('"')) else v }
                5, 6 -> edit(e, at.dropLast(1)) { v ->
                    if (v !is JsonArray) v else { val i = at.last() as Int; val j = r.below(v.size); val moved = v.toMutableList(); if (r.below(2) == 0) moved.add(j, v[i]) else moved.add(j, moved.removeAt(i)); JsonArray(moved) }
                }
                else -> { val key = r.pick(places.filter { it.last() is String }.ifEmpty { listOf(listOf("x")) }).last() as String; edit(e, at.dropLast(1)) { v -> if (v !is JsonObject) v else JsonObject(v.entries.associate { (k, x) -> (if (k == at.last()) key else k) to x }) } }
            } ?: JsonNull
        }
        return e.toString()
    }

    /**
     * [text], JSON, as carelessly written as it may be and still read: about one text in twelve blank, empty or with white
     * space round it, and one list in twelve empty or with an item twice. The keys in [kept] keep theirs.
     */
    fun loosened(r: SplitMix, text: String, kept: Set<String>): String {
        fun loose(key: String, e: JsonElement): JsonElement = when (e) {
            is JsonObject -> JsonObject(e.entries.associate { (k, v) -> k to loose(k, v) })
            is JsonArray -> JsonArray(e.map { loose(key, it) }.let { xs -> if (r.below(12) > 0 || key in kept) xs else if (xs.isEmpty() || r.below(3) == 0) emptyList() else xs + r.pick(xs) })
            is JsonPrimitive -> if (!e.isString || key in kept || r.below(12) > 0) e else JsonPrimitive(r.pick(listOf(" ", " ", "", " ${e.content} ", "${e.content}\n", e.content.uppercase())))
        }
        return loose("", (runCatching { Json.parseToJsonElement(text) }.getOrNull() ?: return text)).toString()
    }

    private fun places(e: JsonElement, at: List<Any>, out: MutableList<List<Any>>) {
        if (at.isNotEmpty()) out += at
        when (e) {
            is JsonObject -> e.forEach { (k, v) -> places(v, at + k, out) }
            is JsonArray -> e.forEachIndexed { i, v -> places(v, at + i, out) }
            else -> Unit
        }
    }

    private fun find(e: JsonElement, at: List<Any>): JsonElement = at.fold(e) { x, k -> if (x is JsonObject) x.getValue(k as String) else (x as JsonArray)[k as Int] }

    private fun edit(e: JsonElement, at: List<Any>, change: (JsonElement) -> JsonElement?): JsonElement? {
        if (at.isEmpty()) return change(e)
        fun inner(v: JsonElement) = edit(v, at.drop(1), change)
        return when (e) {
            is JsonObject -> JsonObject(LinkedHashMap<String, JsonElement>().also { m -> e.forEach { (k, v) -> val now = if (k == at[0]) inner(v) else v; if (now != null) m[k] = now } })
            is JsonArray -> JsonArray(e.mapIndexedNotNull { i, v -> if (i == at[0]) inner(v) else v })
            else -> e
        }
    }
}
