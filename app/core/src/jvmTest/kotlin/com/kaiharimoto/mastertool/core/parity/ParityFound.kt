package com.kaiharimoto.mastertool.core.parity

/**
 * Lines found by planting one-line mistakes in the port, one at a time, and looking for the line whose answer moves. Most
 * read oddly: each stands here because no other line at that table and seat turns on what the mistake changed.
 */
internal object ParityFound {
    private val T = ParityTables

    /** [lines] typed at [table] by [seat]. */
    class At(val table: ParityTables.Table, val seat: Int, val lines: List<String>)

    /** Every several-card word of the line, asked of a card the seat may not see beside one it may: a refusal must not name it. */
    private val several = listOf("g", "b", "bd", "h", "k", "kb", "ks", "x", "t", "o", "f", "r", "p", "c", "attach", "s", "ss", "e").flatMap { v -> listOf("$v oh1 oh2", "$v oh1 m1", "$v oh1 om1", "$v os1 oh1", "$v h1 oh1 m1", "$v oh1 to m1", "$v oh1") }
    private val matrix = listOf("activate", "set", "summon", "special", "place", "move").flatMap { v -> (1..6).flatMap { h -> listOf("m1", "s1", "fz", "e1", "emz left").map { z -> "$v h$h to $z" } } }

    private val common = listOf(
        "counter made up +2", "lock no Spells until end of turn", "lock no Spells (until end of chain)", "lock no Spells(turn)", "h3 to s4continuous", "h3 to s4 ascontinuous", "h3 to s4 acontinuous", "h3 to s4 face-upcontinuous", "h3 to s4 continuousspell", "h3 to s4  as  a  face-up  continuous  spell", "ready player", "think x", "ruling made-up : agreed", "ruling sheep: x", "ruling token: x", "stow dice and coin", "stow my dice and",
        "lp /1", "token defpos", "random h1 2 to gy", "random oh bottom top", "random oh kb k", "random 0 oh to gy", "random oh h1 to gy", "t h1 oh", "g m1 gy", "g m1 h", "x m1 h", "attack withal", "attack without mage", "t m1 with os1", "t m1 with oh1", "target os1 with oh1", "attach h1 to du ma", "h1 to du ma", "s h1 m3 atk", "summon bloom joy atk", "summon h1 atk", "wyrm facedown", "set wyrm facedown", "set h1 fd", "oh1 to m3", "oh1 to om3",
        "dk1 to m3", "oh1 to field", "pot to e1", "wyrm to e1", "bloom to e2", "set fens to field", "summon fens to field", "open gy", "open ogy", "open at m1", "browse at m1", "browse at gy", "open the extra deck", "their m1 m2", "my m1 m2", "negate xl1", "negate xcl1", "negate l1x", "resolve m1", "detach m1 e1", "attach m1", "attack  m1  om1", "attack om1  with  m1", "a m1  om1", "om1  attacked by  m1", "counter  m1  +2", "undo x", "undoes",
        "all m1 to gy", "m1 attacks  om1", "m1  attacks om1", "ec h1", "lp 0", "lp +0", "lp -0", "lp *2", "go", "x", "to gy", "to", "with m1", "m1 with om1", "place", "place h1", "say", "note", "say  hi ", "lock", "lock  ", "unlock x", "mill x", "draw x", "look x", "coin x", "dice x",
    ) + (1..5).map { "e h$it to field" } + (1..5).map { "s h$it to field" }

    private val named = ParityTables.pool.values.map { it.name }.distinct().flatMap { n -> listOf("summon $n", "set $n", "special $n", "activate $n", "place $n", "$n to m4", "$n to s4") }

