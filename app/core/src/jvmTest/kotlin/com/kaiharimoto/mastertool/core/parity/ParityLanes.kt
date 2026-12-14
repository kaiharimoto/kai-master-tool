package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.hand.HandConstraint
import com.kaiharimoto.mastertool.core.hand.HandOdds
import com.kaiharimoto.mastertool.core.hand.HandQuery
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.update.AppVersion
import com.kaiharimoto.mastertool.core.ydk.Base45
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.sign

/**
 * The lanes of the Rust rewrite's parity fixtures (`docs/rust/R0.md`): for each, the real Kotlin code is called on
 * inputs written here, and its answers are what the Rust port is held to.
 *
 * **Every input is synthetic and is written in this file.** Nothing here reads a file, a database, a preference or
 * the network, and nothing may: the fixtures are committed to a public repository. A lane that needs a deck, a
 * card or a guide builds one from made-up values.
 *
 * A lane is added with its Rust runner (`rust/crates/neue-core/tests/parity.rs`): the Rust tests fail on a lane
 * they have no runner for.
 */
internal object ParityLanes {
    fun all(): List<ParityLane> = listOf(kotlinChars(), kotlinStrings(), kotlinIntParse(), base45(), appVersion(), handOdds(), sha256())

    // ---------------------------------------------------------------------------------------------------------
    // Kotlin's own text rules, which every port leans on. Recorded whole, not sampled, where the domain is small.
    // ---------------------------------------------------------------------------------------------------------

    /** Every UTF-16 unit for which [test] holds, as inclusive ranges. */
    private fun ranges(test: (Char) -> Boolean): JsonArray = buildJsonArray {
        var start = -1
        for (code in 0..0x10000) {
            val holds = code <= 0xffff && test(code.toChar())
            if (holds && start < 0) start = code
            if (!holds && start >= 0) {
                add(buildJsonArray { add(start); add(code - 1) })
                start = -1
            }
        }
    }

    /** Every UTF-16 unit [value] gives a digit for, as runs `[first unit, last unit, the first unit's value]`. */
    private fun digitRuns(value: (Char) -> Int?): JsonArray = buildJsonArray {
        var start = -1
        var first = 0
        for (code in 0..0x10000) {
            val v = if (code <= 0xffff) value(code.toChar()) else null
            if (start >= 0 && (v == null || v != first + (code - start))) {
                add(buildJsonArray { add(start); add(code - 1); add(first) })
                start = -1
            }
            if (start < 0 && v != null) {
                start = code
                first = v
            }
        }
    }

    private fun kotlinChars() = ParityLane(
        "kotlin-chars", "kotlin.text.Char: isWhitespace, isDigit, digitToIntOrNull; java.lang.Character.digit",
        listOf(
            ParityCase("isWhitespace", buildJsonObject { put("predicate", "isWhitespace") }, buildJsonObject { put("ranges", ranges { it.isWhitespace() }) }),
            ParityCase("isDigit", buildJsonObject { put("predicate", "isDigit") }, buildJsonObject { put("ranges", ranges { it.isDigit() }) }),
            ParityCase(
                "digitToIntOrNull", buildJsonObject { put("value", "digitToIntOrNull") },
                buildJsonObject { put("runs", digitRuns { it.digitToIntOrNull() }) },
            ),
            ParityCase(
                "Character.digit radix 10", buildJsonObject { put("value", "Character.digit") },
                buildJsonObject { put("runs", digitRuns { c -> Character.digit(c, 10).takeIf { it >= 0 } }) },
            ),
        ),
    )

