package com.kaiharimoto.mastertool.core.parity

/*
 * The lines typed at `ParityTables`' tables (R7.3a): every head, every shape a card's line takes, and what is close to a
 * move and is none. Made-up names only.
 */
internal object ParityLines {
    /** What the table's own words do, as a whole line and with a word too many. */
    val table = listOf(
        "", "   ", "/", "/draw", " / draw", "//draw", "draw", "Draw 2.", "draw 2!", "d", "dr 3", "draw 0", "draw -1", "draw banana", "draw 2 3", "draw marrow", "DRAW MARROW TO GY",
        "draw\u00a02", "draw\t2", "draw  2", "mill", "mill 3", "mill 0", "mill -4", "mill 99", "mill some", "dump 2", "shuffle", "shuffle hand", "shuffle extra", "shuffle ex", "shuffle deck", "shuffle gy",
        "shuffle my hand", "lp", "life", "life points", "lp o", "lp me", "lp -1000", "lp 500", "lp +500", "lp =4000", "lp /2", "lp /0", "lp /3", "lp - 1000", "lp opp /2", "lp op 10", "lp them -100", "lp their 5",
        "lp theirs =1", "lp opponent +7", "lp b 100", "lp a 100", "lp my -1", "lp mine -2", "lp half", "lp 3000000000", "lp me o -3", "life o -800", "lp o -1000", "lp o /2",
        "dp", "draw-phase", "sp", "standby", "m1", "mp1", "main1", "bp", "battle", "m2", "mp2", "main2", "ep", "next", "np", "end", "pass", "et", "end turn", "pass turn", "end now", "next phase", "dp now",
        "battle fennel", "battle fennel to gy", "battle stations",
        "accept", "yes", "decline", "no", "yes please", "no way",
        "lock Made-up monsters only", "lock Made-up only until chain", "lock Made-up only (until the end of the duel)", "lock no Tricks (turn)", "lock X until the end of the turn", "lock until chain", "lock", "lock Until End Of Turn",
        "lock a (CHAIN)  ", "unlock", "unlock 1", "unlock 9", "unlock x",
        "ruling", "ruling no peeking", "ruling pot of plums: no free zone, can't activate", "rule their fluffbit: it; stays", "ruling : agreed", "ruling pot:", "ruling nothing here: agreed", "ruling sheep: a token",
        "coin", "flip-coin", "coin 2", "dice", "roll", "throw", "die", "die 6", "dice lantern", "dice lantern to gy", "roll it", "stow", "stow die", "stow the coin", "stow my dice and coin", "stow both", "stow everything away", "stow cards", "stow all",
        "stow the die and the coin back home",
        "first", "second", "go first", "go second", "go third", "first one", "go",
        "resolve", "res", "resolve keep", "resolve stay", "resolve stays", "resolve chain", "resolve it", "resolve all", "resolve everything", "resolve the whole chain", "resolve it all", "resolve keep it", "resolve half",
        "resolve by shortcut", "resolve all by shortcut", "res whole chain by shortcuts", "resolve one by shortcut", "resolve by shortcut pick=fluffbit order=2,1", "resolve by hand",
        "negate", "neg", "negate 1", "negate 2", "negate 3", "negate 4", "negate 0", "negate link 2", "negate chain link 1", "negate cl2", "negate l1", "negate the last", "negate cl99999999999",
        "think", "thinking", "wait", "ready", "wait for it", "concede", "surrender", "concede now", "say ok?", "say", "say  ", "chat hello; there", "chat", "note a thing", "note", "say Hi There",
        "look", "look 3", "peek", "peek 2", "top", "top 2", "excavate", "excavate 3", "look 99", "look 0", "excavate -2", "look at", "look x",
        "token", "tokens", "token 2", "token 5", "token 6", "token sheep", "token sheep atk 6500 def 8500 def m2", "token their", "token their m3", "token om4", "token goat atk", "token goat defense", "token atk 100", "token attack 5 defense 6 attack",
        "token 2 goats m3", "token big bad wolf in m4", "token to m5", "token in", "token e1", "token fz", "token atk-pos", "token def-pos their", "token m1", "token 3 opponents", "token carter", "token carter to gy", "token \u00e9clair",
        "clear", "clear chain", "clear all", "link m1", "link wyrm", "link nothing", "link", "effect m1", "effect vesper", "effect dusk mage", "effect gy1", "effect", "link gy", "link #6", "link os1",
        "close", "close it", "close pile", "close strip", "swap", "swap seats", "switch seats", "other seat", "undo", "take back", "take it back", "redo", "no response", "no resp", "nr", "let it resolve", "over to you", "pass priority",
        "go ahead", "your move", "your turn", "ai go", "done", "done responding", "i'm done", "don't wait", "dont wait", "go on", "catch up", "catchup", "respond", "i respond", "hold on", "close the door", "undo it",
        "open gy", "open ogy", "open their graveyard", "open", "open hand", "open the door", "look ban", "browse ex", "browse oex", "open dk", "open at gy", "look at ogy", "look at m1", "look at om1", "look at wyrm", "look at nothing", "browse wyrm",
        "read m1", "read om1", "read os1", "read wyrm", "inspect their mage", "read", "read gy", "read my hand", "read nothing at all", "read ashen", "inspect fens", "read their fens", "read #6",
    )

