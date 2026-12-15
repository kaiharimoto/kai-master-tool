package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.web.HtmlText
import com.kaiharimoto.mastertool.core.hand.HandConstraint
import com.kaiharimoto.mastertool.core.hand.HandOdds
import com.kaiharimoto.mastertool.core.hand.HandQuery
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.update.AppVersion
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.SidingMarks
import com.kaiharimoto.mastertool.core.siding.SidingMath
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.deck.BanSource
import com.kaiharimoto.mastertool.core.search.TextMatching
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.deck.DeckValidation
import com.kaiharimoto.mastertool.core.deck.GenesysRules
import com.kaiharimoto.mastertool.core.deck.Legality
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.remote.CardDto
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.ydk.Base45
import com.kaiharimoto.mastertool.core.ydk.DeckCodes
import com.kaiharimoto.mastertool.core.ydk.DeckQr
import com.kaiharimoto.mastertool.core.ydk.DeckQrGrid
import com.kaiharimoto.mastertool.core.ydk.DeckQrParts
import com.kaiharimoto.mastertool.core.ydk.DeckRead
import com.kaiharimoto.mastertool.core.ydk.DeckText
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.mastertool.core.ydk.Zlib
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkeCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.core.web.WebCodec
import com.kaiharimoto.mastertool.core.web.WebFile as Web
import com.kaiharimoto.mastertool.core.web.WebFileDeck
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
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
 * A lane is added with its Rust runner (`rust/crates/neue-lanes/src/runners.rs`): the Rust tests fail on a lane
 * they have no runner for, and on a ported function no runner calls.
 */
internal object ParityLanes {
    fun all(): List<ParityLane> = listOf(kotlinChars(), kotlinStrings(), kotlinIntParse(), base45(), appVersion(), handOdds(), sha256(), kotlinNumbers(), kotlinxJson(), ydk(), ydke(), deckText(), cards(), deckGroups(), cardIdentity(), legality(), webs(), siding(), deckQr(), deckRules(), textMatching(), htmlText())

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

    /** Every UTF-16 unit [map] changes, as pairs `[unit, what it maps to]`. */
    private fun changes(map: (Char) -> Char): JsonArray = buildJsonArray {
        for (code in 0..0xffff) {
            val mapped = map(code.toChar()).code
            if (mapped != code) add(buildJsonArray { add(code); add(mapped) })
        }
    }

