package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.files.KeyScrub
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import kotlinx.serialization.json.JsonPrimitive

/*
 * `key-scrub`: what a log and a crash leave out (`KeyScrub`), each pattern at its edges and all of them in their order. Every
 * key here is made up, and is only the words "made up" and digits in a service's shape.
 */
internal object ParityKeyScrub {
    fun lane(): ParityLane = ParityLane("key-scrub", "com.kaiharimoto.mastertool.core.files.KeyScrub", cases())

    private const val MADE = "madeup0123456789abcdef"

    private val lines = listOf(
        "", " ", "nothing of the kind", "\u00e9\ud83d\ude00\n",
        // The shapes services give their keys, whole, a character short, in capitals, and joined to a word.
        "sk-$MADE", "sk-ant-api03-$MADE", "sk-abcde", "sk-abcdef", "SK-$MADE", "ask-$MADE", "_sk-$MADE", "-sk-$MADE", "sk-a-b_c-", "\u00e9sk-$MADE",
        "e\u0301sk-$MADE", "\u0301sk-$MADE", " \u0301sk-$MADE", "7\u0301\u0302sk-$MADE", "\ud835\udc00\u0301sk-$MADE", "\ud83d\ude00\u0301sk-$MADE", "\u2167\u0301sk-$MADE", "e\ud834\udd85sk-$MADE", "e\ud834\udd85\u0301sk-$MADE", "e\u0301\ud834\udd85sk-$MADE",
        "xai-$MADE", "xai-abcde", "gsk_$MADE", "gsk_abcde", "gsk_abc-def", "gsk_abcdef-ghi", "ghp_$MADE", "gho_$MADE", "gh1_$MADE", "ghP_$MADE", "gh_$MADE", "ghp_abcde", "ghp_abcdef-ghi", "ghp_abc-defghi",
        "github_pat_$MADE", "github_pat_abcde", "AIza$MADE", "AIzaabcde", "aiza$MADE", "ya29.$MADE", "ya29.a.b-c_d.e f", "ya29$MADE", "ya29.abcde",
        "GOCSPX-$MADE", "gocspx-$MADE", "eyJ$MADE.$MADE.$MADE", "eyJ$MADE", "eyJ$MADE.", "eyJ$MADE..$MADE", "eyJ$MADE.a.-._.", "eyJabcde.abcdef", "eyJabcdef.a",
        "1//0$MADE", "1//012345678", "1//0123456789", "11//0$MADE", "a1//0$MADE", "http://1//0$MADE", "1/0$MADE",
        "two: sk-$MADE and sk-other$MADE, then ghp_$MADE.",
        // A header's scheme.
        "Bearer $MADE", "bearer   $MADE", "BEARER $MADE", "Bearer\t$MADE", "Bearer abcde", "Bearer abcdef", "forbearer $MADE", "Bearer $MADE==", "Basic a~b+c/d=e:f-g.h!",
        "Bas\u0131c $MADE", "BAS\u0130C $MADE", "Ba\u017fic $MADE", "Basic $MADE\u00e9", "Authorization: Bearer $MADE", "authorization=Basic $MADE", "Basic  ", "Bearer <left out>",
        // A value under a name that says so.
        "x-goog-api-key: $MADE", "https://page.example/a?key=$MADE&x=1", "client_secret=$MADE", "password = '$MADE'", "passcode:$MADE;", "to\u212aen: $MADE", "\u212aey=$MADE",
        "PASSWORD=$MADE", "pa\u017f\u017fword=$MADE", "author\u0131zation: $MADE", "key: abcde", "key: abcdef", "key:abc,def", "key=\n\n$MADE", "key\u000b:\u000c$MADE", "key\u00a0:$MADE",
        "key\u001c:$MADE", "monkey: bananas", "keyboard: $MADE", "key $MADE", "tokens: $MADE", "token\"$MADE", "token\\\"$MADE", "token\\\" : \\\"$MADE\\\"", "token\\\\\": $MADE",
        "token'': $MADE", "token:: $MADE", "token:=$MADE", "token=\"\"$MADE", "key=$MADE)", "key=(${MADE})", "key=[${MADE}]", "key={$MADE}", "key=<$MADE>", "key=caf\u00e9\ud83d\ude00\ud83d\ude00", "key=\ud83d\ude00\ud83d\ude00\ud83d\ude00",
        "secret: secret: $MADE", "passwordtoken=$MADE", "tokenkey=abcdef",
        """{"access_token":"$MADE","expires_in":3600}""", """{"refresh_token" : "$MADE"}""", """{\"password\":\"$MADE\"}""", """{"tokens":4,"key":1234567}""", """{"key":null,"token":false}""",
        // A member of the keys file.
        """{"connection:c1":"$MADE"}""", """{"operator:token":"$MADE","sync:webdav":"$MADE"}""", """{\"sync:x\":\"$MADE\"}""", """{"a:b":"c"}""", """{"a:b":""}""", """{"A:b":"c"}""",
        """{"a:":"c"}""", """{":b":"c"}""", """{"a:b" : "c d\"e"}""", """{"a:b":"c""", "\"a:b\":\"c\nd\"", """{"a:b::c.d-e_f":"g"}""", """{"a:b c":"d"}""", """{"a1:b":"c"}""", """{\"a:b":"c"}""",
        """{"a:b":c}""", """{"a:b\\":"c"}""", """"x":"a:b":"c"""", "\"sync:x\"\n:\n\"two words of it\"",
        // What a reader of numbers quotes.
        "Failed to parse literal '$MADE' as an int", "For input string: \"$MADE\"", "for input '$MADE'", "FOR INPUT  '$MADE'", "for input'$MADE'", "parse literal ''", "parse literal '", "parse literal 'a\nb'",
        "parse literal 'it's'", "input string: 'a\"b' c", "input string:\"a'b\"", "input string \"$MADE\"", "For \u0131nput string: \"x\"", "For input string: \"\" (radix 16)", "for input string: x",
        // What a parser quotes: to the trace's first frame, its line's end, or 4,000 characters on.
        "Unexpected JSON token at offset 3\nJSON input: {\"a\":\"$MADE", "JSON input: x\ny z\n\tat a.b.C(C.kt:1)\n\tat a.D(D.kt:2)", "JSON input:\n\tat a.b.C(C.kt:1)", "JSON input: x\\n\\tat a.b\\n\\tat c",
        "JSON input: x\n\tat", "JSON input: x\n at a.b", "JSON input: x\ny\n", "JSON input:", "json input: $MADE x", "JSON input: a JSON input: b\nc", "JSON input: a\n\tat b\nJSON input: c\nd",
        "JSON input: " + "x".repeat(3_998) + "\ny\n\tat a.b", "JSON input:" + "x".repeat(3_999) + "\n\tat a.b", "JSON input:" + "x".repeat(4_000) + "\n\tat a.b", "JSON input:" + "x".repeat(4_001) + "\n\tat a.b",
        "JSON input:x\n" + "\ud83d\ude00".repeat(3_998) + "\n\tat a.b", "JSON input:x\n" + "\ud83d\ude00".repeat(3_999) + "\n\tat a.b",
        // A login in an address. (No host here may read as somebody's e-mail address.)
        "https://some:$MADE@page/dav", "https://some@page", "https://@page", "https://so me@page", "https://some/one@page", "https://so'me@page", "ftp://a:b@c://d:e@f", "://x@", "https://a@b@c", "https://some:\ud83d\ude00@page",
        "https://user:sk-$MADE@page", "https://page?token=$MADE@x",
        // Two at once, the order of the patterns, and what is left alone.
        "Authorization: Bearer sk-$MADE", "key=sk-$MADE", """{"connection:c1":"Bearer $MADE"}""", "parse literal 'key=$MADE'", "JSON input: key=$MADE\nkey=$MADE",
        "started \u00b7 Linux 6.1 \u00b7 memory 200 MB of 4096 MB", "failed in the background \u00b7 the art library \u00b7 IOException: no space left \u00b7 at a.b.C.d(C.kt:12)",
        """{"id":"r1","provider":"made-up","model":"m1","rounds":[{"input":10,"output":1,"tokens":4}],"usage":{"input":1200}}""",
        "study: step 3 of 9, https://page.example/a/b?x=1", "crew c1: ended, budget spent, 12 of 12 tasks", "<left out>", "key=<left out>",
    )

    /** What a shaken line has put in. */
    private val pieces = listOf(
        "sk-", "ghp_", "gsk_", "AIza", "ya29.", "eyJ", "1//", "Bearer ", "basic ", "key", "token", "secret", "authorization", ":", "=", "\"", "'", "\\", "\\\"", " ", "\n", "\n\tat ", "\\n\\tat ", "JSON input:",
        "for input ", "parse literal ", "input string:", "://", "@", "sync:x", "abcdef", "012345", "-", "_", ".", "\u0301", "\u00e9", "\u212a", "\u0131", "\u017f", "\ud83d\ude00", "&", "}", "<",
    )

    private fun cases(): List<ParityCase> = listOf(
        case("constants", "constants", expect = JsonPrimitive(KeyScrub.PLACE)),
    ) + (lines + ParityStir.texts("a line logged", lines, pieces)).distinct().chunked(20).mapIndexed { i, some ->
        case("lines ${i + 1}", "scrub", "texts" to words(some), expect = words(some.map(KeyScrub::scrub)))
    }
}