    /** Questions. */
    val asks = listOf(
        "hand", "my hand", "their hand", "ohand", "opponent's hand", "the hand?", "field", "their field", "ofield", "side", "side of the field", "my side", "their side", "board", "table", "both fields", "their board", "gy", "ogy", "grave", "graveyard",
        "their graveyard", "the opponent's graveyard", "ban", "oban", "banished", "their banished", "ex", "oex", "extra", "extra deck", "ed", "dk", "odk", "deck", "their deck", "my deck", "chain", "the chain", "their chain", "lps", "their lp", "turn", "phase",
        "whose turn", "their turn", "whose turn?", "hand!", "?", "??", "?m1", "?m3", "? om1", "?os1", "?oh1", "?wyrm", "?their mage", "?gy", "?nothing", "?e1", "?s1", "?h1", "?gy1", "?ogy1", "?ban1", "?ashen", "?fluffbit", "?dk1", "?odk1", "?ex1", "?m5",
        "o", "opp gy", "opponents hand", "opponent field", "mine gy", "own hand", "your hand",
    )

    /** A card's lines by where it is. */
    val coordinates = listOf(
        "h1", "h9", "h0", "e1", "e2", "s1", "s5", "m3", "om1", "os1", "oh1", "fz", "ofz", "gy1", "ogy1", "ex1", "dk1", "odk1", "ban1", "m6", "h01",
        "s h1 m3", "summon h1 to m3", "s h1", "s h1 m1", "s h1 def", "summon h2 def to m4", "summon h1 in m5", "summon h1 to M3.", "s h3 m3", "s h3 s3", "s h1 s3", "s h1 to emz left", "ss h1 e2", "ss gy1 m4", "ss gy1", "ss ex1 e1", "ss dk1 m3", "s oh1 m3",
        "e h3 s2", "e h1 m2", "e h4", "e h3 fz", "e h1 om3", "a h3", "a h3 s5", "a s1", "a h4", "a gy1", "a m1", "a e1", "a om1", "a os1", "use h3", "act h5", "play h3 in s4", "activate s1", "activate os1", "f os1", "f s1", "f m1", "flip om1", "p m1", "p e1", "p s1", "p om1", "pos m1",
        "g om1", "g os1", "g oh1", "g h1", "g m3", "g gy1", "g m1 gy", "g h1 to ogy", "g h1 to gy", "b gy1", "b m1", "bd h1", "bd os1", "b h1 fd", "b h1 facedown", "banish h1 face-down", "h gy1", "h m1", "h om1", "h dk1", "h ex1", "k h1", "k gy1", "kb h1", "ks h1", "ks h1 h2", "x e1", "x m1", "x h1",
        "o h4 m1", "o h4 m3", "o h4", "attach h4 to m1", "attach h1 to s1", "o h1 om1", "attach m1 to m1", "detach m1", "detach e1", "detach m3", "detach om1", "detach s1", "dt m1", "r h1", "r s1", "r dk1", "c m1", "cd m1", "cd e1", "t om1", "t os1", "t oh1", "t h1", "t ogy1", "t m1", "t e1",
        "target om1 with s1", "target os1 with m1", "target nothing with s1", "t om1 with nothing", "t gy with s1", "t mage with wyrm", "target m1 with m1",
        "counter m1 +2", "counter m1 -1", "c m1 2", "counter m1 0", "counter +2", "counter m1 +1 lap", "counter m1 -1 lap counters", "counter m1 +3 lap counter", "counter s5 -1", "counter m3 +2", "counters m1 5", "counter h1 +1", "counter m1", "uncounter m1", "counter wyrm +1", "counter os1 +2", "counter m1 +99999999999",
        "move m1 to m4", "move m1 m5", "move m1", "move h2 to h1", "move h3 to h9", "move h1 h2", "m m1 m4", "move os1 to os3", "move om1 to m3", "move m1 to s2", "m1 to m5", "m1 to gy", "m1 gy", "m1 to hand", "om1 to hand", "om1 to m2", "h1 to m3", "h3 to s4", "h3 to m4", "h3 to fz", "h1 to s2", "h4 to field", "h3 to field", "os1 to os3", "oh1 to om3", "oh1 to m3",
        "oh1 to field", "os1 to field", "m1 to field", "h1 to deck", "h1 to dk", "h1 to top", "h1 to deck top", "h1 to top of deck", "h1 to bottom", "h1 to deck bottom", "h1 to bottom of deck", "h1 to deck shuffled", "h1 to shuffle", "h1 to ban", "h1 to banished", "bd h1 to ban", "h1 to ex", "e1 to ex", "e1 to extra deck", "gy1 to hand", "gy1 to deck", "h1 to grave",
        "place h3 in s4", "place h1 in s2 as continuous", "place h1 in s3 face-up", "put h1 in m3 as a continuous spell", "place h3 in fz", "place h3 in field", "place m1 to s5", "place h1", "place h1 in nowhere",
        "do h1", "do h3", "do s1", "do os1", "do om1", "do gy1", "do m1", "do e1", "do dk1", "do ex1",
        "attack om1 with m1", "a m1 om1", "attack m1 om1", "m1 attacks om1", "a m1 direct", "attack m1 d", "m1 attacks directly", "m1 attacks lp", "attack m1", "attack direct with m1", "attack with m1", "attack with m1 directly", "at m1 face", "a e1 om1", "a m1 m1", "a om1 m1", "attack om1 with om1", "attack m1 with e1", "a m1 om5", "a m1 os1", "a m1 h1",
        "attack h1 om1", "attack s1 direct", "a s1 direct", "attack om1 with nothing", "attack nothing with m1", "attack wyrm mage bird", "attack", "at", "m1 attacks", "attacks", "attack m1 dir",
        "g h1 h2", "b gy1 h3", "k h1 h2", "kb h1 h2", "k gy1 om1", "g h1 h1", "g h1 h9", "t om1 os1", "g om1 oh1", "a h1 h2", "s h1 h2", "o h1 h2 m1", "o h1 h2 m3", "o h1 h2", "o h1 m1 h2", "r h1 h2", "f s1 os1", "x e1 m1", "h gy1 h2", "h gy1 m1 om1", "g m1 gy1", "g m1 h1 gy1", "f m1 s1 h1", "d h1 h2", "g h1 gy", "b h1 ban1", "k h1 dk1", "bd h1 os1", "ks gy1 h3 m1",
        "their m1 to gy", "their oh1 to gy", "my m1 to gy", "their e1 to gy", "g their m1", "opp s1 to gy", "m1 m2", "h1 h2", "m1 om1", "their",
    )