    /** Text the string rules are asked about: ASCII, accents, scripts, every kind of space, and characters past U+FFFF. */
    private val texts = listOf(
        "", " ", "a", "abc", "  padded  ", "\ttab\t", "\nline\n", "\r\n", "a b", "\u00e9", "e\u0301", "\u00df", "\u0130", "\u01c5", "\u65e5\u672c\u8a9e", "\ud55c\uad6d\uc5b4",
        "\u00a0nbsp\u00a0", "\u2007figure\u2007", "\u202fnarrow\u202f", "\u3000ideographic\u3000", "\u2003em\u2003",
        "\u001cfs\u001c", "\u001dgs\u001d", "\u001ers\u001e", "\u001fus\u001f", "\u000bvt\u000b", "\u000cff\u000c",
        "\u0085nel\u0085", "\u200bzwsp\u200b", "\ufeffbom\ufeff", "\u180emvs\u180e", "\u1680ogham\u1680", "\u2028ls\u2028", "\u2029ps\u2029",
        "\u205fmmsp\u205f", "\u0000nul\u0000", "\ud83d\ude00", " \ud83d\ude00 ", "a\ud83d\ude00b", "\ud800\udc00", "\udbff\udfff",
        "\ud83d\udc68\u200d\ud83d\udc69\u200d\ud83d\udc67", "x\u0301\u0302", "\ue000", "\uffff", "\ufb01", "\uff21", "\uff11\uff12", "\u0663", "1.2.3", "v1.2.3-beta.1",
        // Nothing but space of one kind or another: what isBlank is asked. The JVM's four separators are blank and
        // U+0085 is not, where Rust says the opposite of both (the wrong-port gate found the lane did not ask).
        "\u001c", "\u001c\u001d\u001e\u001f", "\u0085", " \u0085 ", "\u00a0", "\u00a0\u2007\u202f", "\u200b", "\u180e", "\u3000\u2003\u1680", "\u2028\u2029",
        " \t\n\u000b\u000c\r ", "\ufeff", "\u205f", " \u001f ",
    )

    /** Text whose order is asked about. UTF-16 order and code point order disagree on the last few. */
    private val ordered = listOf(
        "", "a", "A", "b", "ab", "a\u0000", "aa", "e\u0301", "z", "~", "1", "10", "9", "alpha", "beta", "beta.1", "rc", "RC1",
        "\u00e9", "\ud7ff", "\ue000", "\uffff", "\ud800\udc00", "\ud83d\ude00", "\udbff\udfff", "a\ue000", "a\ud800\udc00",
    )

    private val splits = listOf("", ".", "..", "a", "a.b", "a..b", ".a", "a.", ".a.", "1.2.3", "1.2.3.", "\ud83d\ude00.x")

    private fun kotlinStrings() = ParityLane(
        "kotlin-strings", "kotlin.String: length, trim, trimStart, trimEnd, isBlank, compareTo, split(Char)",
        buildList {
            texts.forEachIndexed { i, text ->
                add(ParityCase(
                    "text ${i + 1}", buildJsonObject { put("op", "text"); put("text", text) },
                    buildJsonObject {
                        put("length", text.length)
                        put("trim", text.trim())
                        put("trimStart", text.trimStart())
                        put("trimEnd", text.trimEnd())
                        put("isBlank", text.isBlank())
                    },
                ))
            }
            ordered.forEachIndexed { i, left ->
                add(ParityCase(
                    "compare ${i + 1}",
                    buildJsonObject { put("op", "compare"); put("left", left); put("rights", buildJsonArray { ordered.forEach { add(it) } }) },
                    buildJsonObject { put("signs", buildJsonArray { ordered.forEach { add(left.compareTo(it).sign) } }) },
                ))
            }
            splits.forEachIndexed { i, text ->
                add(ParityCase(
                    "split ${i + 1}", buildJsonObject { put("op", "split"); put("text", text) },
                    buildJsonObject { put("parts", buildJsonArray { text.split('.').forEach { add(it) } }) },
                ))
            }
        },
    )

    private val numerals = listOf(
        "0", "7", "-0", "+0", "+5", "-5", "00012", "-00012", "2147483647", "2147483648", "-2147483648", "-2147483649", "+2147483647",
        "99999999999", "", "+", "-", "+-1", "--1", " 1", "1 ", "1_000", "1e3", "0x10", "1.0", "\uff11\uff12", "\u0661\u0662\u0663", "\u0967\u0968",
        "1\u0662", "\u0660", "-\u0663", "+\u0663", "\u00b2", "\u2167", "\ud835\udfce", "\uff11\uff12\uff13\uff14\uff15\uff16\uff17\uff18\uff19\uff10\uff11", "\u0e52\u0e55", "\u0f29", "\u1049",
        "\uff10\uff10\uff17", "9", "10", "0000000000000000000000001", "-0000000000000000000000001",
    )