    /** Every code point [test] holds for, as inclusive ranges. */
    private fun codePointRanges(test: (Int) -> Boolean): JsonArray = buildJsonArray {
        var start = -1
        for (code in 0..0x110000) {
            val holds = code <= 0x10ffff && test(code)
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
        "kotlin-chars",
        "kotlin.text.Char: isWhitespace, isDigit, isLetterOrDigit, digitToIntOrNull, lowercaseChar, uppercaseChar; " +
            "java.lang.Character.digit, getType",
        listOf(
            ParityCase("isWhitespace", buildJsonObject { put("predicate", "isWhitespace") }, buildJsonObject { put("ranges", ranges { it.isWhitespace() }) }),
            ParityCase("isDigit", buildJsonObject { put("predicate", "isDigit") }, buildJsonObject { put("ranges", ranges { it.isDigit() }) }),
            ParityCase(
                "isLetterOrDigit", buildJsonObject { put("predicate", "isLetterOrDigit") },
                buildJsonObject { put("ranges", ranges { it.isLetterOrDigit() }) },
            ),
            ParityCase("lowercaseChar", buildJsonObject { put("mapping", "lowercaseChar") }, buildJsonObject { put("changes", changes { it.lowercaseChar() }) }),
            ParityCase("uppercaseChar", buildJsonObject { put("mapping", "uppercaseChar") }, buildJsonObject { put("changes", changes { it.uppercaseChar() }) }),
            // The marks a regex's word boundary looks through (java.util.regex.Pattern's Bound), over every code point.
            ParityCase(
                "NON_SPACING_MARK", buildJsonObject { put("codePoints", "NON_SPACING_MARK") },
                buildJsonObject { put("ranges", codePointRanges { Character.getType(it) == Character.NON_SPACING_MARK.toInt() }) },
            ),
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
        // Characters past U+FFFF whose low sixteen bits are a space's, which a cast to one unit would trim.
        "\ud808\udc00", "\ud808\udc00x\ud808\udc00", " \ud808\udc09 ", "\ud800\udc09", "\ud800\udc20x", "\ud800\udca0", "\ud805\ude80", "\ud808\udc5f", "\ud80c\udc00", "\ud808\udc28",
    )

    /** Text whose order is asked about. UTF-16 order and code point order disagree on the last few. */
    private val ordered = listOf(
        "", "a", "A", "b", "ab", "a\u0000", "aa", "e\u0301", "z", "~", "1", "10", "9", "alpha", "beta", "beta.1", "rc", "RC1",
        "\u00e9", "\ud7ff", "\ue000", "\uffff", "\ud800\udc00", "\ud83d\ude00", "\udbff\udfff", "a\ue000", "a\ud800\udc00",
        // Two characters past U+FFFF that share their first unit, and two texts of one length in bytes that UTF-16 and code points order differently.
        "\ud83d\ude01", "\ue000x", "\ud800\udc01",
    )

    /** Every unit the JVM calls whitespace, alone and at both ends of a word, so trimming is asked about each one. */
    private val spaces = (0..0xffff).map { it.toChar() }.filter { it.isWhitespace() }.flatMap { listOf(it.toString(), it.toString() + "x" + it) }

    private val splits = listOf("", ".", "..", "a", "a.b", "a..b", ".a", "a.", ".a.", "1.2.3", "1.2.3.", "\ud83d\ude00.x")

    private fun kotlinStrings() = ParityLane(
        "kotlin-strings", "kotlin.String: length, trim, trimStart, trimEnd, isBlank, compareTo, split(Char)",
        buildList {
            (texts + spaces).forEachIndexed { i, text ->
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
        // Past a Long (a sum kept in 64 bits wraps to a small number), signs that are not ASCII, and characters past U+FFFF whose low bits are a digit's.
        "18446744073709551617", "18446744073709551616", "-18446744073709551617", "9223372036854775808", "99999999999999999999", "4294967297",
        "\u22125", "\uff0d5", "\uff0b5", "\ud800\udc37", "1\ud800\udc30", "\ud801\udca5",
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

    private val decimals = listOf(
        "1.0", "1e2", "1E+2", "1e-7", ".5", "5.", "-.5", "+1.5", "1.2.3", "NaN", "-NaN", "+NaN", "Infinity", "-Infinity", "+Infinity",
        "infinity", "nan", "1.0f", "1.0F", "1d", "1D", "1e", "e1", "0x1p3", "0X1.8P1", "0x1.8", "0x.8p1", "0x1P-1074", "1_0", " 1.5", "1.5 ",
        "\t1.5", "\u00001.5", "1.5\u001f", "1e400", "-1e400", "1e-400", "4.9e-324", "2.4703282292062327e-324", "2.4703282292062328e-324",
        "1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308", "0.1", "123456789012345678901234567890", "-0.0",
        "1e+", "1e-", "\u0661.\u0665", "1.5e\u0662", "0.30000000000000004", "9007199254740993", "1.00000000000000011102230246251565404236316680908203125",
        "18446744073709551615", "-9223372036854775808", "-9223372036854775809", "1E0", "1e01", "00.5", "+", "-", ".", "e", "1..5",
        // Exactly halfway between two doubles, normal and below the normal range: ties go to the even one.
        "0x1.00000000000008p0", "0x1.00000000000018p0", "0x1.000000000000081p0", "0x1.8p-1074", "0x1p-1075", "0x1.0000000000001p-1075", "0x1.fffffffffffff8p1023",
    )

    private fun printedDoubles(): List<Double> {
        val random = SplitMix(1952)
        return listOf(
            0.0, -0.0, 1.0, -1.0, 100.0, 1e-3, 9.99e-4, 1e7, 9999999.0, 9999999.999, 12345678.9, 0.1, 1.0 / 3, 2.0 / 3, 123.456, 1e21, 1e-7,
            Double.MIN_VALUE, Double.MAX_VALUE, java.lang.Double.MIN_NORMAL, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY,
            9.223372036854775807E18, 1.8446744073709552E19, 2e-3, 0.001, 1000000.0, 4.35, 0.3, 2.0E-3, 1.0E-5, 5e-324, 1.0E23, 8.41E21, 5.0E-324,
        ) + List(160) { Double.fromBits(random.next()) } + List(40) { (random.next() ushr 11).toDouble() / (1L shl (random.below(60))) }
    }

    private fun kotlinNumbers(): ParityLane {
        val texts = numerals + decimals
        return ParityLane(
            "kotlin-numbers", "kotlin.String: toLongOrNull, toULongOrNull, toDoubleOrNull; java.lang.Double.toString",
            buildList {
                texts.forEachIndexed { i, text ->
                    add(ParityCase(
                        "text ${i + 1}", buildJsonObject { put("op", "parse"); put("text", text) },
                        buildJsonObject {
                            put("toLongOrNull", text.toLongOrNull()?.let { JsonPrimitive(it) } ?: JsonNull)
                            // As text: a ULong past a Long is no number every JSON reader keeps.
                            put("toULongOrNull", text.toULongOrNull()?.let { JsonPrimitive(it.toString()) } ?: JsonNull)
                            put("toDoubleOrNull", text.toDoubleOrNull()?.let { ParityJson.double(it) } ?: JsonNull)
                        },
                    ))
                }
                printedDoubles().forEachIndexed { i, d ->
                    add(ParityCase(
                        "printed ${i + 1}", buildJsonObject { put("op", "toString"); put("double", ParityJson.double(d)) },
                        buildJsonObject { put("text", d.toString()) }, note = null,
                    ))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // kotlinx.serialization's JSON tree as the deck file reads it (`YdkCodec`'s configuration): what a payload the app
    // does not own parses to, and how it is written back. Numbers keep their text and keys their first place.
    // ---------------------------------------------------------------------------------------------------------

    private val lenient = Json {
        ignoreUnknownKeys = true
        isLenient = true
    }

    private val jsonTexts = listOf(
        "{}", "[]", "{\"a\":1}", " { \"a\" : 1 , \"b\" : [ 1 , 2 ] } ", "{\"a\":{\"b\":{\"c\":[]}}}", "\n\t{\"a\":\r\n1}\n",
        // Numbers keep their text, whatever it is.
        "{\"n\":1.0}", "{\"n\":1e2}", "{\"n\":-0}", "{\"n\":1E+2}", "{\"n\":00}", "{\"n\":1.2.3}", "{\"n\":.5}", "{\"n\":+1}", "{\"n\":0x10}",
        "{\"n\":18446744073709551617}", "{\"n\":18446744073709551615}", "{\"n\":9223372036854775808}", "{\"n\":-9223372036854775809}", "{\"n\":1.0f}", "{\"n\":0x1p3}", "[\u0661,\uff11]", "{\"n\":1e400}", "{\"n\":-}", "{\"n\":1e}", "{\"n\":Infinity}", "{\"n\":NaN}", "[1.50,2.000,-0.0,1e-7]",
        // Literals and unquoted text.
        "{\"b\":true}", "{\"b\":false}", "{\"b\":TRUE}", "{\"b\":null}", "{\"b\":Null}", "{\"b\":nul}", "{\"s\":abc}", "{abc:1}", "{\"s\":'x'}",
        "{'k':1}", "{\"s\":a b}", "{\"s\":a-b.c}", "[true,null,false]", "[null]", "{\"a\":null,\"b\":[null,{}]}",
        // Strings and their escapes.
        "{\"s\":\"a\\\"b\"}", "{\"s\":\"\\u00e9\"}", "{\"s\":\"\\u00E9\"}", "{\"s\":\"\u00e9\"}", "{\"s\":\"\\/\"}", "{\"s\":\"\\b\\f\\n\\r\\t\"}",
        "{\"s\":\"\\u0001\\u001f\\u007f\\u0080\"}", "{\"s\":\"\\x\"}", "{\"s\":\"\\u12\"}", "{\"s\":\"\\uZZZZ\"}", "{\"s\":\"a\tb\"}", "{\"s\":\"a\nb\"}",
        "{\"s\":\"\\ud83d\\ude00\"}", "{\"s\":\"\ud83d\ude00\"}", "{\"s\":\"\\\\\"}", "{\"s\":\"\u2028\u2029\"}", "{\"s\":\"\u0000\"}", "{\"s\":\"unclosed}",
        "{\"s\":\"\"}", "{\"\":1}", "{\"a\\nb\":1}",
        // Keys given twice keep the first one's place and the last one's value.
        "{\"a\":1,\"a\":2}", "{\"a\":1,\"b\":2,\"a\":3}", "{\"a\":{\"x\":1},\"a\":[2]}",
        // Around and between the values.
        "{\"a\":1}\n", "\u00a0{\"a\":1}", "{\"a\":1} x", "{\"a\":1}{}", "{\"a\":1,}", "[1,]", "{,}", "[,]", "{\"a\" 1}", "{\"a\":1 \"b\":2}",
        "", "   ", "\"text\"", "1", "null", "[", "{", "{\"a\":[1,2}", "{\"a\":1}//x", "/*c*/{}", "{\"a\":1]", "[1}", "{\"a\"}", "{\"a\":}", "{:1}",
        "\ufeff{}", "{\"a\":1\u0001}", "\u0001{}", "{\"s\":a\u0001}", "[~,\u007f]", "{\"a\":1\u007f}", "{\"a\":[[[[[[[[[[1]]]]]]]]]]}",
    )

    private fun kotlinxJson() = ParityLane(
        "kotlinx-json", "kotlinx.serialization.json.Json { ignoreUnknownKeys; isLenient }: parseToJsonElement, encodeToString",
        jsonTexts.mapIndexed { i, text ->
            ParityCase(
                "text ${i + 1}", buildJsonObject { put("text", text) },
                ParityJson.outcome {
                    val element = lenient.parseToJsonElement(text)
                    buildJsonObject {
                        put("written", lenient.encodeToString(JsonElement.serializer(), element))
                        put("object", element is JsonObject)
                    }
                },
            )
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // YdkCodec (core/ydk/YdkCodec.kt): `.ydk` and `.ydkx`, read permissively and written in YGOPro's order.
    // ---------------------------------------------------------------------------------------------------------

    private val ydkTexts = listOf(
        "#created by Someone\n#main\n89631139\n89631139\n46986414\n#extra\n44508094\n!side\n14558127\n",
        "#main\r\n1\r\n2\r\n#extra\r\n3\r\n!side\r\n4\r\n", "\ufeff#main\n10\n", "10\n20\n30\n", "", "\n\n\n", "\r", "#main", "!main\n1\n!extra\n2\n#side\n3\n",
        "#Main\n1\n#EXTRA\n2\n!Side\n3\n", "# main \n1\n!  extra\n2\n", "#side\n1\n#extra\n2\n#main\n3\n", "#main\n1\n#main\n2\n#extra\n3\n#extra\n4\n",
        "#created by Someone Else\n", "#Created By Someone\n", "#CREATED BY x\n", "#created by\n", "#created by   \n", "#created byX\n", "!created by y\n",
        "#created by first\n#created by second\n", "#a comment\n#another one\n1\n", "#\n!\n1\n",
        "abc\n12a\n-1\n+1\n1.0\n 7 \n\t8\t\n\u00a09\u00a0\n2147483647\n2147483648\n0\n000\n", "\uff11\uff12\n\u0661\u0662\n\u00b2\n\u2167\n",
        "x".repeat(80) + "\n", "a line with \"quotes\" and \\backslashes\\\n", "\u0085123\u0085\n", "\u001c42\u001f\n",
        "\ud83d\ude00" + "x".repeat(70) + "\n", "x".repeat(58) + "\ud83d\ude00y\n", "#main\n1\n#ydkx-extended\n{\"groups\":{\"version\":1},\"notes\":\"n\",\"n\":1e2}\n",
        "#main\n1\n#ydkx-extended\n{\n  \"a\": [1, 2],\n  \"b\": {\"c\": true}\n}\n#extra\n5\n",
        "#main\n1\n#ydkx-extended\n[1,2]\n", "#main\n1\n#ydkx-extended\nnot json\n", "#main\n1\n#ydkx-extended\n", "#main\n1\n#ydkx-extended\n   \n\n",
        "#main\n1\n#ydkx-extended\n{abc: def, \"x\": 0x10}\n", "#main\n1\n#YDKX-EXTENDED\n{\"a\":1}\n", "#main\n1\n!ydkx-extended\n{\"a\":1}\n",
        "#main\n1\n#yd\u212ax-extended\n{\"a\":1}\n", "#main\n1\n#ydkx-extended {\"a\":1}\n", "#main\n1\n#ydkx-extended\n{\"a\":1}\n{\"b\":2}\n",
        "#main\n1\n#ydkx-extended\n{\"n\":NaN}\n", "#main\n1\n#ydkx-extended\n{\"a\":1,\"a\":2}\n", "#main\n1\n#ydkx-extended\n\u00a0{\"a\":1}\u00a0\n",
        "#extra\n#main\n1\n2\n#side\n", "  #main  \n  1  \n", "#mainx\n1\n", "#\u0130main\n1\n", "!side\n1\n#main\n2\n",
    )

    private fun deckJson(deck: Deck) = buildJsonObject {
        put("main", buildJsonArray { deck.main.forEach { add(it.value) } })
        put("extra", buildJsonArray { deck.extra.forEach { add(it.value) } })
        put("side", buildJsonArray { deck.side.forEach { add(it.value) } })
    }

    private fun ydk(): ParityLane = ParityLane(
        "ydk", "com.kaiharimoto.mastertool.core.ydk.YdkCodec: parse, write",
        buildList {
            ydkTexts.forEachIndexed { i, text ->
                val read = YdkCodec.parse(text)
                add(ParityCase(
                    "parse ${i + 1}", buildJsonObject { put("op", "parse"); put("text", text) },
                    buildJsonObject {
                        put("deck", deckJson(read.document.deck))
                        put("createdBy", read.document.createdBy?.let { JsonPrimitive(it) } ?: JsonNull)
                        put("isYdkx", read.document.isYdkx)
                        put("warnings", buildJsonArray { read.warnings.forEach { add(it) } })
                        put("written", ParityJson.outcome { JsonPrimitive(YdkCodec.write(read.document)) })
                    },
                ))
            }
            val decks = listOf(
                Deck(), Deck(main = listOf(CardId(1), CardId(1), CardId(2))), Deck(extra = listOf(CardId(3)), side = listOf(CardId(4), CardId(0), CardId(-5))),
                Deck(main = listOf(CardId(Int.MAX_VALUE), CardId(Int.MIN_VALUE))),
            )
            val makers = listOf(null, "", " ", "\u00a0", "\u0085", "Someone", "two\nlines", " padded ")
            decks.forEachIndexed { d, deck ->
                makers.forEachIndexed { m, by ->
                    add(ParityCase(
                        "write ${d + 1}.${m + 1}", buildJsonObject { put("op", "write"); put("deck", deckJson(deck)); put("createdBy", by?.let { JsonPrimitive(it) } ?: JsonNull) },
                        buildJsonObject { put("written", YdkCodec.write(deck, by)) },
                    ))
                }
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // YdkeCodec and DeckText (core/ydk/DeckExports.kt): the deck as a ydke:// code and as a list a person reads.
    // ---------------------------------------------------------------------------------------------------------

    private val ydkeDecks = listOf(
        Deck(), Deck(main = listOf(CardId(89631139), CardId(89631139), CardId(46986414)), extra = listOf(CardId(44508094)), side = listOf(CardId(14558127))),
        Deck(main = listOf(CardId(1))), Deck(extra = listOf(CardId(255), CardId(256), CardId(65535), CardId(65536))), Deck(side = listOf(CardId(Int.MAX_VALUE), CardId(-1), CardId(Int.MIN_VALUE), CardId(0))),
        Deck(main = List(60) { CardId(10000000 + it * 7919) }, extra = List(15) { CardId(90000000 - it) }, side = List(15) { CardId(it + 1) }),
    )

    private val ydkeCodes = listOf(
        "", "ydke://", "ydke://!!", "ydke://!!!", "ydke://!!!!", "YDKE://!!!", "  ydke://!!!  ", "\u00a0ydke://!!!\u00a0", "ydke:/!!!", "x ydke://!!!",
        "ydke://AQAAAA==!!!", "ydke://AQAAAA!!!", "ydke://AQAAAA=!!!", "ydke://AQAA!!!", "ydke://AQAAAAI=!!!", "ydke://AQAAAA==!AgAAAA==!AwAAAA==!",
        "ydke://AQAAAA==!AgAAAA==!AwAAAA==", "ydke://AQAAAA==!AgAAAA==", "ydke://AQAAAA==!AgAAAA==!AwAAAA==!BAAAAA==!", "ydke://AQAAAA==!AgAAAA==!AwAAAA==!garbage",
        "ydke://AQ AAAA==!!!", "ydke://AQAAAA==\n!!!", "ydke://-_-_AAAA!!!", "ydke://AQAAAA==AQAAAA==!!!", "ydke://=AAAAAA!!!", "ydke://AQAAAB==!!!",
        "ydke://AR==!!!", "ydke://AQAAAA==!!!\n", "ydke://@@@@!!!", "ydke://AAAAAAAA!!!", "ydke://////////!!!", "ydke://AQAAAA==,!!!",
    )

    private fun ydke(): ParityLane = ParityLane(
        "ydke", "com.kaiharimoto.mastertool.core.ydk.YdkeCodec: encode, decode",
        buildList {
            ydkeDecks.forEachIndexed { i, deck ->
                val code = YdkeCodec.encode(deck)
                add(ParityCase("encode ${i + 1}", buildJsonObject { put("op", "encode"); put("deck", deckJson(deck)) }, buildJsonObject { put("code", code) }))
                add(ParityCase("decode what was encoded ${i + 1}", buildJsonObject { put("op", "decode"); put("code", code) }, decodedYdke(code)))
            }
            ydkeCodes.forEachIndexed { i, code ->
                add(ParityCase("decode ${i + 1}", buildJsonObject { put("op", "decode"); put("code", code) }, decodedYdke(code)))
            }
        },
    )

    private fun decodedYdke(code: String) = buildJsonObject { put("deck", YdkeCodec.decode(code)?.let { deckJson(it) } ?: JsonNull) }

    /** Made-up names for a few passcodes; the rest are unknown to the pool and written by number. */
    private val names = mapOf(1 to "One", 2 to "Two & Three", 3 to "\u00c9clair", 89631139 to "A Dragon", 0 to "", -1 to "  ")

    private fun deckText(): ParityLane = ParityLane(
        "deck-text", "com.kaiharimoto.mastertool.core.ydk.DeckText.write",
        (ydkeDecks + listOf(
            Deck(main = listOf(CardId(2), CardId(1), CardId(2), CardId(3), CardId(1), CardId(2))), Deck(extra = listOf(CardId(1)), side = listOf(CardId(1))),
            Deck(main = listOf(CardId(0), CardId(-1), CardId(7))), Deck(side = listOf(CardId(5), CardId(5), CardId(5), CardId(5))),
        )).mapIndexed { i, deck ->
            ParityCase(
                "deck ${i + 1}", buildJsonObject {
                    put("deck", deckJson(deck))
                    put("names", buildJsonObject { names.forEach { (id, name) -> put(id.toString(), name) } })
                },
                buildJsonObject { put("text", DeckText.write(deck) { names[it.value] }) },
            )
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // A card from YGOPRODeck's v7 API (core/remote/CardDto.kt), read with the configuration the pool is read with.
    // ---------------------------------------------------------------------------------------------------------

    private val cardTexts = listOf(
        "{\"id\":10000001,\"name\":\"Test Dragon\",\"type\":\"Effect Monster\",\"frameType\":\"effect\",\"desc\":\"Text.\",\"race\":\"Dragon\",\"attribute\":\"DARK\",\"atk\":2500,\"def\":2000,\"level\":7,\"archetype\":\"Test\",\"card_images\":[{\"id\":10000001,\"image_url\":\"u1\",\"image_url_small\":\"s1\"},{\"id\":10000002,\"image_url\":\"u2\"}],\"banlist_info\":{\"ban_tcg\":\"Limited\",\"ban_ocg\":\"Semi-Limited\"},\"misc_info\":[{\"formats\":[\"TCG\",\"OCG\",\" Master Duel \",\"\"],\"tcg_date\":\"2020-01-01\",\"ocg_date\":\"2019-12-01\",\"konami_id\":12345,\"genesys_points\":3,\"views\":5}]}",
        "{\"id\":2,\"name\":\"X\",\"type\":\"XYZ Monster\",\"frameType\":\"\",\"level\":4}",
        "{\"id\":3,\"name\":\"L\",\"type\":\"Link Monster\",\"frameType\":\"link\",\"atk\":1000,\"linkval\":2,\"linkmarkers\":[\"Top\",\"Bottom\"]}",
        "{\"id\":4,\"name\":\"P\",\"type\":\"Pendulum Effect Fusion Monster\",\"frameType\":\"fusion_pendulum\",\"scale\":4}",
        "{\"id\":5,\"name\":\"S\",\"type\":\"Spell Card\",\"frameType\":\"spell\",\"race\":\"Quick-Play\"}",
        "{\"id\":6,\"name\":\"T\",\"type\":\"Trap Card\",\"frameType\":\"trap\",\"race\":\"Counter\"}",
        "{\"id\":7,\"name\":\"Tok\",\"type\":\"Token\",\"frameType\":\"token\"}",
        "{\"id\":8,\"name\":\"Sk\",\"type\":\"Skill Card\",\"frameType\":\"skill\"}",
        "{\"id\":9,\"name\":\"M\"}",
        "{\"id\":9}",
        "{\"name\":\"No id\"}",
        "[]",
        "\"card\"",
        "{}",
        "{\"id\":10,\"name\":\"N\",\"type\":null,\"frameType\":null,\"desc\":null,\"race\":null,\"attribute\":null,\"atk\":null,\"linkmarkers\":null,\"card_images\":null,\"banlist_info\":null,\"misc_info\":null}",
        "{\"id\":11,\"name\":\"A\",\"attribute\":\"light\"}",
        "{\"id\":12,\"name\":\"A\",\"attribute\":\" Wind \"}",
        "{\"id\":13,\"name\":\"A\",\"attribute\":\"LAUGH\"}",
        "{\"id\":14,\"name\":\"A\",\"attribute\":\"divine\"}",
        "{\"id\":15,\"name\":\"B\",\"banlist_info\":{\"ban_tcg\":\"Banned\",\"ban_ocg\":\"Forbidden\"}}",
        "{\"id\":16,\"name\":\"B\",\"banlist_info\":{\"ban_tcg\":\"semi limited\",\"ban_ocg\":\"UNLIMITED\"}}",
        "{\"id\":17,\"name\":\"B\",\"banlist_info\":{\"ban_tcg\":\"\",\"ban_ocg\":null}}",
        "{\"id\":18,\"name\":\"B\",\"banlist_info\":{\"ban_tcg\":\" Limited \"}}",
        "{\"id\":19,\"name\":\"Q\",\"atk\":\"2500\"}",
        "{\"id\":20,\"name\":\"Q\",\"atk\":2500.0}",
        "{\"id\":\"21\",\"name\":\"Q\"}",
        "{\"id\":22,\"name\":123}",
        "{\"id\":23,\"name\":true}",
        "{\"id\":24,\"name\":\"I\",\"card_images\":[{\"id\":24},{\"id\":25},{\"id\":24},{\"id\":26}]}",
        "{\"id\":27,\"name\":\"I\",\"card_images\":[]}",
        "{\"id\":28,\"name\":\"I\",\"card_images\":[{\"id\":29,\"image_url\":\"x\"}]}",
        "{\"id\":30,\"name\":\"Misc\",\"misc_info\":[{\"tcg_date\":\"\",\"ocg_date\":\"  \",\"formats\":[\"TCG\"]},{\"tcg_date\":\"2021-02-03\",\"ocg_date\":\"2020-02-03\",\"konami_id\":7,\"formats\":[\"OCG\",\"TCG\"]}]}",
        "{\"id\":31,\"name\":\"Misc\",\"misc_info\":[{\"formats\":null,\"konami_id\":null,\"genesys_points\":null}]}",
        "{\"id\":32,\"name\":\"Misc\",\"misc_info\":[]}",
        "{\"id\":33,\"name\":\"U\",\"unknown\":{\"deep\":[1,2,{\"x\":null}]},\"card_sets\":[{\"set_name\":\"s\"}]}",
        "{\"id\":34,\"name\":\"first\",\"name\":\"second\"}",
        "{\"id\":35,\"name\":\"Neg\",\"atk\":-1,\"def\":-1}",
        "{\"id\":36,\"name\":\"Big\",\"atk\":3000000000}",
        "{\"id\":37,\"name\":\"F\",\"type\":\"Effect Monster\",\"frameType\":\"  \"}",
        "{\"id\":38,\"name\":\"C\",\"type\":\"Spell Monster\"}",
        "{\"id\":39,\"name\":\"C\",\"type\":\"Trap Monster\"}",
        "{\"id\":40,\"name\":\"C\",\"type\":\"monster token\"}",
        "{\"id\":41,\"name\":\"E\",\"frameType\":\"synchro_pendulum\"}",
        "{\"id\":42,\"name\":\"E\",\"frameType\":\"xyz_pendulum\"}",
        "{\"id\":43,\"name\":\"E\",\"frameType\":\"LINK\"}",
        "{\"id\":44,\"name\":\"E\",\"frameType\":\"Fusion\"}",
        "{\"id\":45,\"name\":\"E\",\"type\":\"Fusion Monster\",\"frameType\":\"normal\"}",
        "{\"id\":46,\"name\":\"K\",\"linkmarkers\":[\"Top\",1]}",
        "{\"id\":47,\"name\":\"Z\",\"atk\":01}",
        "{\"id\":48,\"name\":Unquoted}",
        "{\"id\":49,\"name\":\"W\",\"level\":\"4\",\"scale\":\"x\"}",
        "{\"id\":50,\"name\":\"W\",\"misc_info\":{\"formats\":[\"TCG\"]}}",
        "{\"id\":51,\"name\":\"W\",\"card_images\":[{\"image_url\":\"no id\"}]}",
        "{\"id\":52,\"name\":\"W\",\"misc_info\":[{\"formats\":[\"TCG\",\"TCG\",\" OCG\",\"OCG \"]}]}",
        "{\"id\":2147483648,\"name\":\"Over\"}",
        "{\"id\":-5,\"name\":\"Minus\"}",
        "{\"id\":53,\"name\":\"Esc\u00e9\n\"}",
        "{\"id\":60,\"name\":\"N\",\"atk\":1e2}",
        "{\"id\":61,\"name\":\"N\",\"atk\":\"1e2\"}",
        "{\"id\":62,\"name\":\"N\",\"atk\":-0}",
        "{\"id\":63,\"name\":\"N\",\"atk\":+5}",
        "{\"id\":64,\"name\":\"N\",\"atk\":\" 5\"}",
        "{\"id\":65,\"name\":\"N\",\"atk\":\"\\u0663\"}",
        "{\"id\":66,\"name\":\"N\",\"atk\":1_000}",
        "{\"id\":67,\"name\":\"N\",\"atk\":true}",
        "{\"id\":68,\"name\":\"N\",\"atk\":\"\"}",
        "{\"id\":69,\"name\":\"N\",\"atk\":\"-\"}",
        "{\"id\":70,\"name\":{\"a\":1}}",
        "{\"id\":71,\"name\":\"N\",\"linkmarkers\":[\"Top\",null]}",
        "{\"id\":72,\"name\":\"N\",\"linkmarkers\":\"Top\"}",
        "{\"id\":73,\"name\":\"N\",\"card_images\":[null]}",
        "{\"id\":74,\"name\":\"N\",\"banlist_info\":[]}",
        "{\"id\":75,\"name\":\"N\",\"atk\":1.5e3}",
        "{\"id\":76,\"name\":\"N\",\"atk\":2147483647,\"def\":-2147483648}",
        "{\"id\":77,\"name\":\"N\",\"atk\":\"x\",\"atk\":5}",
        "{\"id\":78,\"name\":null}",
        "{\"id\":null,\"name\":\"N\"}",
        "{\"id\":79,\"name\":\"N\",\"misc_info\":[null]}",
        "{\"id\":80,\"name\":\"N\",\"atk\":00012}",
        "{\"id\":81,\"name\":\"N\",\"atk\":1e-2}",
        "{\"id\":82,\"name\":\"N\",\"atk\":12e0}",
        "{\"id\":83,\"name\":\"N\",\"atk\":12E1}",
        "{\"id\":84,\"name\":\"N\",\"atk\":\"0x10\"}",
        "{\"id\":85,\"name\":\"N\",\"attribute\":5}",
        "{\"id\":86,\"name\":\"N\",\"race\":[\"a\"]}",
        "{\"id\":87,\"name\":\"N\",\"atk\":-}",
        "{\"id\":88,\"name\":\"C\",\"attribute\":\"d\\u0131v\\u0131ne\"}",
        "{\"id\":89,\"name\":\"C\",\"attribute\":\"DAR\\u212a\"}",
        "{\"id\":90,\"name\":\"C\",\"frameType\":\"l\\u0131nk\"}",
        "{\"id\":91,\"name\":\"C\",\"frameType\":\"to\\u212aen\"}",
        "{\"id\":92,\"name\":\"C\",\"type\":\"SPELL CARD\"}",
        "{\"id\":93,\"name\":\"C\",\"banlist_info\":{\"ban_tcg\":\"L\\u0130M\\u0130TED\",\"ban_ocg\":\"BANNED\"}}",
        "{\"id\":94,\"name\":\"C\",\"attribute\":\"\\u00a0light\\u0085\"}",
        "{\"id\":95,\"name\":\"C\",\"frameType\":\"fus\\u0130on\"}",
        "{\"id\":96,\"name\":\"C\",\"type\":\"skill card\",\"frameType\":\"effect\"}",
        "{\"id\":97,\"name\":\"C\",\"attribute\":\"stra\\u00dfe\"}",
    )

    private fun cardJson(card: Card) = buildJsonObject {
        put("id", card.id.value); put("name", card.name); put("type", card.type); put("frameType", card.frameType); put("description", card.description)
        put("race", card.race?.let { JsonPrimitive(it) } ?: JsonNull); put("attribute", card.attribute.name)
        put("atk", card.atk?.let { JsonPrimitive(it) } ?: JsonNull); put("def", card.def?.let { JsonPrimitive(it) } ?: JsonNull)
        put("level", card.level?.let { JsonPrimitive(it) } ?: JsonNull); put("linkValue", card.linkValue?.let { JsonPrimitive(it) } ?: JsonNull)
        put("linkMarkers", buildJsonArray { card.linkMarkers.forEach { add(it) } }); put("pendulumScale", card.pendulumScale?.let { JsonPrimitive(it) } ?: JsonNull)
        put("archetype", card.archetype?.let { JsonPrimitive(it) } ?: JsonNull); put("imageUrl", card.imageUrl?.let { JsonPrimitive(it) } ?: JsonNull)
        put("imageUrlSmall", card.imageUrlSmall?.let { JsonPrimitive(it) } ?: JsonNull); put("tcgBanStatus", card.tcgBanStatus.name); put("ocgBanStatus", card.ocgBanStatus.name)
        put("alternateIds", buildJsonArray { card.alternateIds.forEach { add(it.value) } }); put("konamiId", card.konamiId?.let { JsonPrimitive(it) } ?: JsonNull)
        put("tcgDate", card.tcgDate?.let { JsonPrimitive(it) } ?: JsonNull); put("ocgDate", card.ocgDate?.let { JsonPrimitive(it) } ?: JsonNull)
        put("formats", buildJsonArray { card.formats.forEach { add(it) } }); put("genesysPoints", card.genesysPoints?.let { JsonPrimitive(it) } ?: JsonNull)
        put("passcodes", buildJsonArray { card.passcodes.forEach { add(it.value) } }); put("category", card.category.name)
        put("isExtraDeck", card.isExtraDeck); put("isPlayable", card.isPlayable); put("requiredSection", card.requiredSection().name)
    }

    private fun cards(): ParityLane = ParityLane(
        "cards", "com.kaiharimoto.mastertool.core.remote.CardDto, read by YgoProDeckApi.json, toDomain",
        cardTexts.mapIndexed { i, text ->
            ParityCase("card ${i + 1}", buildJsonObject { put("text", text) },
                ParityJson.outcome { cardJson(YgoProDeckApi.json.decodeFromString(CardDto.serializer(), text).toDomain()) })
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeckGroupsCodec (core/deck/DeckGroupsCodec.kt): the groups, lens, hand goals and sets of groups in a .ydkx payload.
    // ---------------------------------------------------------------------------------------------------------

    private val groupPayloads = listOf(
        "{}",
        "{\"notes\":\"n\"}",
        "{\"groups\":{\"defs\":[{\"id\":\"g1\",\"name\":\"Handtraps\",\"color\":3,\"order\":0},{\"id\":\"g2\",\"name\":\"Engine\",\"color\":1,\"order\":1}],\"cards\":{\"14558127\":\"g1\",\"2\":\"g2\"},\"lens\":\"ROLES\",\"fitted\":[2,14558127]}}",
        "{\"a\":1,\"groups\":{\"defs\":[{\"id\":\"g1\",\"name\":\"Handtraps\",\"color\":3,\"order\":0},{\"id\":\"g2\",\"name\":\"Engine\",\"color\":1,\"order\":1}],\"cards\":{\"14558127\":\"g1\",\"2\":\"g2\"},\"lens\":\"ROLES\",\"fitted\":[2,14558127]},\"b\":[2]}",
        "{\"groups\":{\"defs\":[{\"id\":\"g1\",\"name\":\"H\",\"color\":3,\"order\":0}],\"cards\":{},\"goals\":[{\"id\":\"q1\",\"name\":\"Opens\",\"hand\":5,\"asks\":{\"g1\":\"AT_LEAST_1\",\"g2\":\"NOPE\",\"g3\":\"NONE\"},\"condition\":\"x\"}]}}",
        "{\"groups\":{\"breakdown\":true}}",
        "{\"groups\":{\"breakdown\":\"true\"}}",
        "{\"groups\":{\"breakdown\":\"TRUE\"}}",
        "{\"groups\":{\"lens\":\"UNKNOWN_LENS\"}}",
        "{\"groups\":{\"lens\":\"archetype\"}}",
        "{\"groups\":{\"lens\":\"LEGALITY\",\"breakdown\":true}}",
        "{\"groups\":[]}",
        "{\"groups\":\"x\"}",
        "{\"groups\":null}",
        "{\"groups\":{\"defs\":\"x\",\"cards\":[],\"fitted\":{}}}",
        "{\"groups\":{\"defs\":[{\"name\":\"no id\"},{\"id\":null},{\"id\":\"g1\"},{\"id\":5,\"name\":7,\"color\":\"3\",\"order\":\" 2\"},{\"id\":\"c\",\"color\":3.5,\"order\":1e1},{\"id\":\"d\",\"color\":\"x\",\"order\":\"-1\"},\"not an object\",null,{\"id\":\"e\",\"color\":true,\"order\":null}],\"cards\":{}}}",
        "{\"groups\":{\"defs\":[],\"cards\":{\"+1\":\"g\",\"01\":\"h\",\"\\u0661\":\"i\",\"x\":\"j\",\"3\":null,\"4\":{\"a\":1},\"5\":5,\"1\":\"k\",\"2147483648\":\"l\",\"-6\":\"m\"}}}",
        "{\"groups\":{\"defs\":[],\"cards\":{\"\u0661\u0662\":\"u\",\"7\":\"v\"}}}",
        "{\"groups\":{\"defs\":[],\"cards\":{},\"fitted\":[1,1,\"2\",null,\"x\",{\"a\":1},3.0,\"+4\",\"\\u0665\",2,-7]}}",
        "{\"groupSets\":{\"active\":\"s2\",\"sets\":[{\"id\":\"s1\",\"name\":\"Roles\"},{\"id\":\"s2\",\"name\":\"Combo\",\"defs\":[{\"id\":\"g9\",\"name\":\"C\",\"color\":2,\"order\":0}],\"cards\":{\"5\":\"g9\"},\"fitted\":[5]}]},\"groups\":{\"defs\":[{\"id\":\"g1\",\"name\":\"Handtraps\",\"color\":3,\"order\":0},{\"id\":\"g2\",\"name\":\"Engine\",\"color\":1,\"order\":1}],\"cards\":{\"14558127\":\"g1\",\"2\":\"g2\"},\"lens\":\"ROLES\",\"fitted\":[2,14558127]}}",
        "{\"groupSets\":{\"sets\":[{\"id\":\"s1\",\"name\":\"A\"},{\"id\":\"s2\",\"name\":\"B\"}]}}",
        "{\"groupSets\":{\"active\":\"s1\",\"sets\":[]}}",
        "{\"groupSets\":{\"active\":\"zz\",\"sets\":[{\"id\":\" \",\"name\":\"blank\"},{\"id\":\"s3\",\"name\":\" \"},{\"id\":\"s3\",\"name\":\"dup\"},{\"id\":\"s4\"}]}}",
        "{\"groupSets\":{\"active\":\"s1\",\"sets\":[{\"id\":\"s1\",\"name\":\"Set 1\"}]}}",
        "{\"groupSets\":{\"active\":\"x\",\"sets\":[{\"id\":\"x\",\"name\":\"Set 1\"}]}}",
        "{\"groupSets\":{\"active\":\"s1\",\"sets\":[{\"id\":\"s1\",\"name\":\"Main\"}]}}",
        "{\"groupSets\":\"x\",\"groups\":{\"defs\":[],\"cards\":{}}}",
        "{\"a\":1,\"groups\":{\"defs\":[],\"cards\":{}},\"b\":2,\"groupSets\":{\"active\":\"s1\",\"sets\":[{\"id\":\"s1\",\"name\":\"Set 1\"}]}}",
        "{\"groups\":{\"defs\":[{\"id\":\"b\",\"name\":\"B\",\"color\":0,\"order\":0},{\"id\":\"a\",\"name\":\"A\",\"color\":0,\"order\":0},{\"id\":\"B\",\"name\":\"C\",\"color\":0,\"order\":0},{\"id\":\"z\",\"name\":\"Z\",\"color\":0,\"order\":-5},{\"id\":\"\\u00e9\",\"name\":\"E\",\"color\":0,\"order\":0}],\"cards\":{}}}",
        "{\"groups\":{\"defs\":[],\"cards\":{},\"goals\":[{\"id\":\"q\",\"hand\":\"6\",\"asks\":[],\"condition\":5},{\"id\":\"r\",\"name\":null,\"asks\":{\"g\":\"ANY\"},\"condition\":\"  \"},{\"name\":\"no id\"},{\"id\":\"t\",\"hand\":7.5,\"asks\":{\"g\":null,\"h\":\"AT_MOST_1\"},\"condition\":null}]}}",
        "{\"groups\":{\"defs\":[],\"cards\":{},\"extra\":1,\"lens\":\"DECK\"}}",
        "{\"groups\":{\"defs\":[],\"cards\":{}},\"other\":{\"n\":1e2}}",
        "{\"groups\":{\"defs\":[],\"cards\":{\"1\":\"g\"}},\"other\":{\"n\":NaN}}",
        "{\"groups\":{\"defs\":[{\"id\":\"g1\",\"name\":\"H\",\"color\":0,\"order\":0}],\"cards\":{\"1\":\"g1\"}},\"groups\":{\"defs\":[],\"cards\":{}}}",
        "{\"groups\":{\"defs\":[],\"cards\":{}},\"groupSets\":{\"active\":\"s2\",\"sets\":[{\"id\":\"s1\",\"name\":\"A\"},{\"id\":\"s2\",\"name\":\"B\",\"defs\":[{\"id\":\"x\",\"name\":\"X\",\"color\":1,\"order\":0}]}]}}",
    )

    private fun groupsJson(groups: DeckGroups) = buildJsonObject {
        put("defs", buildJsonArray { groups.groups.forEach { g -> add(buildJsonObject { put("id", g.id); put("name", g.name); put("color", g.color); put("order", g.order) }) } })
        put("cards", buildJsonArray { groups.assignments.forEach { (card, group) -> add(buildJsonArray { add(card.value); add(group) }) } })
        put("fitted", buildJsonArray { groups.fitted.forEach { add(it.value) } })
        put("ordered", buildJsonArray { groups.ordered().forEach { add(it.id) } })
    }

    private fun storedJson(stored: StoredGroups) = buildJsonObject {
        put("groups", groupsJson(stored.groups))
        put("lens", stored.lens.name)
        put("goals", buildJsonArray {
            stored.goals.goals.forEach { goal ->
                add(buildJsonObject {
                    put("id", goal.id); put("name", goal.name); put("hand", goal.handSize); put("condition", goal.condition)
                    put("asks", buildJsonArray { goal.asks.forEach { (g, ask) -> add(buildJsonArray { add(g); add(ask.name) }) } })
                })
            }
        })
        put("sets", buildJsonObject {
            put("sets", buildJsonArray { stored.sets.sets.forEach { set -> add(buildJsonObject { put("id", set.id); put("name", set.name); put("groups", groupsJson(set.groups)) }) } })
            put("active", stored.sets.active); put("current", stored.sets.current.id); put("isPlain", stored.sets.isPlain)
        })
    }

    private fun writtenPayload(extended: JsonObject, stored: StoredGroups) = ParityJson.outcome {
        DeckGroupsCodec.write(extended, stored)?.let { JsonPrimitive(lenient.encodeToString(JsonElement.serializer(), it)) } ?: JsonNull
    }

    private fun deckGroups(): ParityLane = ParityLane(
        "deck-groups", "com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec: read, write",
        groupPayloads.mapIndexed { i, text ->
            val extended = lenient.parseToJsonElement(text) as JsonObject
            val stored = DeckGroupsCodec.read(extended)
            ParityCase("payload ${i + 1}", buildJsonObject { put("text", text) }, buildJsonObject {
                put("read", storedJson(stored))
                put("rewritten", writtenPayload(extended, stored))
                put("cleared", writtenPayload(extended, StoredGroups.EMPTY))
            })
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // CardIdentity (core/model/CardIdentity.kt) and Legality (core/deck/Legality.kt), over a made-up pool.
    // ---------------------------------------------------------------------------------------------------------

    private fun card(id: Int, alternates: List<Int> = emptyList()) =
        Card(id = CardId(id), name = "Card $id", type = "Effect Monster", frameType = "effect", alternateIds = alternates.map(::CardId))

    /** A card with three printings, one with none listed, one listed under another passcode, and 300 unknown. */
    private val pool: Map<Int, Card> = run {
        val a = card(100, listOf(100, 101, 102))
        val b = card(200)
        val c = card(400, listOf(401))
        mapOf(100 to a, 101 to a, 102 to a, 200 to b, 400 to c, 401 to c)
    }

    private val lookup: (CardId) -> Card? = { pool[it.value] }

    private val identityLists = listOf(
        listOf(), listOf(100), listOf(101, 100, 102, 200, 101), listOf(300, 300, 101), listOf(401, 400, 402, 200, 200, 102), listOf(-1, 0, 100),
    )

    private fun cardIdentity(): ParityLane = ParityLane(
        "card-identity", "com.kaiharimoto.mastertool.core.model.CardIdentity",
        buildList {
            identityLists.forEachIndexed { i, list ->
                val ids = list.map(::CardId)
                add(ParityCase("list ${i + 1}", buildJsonObject { put("op", "list"); put("ids", buildJsonArray { list.forEach { add(it) } }) }, buildJsonObject {
                    put("canonicalised", buildJsonArray { CardIdentity.canonicalised(ids, lookup).forEach { add(it.value) } })
                    put("distinct", buildJsonArray { CardIdentity.distinct(ids, lookup).forEach { add(it.value) } })
                    put("counts", buildJsonArray { CardIdentity.counts(ids, lookup).forEach { (id, n) -> add(buildJsonArray { add(id.value); add(n) }) } })
                }))
            }
            val deck = Deck(main = listOf(100, 101, 300, 200).map(::CardId), extra = listOf(102, 401).map(::CardId), side = listOf(101, 400, 300).map(::CardId))
            listOf(100, 101, 102, 200, 300, 400, 401, 999).forEach { id ->
                add(ParityCase("copies of $id", buildJsonObject { put("op", "copies"); put("deck", deckJson(deck)); put("id", id) }, buildJsonObject {
                    put("copies", CardIdentity.copiesOf(deck, CardId(id), lookup))
                    put("canonical", CardIdentity.canonical(CardId(id), lookup).value)
                    put("same", buildJsonArray { listOf(100, 101, 200, 300, 401).forEach { add(CardIdentity.same(CardId(id), CardId(it), lookup)) } })
                }))
            }
        },
    )

    private class Released(val formats: List<String>, val tcg: String?, val ocg: String?, val absent: Set<String> = emptySet())

    private val releases = listOf(
        Released(emptyList(), "2020-01-01", null), Released(listOf("TCG", "OCG"), "2020-01-01", "2019-06-01"), Released(listOf("OCG"), null, "2019-06-01"),
        Released(listOf("OCG"), null, "2019-06-01", setOf("TCG")), Released(listOf("TCG"), "2030-12-31", null), Released(listOf("TCG"), "2020-1-1", null),
        Released(listOf("TCG", "OCG"), null, null), Released(listOf("Speed Duel"), "2020-01-01", null, setOf("TCG", "OCG")), Released(listOf("tcg"), "2020-01-01", null),
        Released(listOf("TCG"), "2020-02-30", null), Released(listOf("TCG"), "\u0662020-01-01", null), Released(listOf("OCG"), "2020-01-01", "2031-01-01", setOf("TCG")),
        Released(listOf("TCG"), "2020-01-01", "2019-01-01", setOf("OCG")),
    )
    private val asOfs = listOf(null, "2020-01-01", "2019-12-31", "2030-12-31", "2031-01-01", "x", "")

    private val readableDates = listOf(
        "2026-11-14", "2026-01-01", "2026-12-31", "2026-00-10", "2026-13-01", "2026-1-1", "26-11-14", "2026-11-14x", "x", "", "0000-01-00", "2026-02-30",
        "\uff12\uff10\uff12\uff16-11-14", "2026-11-1\u0664", "-2026-11-14",
    )

    private fun legality(): ParityLane = ParityLane(
        "legality", "com.kaiharimoto.mastertool.core.deck.Legality",
        buildList {
            releases.forEachIndexed { r, rel ->
                val c = Card(id = CardId(r), name = "Card $r", type = "Effect Monster", frameType = "effect", formats = rel.formats, tcgDate = rel.tcg, ocgDate = rel.ocg, absentFrom = rel.absent)
                Format.entries.forEach { format ->
                    asOfs.forEach { asOf ->
                        val release = Legality.release(c, format, asOf)
                        add(ParityCase(
                            "card ${r + 1} ${format.name} ${asOf ?: "any day"}",
                            buildJsonObject {
                                put("op", "release"); put("format", format.name); put("asOf", asOf?.let { JsonPrimitive(it) } ?: JsonNull)
                                put("card", buildJsonObject {
                                    put("name", c.name); put("formats", buildJsonArray { rel.formats.forEach { add(it) } })
                                    put("tcgDate", rel.tcg?.let { JsonPrimitive(it) } ?: JsonNull); put("ocgDate", rel.ocg?.let { JsonPrimitive(it) } ?: JsonNull)
                                    put("absentFrom", buildJsonArray { rel.absent.forEach { add(it) } })
                                })
                            },
                            buildJsonObject {
                                put("release", when (release) {
                                    is Legality.Release.Legal -> buildJsonObject { put("kind", "Legal") }
                                    is Legality.Release.Unknown -> buildJsonObject { put("kind", "Unknown") }
                                    is Legality.Release.NotReleased -> buildJsonObject { put("kind", "NotReleased"); put("format", release.format.name) }
                                    is Legality.Release.NotYet -> buildJsonObject { put("kind", "NotYet"); put("format", release.format.name); put("date", release.date) }
                                })
                                put("playable", Legality.playable(c, format, asOf))
                                put("problem", Legality.problem(c, format, asOf)?.let { JsonPrimitive(it) } ?: JsonNull)
                            },
                        ))
                    }
                }
            }
            readableDates.forEachIndexed { i, date ->
                add(ParityCase("date ${i + 1}", buildJsonObject { put("op", "readable"); put("date", date) },
                    buildJsonObject { put("readable", Legality.readable(date)); put("isDate", Legality.isDate(date)) }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // WebCodec (core/web/WebCodec.kt): a web of decks as one `.ydkw` text file.
    // ---------------------------------------------------------------------------------------------------------

    private val webTexts = listOf(
        "#ydkw 1\n#web {\"name\":\"Spring\",\"notes\":\"n\",\"decks\":[{\"id\":\"a\",\"mine\":true,\"share\":20},{\"id\":\"b\",\"share\":0.5}]}\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n\n#deck b Other\n#main\n5\n",
        "#ydkw 1\n#web {\"decks\":[{\"id\":\"b\"},{\"id\":\"a\"}]}\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n\n#deck b Other\n#main\n5\n\n#deck c Unlisted\n#main\n6\n",
        "#ydkw 1\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n",
        "#ydkw 1\n#web not json\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n",
        "#ydkw 1\n#web [1,2]\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n",
        "#ydkw 1\n#web {\"name\":null,\"notes\":5,\"decks\":\"x\"}\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n",
        "#ydkw 1\n#web {name:\"x\"}\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n",
        "#ydkw 1\n#web {\"name\":unquoted}\n\n#deck a Snake One\n#main\n1\n2\n#extra\n3\n!side\n4\n#ydkx-extended\n{\"groups\":{\"defs\":[],\"cards\":{}},\"x\":1}\n",
        "#ydkw 1\n#web {\"decks\":[{\"id\":\"a\",\"share\":\"50%\"},{\"id\":\"b\",\"share\":\" 0.25 \"},{\"id\":\"c\",\"share\":\"150\"},{\"id\":\"d\",\"share\":-1},{\"id\":\"e\",\"share\":\"NaN\"},{\"id\":\"f\",\"share\":\"abc\"},{\"id\":\"g\",\"share\":2.5},{\"id\":\"h\",\"share\":0.005},{\"id\":\"i\",\"share\":99.5},{\"id\":\"j\",\"share\":100.5},{\"id\":\"k\",\"share\":\"1e2\"},{\"id\":\"l\",\"share\":1},{\"id\":\"m\",\"share\":true},{\"id\":\"n\",\"share\":3.5},{\"id\":\"o\",\"share\":\"Infinity\"},{\"id\":\"p\",\"share\":0.125}]}\n#deck a A\n#deck b B\n#deck c C\n#deck d D\n#deck e E\n#deck f F\n#deck g G\n#deck h H\n#deck i I\n#deck j J\n#deck k K\n#deck l L\n#deck m M\n#deck n N\n#deck o O\n#deck p P\n",
        "#ydkw 1\n#web {\"decks\":[{\"id\":\"a\",\"mine\":\"TRUE\"},{\"id\":\"b\",\"mine\":\"yes\"},{\"id\":\"c\",\"mine\":1},{\"id\":\"d\",\"mine\":\"True\"},{\"name\":\"no id\"},{\"id\":\"\"},{\"id\":\"  \"},{\"id\":5},{\"id\":null}]}\n#deck a A\n#deck b B\n#deck c C\n#deck d D\n#deck 5 Five\n",
        "#ydkw 1\n#deck a A\n#web {\"name\":\"late\"}\n#main\n1\n",
        "#ydkw 1\r\n#web {\"name\":\"crlf\"}\r\n#deck a A\r\n#main\r\n1\r\n2\r\n",
        "#ydkw 1\r#web {\"name\":\"cr\"}\r#deck a A\r#main\r1\r",
        "#ydk 1\n#deck a A\n",
        "  #ydkw 1\n#deck a A\n",
        "\ufeff#ydkw 1\n#deck a A\n",
        "\u00a0#ydkw 1\n#deck a A\n",
        "\u0085#ydkw\n#deck a A\n",
        "",
        "#YDKW 1\n",
        "#ydkw 1\n#deck \n#main\n1\n#deck id\n#deck  leading space\n#deck a   spaced   name  \n",
        "#ydkw 1\n#web {\"decks\":[{\"id\":\"a\",\"share\":10},{\"id\":\"a\",\"share\":30}]}\n#deck a First\n#deck a Second\n",
        "#ydkw 1\n#web {\"name\":\"  \"}\n",
        "#ydkw 2\n#web {\"name\":\"two\"}\n#deck x X\n#main\n9\n",
        "#ydkw 1\n#web {\"name\":\"a\"}\n#web {\"name\":\"b\"}\n#deck x X\n",
    )

    private fun webJson(file: Web) = buildJsonObject {
        put("name", file.name); put("notes", file.notes)
        put("decks", buildJsonArray {
            file.decks.forEach { d ->
                add(buildJsonObject {
                    put("id", d.id); put("name", d.name); put("mine", d.mine); put("share", d.share?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("deck", deckJson(d.document.deck))
                    put("extended", ParityJson.outcome { d.document.extended?.let { JsonPrimitive(lenient.encodeToString(JsonElement.serializer(), it)) } ?: JsonNull })
                })
            }
        })
    }

    private val builtWebs = listOf(
        Web("Built", "Notes\nwith lines", listOf(
            WebFileDeck("a b\nc", " x\ny ", YdkDocument(Deck(main = listOf(CardId(1)))), mine = true, share = 25),
            WebFileDeck("plain", "", YdkDocument(Deck(), extended = lenient.parseToJsonElement("{\"k\":1}") as JsonObject), share = 0),
            WebFileDeck(" \r", "\u00a0name\u0085", YdkDocument(Deck(side = listOf(CardId(7))))),
        )),
        Web("", "", emptyList()), Web("only a name"),
    )

    private val shares = listOf("20", "0.5", "50%", " 0.25 ", "150", "-1", "NaN", "abc", "2.5", "0.005", "99.5", "100.5", "1e2", "1", "Infinity", "0.125", "", "%", "5%%", "\u00a050\u00a0", "0", "1.0", "0.999", "1e-3", "-0.0")

    private fun webs(): ParityLane = ParityLane(
        "webs", "com.kaiharimoto.mastertool.core.web.WebCodec: isWeb, read, write, share",
        buildList {
            webTexts.forEachIndexed { i, text ->
                val read = WebCodec.read(text)
                add(ParityCase("read ${i + 1}", buildJsonObject { put("op", "read"); put("text", text) }, buildJsonObject {
                    put("isWeb", WebCodec.isWeb(text))
                    put("read", read?.let { webJson(it) } ?: JsonNull)
                    put("written", read?.let { r -> ParityJson.outcome { JsonPrimitive(WebCodec.write(r)) } } ?: JsonNull)
                }))
            }
            builtWebs.forEachIndexed { i, web ->
                add(ParityCase("write ${i + 1}", buildJsonObject { put("op", "write"); put("web", webJson(web)) }, buildJsonObject { put("written", WebCodec.write(web)) }))
            }
            shares.forEachIndexed { i, raw ->
                add(ParityCase("share ${i + 1}", buildJsonObject { put("op", "share"); put("raw", raw) }, buildJsonObject { put("share", WebCodec.share(raw)?.let { JsonPrimitive(it) } ?: JsonNull) }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // Siding (core/siding/DeckSiding.kt): the plans under a .ydkx payload's `siding` key, the legacy tool's patterns
    // read, and the arithmetic of a plan against a deck.
    // ---------------------------------------------------------------------------------------------------------

    private val sidingPayloads = listOf(
        "{}",
        "{\"notes\":\"n\"}",
        "{\"siding\":{\"matchups\":[{\"id\":\"m1\",\"name\":\"Snakes\",\"deck\":\"w1\",\"note\":\"why\",\"first\":{\"out\":[1,1,2],\"in\":[9],\"note\":\"go first\",\"outCopies\":{\"1\":[2,0]}},\"second\":{\"out\":[],\"in\":[]},\"covers\":[5,6,7,8]}]}}",
        "{\"a\":1,\"siding\":{\"matchups\":[{\"id\":\"m1\",\"name\":\"Snakes\",\"deck\":\"w1\",\"note\":\"why\",\"first\":{\"out\":[1,1,2],\"in\":[9],\"note\":\"go first\",\"outCopies\":{\"1\":[2,0]}},\"second\":{\"out\":[],\"in\":[]},\"covers\":[5,6,7,8]},{\"id\":\"m2\",\"name\":\"Other\",\"second\":{\"out\":[3],\"in\":[4,4]}}]},\"b\":2}",
        "{\"siding\":{\"matchups\":[]}}",
        "{\"siding\":{\"matchups\":\"x\"}}",
        "{\"siding\":[]}",
        "{\"siding\":null,\"sidingPatterns\":{\"Deck A\":{\"out\":[1,\"2\",\" 3 \",-4,0,\"x\",null,1.5],\"in\":[\"9\"]}}}",
        "{\"siding\":{\"matchups\":[{\"name\":\"no id\"},\"not an object\",{\"id\":5,\"name\":7,\"deck\":null,\"note\":3},{\"id\":\"dup\",\"name\":\"First\"},{\"id\":\"dup\",\"name\":\"Second\"},{}]}}",
        "{\"siding\":{\"matchups\":[{\"id\":\"c\",\"first\":{\"out\":[\"1e1\",\" 5\",\"\u0663\",\"+7\",\"07\",-2],\"in\":[]},\"covers\":[1,1,2,2,3,3,4]}]}}",
        "{\"siding\":{\"matchups\":[{\"id\":\"p\",\"first\":{\"out\":[1],\"in\":[],\"outCopies\":{\"1\":[0,0,-1,\"2\",1.5,null],\"0\":[1],\"-3\":[1],\"x\":[1],\"2\":[],\"01\":[3],\"1\":[4]},\"inCopies\":{\"9\":\"x\"}}}]}}",
        "{\"sidingPatterns\":{\"Deck A\":{\"deckName\":\"Named\",\"goingFirst\":{\"out\":[1],\"in\":[2]},\"goingSecond\":{\"out\":[3],\"in\":[4]}},\"Deck B\":{\"ydkDeckName\":\"From ydk\",\"out\":[5],\"in\":[6]},\"Deck C\":\"x\",\"Deck D\":{\"deckName\":\"  \",\"ydkDeckName\":\"\"},\"Deck E\":{\"goingFirst\":null}}}",
        "{\"sidingPatterns\":{\"K\":{\"deckName\":5,\"ydkDeckName\":6}}}",
        "{\"siding\":\"x\",\"sidingPatterns\":{\"L\":{\"out\":[1]}}}",
        "{\"siding\":{\"matchups\":[{\"id\":\"n\",\"note\":\"  \",\"first\":{\"note\":\"  \",\"out\":[1]},\"second\":{\"note\":\"x\"}}]}}",
        "{\"siding\":{\"matchups\":[{\"id\":\"w\",\"deck\":\"w2\"},{\"id\":\"v\",\"deck\":\"gone\"},{\"id\":\"u\"}]},\"other\":{\"n\":1e2}}",
    )

    private fun planJson(p: SidePlan) = buildJsonObject {
        put("out", buildJsonArray { p.out.forEach { add(it.value) } }); put("in", buildJsonArray { p.into.forEach { add(it.value) } }); put("note", p.note)
        put("outCopies", buildJsonArray { p.outCopies.forEach { (c, picks) -> add(buildJsonArray { add(c.value); add(buildJsonArray { picks.forEach { add(it) } }) }) } })
        put("inCopies", buildJsonArray { p.inCopies.forEach { (c, picks) -> add(buildJsonArray { add(c.value); add(buildJsonArray { picks.forEach { add(it) } }) }) } })
        put("balance", p.balance); put("isEmpty", p.isEmpty); put("sided", p.sided)
    }

    private fun sidingJson(siding: DeckSiding) = buildJsonArray {
        siding.matchups.forEach { m ->
            add(buildJsonObject {
                put("id", m.id); put("name", m.name); put("deck", m.deckId?.let { JsonPrimitive(it) } ?: JsonNull); put("note", m.note)
                put("first", planJson(m.first)); put("second", planJson(m.second)); put("covers", buildJsonArray { m.covers.forEach { add(it.value) } })
                put("marks", "${m.mark(Turn.FIRST)}${m.mark(Turn.SECOND)}")
            })
        }
    }

    private fun payloadText(extended: JsonObject?) = ParityJson.outcome { extended?.let { JsonPrimitive(lenient.encodeToString(JsonElement.serializer(), it)) } ?: JsonNull }

    private val sideDeck = Deck(main = listOf(1, 1, 1, 2, 3, 5, 41).map(::CardId), extra = listOf(40, 41, 1).map(::CardId), side = listOf(9, 9, 4, 40, 7).map(::CardId))
    private val sidePlans = listOf(
        SidePlan(), SidePlan(out = listOf(1, 1, 2).map(::CardId), into = listOf(9).map(::CardId)), SidePlan(out = listOf(1, 1, 1, 1, 1).map(::CardId), into = listOf(9, 9, 9, 7).map(::CardId)),
        SidePlan(out = listOf(40, 2).map(::CardId), into = listOf(40, 4).map(::CardId)), SidePlan(out = listOf(41, 1).map(::CardId)), SidePlan(out = listOf(99).map(::CardId), into = listOf(98).map(::CardId), note = "stale"),
        SidePlan(out = listOf(1, 1).map(::CardId), into = listOf(9, 9).map(::CardId), outCopies = mapOf(CardId(1) to listOf(2, 7, 2)), inCopies = mapOf(CardId(9) to listOf(1))),
    )

    private fun siding(): ParityLane = ParityLane(
        "siding", "com.kaiharimoto.mastertool.core.siding: SidingCodec, SidingMath, SidingMarks",
        buildList {
            sidingPayloads.forEachIndexed { i, text ->
                val extended = lenient.parseToJsonElement(text) as JsonObject
                val read = SidingCodec.read(extended)
                add(ParityCase("payload ${i + 1}", buildJsonObject { put("op", "payload"); put("text", text) }, buildJsonObject {
                    put("read", sidingJson(read))
                    put("rewritten", payloadText(SidingCodec.write(extended, read)))
                    put("cleared", payloadText(SidingCodec.write(extended, DeckSiding.EMPTY)))
                    put("remapped", payloadText(SidingCodec.remap(extended, mapOf("w1" to "n1", "w2" to "n2"))))
                }))
            }
            val isExtra: (CardId) -> Boolean = { it.value >= 40 }
            sidePlans.forEachIndexed { i, plan ->
                add(ParityCase("plan ${i + 1}", buildJsonObject { put("op", "plan"); put("deck", deckJson(sideDeck)); put("plan", planJson(plan)) }, buildJsonObject {
                    put("postSide", deckJson(SidingMath.postSide(sideDeck, plan, isExtra)))
                    put("stale", buildJsonArray { SidingMath.stale(sideDeck, plan).forEach { (c, n) -> add(buildJsonArray { add(c.value); add(n) }) } })
                    put("balance", SidingMath.balanceWords(plan))
                    put("counted", buildJsonArray { SidingMath.counted(plan.out + plan.into).forEach { (c, n) -> add(buildJsonArray { add(c.value); add(n) }) } })
                    put("outMarks", buildJsonArray { SidingMarks.of(sideDeck.main + sideDeck.extra, plan.out, plan.outCopies).forEach { add(it) } })
                    put("inMarks", buildJsonArray { SidingMarks.of(sideDeck.side, plan.into, plan.inCopies).forEach { add(it) } })
                    put("canOut", buildJsonArray { listOf(1, 2, 40, 99).forEach { add(SidingMath.canOut(sideDeck, plan, CardId(it))) } })
                    put("canIn", buildJsonArray { listOf(9, 4, 40, 98).forEach { add(SidingMath.canIn(sideDeck, plan, CardId(it))) } })
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeckQr, DeckQrParts, DeckQrGrid and DeckCodes (core/ydk/DeckQr.kt, DeckExports.kt): the whole deck as QR codes.
    // Writing is held with a zlib that stores the bytes as they are, so every character of every part is the same
    // on both sides; reading is held on codes the JDK's own zlib wrote too, which Android's does not match byte for byte.
    // ---------------------------------------------------------------------------------------------------------

    private object Stored : Zlib {
        override fun deflate(bytes: ByteArray): ByteArray = bytes.copyOf()
        override fun inflate(bytes: ByteArray, limit: Int): ByteArray? = if (bytes.size > limit) null else bytes.copyOf()
    }

    private val qrPayload = lenient.parseToJsonElement(
        "{\"groups\":{\"defs\":[{\"id\":\"g1\",\"name\":\"Starters\",\"color\":3,\"order\":0},{\"id\":\"g2\",\"name\":\"Traps\",\"color\":1,\"order\":1}],\"cards\":{\"1\":\"g1\",\"2\":\"g2\"},\"goals\":[{\"id\":\"q\",\"name\":\"Open\",\"hand\":5,\"asks\":{\"g1\":\"AT_LEAST_1\"}}]}," +
            "\"groupSets\":{\"active\":\"s1\",\"sets\":[{\"id\":\"s1\",\"name\":\"Roles\"},{\"id\":\"s2\",\"name\":\"Combo\",\"defs\":[],\"cards\":{}}]},\"sidingPatterns\":{\"x\":{\"out\":[1]}},\"notes\":\"some notes\",\"version\":2}",
    ) as JsonObject

    private val qrDecks = listOf(
        Deck(main = listOf(1, 1, 2).map(::CardId)),
        Deck(main = List(40) { CardId(10_000_000 + it * 7) }, extra = List(15) { CardId(20_000_000 + it) }, side = List(15) { CardId(30_000_000 + it * 3) }),
    )

    private class QrWrite(val name: String, val deck: Int, val extended: Boolean, val covers: List<Int>, val max: Int, val single: Int, val part: Int)

    private val qrWrites = listOf(
        QrWrite("Small", 0, false, emptyList(), DeckQr.MAX_PARTS, DeckQr.SINGLE_CHARS, DeckQr.PART_CHARS),
        QrWrite("Small grouped", 0, true, listOf(1, 2, -3, 0), DeckQr.MAX_PARTS, DeckQr.SINGLE_CHARS, DeckQr.PART_CHARS),
        QrWrite("Two\nlines\r", 0, false, listOf(5), DeckQr.MAX_PARTS, DeckQr.SINGLE_CHARS, DeckQr.PART_CHARS),
        QrWrite("Full", 1, true, listOf(10_000_000), DeckQr.MAX_PARTS, DeckQr.SINGLE_CHARS, DeckQr.PART_CHARS),
        QrWrite("Split", 1, true, emptyList(), 24, 400, 300), QrWrite("Shed", 1, true, emptyList(), 9, 400, 300),
        QrWrite("Shed more", 1, true, emptyList(), 7, 400, 300), QrWrite("Groups only", 1, true, emptyList(), 8, 400, 300),
        QrWrite("Too much", 1, true, emptyList(), 1, 100, 50), QrWrite("Shed 5", 1, true, emptyList(), 5, 400, 300), QrWrite("Shed 4", 1, true, emptyList(), 4, 400, 300), QrWrite("Shed 3", 1, true, emptyList(), 3, 400, 300), QrWrite("Shed 2", 1, true, emptyList(), 2, 400, 300), QrWrite("Exactly one", 0, false, emptyList(), 24, 0, 30),
    )

    private fun readJson(read: DeckRead?) = read?.let { r ->
        buildJsonObject {
            put("deck", deckJson(r.parsed.document.deck)); put("createdBy", r.parsed.document.createdBy?.let { JsonPrimitive(it) } ?: JsonNull)
            put("warnings", buildJsonArray { r.parsed.warnings.forEach { add(it) } })
            put("extended", ParityJson.outcome { r.parsed.document.extended?.let { JsonPrimitive(lenient.encodeToString(JsonElement.serializer(), it)) } ?: JsonNull })
            put("name", r.name?.let { JsonPrimitive(it) } ?: JsonNull); put("covers", buildJsonArray { r.covers.forEach { add(it) } })
        }
    } ?: JsonNull

    private fun deckQr(): ParityLane = ParityLane(
        "deck-qr", "com.kaiharimoto.mastertool.core.ydk: DeckQr, DeckQrParts, DeckQrGrid, DeckCodes",
        buildList {
            val written = mutableListOf<List<String>>()
            qrWrites.forEachIndexed { i, w ->
                val doc = YdkDocument(qrDecks[w.deck], extended = if (w.extended) qrPayload else null)
                val code = DeckQr.write(w.name, doc, w.covers, Stored, w.max, w.single, w.part)
                code?.let { written += it.parts }
                add(ParityCase("write ${i + 1}", buildJsonObject {
                    put("op", "write"); put("name", w.name); put("deck", deckJson(doc.deck)); put("extended", if (w.extended) JsonPrimitive(lenient.encodeToString(JsonElement.serializer(), qrPayload)) else JsonNull)
                    put("covers", buildJsonArray { w.covers.forEach { add(it) } }); put("maxParts", w.max); put("singleChars", w.single); put("partChars", w.part)
                }, code?.let { c ->
                    buildJsonObject {
                        put("parts", buildJsonArray { c.parts.forEach { add(it) } })
                        put("carries", buildJsonArray { c.carries.forEach { add(it) } }); put("leftOut", buildJsonArray { c.leftOut.forEach { add(it) } })
                    }
                } ?: JsonNull))
            }
            // Codes the JDK's zlib wrote, at its best compression.
            val jdk = qrWrites.take(4).mapNotNull { w ->
                DeckQr.write(w.name, YdkDocument(qrDecks[w.deck], extended = if (w.extended) qrPayload else null), w.covers, JvmZlib)?.parts?.singleOrNull()
            }
            val texts = jdk.map { "jdk" to it } + written.filter { it.size == 1 }.map { "stored" to it.single() } + listOf(
                "stored" to "  " + written[0][0], "stored" to "x " + written[0][0], "stored" to written[0][0] + "\r\n", "stored" to written[0][0] + " ",
                "stored" to "NMT1:", "stored" to "NMT1:not base45", "jdk" to "NMT1:" + Base45.encode("not zlib".encodeToByteArray()), "stored" to "nmt1:" + written[0][0].removePrefix("NMT1:"),
                "stored" to "\n" + written[0][0], "stored" to "\u00a0" + written[0][0],
            )
            texts.forEachIndexed { i, (zlib, text) ->
                val z = if (zlib == "jdk") JvmZlib else Stored
                add(ParityCase("read ${i + 1}", buildJsonObject { put("op", "read"); put("zlib", zlib); put("text", text) }, buildJsonObject {
                    put("read", readJson(DeckQr.read(text, z)))
                    put("codes", readJson(DeckCodes.read(text, z)))
                }))
            }
            val other = listOf(
                "ydke://AQAAAAEAAAA=!!!", "https://example.invalid/deck?code=ydke://AQAAAA==!AgAAAA==!AwAAAA==!&x=1", "ydke://!!!", "#main\n1\n2\n", "1\n2\n3\n", "!side\n5\n",
                "#MAIN\n1\n", "text with #main inside\n1\n", "ydke://AQAAAA==!!", "ydke://AQAAAA==!AgAAAA==!AwAAAA==", "", "#main\n",
            )
            other.forEachIndexed { i, text ->
                add(ParityCase("codes ${i + 1}", buildJsonObject { put("op", "codes"); put("text", text) }, buildJsonObject { put("codes", readJson(DeckCodes.read(text, Stored))) }))
            }
            // Parts offered as a camera meets them.
            val split = written.filter { it.size > 1 }
            val orders = listOf(listOf(0, 1, 2, 3), listOf(3, 2, 1, 0), listOf(0, 0, 1, 1, 2, 3), listOf(1, -1, 0, 2, 3), listOf(0, 1, -2, 2, 3, 0, 1, 2, 3))
            val tampered = split[0][1].dropLast(1) + (if (split[0][1].last() == 'A') "B" else "A")
            orders.forEachIndexed { i, order ->
                val offers = order.map { at -> when (at) { -1 -> split[1][0]; -2 -> tampered; else -> split[0].getOrElse(at) { split[0].last() } } }
                val parts = DeckQrParts()
                add(ParityCase("parts ${i + 1}", buildJsonObject { put("op", "parts"); put("offers", buildJsonArray { offers.forEach { add(it) } }) }, buildJsonObject {
                    put("answers", buildJsonArray {
                        offers.forEach { text ->
                            when (val a = parts.offer(text)) {
                                is DeckQrParts.Offer.Whole -> add(buildJsonObject { put("whole", a.text) })
                                is DeckQrParts.Offer.Part -> add(buildJsonObject { put("have", a.have); put("of", a.of); put("new", a.new) })
                            }
                        }
                    })
                }))
            }
            listOf("NMT1P:x", "NMT1P:0/2/AB:x", "NMT1P:3/2/AB:x", "NMT1P:1/2/ab:x", "NMT1P:1/1/ZZ:x", "  NMT1P:1/2/AB:x\n", "NMT1P:1/2/AB:", "NMT1P:1234/2/AB:x", "not a part").forEachIndexed { i, text ->
                add(ParityCase("part ${i + 1}", buildJsonObject { put("op", "parts"); put("offers", buildJsonArray { add(text) }) }, buildJsonObject {
                    put("answers", buildJsonArray {
                        when (val a = DeckQrParts().offer(text)) {
                            is DeckQrParts.Offer.Whole -> add(buildJsonObject { put("whole", a.text) })
                            is DeckQrParts.Offer.Part -> add(buildJsonObject { put("have", a.have); put("of", a.of); put("new", a.new) })
                        }
                    })
                }))
            }
            listOf("", "A", "ABC", "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:", "\u00e9\u1f600").forEachIndexed { i, payload ->
                add(ParityCase("tag ${i + 1}", buildJsonObject { put("op", "tag"); put("payload", payload) }, buildJsonObject { put("tag", DeckQr.tag(payload)) }))
            }
            listOf(listOf(1, 300, 200, 0, 0), listOf(4, 800, 600, 8, 20), listOf(7, 1000, 300, 4, 12), listOf(24, 1920, 1080, 16, 18), listOf(0, 100, 100, 0, 0), listOf(3, 10, 400, 50, 0)).forEachIndexed { i, (count, w, h, gap, label) ->
                val cols = DeckQrGrid.columns(count, w.toFloat(), h.toFloat(), gap.toFloat(), label.toFloat())
                add(ParityCase("grid ${i + 1}", buildJsonObject { put("op", "grid"); put("count", count); put("width", w); put("height", h); put("gap", gap); put("label", label) }, buildJsonObject {
                    put("columns", cols); put("side", java.lang.Integer.toHexString(DeckQrGrid.side(count, cols, w.toFloat(), h.toFloat(), gap.toFloat(), label.toFloat()).toRawBits()))
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeckValidator, DeckRules and GenesysRules (core/deck): whether a deck is legal under the rules in force.
    // ---------------------------------------------------------------------------------------------------------

    private fun ruled(id: Int, type: String, frame: String, tcg: BanStatus = BanStatus.UNLIMITED, ocg: BanStatus = BanStatus.UNLIMITED, alternates: List<Int> = emptyList(),
        formats: List<String> = listOf("TCG", "OCG"), tcgDate: String? = "2002-03-08", ocgDate: String? = "1999-02-04", points: Int? = 0, absent: Set<String> = emptySet()) =
        Card(id = CardId(id), name = "Card $id", type = type, frameType = frame, tcgBanStatus = tcg, ocgBanStatus = ocg, alternateIds = alternates.map(::CardId),
            formats = formats, tcgDate = tcgDate, ocgDate = ocgDate, genesysPoints = points, absentFrom = absent)

    private val rulesPool: Map<Int, Card> = run {
        val two = ruled(2, "Effect Monster", "effect", tcg = BanStatus.LIMITED, alternates = listOf(2, 3), points = 20)
        listOf(
            ruled(1, "Normal Monster", "normal", ocg = BanStatus.LIMITED), two, ruled(4, "Link Monster", "link"), ruled(5, "Pendulum Effect Monster", "effect_pendulum", points = 5),
            ruled(6, "Fusion Monster", "fusion", tcg = BanStatus.FORBIDDEN), ruled(7, "Effect Monster", "effect", formats = listOf("OCG"), tcgDate = null, ocgDate = "2019-01-01", absent = setOf("TCG")),
            ruled(8, "Effect Monster", "effect", tcgDate = "2025-05-01", ocgDate = "2025-01-01"), ruled(9, "Token", "token"), ruled(10, "Effect Monster", "effect", tcg = BanStatus.SEMI_LIMITED, points = null),
            ruled(11, "XYZ Pendulum Effect Monster", "xyz_pendulum", points = 1), ruled(12, "Spell Card", "spell", points = 100), ruled(13, "Synchro Monster", "synchro", formats = emptyList()),
        ).flatMap { card -> card.passcodes.map { it.value to card } }.toMap()
    }

    private val ruledCards: (CardId) -> Card? = { rulesPool[it.value] }

    private fun ids(vararg pairs: Pair<Int, Int>): List<CardId> = pairs.flatMap { (id, n) -> List(n) { CardId(id) } }

    private val ruledDecks = listOf(
        Deck(main = ids(1 to 3, 2 to 1, 5 to 3, 8 to 3, 10 to 2, 12 to 28)),
        Deck(main = ids(1 to 3, 2 to 2, 3 to 2, 12 to 33), extra = ids(6 to 1, 4 to 1, 11 to 1), side = ids(9 to 1, 7 to 1)),
        Deck(main = ids(1 to 30, 4 to 1, 999 to 1), extra = ids(1 to 1, 13 to 16), side = ids(12 to 16)),
        Deck(main = ids(12 to 61)), Deck(), Deck(main = ids(5 to 3, 12 to 37), extra = ids(4 to 2, 11 to 1), side = ids(10 to 3)),
        Deck(main = ids(1 to 3, 7 to 3, 8 to 3, 12 to 31)),
    )

    private val listed = object : BanSource {
        override fun statusOf(card: Card): BanStatus = when (card.id.value) { 1 -> BanStatus.FORBIDDEN; 12 -> BanStatus.LIMITED; else -> BanStatus.UNLIMITED }
        override val label: String = "Test Lists (TCG)"
    }

    private val ruleSets = listOf(
        "TCG" to DeckRules(), "OCG" to DeckRules(format = Format.OCG), "TCG then" to DeckRules(asOf = "2020-06-01"),
        "listed" to DeckRules(asOf = "2021-01-01", limits = listed, listName = "Test Lists (TCG)"), "Genesys" to DeckRules(genesysCap = 100),
        "Genesys small" to DeckRules(genesysCap = 10, asOf = "2024-01-01"), "noted" to DeckRules(note = "the lists could not be read"),
    )

    private fun validationJson(v: DeckValidation) = buildJsonObject {
        put("issues", buildJsonArray {
            v.issues.forEach { i ->
                add(buildJsonObject {
                    put("severity", i.severity.name); put("message", i.message); put("section", i.section?.name?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("card", i.cardId?.let { JsonPrimitive(it.value) } ?: JsonNull)
                })
            }
        })
        put("isLegal", v.isLegal)
    }

    private fun deckRules(): ParityLane = ParityLane(
        "deck-rules", "com.kaiharimoto.mastertool.core.deck: DeckRules, DeckValidator, GenesysRules",
        buildList {
            ruleSets.forEach { (label, rules) ->
                ruledDecks.forEachIndexed { d, deck ->
                    add(ParityCase("$label deck ${d + 1}", buildJsonObject { put("op", "validate"); put("rules", label); put("deck", deckJson(deck)) }, buildJsonObject {
                        put("validation", validationJson(rules.validate(deck, ruledCards, "2026-12-14")))
                        put("points", rules.points(deck, ruledCards)?.let { r ->
                            buildJsonObject {
                                put("points", r.points); put("cap", r.cap); put("over", r.over); put("legal", r.legal)
                                put("problems", buildJsonArray { r.problems.forEach { add(it) } }); put("unknown", buildJsonArray { r.unknown.forEach { add(it.value) } })
                                put("barred", buildJsonArray { r.barred.forEach { (id, name) -> add(buildJsonArray { add(id.value); add(name) }) } })
                                put("costs", buildJsonArray { r.costs.forEach { c -> add(buildJsonArray { add(c.id.value); add(c.name); add(c.copies); add(c.each); add(c.total) }) } })
                            }
                        } ?: JsonNull)
                    }))
                }
                add(ParityCase("$label words", buildJsonObject { put("op", "words"); put("rules", label) }, buildJsonObject {
                    put("words", rules.words()); put("short", rules.short()); put("short92", rules.short(92)); put("tag", rules.tag()?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("tag92", rules.tag(92)?.let { JsonPrimitive(it) } ?: JsonNull); put("listWord", rules.listWord); put("isDefault", rules.isDefault)
                    put("standing", buildJsonArray {
                        listOf(1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13).forEach { id ->
                            val st = rules.standing(rulesPool.getValue(id), "2026-12-14")
                            add(buildJsonArray { add(id); add(st.words); add(st.blocked); add(rules.copyLimit(rulesPool.getValue(id))) })
                        }
                    })
                }))
            }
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
            // A line end or a tab round text that does decode ("AB" alone does not, so "AB\n" asked nothing), and characters whose low byte is a symbol's.
            "BB8\n", "\nBB8", "BB8\r\n", "\tBB8", "BB8\t", "00\n", "\u0142\u0142\u0138", "\u0130\u0130", "0\u01300",
            // A refusal that comes after part of the text was read, each followed by a text that decodes: a decoder that keeps its bytes between calls answers the second with the first one's in front.
            "BB8:::", "100", "BB8::", "010", "BB8BB8:6", "001",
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
        // Too large after a first segment that is no number; a digit of two bytes before the dash; numerals that are not digits; low bits that are a digit's.
        "x.99999999999", "\u0663-rc", "\u0663.1-b", "1.\u00b2", "1.\u2167", "\ud800\udc31.0", "1.\ud800\udc37", " v1.0", "1.18446744073709551617",
    )

    private val versions = listOf(
        "", "x", "0", "0.0.0", "1", "1.0", "1.0.0", "1.0.0.1", "1.2", "1.9", "1.10", "2.0", "10", "1.0-alpha", "1.0-beta", "1.0-beta.1", "1.0-rc",
        "1.0-RC", "1.0+build", "1.0-\ue000", "1.0-\ud800\udc00", "1.0-\uffff", "1.0-\ud83d\ude00", "v1.2.24", "neue-v1.2.25", "3ds-v1.0.0", "1.2-",
        // Text order is not semver's (beta.2 is after beta.10), and unknown is after a pre-release of zero.
        "1.0-beta.2", "1.0-beta.10", "0.0.0-dev",
    )

    private val updates = listOf(
        "1.2.24" to "1.2.25", "1.2.25" to "1.2.24", "1.2.25" to "1.2.25", "v1.4.99" to "v1.5.0", "1.5.0" to "v1.5.0", "1.2" to "1.2.0", "1.2.0" to "1.2.0.1",
        "1.2.3" to "3ds-v1.0.0", "1.2.3" to "neue-v1.2.25", "" to "1.0", "1.0" to "", "x" to "y", "1.0-beta" to "1.0", "1.0" to "1.0-beta",
        "1.0-alpha" to "1.0-beta", "1.0-beta" to "1.0-alpha", "1.0" to "1.0+build", "0.0.0-dev" to "0.0.1", "1.0" to "2147483648.0", "99999999999" to "1.0",
        "1.0" to "1.x.99999999999", " 1.0 " to "\u00a01.1\u00a0", "1.0-\ue000" to "1.0-\ud800\udc00", "1.0-\ud800\udc00" to "1.0-\ue000",
        // The development build is offered nothing unreadable; an unreadable current version still reads the candidate; text order.
        "0.0.0-dev" to "3ds-v1.0.0", "0.0.0-dev" to "", "x" to "99999999999", "1.0-beta.2" to "1.0-beta.10", "1.0-beta.10" to "1.0-beta.2",
        // The same text twice is still read (and throws), not answered "not newer" on sight.
        "99999999999" to "99999999999",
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
            // Each of these was once passed by a wrong port that every case above also passed (rust/crates/neue-lanes/src/mutants.rs lists them).
            Odds("an empty deck, nothing asked", listOf("a" to 3), 0, 5, emptyList()),
            Odds("an empty deck and no hand", listOf("a" to 3), 0, 0, listOf(c("a", 0, 0))),
            Odds("no hand, at most less than nothing", listOf("a" to 3), 40, 0, listOf(c("a", 0, -1))),
            Odds("no hand, groups larger than the deck", listOf("a" to 30, "b" to 30), 40, 0, listOf(c("a", 0, 5), c("b", 0, 5))),
            Odds("a hand of less than nothing, at most less than nothing", listOf("a" to 3), 40, -2, listOf(c("a", 0, -1))),
            Odds("the same group asked twice round another, both binding", listOf("a" to 9, "b" to 7), 40, 5, listOf(c("b", 1, 5), c("a", 0, 5), c("b", 0, 1))),
            Odds("the same group asked twice round another, too large to count twice", listOf("a" to 15, "b" to 14), 40, 5, listOf(c("b", 0, 5), c("a", 0, 5), c("b", 0, 5))),
            Odds("keys that differ only by case", listOf("a" to 12, "A" to 3), 40, 5, listOf(c("a", 1, 5), c("A", 0, 0))),
            Odds("group sizes that wrap to the least Int", listOf("a" to max, "b" to 1), 60, 5, listOf(c("a", 0, 5), c("b", 0, 5))),
            Odds("sums past exact doubles, one order", listOf("a" to 23, "b" to 29, "c" to 19), 80, 20, listOf(c("a", 1, 30), c("b", 0, 40), c("c", 2, 50))),
            Odds("sums past exact doubles, another order", listOf("a" to 23, "b" to 29, "c" to 19), 80, 20, listOf(c("c", 2, 50), c("b", 0, 40), c("a", 1, 30))),
            Odds("sums past exact doubles, a third order", listOf("a" to 23, "b" to 29, "c" to 19), 80, 20, listOf(c("b", 0, 40), c("a", 1, 30), c("c", 2, 50))),
            Odds("sums past exact doubles, 120 cards", listOf("a" to 37, "b" to 41, "c" to 29), 120, 30, listOf(c("a", 1, 30), c("b", 0, 40), c("c", 2, 50))),
            Odds("sums past exact doubles, 300 cards", listOf("a" to 97, "b" to 113, "c" to 89), 300, 40, listOf(c("c", 2, 50), c("b", 0, 40), c("a", 1, 30))),
            Odds("sixty cards, thirty drawn", listOf("a" to 17, "b" to 19, "c" to 13), 60, 30, listOf(c("a", 1, 30), c("b", 0, 40), c("c", 2, 50))),
            Odds("two large groups, one order", listOf("a" to 2000003, "b" to 1000003), 10000019, 8, listOf(c("a", 1, 8), c("b", 1, 8))),
            Odds("two large groups, the other order", listOf("a" to 2000003, "b" to 1000003), 10000019, 8, listOf(c("b", 1, 8), c("a", 1, 8))),
            Odds("a hand too large for a double", emptyList(), 2000, 1000, emptyList()),
            Odds("a hand too large for a double, two of two asked", listOf("a" to 2), 2000, 1000, listOf(c("a", 2, 2))),
            Odds("a product too large for a double, more drawn than the rest holds", listOf("a" to 1100), 1101, 1095, listOf(c("a", 0, 1100))),
            Odds("no hand, at least less than nothing", listOf("a" to 3), 40, 0, listOf(c("a", -1, 5))),
            Odds("a hand of less than nothing, at least less than nothing", listOf("a" to 3), 40, -3, listOf(c("a", -2, 5))),
            Odds("a sum a fused multiply rounds another way, 80 cards", listOf("a" to 13, "b" to 11), 80, 24, listOf(c("a", 1, 3), c("b", 1, 2))),
            Odds("a sum a fused multiply rounds another way, 100 cards", listOf("a" to 13, "b" to 9), 100, 24, listOf(c("a", 1, 4), c("b", 1, 3))),
            Odds("a sum a fused multiply rounds another way, 70 cards", listOf("a" to 6, "b" to 13), 70, 25, listOf(c("a", 0, 2), c("b", 2, 4))),
            Odds("one question, nine of the group", listOf("a" to 9, "b" to 7), 40, 5, listOf(c("a", 1, 5))),
            Odds("one question, twelve of the group", listOf("a" to 12, "b" to 7), 40, 5, listOf(c("a", 1, 5))),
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
                    listOf(100 to 50, 1000 to 500, 2000 to 1000, 1030 to 515, max to 3, max to max - 2, -1 to 0, -5 to -5, 0 to 0, 65541 to 2)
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
        val words = listOf("", "abc", "The quick brown fox jumps over the lazy dog", "\u00e9", "e\u0301", "\u65e5\u672c\u8a9e", "\ud83d\ude00", "a\u0000b", "\uffff", "line\nline\r\n", "x".repeat(200), "\ufeffbom")
        return ParityLane(
            "sha256", "com.kaiharimoto.mastertool.core.sync.Sha256",
            buildList<ParityCase> {
                lengths.forEach { n ->
                    val b = random.bytes(n)
                    add(ParityCase("bytes of length $n", buildJsonObject { put("bytes", ParityJson.hex(b)) }, buildJsonObject { put("hex", Sha256.hex(b)) }))
                }
                add(ParityCase("a million bytes of a", buildJsonObject { put("repeat", "61"); put("times", 1_000_000) },
                    buildJsonObject { put("hex", Sha256.hex(ByteArray(1_000_000) { 0x61 })) }))
                add(ParityCase("a mebibyte and a byte of a", buildJsonObject { put("repeat", "61"); put("times", 1_048_577) },
                    buildJsonObject { put("hex", Sha256.hex(ByteArray(1_048_577) { 0x61 })) }))
                words.forEachIndexed { i, text ->
                    add(ParityCase("text ${i + 1}", buildJsonObject { put("text", text) }, buildJsonObject { put("hex", Sha256.hex(text)) }))
                }
                add(ParityCase("a question mark", buildJsonObject { put("text", "?") }, buildJsonObject { put("hex", Sha256.hex("?")) },
                    note = "half a pair hashes to " + Sha256.hex("\ud800") + " and U+FFFD to " + Sha256.hex("\ufffd")))
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // TextMatching (core/search/TextMatching.kt): names as the pool and the banlists match them.
    // ---------------------------------------------------------------------------------------------------------

    /** Card names and the letters that are not what they look like: titlecase, Kelvin, Cherokee, a Unicode 16 letter. */
    private val cardNames = listOf(
        "Ash Blossom & Joyous Spring", "Nibiru, the Primal Being", "Ip Masquerena", "D/D/D Wave King", "  Leading and trailing  ",
        "\u00c9lan Vital", "\uff21\uff22\uff23 \uff11\uff12\uff13", "\u0130stanbul", "K\u212aelvin", "\u01c5ungla", "\u03a3\u038a\u03a3\u03a5\u03a6\u039f\u03a3",
        "\u216b twelve \u217b", "\u2460 \u2461 \u00b2", "\u01f0 \u00df \ufb01", "\u0345", "\u13a0 Cherokee \uab70", "\u1c90 Mtavruli", "\ua7cb ramshorn",
        "\u65e5\u672c\u8a9e\u306e\u540d\u524d", "\ud55c\uad6d\uc5b4", "a\ud83d\ude00b", "\ud801\udc00 Deseret", "x__y--z", "tab\there", "1st", "!!!",
        "a!!!b", "\u00aa\u00ba", "\u02b0", "\u3005", "\u0660\u0661", "\u00b5", "\u1e9e", "\u2c2f", "\u0130\u0131", "\u0587", "\u1f88", "Dark Magician (card)",
    )

    private fun textMatching() = ParityLane(
        "text-matching", "com.kaiharimoto.mastertool.core.search.TextMatching: normalize, tokenize",
        (texts + cardNames).distinct().mapIndexed { i, text ->
            ParityCase(
                "text ${i + 1}", buildJsonObject { put("text", text) },
                buildJsonObject {
                    put("normalized", TextMatching.normalize(text))
                    put("tokens", buildJsonArray { TextMatching.tokenize(text).forEach { add(it) } })
                },
            )
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // HtmlText.decode (core/ai/web/HtmlText.kt): the character references in a wiki page's names and dates.
    // ---------------------------------------------------------------------------------------------------------

    private fun htmlText(): ParityLane {
        val refs = listOf(
            "", "plain text", "&amp;", "a &amp; b", "&AMP;", "&Amp;", "&nbsp;x", "&#65;", "&#x41;", "&#X41;", "&#x+41;", "&#+65;", "&#-65;",
            "&#0;", "&#x0;", "&#x10FFFF;", "&#x110000;", "&#xD800;", "&#xDFFF;", "&#xFFFF;", "&#65536;", "&#x1F600;", "&#X1f600;", "&#128512;",
            "&#\u0666\u0665;", "&#x\uff21;", "&#x\uff41;", "&#x\uff27;", "&#\uff11;", "&unknown;", "&amp", "&;", "&#;", "&#x;", "&&amp;",
            "&amp;&lt;&gt;&quot;&apos;", "&abcdefghijk;", "&abcdefghijkl;", "&\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00;",
            "&\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00\ud83d\ude00;amp;",
            "&mdash;&ndash;&hellip;&rsquo;&lsquo;&rdquo;&ldquo;&copy;&reg;&trade;&bull;&middot;&times;&laquo;&raquo;", "a&shy;b&zwj;c&zwnj;d",
            "&#2147483647;", "&#2147483648;", "&#99999999999;", "&#x7fffffff;", "&#x80000000;", "&#0065;", "&# 65;", "&#65 ;", "&#9;",
            "&#x2028;", "&amp;amp;", "AT&T; and &T", "&lt;b&gt;bold&lt;/b&gt;", "&LT;", "&NbSp;", "&#x00041;", "&\u212a;", "&amp;\u00e9&amp;",
            "&#0000000065;", "&#00000000065;", "&#\u0660\u0660\u0660\u0660\u0660\u0666\u0665;", "&#x0000000041;", "&#xg;", "&#12a;", "&#x-41;", "&#--65;", "&#-;", "&#+;", "& amp;", "&a\u0000;", "&apos;&APOS;&Apos;", "&\u0130;", "x&",
        )
        return ParityLane(
            "html-text", "com.kaiharimoto.mastertool.core.ai.web.HtmlText: decode",
            refs.mapIndexed { i, s -> ParityCase("references ${i + 1}", buildJsonObject { put("text", s) }, buildJsonObject { put("decoded", HtmlText.decode(s)) }) },
        )
    }
}