    /** A card's lines by its name, exactly, loosely, by its sound, or two at once. */
    val names = listOf(
        "wyrm", "blue-iced white wyrm", "summon wyrm", "summon blue iced to m3", "summon wyrm def", "wyrm to gy", "g wyrm", "bw to gy", "biww to gy", "blueiced to hand", "iced wyrm to gy", "white blue to gy",
        "mage to gy", "their mage to gy", "opponent's mage to hand", "the opponent's mage to gy", "opp mage gy", "attack mage with wyrm", "wyrm attacks dusk mage", "wyrm attacks directly", "wyrm attacks", "mage attacks wyrm", "wyrm attacks nothing", "nobody attacks mage", "engine attacks mage", "attack mage with the wyrm",
        "pot", "activate pot", "activate pot of plums", "activate plums in s3", "set pot", "set mirror fens", "pot of plums to hand", "search marrow", "add marrow", "add marrow to hand", "marrow to hand", "ashen to hand", "ashen bloom to hand", "bloom to hand", "merry thaw to gy", "summon ashen", "chain ashen bloom", "chain bloom",
        "summon ashen blom and mery thaw", "summon ashen bloom & merry thaw", "summon bloom joy", "summon drawlop and lock wood", "ss drolop", "summon fluffbit", "summon flufbit", "their fluffbit to gy", "their dusk maje to gy", "summon wirm", "summon blu ised wite wurm", "sett plumbs", "banish thaw merry", "summon qqqq", "summon zz zz zz",
        "back to square nine to hand", "back to square nine", "back to square nine to deck bottom", "set back to square nine to s4", "activate gateway to cavern", "gateway to cavern to fz", "gateway to cavern to field", "gateway to cavern", "place gateway to cavern in field", "activate cavern from deck to fz", "endgame riddle to field",
        "emblem four to hand", "activate emblem four", "e4", "ef to hand", "harness of wool to m1", "attach fennel to wyrm", "attach fennel to engine", "attach fennel to nothing", "attach fennel", "fennel to wyrm", "overlay fennel wyrm", "attach fennel to fens", "attach pot to pot",
        "summon wyrm from hand", "summon wyrm from gy", "summon drollop from gy to m2", "summon drollop from the gy", "summon wyrm from the deck", "wyrm from field to gy", "wyrm from the field to gy", "from gy to hand", "summon wyrm from nowhere", "banish drollop from gy", "add wyrm from deck", "ss divine engine from ex", "ss gate from extra to e2",
        "banish wyrm", "banish wyrm facedown", "wyrm banish", "wyrm gy", "bloom discard", "discard bloom", "send bloom", "destroy fens", "tribute wyrm", "kill mage", "remove wyrm", "bfd wyrm", "wyrm set", "mage bounce", "plums activate", "engine extra", "wyrm s", "wyrm g",
        "reveal bloom", "show bloom", "target mage", "point mage", "target wyrm", "target fens", "target their fens", "flip fens", "pos wyrm", "position wyrm", "wyrm def", "wyrm atk", "def wyrm", "atk wyrm", "detach snare", "detach wyrm", "spin wyrm", "top bloom", "bottom bloom", "extra engine", "bounce wyrm", "hand wyrm",
        "place scale piper in s1", "activate scale piper", "activate scale piper to p1", "summon scale piper to pz2", "summon scale piper to emz right", "ss scale piper el", "ss scale piper to er", "scale piper to s/t 5", "scale piper to st5", "scale piper to monster 3", "scale piper to field zone", "scale piper to spell2", "scale piper to trap 3",
        "m3 runner with 7 laps to hand", "m3 runner to hand", "runner with 7 laps", "summon m3 runner", "enemy comptroller", "activate enemy comptroller", "ive lamplight to gy", "\u0130v\u00e9 lamplight to gy", "\u0130V\u00c9 LAMPLIGHT to gy", "their i\u0307v\u00e9 to gy",
        "sheep to gy", "goat to gy", "summon sheep", "token to gy", "#6 to gy", "#1006 to gy", "#1005 to gy", "#999 to gy", "#12 to hand", "#99999999999 to gy", "# to gy", "summon wyrm to m3 to m4", "wyrm to mage to gy", "do wyrm", "do bloom", "move wyrm", "move wyrm to m5", "counter wyrm +2", "wyrm to hand to gy",
        "u h1", "u h1 e2", "u h1 Search", "u m1 e1 pick=wyrm, gy1 target=om1 zone=m3 declare=Warrior", "shortcut wyrm e1", "shortcut", "u", "u os1", "u oh1 e1", "u m3", "shortcut nothing at all", "shortcut pick=x", "u wyrm", "shortcut m1", "wyrm shortcut", "shortcut blue-iced white wyrm search it", "shortcut ashen", "shortcut dusk mage e1 e2", "u h1 option=yes order=2,x,1 pos=def",
    )

