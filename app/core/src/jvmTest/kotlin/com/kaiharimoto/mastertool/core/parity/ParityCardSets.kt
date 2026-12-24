package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.remote.CardSetRelease
import com.kaiharimoto.mastertool.core.remote.CardSetReleases
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.ydk.FileNames
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * The printed sets of YGOPRODeck's cardsets.php as the deck's picture reads them (`CardSetRelease`), and the newest one out on
 * a day (`CardSetReleases.latest`). Every set is made up. And what that picture, and anything else shared, is called as a file.
 */
internal object ParityCardSets {

    fun lanes(): List<ParityLane> = listOf(
        ParityLane("card-sets", "com.kaiharimoto.mastertool.core.remote: CardSetRelease read by YgoProDeckApi.json, CardSetReleases.latest", cases()),
        ParityLane("file-names", "com.kaiharimoto.mastertool.core.ydk.FileNames.safe", names()),
    )

    private fun row(name: String, code: String, cards: Any, date: String?) =
        """{"set_name":"$name","set_code":"$code","num_of_cards":$cards${date?.let { ",\"tcg_date\":\"$it\"" } ?: ""}}"""

    private fun cases(): List<ParityCase> = buildList {
        val shelf = listOf(
            row("Made-up Harvest", "MUHA", 100, "2026-07-02"),
            row("Made-up Lanterns", "MULA", 126, "2026-09-04"),
            row("A promo on the same day", "MUPR", 3, "2026-09-04"),
            row("Made-up Tides", "MUTI", 8, "2026-10-08"),
            row("Never out", "MUNO", 1, null),
            row("A word for a day", "MUWO", 900, "soon"),
        ).joinToString(",", "[", "]")
        fun case(name: String, text: String, vararg days: String) = add(
            ParityCase(
                name,
                buildJsonObject {
                    put("text", text)
                    put("days", buildJsonArray { days.forEach { add(it) } })
                },
                ParityJson.outcome {
                    val sets = YgoProDeckApi.json.decodeFromString(ListSerializer(CardSetRelease.serializer()), text)
                    buildJsonObject {
                        put("sets", buildJsonArray { sets.forEach { add("${it.name}|${it.code}|${it.cards}|${it.tcgDate}") } })
                        put("latest", buildJsonArray { days.forEach { d -> add(CardSetReleases.latest(sets, d)?.let { "${it.name}|${it.cards}" }) } })
                    }
                },
            ),
        )
        val days = arrayOf("2020-01-01", "2026-07-01", "2026-07-02", "2026-09-03", "2026-09-26", "2026-10-07", "2026-10-08", "9999-12-31", "", "soon")
        case("a shelf", shelf, *days)
        case("nothing printed", "[]", *days)
        case("two as large on one day", "[${row("The first", "A", 5, "2026-01-01")},${row("The second", "B", 5, "2026-01-01")}]", *days)
        case("the larger comes last", "[${row("The small", "A", 5, "2026-01-01")},${row("The large", "B", 6, "2026-01-01")}]", *days)
        case("the older comes last", "[${row("The new", "A", 5, "2026-02-01")},${row("The old", "B", 60, "2026-01-01")}]", *days)
        case("fewer than no cards", "[${row("The owing", "A", -4, "2026-01-01")},${row("The bare", "B", 0, "2026-01-01")}]", *days)
        val dates = listOf("2026-1-01", "2026-01-1", "02026-01-01", "2026-01-01 ", " 2026-01-01", "2026/01/01", "20260-1-01", "2026-13-99", "0000-00-00", "202a-01-01", "2026-01-0b", "")
        case("days that are none", dates.mapIndexed { i, d -> row("Number $i", "", i, d) }.joinToString(",", "[", "]"), *days)
        case("only its name", """[{"set_name":"Bare"}]""", *days)
        case("no name", """[{"set_code":"MU","tcg_date":"2026-01-01"}]""")
        case("a null name", """[{"set_name":null}]""")
        case("nulls where a default stands", """[{"set_name":"Nulls","set_code":null,"num_of_cards":null,"tcg_date":null}]""", *days)
        case("a number in quotes and a name without", """[{"set_name":Bare,"set_code":12,"num_of_cards":"40","tcg_date":"2026-01-01"}]""", *days)
        case("a day that is a number", """[{"set_name":"N","tcg_date":20260101}]""", *days)
        case("a number that is none", """[{"set_name":"N","num_of_cards":"many"}]""")
        case("a number too large", """[{"set_name":"N","num_of_cards":2147483648}]""")
        case("a key it does not know, and one twice", """[{"set_name":"N","set_image":{"a":[1]},"set_name":"M","num_of_cards":1,"num_of_cards":2,"tcg_date":"2026-01-01"}]""", *days)
        case("one bad row fails them all", """[{"set_name":"N"},7]""")
        case("an object for a list", """{"error":"none"}""")
        case("not JSON", "<html>")
        case("nothing at all", "")
    }

    /** A person's words made a file's name (`FileNames.safe`), as a deck, its picture and a backup are shared by. */
    private fun names(): List<ParityCase> = buildList {
        fun case(name: String, words: String) =
            add(ParityCase(name, buildJsonObject { put("name", words) }, JsonPrimitive(FileNames.safe(words))))
        val han = Char(0x9f8d).toString()
        val pair = String(Character.toChars(0x1f0cf))
        val e = Char(0xe9).toString()
        val plain = listOf(
            "Deck.ydkx", "Spring: first/second.ydk", "a\\b*c?d\"e<f>g|h.png", "", " ", ".", "...", ".ydk", " . .ydk", "..ydkx.", "name.", "name .ydk ",
            "name. ydk", "a.b.c.ydk", "line\nend\ttab.ydk", "nul${Char(0)}del${Char(0x7f)}c1${Char(0x9f)}no${Char(0xa0)}.ydk", ":::", ":a:", "a.:::", "$han $han.ydkx",
            "$pair.ydkx", "deck 2026-01-01.png", "a./b", "a/.b", "x.y/z", "   three   .   ydk   ",
        )
        plain.forEachIndexed { i, words -> case("words $i", words) }
        for (n in 9..14) {
            case("an ending of $n", "a." + "x".repeat(n - 1))
            case("an ending of $n in pairs", "a." + "x".repeat((n - 1) % 2) + pair.repeat((n - 1) / 2))
        }
        for (n in listOf(1, 170, 174, 175, 176, 179, 180, 181, 182, 400)) case("$n letters", "x".repeat(n) + ".ydkx")
        for (n in listOf(180, 181, 300)) case("$n letters, no ending", "x".repeat(n))
        for (n in listOf(87, 88, 90, 91)) case("$n letters of two bytes", e.repeat(n) + ".ydkx")
        for (n in listOf(57, 58, 59, 60, 61)) case("$n of three", han.repeat(n) + ".ydkx")
        for (n in listOf(43, 44, 45, 46)) case("$n of four", pair.repeat(n) + ".ydk")
        for (n in listOf(172, 173, 174, 175)) case("$n letters and then spaces", "x".repeat(n) + " . " + "y".repeat(20) + ".ydkx")
        case("a dot far from the end of a long name", "x".repeat(100) + "." + "y".repeat(120))
        case("a dot at the head of a long name", "." + "y".repeat(200))
        case("a long ending of long letters", "z".repeat(200) + "." + han.repeat(11))
    }
}