    val parsed: List<At> = listOf(
        At(T.main, 0, common + matrix + listOf("\"as a Continuous Spell\"", "as a Continuous Spell")),
        At(T.crowd, 0, common.filterIndexed { i, _ -> i % 2 == 0 } + named + (listOf("m1", "m2", "m3", "m4", "e2", "s1", "s2", "s5", "fz", "gy1", "h1", "om1").map { "detach $it" }) + listOf("Ai: Don't wait", "stow my dice and", "om5 hey ai #99999999999", "ruling sheep: x", "sheep facedown", "goat")),
        At(T.crowd, 1, listOf("unlock ", "counter m3 TO +2", "look at ogy", "token om4", "token their", "open ogy", "look ogy", "lp o -5")),
        At(T.bare, 0, listOf("opponent ice", "def runner atk", "herald facedown", "Redo", "?out of", "summon d", "set d", "special d", "place d", "activate d", "move d", "d to m3", "move d to m3", "d to gy", "d to hand", "h d", "read d")),
        At(T.battle, 0, listOf("pot to emz right", "Undo", "a m1 e1", "a e1 m1", "attack mage with engine", "attack with m1", "attack with m1 om1", "at om1", "a om1 m1")),
        At(T.leak, 0, several + named.filterIndexed { i, _ -> i % 3 == 0 } + listOf("ready e2 Add om3", "OM2 oex1", "flip oban1 to emz left", "detach m1", "detach om2")),
        At(T.leak, 1, several + named.filterIndexed { i, _ -> i % 3 == 1 }),
        At(T.solo, 0, listOf("open the extra deck", "open gy", "open ogy", "look at gy", "bp", "main phase", "end phase", "your turn", "his turn")),
        At(T.solo, 1, listOf("wait;", "next", "np", "end", "bp", "ep", "main phase 2", "token om4", "token their", "open ogy", "look ogy", "lp o -5", "draw", "accept")),
        At(T.over, 1, listOf("ready ")), At(T.stranger, 1, listOf("stow die", "u oh1", "g om1")), At(T.chain, 1, listOf("token om5 ", "negate xl1", "negate xcl1", "negate l 1", "negate cl3", "resolve 3")),
        At(T.odd, 0, listOf("counter m1 x5", "counter m1 5x", "counter m1 + lap", "counter m1 lap +1", "counter e1 -1", "counter e1 +2", "detach m1", "unlock") + (1..5).flatMap { listOf("counter m$it +1", "counter m$it +2") }),
        At(T.scaled, 0, listOf("detach s1", "detach s5", "place h1", "e h1", "e h2", "e h3", "e h4", "e h5", "e h6", "e h7", "scale piper to s5", "place scale piper")),
        At(T.full, 1, listOf(" ;", "battle to emz left", "EP om2")), At(T.opening, 0, listOf("drollop to emz left", "go first", "first", "second")), At(T.rolled, 0, listOf("go first", "second")), At(T.chosen, 0, listOf("go first", "second", "roll")),
        At(T.wordy, 0, listOf("hat attacks tw", "en that attacks twice", "ool set", "token carter", "token carter to gy", "u wren on", "u wren on oars", "u wren", "u wren e1", "effect vesper", "effect vane", "effect vane to field", "woo set", "attack of marrows with mage", "plain set", "target plain", "?plain")),
        At(T.wordyBattle, 0, listOf("plain", "plain to gy", "plain to hand", "a plain", "g plain", "read plain")),
    )

    val previewed: List<At> = listOf(
        At(T.main, 0, listOf("as a Continuous Spell", "target wirm to wirm", "attack wirm with wirm", "wirm; wirm", "wirm wirm to gy", "target \u0130\u0130 with wirm", "\u0130\u0130\u0130 wirm to gy", "send wirm to gy; send wirm to hand", "summon the wirm the", "?wirm", "\u0130 wirm")),
        At(T.crowd, 0, listOf("stow my dice and", "om5 hey ai #99999999999", "wirm to gy", "target fluffbt")), At(T.crowd, 1, listOf("look at ogy", "unlock ")), At(T.leak, 0, listOf("flip oban1 to emz left") + several.filterIndexed { i, _ -> i % 3 == 0 }), At(T.leak, 1, several.filterIndexed { i, _ -> i % 3 == 1 }), At(T.bare, 0, listOf("Redo", "opponent ice")), At(T.opening, 0, listOf("drollop to emz left")),
    )

    val cleaned = listOf("the  ofield? ", "hand ?", " hand", "hand .", "hand  ", "HAND ?", "\thand", "the hand ?", "their  field ?", "\u201chand\u201d", "'hand'", "hand!", "hand,", "hand;", "hand:", "...hand", "s h1  m3", "s  h1 m3.", "S H1 M3?")
    val zones = listOf("s1;", "?os1", "lp opp /2", "xs3", "s33", "xm3", "m33", "xp1", "p12", "xemz1", "emz12", "xemz left", "emz leftx", "xfz", "fzx", "emz  left", "left  emz", "monster zone 3", "spell zone 2", "spell/trap zone 2", "st zone 1", "m", "s", "p", "pendulum zone 1", "pendulum left", "left pendulum", "el1", "er1", "m 3", " m3", "m3 ", "emz1 ", "s0", "s6", "p0", "emz0", "3", "33")

    val heardNames = listOf("!!", "&", "a&b", "&&", "tth", "thh", "th", "ch", "ck", "ph", "sh", "dg", "gh", "wh", "kn", "gn", "wr", "pn", "ps", "tch", "thx", "thth", "chch", "shsh", "phph", "ghgh", "dgdg", "ckck", "signed", "signe", "gne", "gned", "gn", "agn", "agne", "agned", "kq", "kqa", "ka", "qa", "qua", "kwa", "q", "k", "ks", "x", "xx", "cks", "cc", "cca", "cci", "sce", "sci", "sch", "mb", "mba", "bmb", "tle", "stle", "sten", "tio", "sio", "dge", "dgi", "dgy", "gg", "gge", "ggi", "wyrm!!", "m!!")
    val shownNames = listOf("!!", "& & &", "Signed Gneiss", "Quark Kiosk", "Thth Chch", "Succinct Scion")

    /** What is looked for, beside the lane's own words. */
    val lookedFor = listOf("opponent mage", "their  mage", "my  wyrm", "My wyrm", " wyrm ", "#1x", "x#1", "# 1", "#1 ", "#", "##1", "their #1", "my #1", "theirmage", "my", "opp", "opponent", "the mage", "their the mage", "mage mage", "wyrm mage", "blue white", "white blue", "plums of pot", "m1 m1", "!!", "&", "a", "e", "o", "th", "sheeps", "tokens")
}