    /** Chance. */
    val chance = listOf(
        "random", "discard random", "discard 2 random", "discard random oh", "discard 2 random oh", "banish random ex down", "random oh to gy", "random 3 ex bd", "random h2 h4 kb", "random h1 h1 k", "random hand to gy", "random gy to deck", "random gy to bottom", "random hand", "random to gy", "randomly banish my hand",
        "random their hand to gy", "random their gy to ban", "random ban to extra", "random ogy top", "spin random hand", "random h1 h9 kb", "random h1 to nowhere", "random hand x", "random dk mill", "random 2 h1 h2 h3 gy", "g random oh", "random hand to deck", "random hand on the bottom", "random at hand to banished face-down", "random gy to hand", "random ex to ex",
        "banish random hand facedown", "random m1 om1 to gy", "random oh1 b",
    )

    /** Several moves on a line, and what only looks like several. */
    val several = listOf(
        "s h1 m3; a m3 om1", "m2; s h1 m3", "s h1 m3; s h2 m3", "s h1 m3 ;; s h2 m4", "; draw", "draw;", ";", ";;", "draw; draw", "hand; draw", "draw; hand", "draw; undo", "say wait; what", "note a; b", "lock a; b", "ruling a: b; c", "draw; ruling a: b", "u h1; draw", "draw; u h1",
        "g oh1; b ogy1", "g om1; b ogy1", "draw; s h7 m3", "draw; g h1", "g m3; s h1 m3", "ep; end", "end; draw", "a m1 om1; g om1", "g os1; b ogy2", "g os1; ogy2 to hand", "mill 1; b gy2", "mill 1; wyrm to hand", "look 1; h dk1", "excavate 1; h dk1", "k h1; h dk1", "ks h1; h dk1",
        "g oh1; g oh1", "f os1; g os1", "f os1; a os1", "f os1; read os1", "s h1 m3; e h3 s2; bp; a m3 om1", "s h1 m3; o h1 m3", "draw 2; k h6 h7", "token m3; g m3", "token m3; a m3 direct", "discard random; b gy2", "random oh to gy; b ogy2", "coin; dice", "t om1; lp o -500", "g m1; ss gy2 m2", "bounce mage; oh5 to gy",
        "resolve; resolve", "accept; draw", "swap; draw", "draw; ?m1", "draw; draw banana", "draw banana; draw", "s h1 m3;a m3 om1 ; lp o -500;",
    )

