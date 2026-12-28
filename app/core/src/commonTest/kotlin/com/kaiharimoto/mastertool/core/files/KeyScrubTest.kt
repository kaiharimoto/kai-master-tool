package com.kaiharimoto.mastertool.core.files

import com.kaiharimoto.mastertool.core.async.Background
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlin.time.measureTime

/** What a log leaves out ([KeyScrub]). Every key here is made up. */
class KeyScrubTest {
    private val made = "madeup0123456789abcdef"

    private fun gone(text: String) = assertFalse(made in KeyScrub.scrub(text), KeyScrub.scrub(text))

    @Test
    fun keysAndLoginsAreLeftOut() {
        listOf(
            "sk-$made", "sk-ant-api03-$made", "xai-$made", "gsk_$made", "ghp_$made", "github_pat_$made", "AIza$made", "ya29.$made",
            "GOCSPX-$made", "eyJ$made.$made.$made", "eyJ$made.$made.$made.$made.$made", "eyJmadeup" + ".a".repeat(20) + made, "1//0$made", "Authorization: Bearer $made", "authorization=Basic $made",
            "x-goog-api-key: $made", "https://page.example/a?key=$made&x=1", "https://some:$made@page.example/dav", "client_secret=$made",
            """{"access_token":"$made","expires_in":3600}""", """{"refresh_token" : "$made"}""", """{\"password\":\"$made\"}""",
            """{"connection:c1":"$made"}""", """{"operator:token":"$made","sync:webdav":"$made"}""", "Failed to parse literal '$made' as an int",
            "For input string: \"$made\"",
        ).forEach(::gone)
    }

    @Test
    fun aParsersErrorKeepsWhatWentWrongAlone() {
        for (text in listOf("""{"connection:c1":"$made""", """{"c1":$made}""", """[1,2,"$made", oops]""", "$made")) {
            val e = runCatching { Json.parseToJsonElement(text).let { it as kotlinx.serialization.json.JsonObject } }.exceptionOrNull() ?: continue
            val said = Background.words(IllegalStateException("It does not read: ${e.message}", e))
            assertFalse(made in said, said)
            assertTrue("It does not read" in said, said)
            val trace = e.stackTraceToString()
            gone(trace)
            // Every frame, whatever each system calls one: Node keeps the ten nearest alone, so this test's own may not be among them.
            val frames = trace.lines().filter { it.trimStart().startsWith("at ") }
            assertTrue(frames.isNotEmpty(), trace)
            assertEquals(frames, KeyScrub.scrub(trace).lines().filter { it.trimStart().startsWith("at ") }, "the trace's frames are kept")
        }
    }

