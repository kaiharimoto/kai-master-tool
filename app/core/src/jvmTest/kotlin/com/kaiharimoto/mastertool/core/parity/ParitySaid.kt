package com.kaiharimoto.mastertool.core.parity

/**
 * Every way a thing is said, for `duel-speech` and the lines beside it: a template's groups in braces, each way of each
 * group heard once beside the first way of the rest, and the whole with a word before it and a word after.
 */
internal object ParitySaid {
    private const val ZONES = "spell and trap|spell trap|back row|backrow|monster|spell|trap"
    private const val HERS = "|my |their "
    private const val PILES = "banished zone|banished pile|banished cards|banishment|banished|removed from play"

    private val templates = listOf(
        // Filler, politeness, and one move after another.
        "{uh|uhh|uhhh|um|umm|ummm|uhm|erm|er|hmm|hmmm|hm|ah|ahh} draw", "{please|pleased} draw", "{okay|ok|alright|all right|so|right|now|well|and} {draw|okay draw|so now draw|}",
        "{i'll|i will|i'm going to|im going to|i am going to|i want to|i'd like to|i would like to|let's|lets|let me|we'll|i'm gonna|im gonna|i'm|i} {draw|}", "go ahead {and|and then|andy|and please} {draw|}",
        "draw {and then|then|after that|and after that|and} draw", "{draw then|the then|then} {the|draw|then the}",
        // The opening roll, the die and the coin put back.
        "{|let me |i'll |ill |i will |i'll i'll |i'll ill |i'll let me |i'll i will }{roll|throw}{| the} dice", "{put|stow|pack|tidy}{| away| back| up} {|the |my }{dice|die|coin|dice and coin|dice and the coin|die and coin|die and the coin|coin and dice|coin and the dice|coin and die|coin and the die}{| away| back| home| up}",
        "{|ill |well |i'll i'll |i'll ill |i'll i will |i'll we'll |i'll well |i'll let me |let me }go {first|1st|1|second|2nd|2|third}",
        // Whose, and life points.
        "{the opponent's|my opponent's|opponent's|opponents|opponent|theirs|their|his|her|the other player's|other player's} {lp minus five hundred|graveyard|m1}", "lp {minus|plus} {500|5|fifty|}",
        "{deal|inflict|do} {500|5}{| points of| points}{| damage}{| to their| to their lp| to their life points| to them}", "{take|lose} {500|5}{| damage| life points| lp}", "{gain} {500|5}{| life points| lp}",
        "their {lp|life points} {-|+}{500|5}", "{|my }{lp|life points} {-|+}{500|5}", "{halve|half} {|my |their }{lp|life points}", "{halve|half} their {lp|life points}", "set their {lp|life points} to {500|5}",
        "{|how many |what are |what's |whats |what is }{|my |our |the |their }{lp|life points|lifepoints|life point|lps}{| do i have| left| does their have| are}",
        // Phases and the turn.
        "{|go to |enter |move to |going to |into |to }{|the }battle phase", "{go to battle|battle|go to battles}", "{|go to |enter |move to }{|the }{main phase 2|main 2|2 main phase|second main phase|main phase two|main phase 1|main 1|1 main phase|first main phase}",
        "{|go to |enter |move to |into }{|the }{end|standby|draw} phase", "{enter|go to|move to} the {end|standby|draw} phase", "{end|finish} {|my |the |our |their }turn", "pass {|the |my |their }turn", "{turn end|that's my turn|thats my turn|that's turn|done with my turn}", "{|go to |move to }{|the }next phase",
        "{whose turn is it|what turn is it|what phase is it|what phase are we in}",
        // A zone's number heard as a word, and the zones.
        "s h1 {monster|spell and trap|spell trap|back row|backrow|spell|trap|zone|hand}{| zone} {to|too|for|won}{| with m1| attacks m1| then draw| x}", "hand {to|too|for|won}{| with m1| attacks m1| then draw| x}", "zone zone {to|for|won}",
        "{|the }{left|right} extra monster zone", "{|the }extra monster zone {1|2|one|3}", "{|the }{1|2|3} extra monster zone", "emz {1|2|3}", "{$HERS}{|the }field{| spell} zone",
        "{|the }{3|12} card {in|of|from} {$HERS}hand", "card {3|12} {in|of|from} {$HERS}hand", "{$HERS}hand {|card }{|number }{3|12}", "{$HERS}{|the }{3|6} {$ZONES}{| card}{| zone| slot}", "{$HERS}{|the }{$ZONES}{| card}{| zone| slot| number| row} {3|6}", "{$HERS}{|the }{m|s|h|b} {3|9|0}",
        // Piles and what is whose.
        "{$HERS}{|the }{graveyard|grave yard|cemetery}", "{my|their|the} grave", "{$HERS}{|the }{$PILES}", "{$HERS}{|the }extra deck", "{my|their|the} deck", "{|o}{gy|ban|ex|dk|h} {1|12|123}", "{my|their|the} {h1|h12|m1|m5|m6|s1|s5|s6|fz|gy|gy1|gy12|ban|ban12|ex|ex12|dk|dk1|e1|card|m12}", "{to|from|in} my {hand|field|deck|fields}",
        // Verbs.
        "{normal|flip|tribute|special|great} summon h1", "m1 in {|face up }{attack|defence|defense} position", "m1 in {|face up }{defense|defence}", "{defence|defences}", "{banish|set} {m1|the wyrm|} face down", "attack {directly|direct}", "with {m1|two words} attack {om1|the wyrm|}", "attack {om1|the wyrm} using {m1|two words}",
        "{m1|gy|e1|e3|om1|fz|ban2|wyrm} attack {om1|the wyrm|}", "respond with {m1|the wyrm|}", "draw in {response|responses}", "resolve {it|the chain|chain|that|the effect|effect|link 2}", "draw {a|1|one|2|12|} {card|cards}", "draw for {|my |their }turn",
        "{change|switch} {|the }{|battle }position of {m1|the wyrm|}", "{change|switch} {m1|the wyrm} to {attack|defense|defence}{| position}", "{check|look at|inspect} {m1|the wyrm|}",
        // Questions.
        "{what's|whats|what is|what are|what s|tell me|show me|read me|read out|what do i have|what have i got|how many cards are|how many cards} {|on |in |at }{|the }{gy|gy1|m1|h2|wyrm|m1 now|x m1|e1|e3}", "{|read }{|the }chain", "{the|then|theme} draw",
        // Numbers in words.
        "{zero|one|nine|ten|eleven|nineteen|twenty|ninety|oh} {hundred|thousand|one|five|ten|eleven|twenty|st}", "{one|2|two hundred} {hundred|thousand} {five|ten|eleven|twenty|twenty five|five hundred|thousand|3|one hundred twenty one|and one}", "{hundred|thousand} {five|thousand}", "mill {first|second|third|tenth|1st|2nd|3rd|4th|11th|1th|eleventh|2nd hundred|xst|1sts}",
        // Marks.
        "{a.i.|a.i|a. i.|a. i|a.i.x|xa.i.|a. ix} {draw|, draw|}", "i\u2018ll {\u2018draw\u2019|'draw'|don't|rock'n'roll|'|a' 'b}", "{draw&bp|a-b|a/b|1/2|a-1|-a|a- b|lp =5|lp /2|#5|a_b|a+b}", "{?m1|?m1?|??m1|m1? the|?m1? the|? the|?|??|m1??|m1 ?|? ?|the ?m1}", "{draw|; draw ;|draw; draw|;|;;|the ; draw|draw the ; the}",
    )

    /** [template] with each way of each group once, the first of the rest beside it, and then the last of them all. */
    fun ways(template: String): List<String> {
        val parts = Regex("\\{([^{}]*)\\}").findAll(template).toList()
        val groups = parts.map { it.groupValues[1].split('|') }
        fun with(pick: List<Int>): String {
            var at = 0
            return buildString {
                parts.forEachIndexed { i, m -> append(template, at, m.range.first); append(groups[i][pick[i]]); at = m.range.last + 1 }
                append(template, at, template.length)
            }
        }
        val first = groups.map { 0 }
        val picks = listOf(first) + groups.flatMapIndexed { i, g -> (1 until g.size).map { k -> first.mapIndexed { j, z -> if (i == j) k else z } } } + listOf(groups.map { it.size - 1 }, groups.map { (it.size - 1).coerceAtMost(1) })
        return picks.map { with(it) }.distinct()
    }

    /** Every way of every template, the first and the last of each between other words too. */
    val all: List<String> = templates.flatMap { t -> ways(t).let { w -> w + listOf(w.first(), w.last()).flatMap { listOf("x $it", "$it x", "x$it", "${it}x") } } }.distinct()
}