    /** Every line of the coordinate and the table's own kind a seat at a leaking table might try. */
    val prying: List<String> = buildList {
        for (at in listOf("os1", "os4", "om2", "om1", "oh1", "oh2", "oh3", "oh4", "oban1", "ofz", "odk1", "oex1", "oex2", "ban1", "ban2", "dk1", "s3", "m3", "h1")) {
            for (how in listOf("", "?", "read ", "g ", "b ", "bd ", "h ", "k ", "a ", "s ", "e ", "f ", "p ", "t ", "r ", "c ", "do ", "u ", "link ", "negate ", "detach ")) add(how + at)
            add("$at to m4"); add("$at to s4"); add("$at to om3"); add("$at to gy"); add("$at to field"); add("$at to ogy1"); add("attach $at to m1"); add("m1 attacks $at"); add("a m1 $at"); add("target $at with m1"); add("random $at to gy"); add("place $at in s5"); add("ss $at m5")
            add("summon $at to e2"); add("activate $at"); add("$at gy")
        }
        for (first in listOf("mill 1", "mill 2", "excavate 1", "look 2", "draw", "dk1 to gy", "lp -100; mill 1")) {
            for (then in listOf("t gy1", "h gy1", "h dk1", "ss dk1", "mill 1", "bloom to hand", "herald to gy", "ss wyrm", "s h1 m3")) add("$first; $then")
        }
        for (name in listOf("fens", "fluffbit", "enemy", "mage", "bloom", "carter", "vesper", "lantern", "engine", "gate", "herald", "wyrm", "plums", "drollop", "fennel", "marrow", "cavern")) {
            for (how in listOf("their ", "", "?", "read ", "target ", "target their ", "read their ", "link their ", "?their ")) add(how + name)
            add("their $name to gy"); add("$name to gy"); add("attack $name with m1"); add("ruling their $name: agreed"); add("ruling $name: agreed")
        }
        addAll(listOf("g oh1; b ogy1", "g oh1; ogy1 to m3", "g os1; b ogy1", "g oh1; ?ogy1", "mill 1; b gy1", "mill 1; s gy1 m4", "draw; s h3 m4", "draw; e h3", "g om2; ogy1 to m3", "f om2; a m1 om2", "f os1; a os1", "h os1; oh5 to m3", "k os1; h odk1", "g oh1; g oh1; g oh1; g oh1; g oh1", "a m1 om2; f om2", "g os1; their fens to hand", "g oh1; their fluffbit to hand"))
    }

