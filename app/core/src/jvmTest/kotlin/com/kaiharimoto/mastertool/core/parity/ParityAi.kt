package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.calc.Calc
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.round

/*
 * R6.1a, the core of Ai's harness (docs/perf/RUST-PLAN.md): the conversation and its codec, the loop, the tools' tiers,
 * the wire to an OpenAI-compatible model, the trace, the context windows and the calculator. Every conversation, tool
 * call, model and answer here is made up; where a fixed list of Kotlin's own is asked (the tool catalogue's names, the
 * price table, the model families `AnthropicModels` and `ContextWindows` read), the case says which.
 */
internal object ParityAi {
    fun lanes(): List<ParityLane> = listOf(calc())

    /** A double held exactly: its bits. */
    private fun bits(x: Double): JsonObject = ParityJson.double(x)

    /** A double that passed through `pow`, `ln` or `log10`, held within the runner's tolerance. */
    private fun near(x: Double): JsonObject = buildJsonObject { put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0')) }

    // ---------------------------------------------------------------------------------------------------------------
    // ai-calc
    // ---------------------------------------------------------------------------------------------------------------

    /**
     * Whether `Calc.format(x)` decides nothing within a platform's last place of a line: `log10(a)` is clear of a whole
     * number by more than a few of its last places, unless `a` is a power of ten Java and every libm give exactly (10^0
     * to 10^22), and the scientific mantissa is clear of a half. The fixed branch multiplies by an exact power of ten,
     * the same everywhere.
     */
    private fun formatClear(x: Double): Boolean {
        if (!x.isFinite() || x == 0.0) return true
        val a = abs(x)
        if (a < 1e15 && a == floor(a)) return true
        val l = log10(a)
        val whole = round(l)
        // A log10 within a few of its last places of a whole number could be floored either way, unless it is one exactly.
        if (abs(l - whole) <= 4 * Math.ulp(l) && !(whole in 0.0..22.0 && 10.0.pow(whole) == a)) return false
        val exp = floor(l).toInt()
        if (exp in -5..14) return true
        val raw = a / 10.0.pow(exp) * 1e5
        if (!raw.isFinite()) return true
        return abs(raw - floor(raw) - 0.5) > 1e-6
    }

    private fun calcAnswer(x: Result<Double>, near: Boolean): JsonObject = buildJsonObject {
        x.fold(
            onSuccess = { v ->
                put("ok", if (near) near(v) else bits(v))
                if (!near) {
                    require(formatClear(v)) { "format($v) lies at a line a platform may round across" }
                    put("format", Calc.format(v))
                }
            },
            onFailure = { put("error", it.message ?: "") },
        )
    }

    private fun calc(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        fun eval(name: String, expr: String) {
            val near = '^' in expr || "ln" in expr.lowercase() || "log10" in expr.lowercase()
            cases += ParityCase(
                "eval: $name",
                buildJsonObject { put("op", "eval"); put("expr", expr); put("near", near) },
                calcAnswer(Calc.eval(expr), near),
            )
        }
        fun e(expr: String) = eval(expr, expr)
        // Order, signs and the postfix percent.
        listOf(
            "1 + 2 * 3", "(1 + 2) * 3", "10 - 4 - 3", "100 / 10 / 5", "-2 + 5", "--3", "+-+4", "2 * -3", "50%", "50%%",
            "200% * 3", "-50%", "c(4,2)%", "1.5e3", "1.5E+2", "2e-3", ".5 + 5.", "  3  ", "0 / 5", "7 - 10",
            "0.1 + 0.2", "1e400", "1e-400", "1e308 * 10", "1e308*10 - 1e308*10",
        ).forEach(::e)
        // Powers, right-associative, under a unary.
        listOf("2 ^ 10", "2^3^2", "-2^2", "2^-1", "2^2^2^2", "50%^2", "2^50%", "(-8)^(1/3)", "0^-1", "0^0", "10^400", "9^0.5").forEach(::e)
        // White space and signs as the JVM reads them: U+00A0 and U+2003 are white space, U+001C too; U+0085 is not.
        eval("no-break and em spaces", "\t4\u00a0+\u20031")
        eval("a file separator", "\u001c2\u001c*\u001c3")
        eval("a next-line character", "1\u0085+1")
        eval("an ideographic space alone", "\u3000")
        eval("typographic times", "3 \u00d7 4")
        eval("typographic divide", "12 \u00f7 4")
        eval("typographic minus", "5 \u2212 2")
        eval("typographic unary minus", "\u22122")
        eval("typographic times where a value is", "\u00d7 2")
        eval("an Arabic-Indic digit", "\u0663")
        eval("a digit then an Arabic-Indic digit", "1\u0663")
        // Functions.
        listOf(
            "c(40, 5)", "choose(60, 10)", "C(5,2)", "CHOOSE(5, 2)", "c(5, 7)", "c(5.5, 2)", "c(-1, 0)", "c(2000000, 1)",
            "c(1000000, 3)", "c(10)", "fact(5)", "fact(0)", "fact(170)", "fact(171)", "fact(2.5)", "fact()",
            "hypergeo(40, 3, 5, 1)", "atleast(40,3,5,1)", "atmost(40,3,5,0)", "atleast(40, 3, 5, 0)", "atleast(40, 45, 5, 1)",
            "atmost(40, 3, 41, 1)", "hypergeo(40,3,5)", "atleast(40, 3, 5, 1.5)", "atleast(60, 9, 6, 2)", "hypergeo(1000000, 3, 5, 1)",
            "atleast(40, 3, 5, -1)", "hypergeo(1000001, 3, 5, 1)", "atmost(40, 3, 5, 10)",
            "min(3, 1, 2)", "max(3, 1, 2)", "min()", "max()", "min(0, -0)", "max(-0, 0)", "min(-0, 0)", "max(0, -0)",
            "max(1e308*10-1e308*10, 1)", "max(1, 1e308*10-1e308*10)", "min(1e308*10-1e308*10, 1)",
            "round(2.5)", "round(-2.5)", "round(1.005, 2)", "round(3.14159, 3)", "round(1, 13)", "round(1, 1.5)",
            "round()", "round(1,2,3)", "round(-0.4)", "round(123.456, 12)",
            "sqrt(2)", "sqrt(-1)", "sqrt(4, 1)", "sqrt (4)", "ln(e)", "ln(0)", "log10(1000)", "log10(-1)", "LN(2)", "Log10(2)",
            "pi", "PI * 2", "e", "E", "pie", "sqrt", "foo(1)", "x_1", "max 3", "Max", "e1",
        ).forEach(::e)
        // What does not parse.
        listOf("(1 + 2", "1 +", ")", "1 2", "#", "", "   ", "1 / 0", "1 / (2 - 2)", "1e", "1.2.3", ".", "1,2", "3!", "0x10", "1_000", "(2)(3)", "2 e")
            .forEach(::e)
        // The caps: 500 units, 64 levels.
        eval("500 units", "1" + " ".repeat(499))
        eval("501 units", " ".repeat(500) + "1")
        eval("ideographic spaces under the cap in units, over it in bytes", "\u3000".repeat(200) + "1")
        eval("31 parentheses", "(".repeat(31) + "1" + ")".repeat(31))
        eval("32 parentheses", "(".repeat(32) + "1" + ")".repeat(32))
        eval("62 minuses", "-".repeat(62) + "1")
        eval("63 minuses", "-".repeat(63) + "1")
        eval("seventy additions", "1" + "+1".repeat(70))
        eval("a half rounded in its addition", "round(0.49999999999999994)")
        eval("a negative zero rounded", "round(-0)")
        eval("more hits and more drawn than cards", "atleast(4, 5, 6, 1)")

        // format alone.
        val formats = listOf(
            0.0, -0.0, 1.0, -1.0, 123456789.0, 1e15, 999999999999999.0, 1.5, 0.15, 1.0 / 3, 2.0 / 3, 1.5e-5, 1.234e-7,
            123456.789, 1234567.89, 1.5e20, 9.9999995e20, 3.5e300, 4.9e-324, Double.NaN, Double.POSITIVE_INFINITY,
            Double.NEGATIVE_INFINITY, 3e-7, 0.00012345, 4e-6, 0.5, -1234.5678, 0.0000049999996, 123456.5, 234567.5,
            -123456.5, 12345.25, 1e22, 1e14, 99999.95, 0.000009999994, 1.7976931348623157e308, 12.0005, 1e5 + 0.5,
        )
        for (x in formats) {
            require(formatClear(x)) { "format($x) lies at a line" }
            cases += ParityCase(
                "format: $x",
                buildJsonObject { put("op", "format"); put("x", bits(x)) },
                buildJsonObject { put("text", Calc.format(x)) },
                note = x.toString(),
            )
        }

        // The deck functions called directly, which throw what eval's checks never let through.
        fun direct(op: String, vararg args: Double, call: () -> Double) {
            val out = runCatching(call)
            cases += ParityCase(
                "$op(${args.joinToString(", ")})",
                buildJsonObject {
                    put("op", op)
                    put("args", kotlinx.serialization.json.JsonArray(args.map { bits(it) }))
                },
                out.fold({ buildJsonObject { put("ok", bits(it)) } }, { buildJsonObject { put("error", it.message ?: "") } }),
            )
        }
        val nan = Double.NaN
        val inf = Double.POSITIVE_INFINITY
        direct("choose", 5.0, 2.0) { Calc.choose(5.0, 2.0) }
        direct("choose", 5.0, -1.0) { Calc.choose(5.0, -1.0) }
        direct("choose", 5.0, 6.0) { Calc.choose(5.0, 6.0) }
        direct("choose", 2e7, 1.0) { Calc.choose(2e7, 1.0) }
        direct("choose", nan, 1.0) { Calc.choose(nan, 1.0) }
        direct("choose", inf, 1.0) { Calc.choose(inf, 1.0) }
        direct("choose", 1.5e7 + 0.5, 1.0) { Calc.choose(1.5e7 + 0.5, 1.0) }
        direct("choose", 5.5, 2.5) { Calc.choose(5.5, 2.5) }
        direct("choose", 10.0, nan) { Calc.choose(10.0, nan) }
        direct("choose", 1e7, 3.0) { Calc.choose(1e7, 3.0) }
        direct("choose", 60.0, 30.0) { Calc.choose(60.0, 30.0) }
        direct("choose", 1e7, 1e7) { Calc.choose(1e7, 1e7) }
        direct("hypergeo", 40.0, 3.0, 5.0, 1.0) { Calc.hypergeo(40.0, 3.0, 5.0, 1.0) }
        direct("hypergeo", 40.0, 3.0, 5.0, -1.0) { Calc.hypergeo(40.0, 3.0, 5.0, -1.0) }
        direct("hypergeo", 40.0, 3.0, 5.0, 4.0) { Calc.hypergeo(40.0, 3.0, 5.0, 4.0) }
        direct("hypergeo", 40.0, 3.0, 5.0, 6.0) { Calc.hypergeo(40.0, 3.0, 5.0, 6.0) }
        direct("hypergeo", 40.0, 38.0, 5.0, 0.0) { Calc.hypergeo(40.0, 38.0, 5.0, 0.0) }
        direct("hypergeo", 2e7, 3.0, 5.0, 1.0) { Calc.hypergeo(2e7, 3.0, 5.0, 1.0) }
        direct("hypergeo", 40.0, 2e7, 5.0, 1.0) { Calc.hypergeo(40.0, 2e7, 5.0, 1.0) }
        direct("atLeast", 40.0, 3.0, 5.0, 1.0) { Calc.atLeast(40.0, 3.0, 5.0, 1.0) }
        direct("atLeast", 40.0, 3.0, 5.0, 0.0) { Calc.atLeast(40.0, 3.0, 5.0, 0.0) }
        direct("atLeast", 40.0, 3.0, 5.0, -2.0) { Calc.atLeast(40.0, 3.0, 5.0, -2.0) }
        direct("atLeast", 2e7, 1.0, 1.0, 1.0) { Calc.atLeast(2e7, 1.0, 1.0, 1.0) }
        direct("atLeast", 40.0, 3.0, 2e7, 1.0) { Calc.atLeast(40.0, 3.0, 2e7, 1.0) }
        direct("atLeast", 40.0, nan, 5.0, 1.0) { Calc.atLeast(40.0, nan, 5.0, 1.0) }
        direct("atLeast", 40.0, 3.0, 5.0, nan) { Calc.atLeast(40.0, 3.0, 5.0, nan) }
        direct("atLeast", 60.0, 60.0, 6.0, 0.0) { Calc.atLeast(60.0, 60.0, 6.0, 0.0) }
        direct("atMost", 40.0, 3.0, 5.0, 1.0) { Calc.atMost(40.0, 3.0, 5.0, 1.0) }
        direct("atMost", 40.0, 3.0, 5.0, 10.0) { Calc.atMost(40.0, 3.0, 5.0, 10.0) }
        direct("atMost", 40.0, 3.0, 5.0, -1.0) { Calc.atMost(40.0, 3.0, 5.0, -1.0) }
        direct("atMost", 40.0, 3.0, inf, 1.0) { Calc.atMost(40.0, 3.0, inf, 1.0) }
        direct("atMost", 40.0, nan, 5.0, 5.0) { Calc.atMost(40.0, nan, 5.0, 5.0) }
        return ParityLane("ai-calc", "com.kaiharimoto.mastertool.core.ai.calc.Calc", cases)
    }

    @Suppress("unused")
    private fun str(x: String): JsonElement = JsonPrimitive(x)
}
