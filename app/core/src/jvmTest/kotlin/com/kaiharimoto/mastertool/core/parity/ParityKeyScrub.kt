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
        "Bearer $MADE", "bearer   $MADE", "BEARER $MADE", "Bearer\t$MADE", "Bearer \t $MADE", "Bearer\n$MADE", "Bearer\u000b$MADE", "Bearer abcde", "Bearer abcdef", "forbearer $MADE", "Bearer $MADE==", "Basic a~b+c/d=e:f-g.h!",
        "Bas\u0131c $MADE", "BAS\u0130C $MADE", "Ba\u017fic $MADE", "Basic $MADE\u00e9", "Authorization: Bearer $MADE", "authorization=Basic $MADE", "Basic  ", "Bearer <left out>",
        // A value under a name that says so.
        "x-goog-api-key: $MADE", "https://page.example/a?key=$MADE&x=1", "client_secret=$MADE", "password = '$MADE'", "passcode:$MADE;", "to\u212aen: $MADE", "\u212aey=$MADE",
        "PASSWORD=$MADE", "pa\u017f\u017fword=$MADE", "author\u0131zation: $MADE", "key: abcde", "key: abcdef", "key:abc,def", "key=\n\n$MADE", "key\u000b:\u000c$MADE", "key\u00a0:$MADE",
        "key\u001c:$MADE", "monkey: bananas", "keyboard: $MADE", "key $MADE", "tokens: $MADE", "token\"$MADE", "token\\\"$MADE", "token\\\" : \\\"$MADE\\\"", "token\\\\\": $MADE",
        "token'': $MADE", "token:: $MADE", "token:=$MADE", "token=\"\"$MADE", "key=$MADE)", "key=(${MADE})", "key=[${MADE}]", "key={$MADE}", "key=<$MADE>", "key=caf\u00e9\ud83d\ude00\ud83d\ude00", "key=\ud83d\ude00\ud83d\ude00\ud83d\ude00",
        "secret: secret: $MADE", "passwordtoken=$MADE", "tokenkey=abcdef",
        """{"access_token":"$MADE","expires_in":3600}""", """{"refresh_token" : "$MADE"}""", """{\"password\":\"$MADE\"}""", """{"tokens":4,"key":1234567}""", """{"key":null,"token":false}""",
        // Its value whole, whatever it holds: in quotes, in apostrophes, escaped once, and with none.
        """{"password":"ab&cdefghij","n":1}""", """{"password":"made up words"}""", """{"passcode":"12345"}""", """{"secret":"7"}""", """{"password":""}""", """{"password":"a\"b, c","n":1}""", """{"password":"a\\","n":1}""",
        """{"password":"a\\\"b","n":1}""", """{"password":"a""", "{\"password\":\"a\\\nb\"", "{\"password\":\"a\nb\"", """{"password":"a\""", "password:\"\u00e9\\\ud83d\ude00\ud83d\ude00\" n", """password':"x" n""", """password\":"x" n""", "password\"\":\"x\"",
        "key = 'it is' n", "token='a\"b\\' n'", "token=''", "token='a\nb'", "'password':'x' n", "\"password\" = 'x' n", "secret='x",
        """{\"secret\":\"made up\",\"n\":1}""", """{\"secret\":\"a\\\"b\",\"n\":1}""", """{\"secret\":\"a\\nb\",\"n\":1}""", """{\"secret\":\"a\\","n":1}""", """{\"secret\":\"a\\\\\"b\"}""", """{\"secret\":\"a""", """{\"secret\":\"\"}""", """{\"secret\":\"a"b""",
        """{\"secret":\"a\"}""", """{"secret\":\"a\"}""", "{\\\"secret\\\":\\\"a\\\nb", """{\"secret\" = \"a b\" }""", """{\\"secret\\":\\"a b\\"}""",
        "password=ab&cd,ef;gh) x", "password=<left out> x", "password=<leftover> x", "password=<lef x", "password: <left out>,b", "passcode: 1", "secret=\\x", "secret:=x y", "password =\n x y", "my_password=x", "password= ",
        "key=<$MADE>", "key=[$MADE]", "token: ($MADE)", "key=(abcde", "key=[abcde", "key=<abcde", "key=((abcde", "key=((abcd", "key=<<$MADE>", "key={abcdef}", "token: 4, tokens: 1200", "key=<left out>", "key=<leftov>", "key=<leftover>",
        "password=\"" + "a\\\\".repeat(249) + "b\" n", "password=\"" + "a\\\\".repeat(250) + "b\" n", "password=\"" + "a\\\\".repeat(251) + "b\" n", "password=\"" + "\\\\".repeat(499) + "b\" n", "password=\"" + "\\\\".repeat(500) + "b\" n",
        "token\\\":\\\"" + "a\\\\\\\"".repeat(250) + "b\\\" n", "token\\\":\\\"" + "a\\\\\\\"".repeat(251) + "b\\\" n",
        // A bare value after a quoted name, to what ends it.
        """{"passcode":123456}""", """{"password":12345,"n":1}""", """{"token":$MADE}""", """["x",{"secret" : 7},2]""", """{\"passcode\":123456,\"n\":1}""", "{'password':12,'n':1}", "'key'=abcdef]x", """{"key":abcde}""", """{"key":abcdef}""",
        """{"password":a&b;c)d>e,f}""", """{"password":null,"token":false}""", """{"password":true}""", """{"password":false}""", """{"password":nullable}""", """{"password":NULL}""", """{"password":nul}""", """{"token":4,"tokens":1200000}""",
        """{"password":<left out>,"n":1}""", """{"password":<left}""", """{"key":<left out>}""", """{"key":(abcdef)}""", """{"password\\":12}""", """{"password"":12}""", """{"password":}""", "password=null", "password=false x", "password=null,1", "passcode: true",
        // A member of the keys file.
        """{"connection:c1":"$MADE"}""", """{"operator:token":"$MADE","sync:webdav":"$MADE"}""", """{\"sync:x\":\"$MADE\"}""", """{"a:b":"c"}""", """{"a:b":""}""", """{"A:b":"c"}""",
        """{"a:":"c"}""", """{":b":"c"}""", """{"a:b" : "c d\"e"}""", """{"a:b":"c""", "\"a:b\":\"c\nd\"", """{"a:b::c.d-e_f":"g"}""", """{"a:b c":"d"}""", """{"a1:b":"c"}""", """{\"a:b":"c"}""",
        """{"a:b":c}""", """{"a:b\\":"c"}""", """"x":"a:b":"c"""", "\"sync:x\"\n:\n\"two words of it\"",
        // What a reader of numbers quotes.
        "Failed to parse literal '$MADE' as an int", "For input string: \"$MADE\"", "for input '$MADE'", "FOR INPUT  '$MADE'", "for input'$MADE'", "parse literal ''", "parse literal '", "parse literal 'a\nb'",
        "parse literal 'it's'", "input string: 'a\"b' c", "input string:\"a'b\"", "input string \"$MADE\"", "For \u0131nput string: \"x\"", "For input string: \"\" (radix 16)", "for input string: x", "for input string: \"x y", "for input 'x\ny'", "for input '\"x\"", "for input '",
        // What a parser quotes: to the trace's first frame, its line's end, or 4,000 characters on.
        "Unexpected JSON token at offset 3\nJSON input: {\"a\":\"$MADE", "JSON input: x\ny z\n\tat a.b.C(C.kt:1)\n\tat a.D(D.kt:2)", "JSON input:\n\tat a.b.C(C.kt:1)", "JSON input: x\\n\\tat a.b\\n\\tat c",
        "JSON input: x\n\tat", "JSON input: x\n at a.b", "JSON input: x\ny\n", "JSON input:", "json input: $MADE x", "JSON input: a JSON input: b\nc", "JSON input: a\n\tat b\nJSON input: c\nd",
        "JSON input: " + "x".repeat(3_998) + "\ny\n\tat a.b", "JSON input:" + "x".repeat(3_999) + "\n\tat a.b", "JSON input:" + "x".repeat(4_000) + "\n\tat a.b", "JSON input:" + "x".repeat(4_001) + "\n\tat a.b",
        "JSON input:x\n" + "\ud83d\ude00".repeat(3_998) + "\n\tat a.b", "JSON input:x\n" + "\ud83d\ude00".repeat(3_999) + "\n\tat a.b",
        // A login in an address. (No host here may read as somebody's e-mail address.)
        "https://some:$MADE@page/dav", "https://some@page", "https://@page", "https://so me@page", "https://some/one@page", "https://so'me@page", "ftp://a:b@c://d:e@f", "://x@", "https://a@b@c", "https://some:\ud83d\ude00@page",
        "https://me:made/up@page/x", "https://me:made@up@page", "https://:x@page", "https://me:@page", "https://me:x@", "https://a:b:c@page", "https://page:8443/@name", "https://page:8443/@name/a@b", "https://page:84430/@x", "https://page:844300/@x",
        "https://page:/@x", "https://page:84a/@x", "https://page:8443@x", "https://me:123/x@page", "https://page:\u0661/@x", "https://<a:b@page", "https://a:b<c@page", "https://a:b c@page", "https://page/a:b@c", "https://<left out>@page", "https://a<b@page",
        "https://user:sk-$MADE@page", "https://page?token=$MADE@x",
        // A header to its line's end, whatever its scheme.
        "Authorization: Token $MADE", "Proxy-Authorization: Bearer $MADE", "authorization\t :\t Digest username=\"some\", response=\"$MADE\"\nnext", "Authorization: \"$MADE x\" y", "Authorization:\nnext $MADE", "Authorization: x\\ny z", "Authorization= x y",
        "Cookie: session=$MADE; b=2\nnext", "set-cookie: s=$MADE; HttpOnly", "Cookie: null", "Cookie: <left out> x", "Cookie: <lef x", "a cookie: b c", "acookie: b c", "_cookie: b c", "\u00e9cookie: b c", "e\u0301cookie: b c", "cookies: 3 kept", "coo\u212aie: a b", "a\u017fet-cookie: a b",
        "Cookie:", "Cookie: 'a b", "Cookie: a\rb", "Cookie : \u000bx", "cookie=a b", """{"cookie":"s=$MADE"}""", """{"Authorization":"Token $MADE","n":1}""", """{\"cookie\":\"a b\",\"n\":1}""", "cookie='a b' c", """{"cookie":12345678}""",
        // What a program is started with.
        "tunnel run --token $MADE --url x", """["--token","$MADE","x"]""", """[\"--token\" , \"$MADE\",\"x\"]""", "['--token', '$MADE']", "--api-key '$MADE'", "--api-key \\\"a b", "--api_key\t x,y] z", "--to\u212aen x", "--my\u017fecret x", "--passcode 1", "--password a\"b",
        "--token", "--token ", "--token=$MADE", "--token=abc", "--tokens $MADE", "--no-token --url x", "--token , x", "--token ] x", "--token \\x", "--token \\\\x", "--token \"\"x", "--token\nx", "--token\"x", "--token\" x", "--token\\\\\",\"x", "-token $MADE", "---token x", "--a--token x", "--token--key x",
        "--key null", "--key true,", "--key <left out>", "--key <x", "--token-key-secret x", "--keykey x", "--token token x", "--token --key x",
        // An address's one-time answer and its sign.
        "GET /?state=$MADE&code=4/$MADE&x=1", "?sig=a", "&signature=a#b", "?code=<left out>", "?code=a<b", "?Code=a", "?\u017ftate=a", "?code=null&state=nullx", "?code=", "code=a", "?xcode=a", "?code=a?code=b", "&sig=a'b", "?signatur=a", "ended with code: 137", "a code of 12 cards", "a session of an hour",
        // A key said back.
        "Incorrect API key provided: abcd****wxyz.", "key provided abcdef", "key provided: abcde", "token provided:\tabcdef", "token provided :abcdef", "key provided:abcdef", "key  provided: abcdef", "secret provided: abcdef", "KEY PROVIDED: \"abcdef\"", "key provided: <left out>", "key provided: a,b&c<d", "monkey provided: bananas", "the token was not kept",
        "Authorization: --token $MADE", "--key key=$MADE", "?code=sk-$MADE", "key provided: sk-$MADE x", "--token Bearer $MADE",
        // A scheme after an equals sign, an address's longer names, and a flag of many words.
        "authorization=Token $MADE x", "AUTHORIZATION \t= \tToken  $MADE&x", "authorization=${"w".repeat(20)} $MADE", "authorization=${"w".repeat(21)} $MADE", "authorization=a-b $MADE", "authorization=Token abcde", "authorization=Token\n$MADE", "myauthorization=a bcdefg", "authorization=a <left out>", "authorization=a b,cdefgh",
        "authorization: a=$MADE", "authorization=Token abcdef,g", "a?code_verifier=$MADE&x=1", "&X-Amz-Signature=$MADE", "?x-amz-signature=a", "?code_verify=a", "--${"a".repeat(40)}key x", "--${"a".repeat(41)}key x", "--${"-".repeat(45)}token x", "--${"a".repeat(41)}key --key x", "--${"a".repeat(37)}key-token x",
        // Several addresses run together, and what stands before the last @.
        "x://b/https://me:made/up@page/x", "x://b:80/https://me:made@page", "x://b@c/https://me:made@page", "x://b:80/https://me:ma/de@page", "x://b/y://c/z://d:e@f", "x://b/y://c", "://a:b://c:d@e", "://:x@", "://a:12345/@", "://a:123456/@", "://a:12@/", "://a:/@", "://a/:b@c", "://a@:b@c", "://a:b@c'd:e@f", "://a:b@c x://d:e@f", "://@a:b", "x:///a:b@c", "a://b/:/c://d:e@f", "eyJabcdef.a..b-", "eyJabcdef-.\u00e9",
        // One pattern's match inside another's, which their order settles.
        "Bearer authorization: a b", """"password":"a:b":"c"""", """"password":passcode=a,b""", "Bearer$MADE", "Cookie: <leftover> x", "authorization=$MADE",
        // Two at once, the order of the patterns, and what is left alone.
        "Authorization: Bearer sk-$MADE", "key=sk-$MADE", """{"connection:c1":"Bearer $MADE"}""", "parse literal 'key=$MADE'", "JSON input: key=$MADE\nkey=$MADE",
        "started \u00b7 Linux 6.1 \u00b7 memory 200 MB of 4096 MB", "failed in the background \u00b7 the art library \u00b7 IOException: no space left \u00b7 at a.b.C.d(C.kt:12)",
        """{"id":"r1","provider":"made-up","model":"m1","rounds":[{"input":10,"output":1,"tokens":4}],"usage":{"input":1200}}""",
        "study: step 3 of 9, https://page.example/a/b?x=1", "crew c1: ended, budget spent, 12 of 12 tasks", "<left out>", "key=<left out>",
    )

    /** What a log's line cuts before it goes over it: at a space, 4,000 characters on at the most. */
    private val longs = listOf(
        "", "a\nb", "word ".repeat(900), "said https://me:$MADE${"p".repeat(5_000)}@page", "https://me:$MADE${"p".repeat(5_000)}@page", "a ".repeat(2_000), "a ".repeat(2_000) + "b", "a".repeat(3_999) + " b", "a".repeat(4_000) + " b", "a".repeat(4_000),
        "a".repeat(4_001), "a\u00a0" + "b".repeat(4_000), "a\u2028" + "b".repeat(4_000), "a\u001c" + "b".repeat(4_000), "a\u200b" + "b".repeat(4_000), "password=$MADE\nnext ".repeat(300), "\ud83d\ude00".repeat(1_999) + "a b", "\ud83d\ude00".repeat(1_999) + "ab c", "For input string: \"$MADE ${"word ".repeat(1_000)}\"",
    )

    /** What a shaken line has put in. */
    private val pieces = listOf(
        "sk-", "ghp_", "gsk_", "AIza", "ya29.", "eyJ", "1//", "Bearer ", "basic ", "key", "token", "secret", "authorization", ":", "=", "\"", "'", "\\", "\\\"", " ", "\n", "\n\tat ", "\\n\\tat ", "JSON input:",
        "for input ", "parse literal ", "input string:", "://", "@", "sync:x", "abcdef", "012345", "password", "\\\\", "\\\"", "<left out>", "<", "[", "(", "8443/", "/", ";", "-", "_", ".", "\u0301", "\u00e9", "\u212a", "\u0131", "\u017f", "\ud83d\ude00", "&", "}", "<",
        "cookie", "Set-Cookie: ", "--", "--token ", "--key\",\"", ",", "?code=", "&sig=", "&state=", " provided: ", "Authorization: ", "\t", "null",
    )

    /** A line cut inside a pair, as a file has it: half a character is written as the one that says it could not be. */
    private fun whole(line: String): String = if (line.lastOrNull()?.isHighSurrogate() == true) line.dropLast(1) + "\ufffd" else line

    private fun cases(): List<ParityCase> = listOf(
        case("constants", "constants", expect = JsonPrimitive(KeyScrub.PLACE)),
    ) + (lines + ParityStir.texts("a line logged", lines, pieces)).distinct().chunked(20).mapIndexed { i, some ->
        case("lines ${i + 1}", "scrub", "texts" to words(some), expect = words(some.map(KeyScrub::scrub)))
    } + listOf(9, 200, 600).map { most ->
        val some = longs + "one\r\ntwo\rthree" + ParityStir.texts("a long line logged", longs, pieces)
        case("cut at $most", "line", "texts" to words(some), "most" to JsonPrimitive(most), expect = words(some.map { whole(KeyScrub.line(it, most)) }))
    }
}