    private fun kotlinIntParse() = ParityLane(
        "kotlin-int-parse", "kotlin.String: toInt, toIntOrNull",
        numerals.mapIndexed { i, text ->
            ParityCase(
                "numeral ${i + 1}", buildJsonObject { put("text", text) },
                buildJsonObject {
                    put("toInt", ParityJson.outcome { JsonPrimitive(text.toInt()) })
                    put("toIntOrNull", text.toIntOrNull()?.let { JsonPrimitive(it) } ?: JsonNull)
                },
            )
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // Base45 (core/ydk/Base45.kt): the deck QR code's alphabet.
    // ---------------------------------------------------------------------------------------------------------

    private fun base45(): ParityLane {
        val random = SplitMix(45)
        val bytes = buildList {
            add(ByteArray(0))
            add(byteArrayOf(0)); add(byteArrayOf(-1)); add(byteArrayOf(0, 0)); add(byteArrayOf(-1, -1)); add(byteArrayOf(0, 0, 0)); add(byteArrayOf(-1, -1, -1))
            add("AB".encodeToByteArray()); add("Hello!!".encodeToByteArray()); add("base-45".encodeToByteArray()); add("ietf!".encodeToByteArray())
            add(ByteArray(256) { it.toByte() })
            for (n in 1..24) add(random.bytes(n))
            add(random.bytes(257)); add(random.bytes(1000))
        }
        val asked = listOf(
            "A", "ABCD", "ABCDEFG", "abc", "AB c", "AB_", "AB\u00e9", "\ud83d\ude00", "A\ud83d\ude00", "GGW", ":::", "::", ":6", "U5", "%%%", "ZZZ", "000",
            "00", "0", " ", "  ", "   ", "A B", "AB\n", "\tAB", "QED8WEX0", "QED8WEX", "QED8WE", "BB8", "FGW", "EGW", "5V:", "6V:", "V5", "W5",
        )
        return ParityLane(
            "base45", "com.kaiharimoto.mastertool.core.ydk.Base45",
            buildList {
                bytes.forEachIndexed { i, b ->
                    val text = Base45.encode(b)
                    add(ParityCase("encode ${i + 1}", buildJsonObject { put("op", "encode"); put("bytes", ParityJson.hex(b)) }, buildJsonObject { put("text", text) }))
                    add(ParityCase("decode what was encoded ${i + 1}", buildJsonObject { put("op", "decode"); put("text", text) }, decoded(text)))
                }
                asked.forEachIndexed { i, text ->
                    add(ParityCase("decode ${i + 1}", buildJsonObject { put("op", "decode"); put("text", text) }, decoded(text)))
                }
            },
        )
    }

    private fun decoded(text: String) = buildJsonObject { put("bytes", Base45.decode(text)?.let { JsonPrimitive(ParityJson.hex(it)) } ?: JsonNull) }

    // ---------------------------------------------------------------------------------------------------------
    // AppVersion (core/update/AppVersion.kt): what a release tag means to the updater.
    // ---------------------------------------------------------------------------------------------------------

    private val tags = listOf(
        "v1.2.3", "1.2.3", "1.2", "1", "V2.0", "vV1.0", "Vv1.0", "vv1.0", "v", "V", "", "   ", "\t\n", "1.2.3-beta.1", "1.2.3+build", "1.2.3-beta+build",
        "1.2-", "1.2+", "1.2--x", "1.2-+", "-1.0", "+1.0", "1..2", ".1", "1.", "1.2.x.4", "1.x", "x.1", "1.2.3rc", "1.2rc.3", "01.002", "1.2.3.4.5",
        "0", "0.0.0", "10", "1.10", "1.9", "2.0", "neue-v1.2.3", "3ds-v1.0.0", "3ds", "v3ds", " 1.0 ", "\u00a01.0\u00a0", "\u001c1.0", "\u00851.0",
        "\u200b1.0", "v 1.0", "1 .0", "1. 0", "\u0663.\u0661", "\uff11.\uff12", "1.\u0662", "2147483647.0", "2147483648.0", "1.x.99999999999", "99999999999",
        "1.0-99999999999", "1.0-\u03b2", "1.0-\ud83d\ude00", "1.0-\ue000", "1.0-\ud800\udc00", "v1.2.3-RC1", "1.0.0-alpha", "1.0.0-beta", "1.0.0-rc",
        "1.2.3 ", "1.2.3\n", "v1.2.3-", "1,2", "1.2.3.", "1.0e3", "1.-2", "1.+2", "v-1", "v+1",
    )

    private val versions = listOf(
        "", "x", "0", "0.0.0", "1", "1.0", "1.0.0", "1.0.0.1", "1.2", "1.9", "1.10", "2.0", "10", "1.0-alpha", "1.0-beta", "1.0-beta.1", "1.0-rc",
        "1.0-RC", "1.0+build", "1.0-\ue000", "1.0-\ud800\udc00", "1.0-\uffff", "1.0-\ud83d\ude00", "v1.2.24", "neue-v1.2.25", "3ds-v1.0.0", "1.2-",
    )

    private val updates = listOf(
        "1.2.24" to "1.2.25", "1.2.25" to "1.2.24", "1.2.25" to "1.2.25", "v1.4.99" to "v1.5.0", "1.5.0" to "v1.5.0", "1.2" to "1.2.0", "1.2.0" to "1.2.0.1",
        "1.2.3" to "3ds-v1.0.0", "1.2.3" to "neue-v1.2.25", "" to "1.0", "1.0" to "", "x" to "y", "1.0-beta" to "1.0", "1.0" to "1.0-beta",
        "1.0-alpha" to "1.0-beta", "1.0-beta" to "1.0-alpha", "1.0" to "1.0+build", "0.0.0-dev" to "0.0.1", "1.0" to "2147483648.0", "99999999999" to "1.0",
        "1.0" to "1.x.99999999999", " 1.0 " to "\u00a01.1\u00a0", "1.0-\ue000" to "1.0-\ud800\udc00", "1.0-\ud800\udc00" to "1.0-\ue000",
    )

    private fun appVersion() = ParityLane(
        "app-version", "com.kaiharimoto.mastertool.core.update.AppVersion",
        buildList {
            tags.forEachIndexed { i, tag ->
                add(ParityCase(
                    "parse ${i + 1}", buildJsonObject { put("op", "parse"); put("raw", tag) },
                    ParityJson.outcome {
                        val v = AppVersion.parse(tag)
                        buildJsonObject {
                            put("numbers", buildJsonArray { v.numbers.forEach { add(it) } })
                            put("preRelease", v.preRelease?.let { JsonPrimitive(it) } ?: JsonNull)
                            put("raw", v.raw)
                            put("isPreRelease", v.isPreRelease)
                            put("isUnknown", v == AppVersion.UNKNOWN)
                        }
                    },
                ))
            }
            versions.forEachIndexed { i, left ->
                add(ParityCase(
                    "compare ${i + 1}",
                    buildJsonObject { put("op", "compare"); put("left", left); put("rights", buildJsonArray { versions.forEach { add(it) } }) },
                    buildJsonObject {
                        put("signs", buildJsonArray { versions.forEach { add(AppVersion.parse(left).compareTo(AppVersion.parse(it)).sign) } })
                    },
                ))
            }
            updates.forEachIndexed { i, (current, candidate) ->
                add(ParityCase(
                    "isNewer ${i + 1}", buildJsonObject { put("op", "isNewer"); put("current", current); put("candidate", candidate) },
                    ParityJson.outcome { JsonPrimitive(AppVersion.isNewer(current, candidate)) },
                ))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // HandOdds (core/hand/HandOdds.kt): exact opening-hand odds. Doubles, so the order of every sum counts.
    // ---------------------------------------------------------------------------------------------------------

    private class Odds(val name: String, val sizes: List<Pair<String, Int>>, val deck: Int, val hand: Int, val constraints: List<HandConstraint>)

    private fun c(group: String, min: Int, max: Int) = HandConstraint(group, min, max)

    private fun handOdds(): ParityLane {
        val max = Int.MAX_VALUE
        val written = listOf(
            Odds("no constraints", listOf("a" to 12), 40, 5, emptyList()),
            Odds("an empty deck", listOf("a" to 3), 0, 5, listOf(c("a", 1, 5))),
            Odds("a deck of less than nothing", listOf("a" to 3), -4, 5, listOf(c("a", 1, 5))),
            Odds("no hand, nothing asked", listOf("a" to 3), 40, 0, listOf(c("a", 0, 5))),
            Odds("no hand, one asked", listOf("a" to 3), 40, 0, listOf(c("a", 1, 5))),
            Odds("a hand of less than nothing", listOf("a" to 3), 40, -2, listOf(c("a", 0, 0))),
            Odds("a hand larger than the deck", listOf("a" to 3), 4, 9, listOf(c("a", 3, 9))),
            Odds("one starter of twelve in forty", listOf("starter" to 12), 40, 5, listOf(c("starter", 1, 5))),
            Odds("the one-of", listOf("one" to 1), 40, 5, listOf(c("one", 1, 1))),
            Odds("no bricks", listOf("brick" to 4), 40, 5, listOf(c("brick", 0, 0))),
            Odds("two bricks or more", listOf("brick" to 4), 40, 5, listOf(c("brick", 2, 5))),
            Odds("a starter and a hand trap", listOf("starter" to 12, "trap" to 9), 40, 5, listOf(c("starter", 1, 5), c("trap", 1, 5))),
            Odds("going second, six cards", listOf("starter" to 12, "trap" to 9), 40, 6, listOf(c("starter", 1, 6), c("trap", 1, 6))),
            Odds("the same group asked twice", listOf("starter" to 12), 40, 5, listOf(c("starter", 1, 5), c("starter", 0, 2))),
            Odds("the same group asked twice, impossibly", listOf("starter" to 12), 40, 5, listOf(c("starter", 3, 5), c("starter", 0, 2))),
            // The narrower one first: the second may not widen it (the wrong-port gate found the lane did not ask).
            Odds("the same group asked twice, the narrow one first", listOf("starter" to 12), 40, 5, listOf(c("starter", 0, 2), c("starter", 1, 5))),
            Odds("the same group asked three times", listOf("a" to 14), 40, 6, listOf(c("a", 0, 3), c("a", 1, 6), c("a", 0, 4))),
            Odds("the same group asked twice between two others", listOf("a" to 9, "b" to 7, "c" to 5), 40, 5,
                listOf(c("b", 0, 1), c("a", 1, 2), c("b", 0, 4), c("c", 0, 5), c("a", 0, 5))),
            Odds("a group the deck does not have, one asked", listOf("starter" to 12), 40, 5, listOf(c("missing", 1, 5))),
            Odds("a group the deck does not have, none asked", listOf("starter" to 12), 40, 5, listOf(c("missing", 0, 5), c("starter", 1, 5))),
            Odds("groups larger than the deck", listOf("a" to 30, "b" to 30), 40, 5, listOf(c("a", 1, 5), c("b", 1, 5))),
            Odds("at most less than at least", listOf("a" to 12), 40, 5, listOf(c("a", 3, 1))),
            Odds("at least less than nothing", listOf("a" to 12), 40, 5, listOf(c("a", -3, 2))),
            Odds("at most less than nothing", listOf("a" to 12), 40, 5, listOf(c("a", 0, -1))),
            Odds("a group of less than nothing", listOf("a" to -5), 40, 5, listOf(c("a", 0, 5))),
            Odds("a group of less than nothing, one asked", listOf("a" to -5), 40, 5, listOf(c("a", 1, 5))),
            Odds("the whole deck is the group", listOf("a" to 40), 40, 5, listOf(c("a", 5, 5))),
            Odds("the whole deck is the group, four asked", listOf("a" to 40), 40, 5, listOf(c("a", 0, 4))),
            Odds("sixty cards, six drawn, five groups", listOf("a" to 12, "b" to 9, "c" to 6, "d" to 3, "e" to 15), 60, 6,
                listOf(c("a", 1, 6), c("b", 0, 2), c("c", 0, 6), c("d", 0, 1), c("e", 1, 4))),
            Odds("the order of the constraints, one way", listOf("a" to 7, "b" to 11, "c" to 5), 43, 5, listOf(c("a", 0, 3), c("b", 1, 4), c("c", 0, 2))),
            Odds("the order of the constraints, the other way", listOf("a" to 7, "b" to 11, "c" to 5), 43, 5, listOf(c("c", 0, 2), c("b", 1, 4), c("a", 0, 3))),
            Odds("group sizes that overflow an Int together", listOf("a" to max, "b" to max), 60, 5, listOf(c("a", 0, 5), c("b", 0, 5))),
            Odds("a deck as large as an Int", listOf("a" to 12), max, 5, listOf(c("a", 1, 5))),
            Odds("limits as large as an Int", listOf("a" to 12), 40, 5, listOf(c("a", Int.MIN_VALUE, max))),
            Odds("a one-card deck", listOf("a" to 1), 1, 1, listOf(c("a", 1, 1))),
            Odds("a one-card deck, the other card", listOf("a" to 0), 1, 1, listOf(c("a", 1, 1))),
        )
        val random = SplitMix(20261214)
        val keys = listOf("a", "b", "c", "d", "e", "zz")
        val drawn = List(60) { i ->
            val deck = random.between(1, 60)
            val sizes = keys.take(5).filter { random.below(4) != 0 }.map { it to random.between(0, 20) }
            val constraints = List(random.between(0, 4)) { c(keys[random.below(keys.size)], random.between(-1, 4), random.between(-1, 7)) }
            Odds("drawn ${i + 1}", sizes, deck, random.between(0, 8), constraints)
        }
        return ParityLane(
            "hand-odds", "com.kaiharimoto.mastertool.core.hand.HandOdds",
            buildList {
                val rows = listOf(0, 1, 2, 3, 5, 10, 15, 30, 40, 41, 59, 60).map { n -> Triple("binomial of $n", n, -1..n + 1) } +
                    listOf(100 to 50, 1000 to 500, 2000 to 1000, 1030 to 515, max to 3, max to max - 2, -1 to 0, -5 to -5, 0 to 0)
                        .map { (n, k) -> Triple("binomial $n over $k", n, k..k) }
                for ((name, n, ks) in rows) {
                    val values = ks.map { k -> HandOdds.binomial(n, k) }
                    add(ParityCase(
                        name, buildJsonObject { put("op", "binomial"); put("n", n); put("from", ks.first); put("to", ks.last) },
                        buildJsonObject { put("values", buildJsonArray { values.forEach { add(ParityJson.double(it)) } }) },
                        note = values.joinToString(" "),
                    ))
                }
                for (o in written + drawn) {
                    val answer = runCatching { HandOdds.probability(o.sizes.toMap(), o.deck, o.hand, HandQuery(o.constraints)) }
                    add(ParityCase(
                        o.name,
                        buildJsonObject {
                            put("op", "probability")
                            put("groupSizes", buildJsonObject { o.sizes.forEach { (k, v) -> put(k, v) } })
                            put("deckSize", o.deck)
                            put("handSize", o.hand)
                            put("constraints", buildJsonArray {
                                o.constraints.forEach { add(buildJsonObject { put("groupKey", it.groupKey); put("min", it.min); put("max", it.max) }) }
                            })
                        },
                        ParityJson.outcome { ParityJson.double(answer.getOrThrow()) },
                        note = answer.getOrNull()?.toString(),
                    ))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // Sha256 (core/sync/Sha256.kt): what names a synced file's content.
    // ---------------------------------------------------------------------------------------------------------

    private fun sha256(): ParityLane {
        val random = SplitMix(256)
        val lengths = listOf(0, 1, 2, 3, 31, 32, 54, 55, 56, 57, 63, 64, 65, 111, 119, 120, 127, 128, 129, 255, 256, 1000, 4096)
        val words = listOf("", "abc", "The quick brown fox jumps over the lazy dog", "\u00e9", "e\u0301", "\u65e5\u672c\u8a9e", "\ud83d\ude00", "a\u0000b", "\uffff", "line\nline\r\n", "x".repeat(200))
        return ParityLane(
            "sha256", "com.kaiharimoto.mastertool.core.sync.Sha256",
            buildList<ParityCase> {
                lengths.forEach { n ->
                    val b = random.bytes(n)
                    add(ParityCase("bytes of length $n", buildJsonObject { put("bytes", ParityJson.hex(b)) }, buildJsonObject { put("hex", Sha256.hex(b)) }))
                }
                add(ParityCase("a million bytes of a", buildJsonObject { put("repeat", "61"); put("times", 1_000_000) },
                    buildJsonObject { put("hex", Sha256.hex(ByteArray(1_000_000) { 0x61 })) }))
                words.forEachIndexed { i, text ->
                    add(ParityCase("text ${i + 1}", buildJsonObject { put("text", text) }, buildJsonObject { put("hex", Sha256.hex(text)) }))
                }
            },
        )
    }
}