    /** What a line is completed from: its start, caret at the end. */
    val starts = listOf(
        "", "s", "su", "S", "b", "no", "og", "o", "ashen", "wy", "blue", "h", "m", "e", "g", "?", "?m", "s ", "s h", "s h1 ", "s h1 m", "s h1 m3; ", "s h1 m3; b", "s h1 m3 ;b", "e h3 ", "e h1 ", "e ", "a ", "a h", "a m1 ", "a m1 o", "a s1 ", "o ", "o h1 ", "o h1 m", "attack ", "attack m1 ", "attack om", "attack m1 d", "attack m1 om1 ", "at ",
        "t ", "t o", "target ", "target om1 ", "target om1 with ", "target om1 with s", "g ", "g o", "g h1 ", "b gy", "b gy1 ", "h ", "h gy", "h gy1 ", "k ", "x ", "x e", "f ", "p ", "r ", "c ", "d ", "u ", "do ", "ss ", "ss gy1 ", "ss ex", "place h3 ", "place h3 in ", "place h3 in s", "move ", "move m1 ", "move m1 to ", "move m1 to m", "m m1 ", "attach h1 to ", "attach ",
        "h1 to ", "h1 ", "m1 ", "m1 to ", "m1 attacks ", "wyrm ", "wyrm to ", "wyrm to g", "lp ", "lp o", "lp o -", "open ", "open o", "read ", "read om", "read ohm", "say ", "say w", "lock ", "phase", "bp ", "ne", "ne ", "end ", "resolve", "resolve ", "random ", "random o", "tok", "token ", "token atk ", "counter ", "counter m1 ", "detach ", "summon ", "summon b", "summon blue-iced ", "chain ", "activate p",
        "discard ", "ban", "ban ", "their ", "their m", "zz", "zz ", "   ", " s", "s  h1", ";", "S H1 M", "swap", "un", "ca", "go", "fz", "\u0130v", "\u0130v\u00e9 ", "q\u0130 s h1 m",
    )

    /** Lines whose caret is not at the end: the line, the caret. */
    val carets = listOf("s h1 m3" to 0, "s h1 m3" to 1, "s h1 m3" to 2, "s h1 m3" to 3, "s h1 m3" to 4, "s h1 m3" to 5, "s h1 m3" to -3, "s h1 m3" to 99, "s h1; b h2" to 3, "s h1; b h2" to 6, "s h1; b h2" to 5, "attack m1 om1" to 10, "\u0130 s h" to 1, "\u0130 s h" to 5)

