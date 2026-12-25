package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.Admit
import com.kaiharimoto.mastertool.core.ai.code.AgentRecipe
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeCritic
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.ai.code.Mutants
import com.kaiharimoto.mastertool.core.ai.code.PackageHarness
import com.kaiharimoto.mastertool.core.ai.code.PriorPackage
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.search.Prior
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

/*
 * R6.4a, `ai-code`: Ai's own code, and what lets it in. A package and its files as they are stored, the wrong versions of
 * it the app writes, each gate passed and failed with the scripts it asks to be run (running one is the World's), the
 * critic that may only veto, this device's admissions by the file's hash, and what an admitted answer becomes.
 */
internal object ParityAiCode {
    private val plain = Json { }
    private const val MAIN = "function main(args, ygo) {\n  var n = 0; // count < 5 && more\n  for (var i = 0; i < 40; i++) { if (i >= 3 && i != 7) { n = n + 1.5; } }\n  if (n === 0) { return { answer: 0 }; }\n  return { answer: ygo.comb(5, 2) / 0.35, lines: ['a \\'if\\' < b'] };\n}"
    private const val TESTS = "ygo.test.case('odds', function () { ygo.test.eq(main({}, ygo).answer, ygo.comb(5, 2)); ygo.test.near(main({}, ygo).answer, 0.35, 40); });"

    private fun packaged(kind: String = "instrument", main: String = MAIN, tests: String = TESTS, example: String = "{}", name: String = "opener", version: Int = 2) =
        CodePackage(name, version, kind, "The odds of a fair opener", main, tests, example = example)

    private fun text(p: CodePackage) = plain.encodeToString(CodePackage.serializer(), p)
    private fun text(a: Admission) = plain.encodeToString(Admission.serializer(), a)
    private fun data(of: String?): JsonElement? = of?.let { plain.parseToJsonElement(it) }

    private fun gates(vararg ok: Boolean) = Admission(ok.mapIndexed { i, o -> Admission.Gate("gate $i", o, if (i == 1) " " else "words $i") })

    fun lane(): ParityLane {
        val a = Asking()
        stored(a)
        mutants(a)
        admission(a)
        answers(a)
        critic(a)
        return ParityLane(
            "ai-code",
            "com.kaiharimoto.mastertool.core.ai.code: CodePackage, CodeManifest, CodePaths, Admission, Admit, Mutants, PackageHarness, CodeCritic, CodeTools, AgentRecipe, PriorPackage, CodeReading; core.duel.effects.goldfish: GoldfishCodec.target",
            a.cases,
        )
    }