    @Test
    fun aValueIsLeftOutWholeWhateverItHolds() {
        for (value in listOf("ab&cdefghij", "made up words", "made;up,words", "12345", "7", "b) c] d} <e>", "it's", "tab\there")) {
            for (text in listOf("""{"password":"$value","n":1}""", """{"secret" : "$value"""", """{\"passcode\":\"$value\",\"n\":1}""", "password=\"$value\" n")) {
                val said = KeyScrub.scrub(text)
                assertFalse(value in said, said)
                assertEquals("n" in text.substringAfterLast(value), "n" in said.substringAfterLast(KeyScrub.PLACE), said)
            }
        }
        assertEquals("""{"password":"${KeyScrub.PLACE}","n":1}""", KeyScrub.scrub("""{"password":"a\"b, c","n":1}"""))
        for (text in listOf(
            "password=ab&$made", "passcode: 12345", "https://me:made/$made@page.example/x", "https://me:made@$made@page.example", "https://$made@page.example",
            "Bearer\t$made", "key=<$made>", "key=[$made]", "token: ($made)",
        )) assertFalse(made in KeyScrub.scrub(text) || "12345" in KeyScrub.scrub(text) || "made/" in KeyScrub.scrub(text), KeyScrub.scrub(text))
    }

    @Test
    fun aBareValueAfterAQuotedNameIsLeftOutAndTheRestStays() {
        val p = KeyScrub.PLACE
        for ((text, left) in listOf(
            """{"passcode":123456}""" to """{"passcode":$p}""", """{"password":12345,"n":1}""" to """{"password":$p,"n":1}""",
            """{"token":$made}""" to """{"token":$p}""", """["x",{"secret" : 7},2]""" to """["x",{"secret" : $p},2]""",
            """{\"passcode\":123456,\"n\":1}""" to """{\"passcode\":$p,\"n\":1}""", "{'password':12,'n':1}" to "{'password':$p,'n':1}",
        )) {
            assertEquals(left, KeyScrub.scrub(text))
            assertEquals(left, KeyScrub.scrub(left))
        }
        for (same in listOf("""{"password":null,"token":false}""", """{"token":4,"tokens":1200000}""")) assertEquals(same, KeyScrub.scrub(same))
    }

    @Test
    fun aHeaderAFlagAndAnAnswerAreLeftOut() {
        val p = KeyScrub.PLACE
        for ((text, left) in listOf(
            "Authorization: Token $made" to "Authorization: $p", "Proxy-Authorization: Bearer $made" to "Proxy-Authorization: $p",
            "Authorization: Digest username=\"some\", response=\"$made\"\nnext" to "Authorization: $p\nnext",
            """{"Authorization":"Token $made","n":1}""" to """{"Authorization":"$p","n":1}""",
            "Cookie: session=$made; b=2\nnext" to "Cookie: $p\nnext", "set-cookie: s=$made; Path=/" to "set-cookie: $p", """{"cookie":"s=$made"}""" to """{"cookie":"$p"}""",
            "tunnel run --token $made --url x" to "tunnel run --token $p --url x", """["--token","$made","x"]""" to """["--token","$p","x"]""",
            "--api-key '$made'" to "--api-key '$p'", "GET /?state=$made&code=4/$made&x=1" to "GET /?state=$p&code=$p&x=1",
            "authorization=Token $made x" to "authorization=$p x", "grant=a&code_verifier=$made&x=1" to "grant=a&code_verifier=$p&x=1",
            "/a?X-Amz-Date=1&X-Amz-Signature=$made" to "/a?X-Amz-Date=1&X-Amz-Signature=$p", "--${"my-".repeat(12)}token $made" to "--${"my-".repeat(12)}token $p",
            "Incorrect API key provided: abcd****wxyz." to "Incorrect API key provided: $p",
        )) {
            assertEquals(left, KeyScrub.scrub(text))
            assertEquals(left, KeyScrub.scrub(left))
        }
    }

    @Test
    fun aVeryLongLineIsGoneOver() {
        val long = "a\\\\b\\n ".repeat(40_000)
        for (text in listOf("{\"password\":\"$long", "{\\\"token\\\":\\\"$long", "password=$long", "https://$long", "JSON input: $long", long))
            assertTrue(KeyScrub.scrub(text).isNotEmpty())
        // A line that begins the same thing over and over is not read again from each beginning.
        for (piece in listOf("-", "--a", "--key", "://", "://a:", "://a:b", "https://a:b/c?d=", "Bearer ", "authorization=a ", "key ", "token:", "JSON input:", "for input '", "\"a:", "\\\"", "eyJ", "eyJaaaaaa.", "sk-", "1//", "?code=", "cookie:", " ")) {
            val line = piece.repeat(100_000 / piece.length)
            val took = measureTime { KeyScrub.scrub(line) }
            assertTrue(took.inWholeMilliseconds < 3_000, "$piece took $took")
        }
        // A long name or password is left out whole, whatever it holds.
        for (long in listOf("p/", "@p", "p:")) for (text in listOf("https://me:${long.repeat(1_500)}$made@page.example/a", "https://${"n".repeat(3_000)}:$made@page.example", "x://b/https://me:$made/${long.repeat(1_500)}@page.example"))
            gone(text)
        assertEquals("https://${KeyScrub.PLACE}@page.example/a", KeyScrub.scrub("https://me:${"p/@".repeat(1_500)}@page.example/a"))
        assertEquals("x://b:80/https://${KeyScrub.PLACE}@page.example", KeyScrub.scrub("x://b:80/https://me:ma/$made@page.example"))
        // A log's line is cut before it is gone over, and says no more than it may.
        assertEquals(600, KeyScrub.line("word ".repeat(100_000), 600).length)
        assertEquals("No.  12:00  closed", KeyScrub.line("No.\r\n12:00  closed", 600), "one line, whichever sign ends one")
        gone(KeyScrub.line("password=$made\nnext ".repeat(10_000), 600))
        assertEquals("said ", KeyScrub.line("said https://me:$made${"p".repeat(5_000)}@page.example", 600))
        assertEquals(KeyScrub.PLACE, KeyScrub.line("https://me:$made${"p".repeat(5_000)}@page.example", 600))
        // Nor is one shown for want of the quote that a cut took.
        for (quote in listOf("'", "\"")) gone(KeyScrub.line("For input string: $quote$made ${"word ".repeat(2_000)}$quote", 600))
        assertEquals("a b", KeyScrub.line("a\nb", 9))
    }

    @Test
    fun whatWasLeftOutOnceStaysAsItWasSaid() {
        for (text in listOf("password=$made x", "key=<$made>", "{\"token\":\"$made\"}", "Bearer $made", "https://me:$made@page.example/a", "https://me@page.example", "sk-$made")) {
            val once = KeyScrub.scrub(text)
            assertEquals(once, KeyScrub.scrub(once), text)
        }
    }

    @Test
    fun ordinaryLinesAreLeftAsTheyAre() {
        for (line in listOf(
            "started \u00b7 Linux 6.1 \u00b7 memory 200 MB of 4096 MB",
            "failed in the background \u00b7 the art library \u00b7 IOException: no space left \u00b7 at a.b.C.d(C.kt:12)",
            """{"id":"r1","provider":"anthropic","model":"m1","rounds":[{"input":10,"output":1,"tokens":4}],"usage":{"input":1200}}""",
            "study: step 3 of 9, https://page.example/a/b?x=1", "https://page.example/@name/course", "http://localhost:8443/@name/a@b", "token: 4, tokens: 1200",
            "a code of 12 cards", "a session of an hour", "cookies: 3 kept", "ended with code: 137", "--url http://localhost:8080 --no-token", "the token was not kept", "crew c1: ended, budget spent, 12 of 12 tasks",
        )) assertEquals(line, KeyScrub.scrub(line))
    }
}