    /** What is said at the table, as a transcriber writes it. */
    val said = listOf(
        "Summon Ashen Bloom to monster three.", "summon ashen bloom to monster zone three", "Summon h2 to m3", "I'll summon blue iced to monster zone two", "Normal summon Blue-Iced White Wyrm to my third monster zone", "summon hand one to monster four", "summon the first card in my hand to monster five",
        "Special summon Engine to the left extra monster zone", "special summon from my graveyard drollop to monster one", "Set pot of plums in spell two", "set the fourth card in my hand in back row three", "Set hand three to spell/trap zone 4.", "um, set mirror fens face down", "summon battle fennel in defense position",
        "Uh, summon drollop and lockwood to monster to", "summon fluffbit to monster for", "summon h1 to monster won", "Activate pot of plums", "activate my spell one", "Activate the card in spell zone one.", "Chain Ashen Bloom.", "respond with ashen bloom", "I activate ashen bloom in response", "Resolve.", "resolve the chain", "resolve it", "resolve the effect",
        "Attack their monster one with my monster three", "attack the opponent's monster zone one with monster three", "Monster three attacks their monster one.", "my monster one attacks directly", "Attack directly with monster one", "With monster two attack their monster three", "m3 attack om2", "attack their m1 using m2", "with monster one attack",
        "Go to battle.", "Battle phase", "go to the battle phase", "Battle.", "Main phase two", "main two", "second main phase", "go to main phase 1", "main phase one", "End phase.", "End turn.", "end my turn", "Pass the turn", "I end my turn", "finish the turn", "that's my turn", "turn end", "Next phase", "go to the next phase please", "standby phase", "enter the draw phase", "move to the end phase",
        "Send their monster one to the graveyard", "destroy their spell two", "destroy the opponent's back row one", "banish the top card of my graveyard", "Banish Drollop from my graveyard", "Add Ashen Bloom to my hand", "return their monster one to their hand", "Target their spell one", "target their monster one with my spell one", "Banish ashen face down", "switch monster one to defense position",
        "change the battle position of monster one", "change the position of the wyrm", "move monster one to monster four", "Draw a card.", "Draw two cards", "draw for turn", "draw for my turn", "draw three cards", "draw one card",
        "Deal three thousand damage", "inflict eighteen hundred damage to them", "Take five hundred damage", "I lose one thousand life points", "gain one thousand", "gain five hundred lp", "their life points minus two thousand five hundred", "my life points plus one hundred", "halve their life points", "half my life points", "halve lp", "set their life points to four thousand", "lp minus 300", "do 500 points of damage",
        "What's on their field?", "Read my hand", "What's in their graveyard?", "what is in my graveyard", "What's the chain?", "how many life points do I have", "Life points.", "what is monster three", "what's in their monster zone one", "how many cards are in their hand", "whose turn is it", "what phase are we in", "look at their spell one", "inspect the wyrm", "Open their graveyard", "open the extra deck", "tell me their banished cards", "show me the board", "read the chain",
        "Monster zone 3.", "Yes.", "No response.", "Your move.", "Over to you.", "Undo that", "OK, summon h1 to m3", "Summon H1 to M3 and then go to battle", "summon h1 to m3 then draw", "summon h1 after that end turn", "A.I., what should I play?", "a.i. what now", "A. I. go", "Hmm, banish their graveyard two", "summon h 2 to m 3", "ai", "hey ai", "hey ai, your turn", "ok ai what", "ai go",
        "roll the dice", "let me roll dice", "throw the dice", "I'll go first", "we'll go second", "go first", "put the dice away", "stow my coin", "put the die and coin back", "pack up the die", "tidy away the coin and the dice", "put the coin back",
        "twenty one", "one hundred and five", "two hundred fifty", "a hundred", "five thousand two hundred", "thirty five hundred", "nineteen", "ninety nine", "forty twelve", "ten five", "two three", "thousand", "hundred", "three thousand thousand", "one two hundred", "zero", "oh", "twenty 5", "5 hundred", "7 thousand 20", "seventh", "first", "third card in hand", "second hand card", "two hundred and", "one and two", "eleven hundred",
        "extra monster zone two", "the second extra monster zone", "emz one", "my field zone", "their field spell zone", "the field zone", "card two in their hand", "hand card number three", "their hand two", "my back row five", "trap three", "their spell and trap zone four", "monster slot two", "the third monster card zone", "monster six",
        "their grave", "the cemetery", "my grave yard two", "the banished pile", "removed from play three", "their extra deck", "my deck", "their deck two", "gy twelve", "ban 123", "my h1", "my mage", "their mage", "to my hand", "from my field", "to my field", "flip summon monster one", "tribute summon the wyrm", "in face up attack position", "in defence", "defence", "set the pot face down", "set h1 face down in s1",
        "check their monster one", "i will", "i", "okay", "okay so right now draw", "well well draw", "please", "uh um er", "go ahead and draw", "let's battle", "lets draw", "me", "the", "...", "", "   ", "?", "what?", "m3?", "?m3", "??", "it's a b-c/d-e", "rock & roll", "caf\u00e9 au lait", "it\u2019s mine", "\u2018quoted\u2019", "'tis", "dogs' day", "don't wait", "ONE", "HAND ONE", "\u0130ce", "#6 to gy", "pick=x", "+5", "a_b", "tab\there", "line\nbreak", ";", "; draw ;", "draw and after that draw",
        "enemy comptroller", "activate enemy comptroller", "nice play", "Nice play!", "cancel", "never mind", "confirm", "yes do it", "do it", "no", "nope", "scratch that", "take that back", "undo", "pass", "Pass.", "no response", "let it resolve", "okay resolve", "catch up", "go ahead", "done", "thank you for watching", "you", "bye",
        "summon hand one to monster one", "summon blossom joy", "zebra crossing", "wyrm", "wyrm to gy", "m3 looks good", "e1 is mine", "gy", "om1 what", "swap", "redo", "random oh to gy", "a", "s", "lp", "lp banana", "lunch", "open sesame", "use the force", "place your bets", "first things first", "shortcut wyrm", "u h1",
    )
}