    private fun stored(a: Asking) {
        val full = packaged().copy(
            deckPrint = "p1", library = "l1", admitted = gates(true, true).copy(killed = 3, mutants = 4, survivors = listOf("bound: 1 \u2192 2"), flags = listOf("f"), at = 9L, author = "m1", critic = "m2"),
            parent = 1, why = "a \"why\"", by = "worker", model = "m1", at = 1234567890123L,
        )
        val names = listOf("opener", "a", "", "_a", "9a", "a9_", "a-b", "a b", "\u00c9mber", "x".repeat(40), "x".repeat(41), "\u0661a", "a\u0661", "\ud83c\udccf", "a\u0301")
        a.ask("names", "names", "of" to names) { names.map { CodePackage.validName(it) } }
        val texts = listOf(
            "the whole of one" to text(full), "the least of one" to text(packaged()), "a newer build's" to text(full).dropLast(1) + ",\"later\":{\"a\":[1]},\"at\":7}", "an admission with a key of tomorrow's" to text(full).replace("\"killed\":3", "\"killed\":3,\"judge\":[]"),
            "no tests" to """{"name":"a","version":1,"kind":"prior","summary":"s","main":"m"}""", "a version in words" to """{"name":"a","version":"two","kind":"prior","summary":"s","main":"m","tests":"t"}""",
            "a version as text" to """{"name":"a","version":"2","kind":"prior","summary":"s","main":"m","tests":"t"}""", "nothing" to "", "no JSON" to "{", "none" to null,
        )
        for ((what, t) in texts + ParityStir.documents("packages", texts.mapNotNull { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask("a package, $what", "package", "text" to t) { CodeCodec.read(t)?.let { listOf(text(it), CodeCodec.write(it)) } }
        for ((what, t) in listOf("one" to """{"inUse":{"opener":2,"b":1}}""", "a newer one" to """{"inUse":{"opener":2},"by":"x"}""", "an empty one" to "{}", "blank" to " \n", "none" to null, "torn" to "{\"inUse\":{", "a version in words" to """{"inUse":{"a":"b"}}""")) {
            a.ask("a manifest, $what", "manifest", "text" to t) { CodeCodec.manifest(t)?.let { m -> listOf(m.inUse, CodeCodec.write(m)) } }
        }
        val ways = listOf(packaged(), packaged(name = "9a"), packaged(kind = "recipe"), packaged(version = 3), packaged(version = Int.MAX_VALUE), packaged(name = "", kind = ""))
        for (exists in listOf(listOf(2, Int.MAX_VALUE), emptyList())) {
            a.ask("written over ${exists.size}", "refusal", "deck" to "a deck", "exists" to exists, "of" to ways.map(::text)) {
                ways.map { CodeCodec.refusal(it, { at -> exists.any { v -> at == CodePaths.version("a deck", "opener", v) } }, "a deck") }
            }
        }
        val decks = listOf("d1", "a deck/2", "", "..")
        // The "@" of a version's file is written " at ": the fixtures hold nothing that reads as an address.
        a.ask("where they are kept", "places", "of" to decks) {
            decks.map { listOf(CodePaths.dir(it), CodePaths.version(it, "opener", 2).replace("@", " at "), CodePaths.manifest(it), CodeReading.dir(it), CodeReading.path(it, "opener"), CodeTools.admittedPath(it)) }
        }
        // This device's admissions: by the exact text of the package's file, and only a passed one.
        val file = CodeCodec.write(full)
        val records = mapOf(
            CodeTools.hash(file) to gates(true, true).copy(at = 5L), CodeTools.hash("$file ") to gates(true, false), CodeTools.hash("empty") to Admission(emptyList()),
        )
        val kept = CodeTools.writeAdmitted(records)
        val asked = listOf(file, "$file ", "$file\n", "empty", CodeCodec.write(full.copy(at = 1)))
        for ((what, t) in listOf("kept" to kept, "with a key of tomorrow's" to kept.replace("\"at\": 5", "\"at\": 5, \"device\": \"x\""), "blank" to "", "none" to null, "torn" to kept.dropLast(9), "a list" to "[]")) {
            a.ask("this device's admissions, $what", "admitted", "text" to t, "files" to asked) {
                val r = CodeTools.readAdmitted(t)
                listOf(r.keys.toList(), CodeTools.writeAdmitted(r), asked.map { CodeTools.hash(it) }, asked.map { f -> CodeTools.admittedHere(r, f)?.let(::text) })
            }
        }
        // One let in on nothing before its example was a gate is no admission: its package is judged again.
        fun judged(vararg of: Pair<String, String>) = Admission(of.map { (name, words) -> Admission.Gate(name, true, words) })
        val twice = "checked a second way"
        val none = "its answer is not a number"
        val old = listOf(judged(twice to none), judged(twice to "its number is held to the app's own"), judged(Admit.EXAMPLE to "", twice to none), judged("tests are real" to none), Admission(listOf(Admission.Gate(twice, false, none))))
        val kinds = CodePackage.KINDS + listOf("a kind of tomorrow's", null)
        a.ask("let in on nothing", "nothing", "of" to old.map(::text), "kinds" to kinds) { old.map { o -> kinds.map { Admit.onNothing(o, it) } } }
        val files = listOf("instrument", "classifier").map { CodeCodec.write(packaged(kind = it)) } + "no package"
        a.ask("this device's admissions made on nothing", "admitted", "text" to CodeTools.writeAdmitted(files.associate { CodeTools.hash(it) to old[0] }), "files" to files) {
            val r = files.associate { CodeTools.hash(it) to old[0] }
            listOf(r.keys.toList(), CodeTools.writeAdmitted(r), files.map { CodeTools.hash(it) }, files.map { f -> CodeTools.admittedHere(r, f)?.let(::text) })
        }
        // Its number proves something only where its own example's was checked: never on any other gate's word, nor a refused one's.
        val own = "its number is held to the app's own"
        val may = old + listOf(judged("tests are real" to own), judged(Admit.EXAMPLE to "", twice to own), Admission(listOf(Admission.Gate(twice, true, own), Admission.Gate("its output decodes", false, ""))), Admission(emptyList()))
        a.ask("whether its numbers may prove anything", "vouches", "of" to may.map(::text)) { may.map(Admit::vouches) }
        a.ask("whether they may on this device", "vouches here", "of" to may.map(::text), "files" to files) {
            may.map { m -> files.map { CodeTools.vouchesHere(mapOf(CodeTools.hash(files[0]) to m, CodeTools.hash(files[1]) to m), it) } }
        }
        val both = listOf(gates(true), gates(true, false), Admission(emptyList()), gates(true).copy(author = "m1", critic = "m1"), gates(true).copy(author = " ", critic = " "), gates(true).copy(author = "m1", critic = "m2"), gates(true).copy(author = "m1"))
        a.ask("whether it passed, and who judged it", "passed", "of" to both.map(::text)) { both.map { listOf(it.passed, it.sameModel, it.sameModelWords) } }
        a.ask("the fixed words and numbers", "fixed") {
            listOf(
                CodePackage.KINDS, CodePaths.FOLDER, Admission.SAME_MODEL, Admit.EXAMPLE, Admit.ALONE, Admit.REFERENCES, Admit.MUTANTS_DESK, Admit.MUTANTS_PHONE, Admit.BUDGET_DESK_MS, Admit.BUDGET_PHONE_MS,
                CodeCritic.TOOL, CodeCritic.GATE, CodeCritic.MAX, PackageHarness.SEED, AgentRecipe.PREFIX, AgentRecipe.MOST_STEPS, AgentRecipe.ALLOW, Roles.TALK, PriorPackage.MOST,
                Mutants.COMPARISON, Mutants.BOUND, Mutants.LOGIC, Mutants.CONSTANT, Mutants.BRANCH, Mutants.RETURN, GoldfishCodec.EXAMPLE, GoldfishCodec.MOST_CONDITIONS,
            )
        }
    }

    private fun mutants(a: Asking) {
        val codes = listOf(
            "the sample" to MAIN,
            "each comparison" to "a<b;a<=b;a>b;a>=b;a==b;a!=b;a===b;a!==b",
            "what is no comparison" to "x => y; a << 2; b >> c; a >>> c; f(=>); p<!--q; a<=>b; a=<b; a!>b",
            "logic" to "a && b || c; '&&'; a&&&b; a|b; a||||b",
            "numbers" to "0 1 007 1.5 1.2.3 .5 a1 _2 3px 4_ 5 9223372036854775807 9223372036854775808 0.0 00 1e5 \u0663 \u06603 x.7 8",
            "returns" to "return a; return\nreturn ; return b\nreturn(c); returned; xreturn d; _return e; return_f; return",
            "branches" to "if (a) { b; } else { c; }\nif(a){if (b) { }}\nif a { b }\nifx (a) { b }\nif (a) b; { c; }\nif (d) { e",
            "strings and comments" to "'if (a) { return 1; }' + \"a \\\" < 1\" + `x < 2`; /* 3 < 4 */ 5 // 6 < 7\n8 /* 9 < 1",
            "a return with no mark after it" to "return a + b\n}", "an if with no bracket" to "if ok(a) { b; }", "a string never closed" to "a < 'b < c", "an escape at the end" to "1 'a\\", "a brace in a string" to "if (a) '{' + b; } { 1; } }", "a comment never closed" to "1 < 2 /*/ 3 < 4",
            "a body behind a string" to "if (s == '{') { t(); }", "wide characters" to "'\ud83c\udccf' + \u00e9 < \ud83c\udccf 1", "nothing" to "", "no code" to "// a", "wrong versions that are the same" to "if (a) { } if (b) { /* c */ } if (d) { '' } return null; return  null ; return null\nreturn nulls;",
            "names that hold a word" to "my_if (a) { b(); } if_any (a) { b(); } \$if (a) { b(); } if\$ (a) { b(); } \$return c; my_return c; return\$ c; _return", "spread" to "a < b; c < d; e < f; 1; 2; g && h; return i;",
        )
        val pieces = listOf("if (", "{", "}", "return ", ";", "&&", "||", "<", "<=", "===", "!=", "=>", "1", "0.5", "'", "\"", "`", "/*", "*/", "//", "\n", "\\", "(", ")", "a", "_1", "else ")
        for ((what, src) in codes + ParityStir.texts("codes to break", codes.map { it.second }, pieces).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask("wrong versions of $what", "mutants", "src" to src, "most" to 5) { listOf(Mutants.all(src).map { listOf(it.kind, it.at, it.code, it.words) }, Mutants.pick(src, 5).map { it.code }) }
        val runs = listOf(MAIN to "{}", "m" to " ", "m" to "{\"b\": [1, \"a\\\"'\u00e9\\n\"], \"a\": null, \"b\": 2.50}", "m" to "{", "m" to "'; return 1; '", "m" to "[1]", "m" to "word", "m" to "\"\u2028</script>\"")
        a.ask("how it is run", "harness", "of" to runs, "tests" to TESTS) { runs.map { (m, args) -> listOf(digested(PackageHarness.run(m, args)), PackageHarness.run(m, args).substringAfterLast("(function"), digested(PackageHarness.tests(m, TESTS)), digested(PackageHarness.tests(m, args, seed = 7L)), PackageHarness.isJson(args)) } }
    }

    private const val OK = """[{"name":"odds","ok":true,"err":""}]"""
    private const val BAD = """[{"name":"odds","ok":true,"err":""},{"name":"Odds, twice","ok":false,"err":"eq"}]"""

    private class Said(val data: String?, val err: String = "", val late: Boolean = false)

    /** [p] judged with [runs] as what each script comes to, the last one said again, and [ticks] as the time. */
    private fun admit(a: Asking, name: String, p: CodePackage, runs: List<Said>, phone: Boolean = false, ticks: List<Long> = listOf(0L)) {
        a.ask("the gates, $name", "admit", "package" to text(p), "runs" to runs.map { listOf(it.data, it.err, it.late) }, "phone" to phone, "now" to 77, "ticks" to ticks) {
            val scripts = ArrayList<String>()
            var tick = 0
            val out = Admit.admit(p, { script ->
                val r = runs[minOf(scripts.size, runs.size - 1)]
                scripts += script
                Admit.Ran(data(r.data), r.err, r.late)
            }, phone, 77L, { ticks[minOf(tick++, ticks.size - 1)] })
            listOf(text(out), scripts.size, scripts.map { ParityJson.sha256(it.encodeToByteArray()).take(12) }, tick)
        }
    }

    private fun admission(a: Asking) {
        val ok = Said(OK)
        val bad = Said(BAD)
        val answer = Said("""{"answer":10,"lines":[]}""")
        val all = Mutants.pick(MAIN, Admit.MUTANTS_DESK).size
        admit(a, "all passed", packaged(), listOf(ok, ok) + List(all) { bad } + answer)
        admit(a, "all passed on a phone", packaged(), listOf(ok, ok) + List(Admit.MUTANTS_PHONE) { bad } + answer, phone = true)
        admit(a, "a test that throws", packaged(), listOf(Said(null, "e".repeat(230)), ok))
        admit(a, "no test", packaged(), listOf(Said("[]"), Said("[]")))
        admit(a, "no report", packaged(), listOf(Said("{}")))
        admit(a, "a test that fails", packaged(), listOf(bad, bad))
        admit(a, "another report the second time", packaged(), listOf(ok, bad))
        admit(a, "the same report in another order", packaged(), listOf(ok, Said("""[{"err":"","ok":true,"name":"odds"}]""")) + List(all) { bad } + answer)
        admit(a, "tests that ask nothing of the app", packaged(tests = "ygo.test.case('a', function () { ygo.test.eq(main({}).answer, 0.35); ygo.test.near(x, 40); ygo.test.eq(y, 0.35); });"), listOf(ok, ok))
        for (n in listOf(all / 2 - 1, all / 2, all / 2 + 1)) admit(a, "$n of its wrong versions caught", packaged(), listOf(ok, ok) + List(n) { if (it % 2 == 0) bad else Said(null, "it threw") } + List(all - n) { if (it == 1) Said(null, "", late = true) else ok } + answer)
        admit(a, "caught only by running out of time", packaged(), listOf(ok, ok) + List(all) { Said(BAD, "slow", late = true) })
        admit(a, "the budget spent", packaged(), listOf(ok, ok, bad), ticks = listOf(1_000L, 1_000L, 181_000L, 181_001L))
        admit(a, "the budget spent on a phone", packaged(), listOf(ok, ok, bad), phone = true, ticks = listOf(1_000L, 1_000L, 2_000L, 3_000L, 4_000L, 5_000L, 61_000L, 61_001L))
        val nothing = "function main(args, ygo) { lines.push(args); }"
        admit(a, "a word that only looks like a return", packaged(main = "function main(args, ygo) { return_x; }"), listOf(ok, ok, answer))
        admit(a, "nothing to change", packaged(main = nothing), listOf(ok, ok, answer))
        val alone = "ygo.test.case('a', function () { ygo.test.eq(main({}).answer, 10); ygo.test.eq(ygo.comb(5, 2), 10); });"
        for ((what, said) in listOf("a number" to """{"answer":10}""", "a number in quotes" to """{"answer":"10.5"}""", "no number, in quotes" to """{"answer":"NaN"}""", "words" to """{"answer":"ten"}""", "no number at all" to """{"answer":null}""", "a list" to """{"answer":[1]}""", "no answer" to """{"lines":[]}""")) {
            admit(a, "$what nobody worked out twice", packaged(main = nothing, tests = alone), listOf(ok, ok, Said(said)))
        }
        admit(a, "a number held to the app's own", packaged(main = nothing, tests = "ygo.test.near(main({}).answer, ygo.hypergeo(40, 3, 5, 1), 1e-9)"), listOf(ok, ok, answer))
        admit(a, "a shape that is not its kind's", packaged(kind = "classifier", main = nothing), listOf(ok, ok, Said("""{"answer":{"h":1}}""")))
        admit(a, "a run with no answer", packaged(kind = "evaluator", main = nothing), listOf(ok, ok, Said(null, "threw")))
        for ((what, example, said) in listOf(Triple("words", "five cards", answer), Triple("half a list", "[1,", answer), Triple("no arguments", " ", answer), Triple("arguments it throws at", """{"cards":5}""", Said(null, "No cards. " + "e".repeat(230))), Triple("arguments it never answers", """{"cards":5}""", Said(null, "Stopped: past 10 seconds", late = true)))) {
            admit(a, "its example is $what", packaged(main = nothing, tests = "ygo.test.near(main({}).answer, ygo.comb(5, 2), 1e-9)", example = example), listOf(ok, ok, said))
        }
        val literals = packaged(main = "x = 12.5; y = 40; z = 7; w.33; v1.5; 40; 100;", tests = "ygo.stats; eq(a, 40); near(b,\n 12.5, 1); eq(c, 7); eq(f(1, 2), 40); eq(d, 33); eq(e, .100.); eq(100, 100); near(g, 1.5)")
        admit(a, "answers written in", literals, listOf(ok, ok, ok, answer))
        val reports = listOf(OK, BAD, "[]", "{}", "[1,null,{}]", """[{"name":null,"ok":"TRUE"},{"name":3,"ok":"yes"},{"ok":null,"name":"a"}]""", """[{"name":["a"],"ok":true},{"name":{},"ok":[true]},{"name":"b","ok":{}}]""", null)
        a.ask("a report read", "cases", "of" to reports) { reports.map { Admit.cases(Admit.Ran(data(it), "")) } }
        val tests = listOf(TESTS, "eq(a, (b)); near(c); neq(d); eq (e); eq(f", "eq((1)", "x.eq(a)near(b(c)d)", "eq(eq(a), 2)", "'\ud83c\udccf' eq(\ud83c\udccf)", "")
        a.ask("what each test compares", "assertions", "of" to tests) { tests.map { Admit.assertions(it) } }
    }

    private fun answers(a: Asking) {
        val control = """{"t":"controls","where":{"t":"name-has","word":"Ember"},"n":2}"""
        val shapes = listOf(
            "instrument" to null, "evaluator" to "{}", "classifier" to "{}", "prior" to "[]", "instrument" to """{"answer":[]}""", "a kind of tomorrow's" to """{"answer":1}""", "a kind of tomorrow's" to "{}",
            "classifier" to """{"answer":{"h1":"engine","h2":"brick"}}""", "classifier" to """{"answer":{}}""", "classifier" to """{"answer":{"h1":null}}""", "classifier" to """{"answer":["a"]}""", "classifier" to """{"answer":{"h1":"a","h2":2}}""",
            "prior" to """{"answer":{"Ember Fox":0.5,"Glass Moth":"1","Tide":0}}""", "prior" to """{"answer":{}}""", "prior" to """{"answer":{"Ember Fox":1.01}}""", "prior" to """{"answer":{"Ember Fox":-0.1}}""", "prior" to """{"answer":{"Ember Fox":"NaN"}}""", "prior" to """{"answer":{"Ember Fox":null}}""", "prior" to """{"answer":{"Ember Fox":[1]}}""", "prior" to """{"answer":1}""",
            "agent" to """{"answer":{}}""", "agent" to """{"answer":{"instructions":"Look.","tools":["calculate"]}}""",
            "target" to """{"answer":{"name":"Two Foxes","goldfish":[$control]}}""", "target" to """{"answer":{"name":"Two Foxes","mapper":{}}}""", "target" to """{"answer":{"name":"Two Foxes"}}""", "target" to """{"answer":{"name":" ","goldfish":[$control]}}""", "target" to """{"answer":{"name":7,"goldfish":[$control]}}""", "target" to """{"answer":[]}""",
            "target" to """{"answer":{"name":"a","goldfish":[$control],"mapper":[]}}""", "target" to """{"answer":{"name":"a","goldfish":[],"mapper":[]}}""", "target" to """{"answer":{"name":"a","goldfish":null}}""", "target" to """{"answer":{"name":"a","mapper":null}}""",
        )
        a.ask("each kind's shape", "decodes", "of" to shapes) { shapes.map { (kind, d) -> Admit.decodes(kind, data(d)) } }
        val conditions = listOf(
            null, "{}", "[]", "[$control]", """[{"t":"set"},{"t":"holds"},{"t":"gy","n":3},{"t":"banished","where":{"t":"any"},"n":1},{"t":"interruptions","n":2}]""", """[{"t":"any-of","any":[$control,{"t":"later","n":1}]}]""", """[$control,{"t":"later","n":1}]""", "[1]",
            """[{"n":1}]""", """[{"t":"any-of"}]""", """[{"t":"controls","n":"two"}]""", """[{"t":"?","raw":{"a":1}}]""", """[{"t":"controls","where":{"t":"later","a":[1]},"later":2}]""", """[{"n":1,"t":"set"}]""", "[" + List(12) { control }.joinToString(",") + "]", "[" + List(13) { control }.joinToString(",") + "]",
        )
        for (name in listOf(" Two Foxes ", "n".repeat(130), "\t")) {
            a.ask("a target's conditions, named ${name.trim().take(9)}", "target", "name" to name, "of" to conditions) {
                conditions.map { c -> runCatching { GoldfishCodec.encodeTarget(GoldfishCodec.target("t1", name, "d1", data(c), "ai", 5L)) }.getOrElse { it.message } }
            }
        }
        val recipes = listOf(
            null, "[]", "{}", """{"instructions":""}""", """{"instructions":5}""", """{"instructions":" Look. "}""", """{"instructions":"Look.","tools":[]}""", """{"instructions":"Look.","tools":"calculate"}""", """{"instructions":"Look.","tools":["calculate",1]}""", """{"instructions":"Look.","tools":["calculate",null]}""",
            """{"instructions":" Look.\n","tools":[" calculate ","get_deck","calculate"]}""", """{"instructions":"Look.","tools":["web_search","calculate","","edit_deck"]}""", """{"instructions":"Look.","tools":["calculate"],"packages":["opener"]}""", """{"instructions":"Look.","tools":["calculate","code_run"],"packages":["opener","b","opener"],"steps":30}""",
            """{"instructions":"Look.","tools":["code_run"],"packages":["a-b"]}""", """{"instructions":"Look.","tools":["code_run"],"packages":{"a":1},"steps":"5"}""", """{"instructions":"Look.","tools":["calculate"],"steps":0}""", """{"instructions":"Look.","tools":["calculate"],"steps":31}""", """{"instructions":"Look.","tools":["calculate"],"steps":2.5}""", """{"instructions":"Look.","tools":["calculate"],"steps":null}""",
            """{"instructions":"${"x".repeat(6000)}","tools":["calculate"],"steps":1}""", """{"instructions":"${"x".repeat(6001)}","tools":["calculate"]}""",
        )
        a.ask("an agent's recipe", "recipe", "of" to recipes) {
            recipes.map { t ->
                AgentRecipe.read(data(t)).fold({ r ->
                    val role = r.role("scout2", "Finds openers")
                    listOf(r.instructions, r.tools, r.packages, r.steps, role.name, role.summary, digested(role.instructions), role.tools, role.effort, role.steps, role.mostSteps, role.spawns, role.looksOnly, role.packages)
                }, { it.message })
            }
        }
        val cards = mapOf("Ember Fox" to 900000001, "ember fox" to 900000001, "Glass Moth" to 900000002)
        val priors = listOf(
            null, "[]", "{}", """{"Ember Fox":0.5,"Glass Moth":1,"ember fox":0.25}""", """{"Ember Fox":0}""", """{"Ember Fox":1.5}""", """{"Ember Fox":-1e-3}""", """{"Ember Fox":"NaN"}""", """{"Ember Fox":"Infinity"}""", """{"Ember Fox":"often"}""", """{"Ember Fox":{}}""", """{"Nobody":0.5}""", """{"Nobody":2}""",
            "{" + (1..300).joinToString(",") { "\"$it\":0.5" } + "}", "{" + (1..301).joinToString(",") { "\"$it\":0.5" } + "}",
        )
        for (admitted in listOf(true, false)) a.ask("a guess at their hand${if (admitted) "" else " from a package not admitted here"}", "prior", "admitted" to admitted, "cards" to cards, "of" to priors) {
            priors.map { t ->
                val r = PriorPackage.read(data(t), admitted) { cards[it] }
                (r.prior as Prior.Interaction?)?.chance?.map { (c, p) -> listOf(c, p) } ?: r.why
            }
        }
        val classes = listOf(
            """{"h1":"hand trap","h2":"brick","h3":"engine","h4":"engine","h5":"brick","h6":"a","h7":"b","h8":"c","h9":"d"}""", """{"h1":"engine","h2":1}""", """{"h1":null}""", "{}",
        )
        for (code in listOf("opener@2#abc#d", "opener")) a.ask("a classifier's reading, by $code", "reading", "package" to text(packaged(kind = "classifier")), "code" to code, "of" to classes) {
            classes.map { t -> CodeReading.of(packaged(kind = "classifier"), code, data(t)!!.jsonObject, 12L)?.let { listOf(CodeReading.write(it), it.counts, it.words()) } }
        }
        val texts = listOf("""{"name":"a","version":1,"code":"a@1"}""", """{"name":"a","version":1,"code":"a@1","summary":"s","at":3,"classes":{"h":"b"},"later":1}""", """{"name":"a","version":1}""", "", null)
        a.ask("a reading as it is kept", "readings", "of" to texts) { texts.map { t -> CodeReading.read(t)?.let { listOf(plain.encodeToString(CodeReading.serializer(), it), CodeReading.write(it)) } } }
    }

    private fun spec(t: ToolSpec) = mapOf("name" to t.name, "description" to t.description, "schema" to t.schema, "group" to t.group, "destructive" to t.destructive, "phase" to t.phase, "readOnly" to t.readOnly)

    private fun critic(a: Asking) {
        a.ask("the critic's words and its one tool", "critic") { listOf(digested(CodeCritic.SYSTEM), spec(CodeCritic.SPEC)) }
        val p = packaged(example = "{\"n\": 1}")
        val passed = gates(true, true, false)
        val judged = listOf(passed, passed.copy(mutants = 9, killed = 8, survivors = List(9) { "s$it" }, flags = listOf("f1", "f2")), passed.copy(mutants = 3, killed = 3), passed.copy(survivors = listOf("s"), flags = emptyList()))
        a.ask("what the critic is shown", "brief", "package" to text(p), "of" to judged.map(::text)) { judged.map { CodeCritic.brief(p, it) } }
        val calls = listOf(
            null, "{}", """{"verdict":"pass"}""", """{"verdict":" PASS ","why":" fine "}""", """{"verdict":"veto"}""", """{"verdict":"Veto","why":" "}""", """{"verdict":"veto","why":"line 3 is copied in"}""", """{"verdict":"admit","why":"x"}""", """{"verdict":true}""", """{"verdict":["pass"]}""", """{"verdict":"pass","why":"${"w".repeat(700)}"}""", """{"why":"pass"}""",
        )
        a.ask("the critic's call read", "verdict", "of" to calls) { calls.map { c -> CodeCritic.read(c?.let { data(it) as JsonObject }).let { listOf(it.name, it.ok, it.words) } } }
        a.ask("a critic that could not judge", "closed", "why" to "no connection") { CodeCritic.closed("no connection").let { listOf(it.name, it.ok, it.words) } }
        val twice = passed.copy(gates = passed.gates + Admission.Gate(CodeCritic.GATE, true, "earlier") + Admission.Gate("after", true, ""), author = "old", critic = "old", at = 4L)
        for ((what, gate) in listOf("passed" to Admission.Gate(CodeCritic.GATE, true, "fine"), "vetoed" to CodeCritic.closed("an error"))) {
            a.ask("a verdict kept, $what", "judged", "of" to listOf(passed, twice).map(::text), "ok" to gate.ok, "words" to gate.words, "model" to "m2", "author" to "m1") {
                listOf(passed, twice).map { listOf(text(CodeCritic.withVerdict(it, gate)), text(CodeCritic.judged(it, CodeCritic.Verdict(gate, "m2"), "m1"))) }
            }
        }
        val long = listOf(packaged(main = "m".repeat(12_000), tests = "t".repeat(12_000)), packaged(main = "m".repeat(12_001), tests = "t".repeat(12_001)), packaged(tests = "\u00e9".repeat(12_001)))
        a.ask("too long to read whole", "long", "of" to long.map(::text)) { long.map { CodeCritic.tooLong(it) } }
    }
}
