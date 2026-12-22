//! R7.1a's wrong ports: the window's frame, its help and its settings in force, and Material's ground.

use super::Mutant;

const DUEL: &str = "crates/neue-core/src/input/duel_input.rs";
const PRESENT: &str = "crates/neue-core/src/input/present_input.rs";
const SHOOTOUT: &str = "crates/neue-core/src/input/shootout_input.rs";
const MAPPER: &str = "crates/neue-core/src/input/mapper_input.rs";
const HELP: &str = "crates/neue-core/src/duel/text/command_help.rs";
const FOLLOW: &str = "crates/neue-core/src/layout/follow_scroll.rs";
const FORCE: &str = "crates/neue-core/src/stored/in_force.rs";
const TABLES: &str = "crates/neue-core/src/look/material/tables.rs";
const FIELD: &str = "crates/neue-core/src/look/material/field.rs";
const TILE: &str = "crates/neue-core/src/look/material/tile.rs";

/// The frame's wrong ports, lane by lane.
pub const MUTANTS: &[Mutant] = &[
    // page-gestures: the tables of the pages with their own.
    Mutant {
        lane: "page-gestures",
        file: DUEL,
        from: "Self::StripCard => \"A card in an open pile\"",
        to: "Self::StripCard => \"A card in a pile\"",
        what: "a heading of the help in other words",
    },
    Mutant {
        lane: "page-gestures",
        file: MAPPER,
        from: "bind(MapperTarget::Card, \"Hold\", MapperAction::CardRule,",
        to: "bind(MapperTarget::Card, \"Right-click\", MapperAction::CardRule,",
        what: "a finger told to right-click",
    },
    Mutant {
        lane: "page-gestures",
        file: MAPPER,
        from: "        CardRule = \"CARD_RULE\",",
        to: "        CardRule = \"CARDS_RULE\",",
        what: "an action by another name",
    },
    Mutant {
        lane: "page-gestures",
        file: MAPPER,
        from: "    bind(MapperTarget::Weight, \"Drag\", MapperAction::Weigh, \"More is better to the right, less to the left\"),\n    bind(MapperTarget::Share, \"Tap\"",
        to: "    bind(MapperTarget::Share, \"Tap\"",
        what: "a finger's row left out",
    },
    Mutant {
        lane: "page-gestures",
        file: SHOOTOUT,
        from: "pub static TOUCH: &[ShootoutBinding] = &[",
        to: "pub static TOUCH: &[ShootoutBinding] = MOUSE;\n#[allow(dead_code)]\nstatic FINGER: &[ShootoutBinding] = &[",
        what: "Shootout's finger given the mouse's rows",
    },
    Mutant {
        lane: "page-gestures",
        file: PRESENT,
        from: "pub static TOUCH: &[PresentBinding] = &[",
        to: "pub static TOUCH: &[PresentBinding] = MOUSE;\n#[allow(dead_code)]\nstatic FINGER: &[PresentBinding] = &[",
        what: "Present's finger given the mouse's rows",
    },
    // command-help: the help's lists on Command mode.
    Mutant {
        lane: "command-help",
        file: HELP,
        from: "row(\"gy3\", \"The third card from the top of your GY\"),",
        to: "row(\"gy3\", \"The third card of your GY\"),",
        what: "a coordinate explained in other words",
    },
    Mutant {
        lane: "command-help",
        file: HELP,
        from: "    row(\"x\", \"To Extra Deck\"),\n    row(\"bd\", \"Banish face-down\"),",
        to: "    row(\"bd\", \"Banish face-down\"),\n    row(\"x\", \"To Extra Deck\"),",
        what: "the letters by the alphabet alone, a pair of them among the single ones",
    },
    Mutant {
        lane: "command-help",
        file: HELP,
        from: "    row(\"“Life points”\", \"lp\"),",
        to: "    row(\"“Life points”\", \"life\"),",
        what: "a phrase that becomes another line, which its digest alone holds",
    },
    Mutant {
        lane: "command-help",
        file: HELP,
        from: "row(\"Shift Enter\", \"Make it, and keep typing\"),",
        to: "row(\"Shift+Enter\", \"Make it, and keep typing\"),",
        what: "a key of the box written another way",
    },
    Mutant {
        lane: "command-help",
        file: HELP,
        from: "matches!(row.action, DeskAction::DuelCommand | DeskAction::DuelVoice)",
        to: "matches!(row.action, DeskAction::DuelCommand)",
        what: "the key that listens left out of what opens the box",
    },
    // follow-scroll: the palette's list.
    Mutant {
        lane: "follow-scroll",
        file: FOLLOW,
        from: "by_keys && !self.released",
        to: "!self.released",
        what: "the list following the pointer's highlight, so the wheel fights it",
    },
    Mutant {
        lane: "follow-scroll",
        file: FOLLOW,
        from: "by_keys && !self.released",
        to: "by_keys",
        what: "the keys taking back a list a hand has scrolled",
    },
    Mutant {
        lane: "follow-scroll",
        file: FOLLOW,
        from: "        self.released = true;",
        to: "        self.released = !self.released;",
        what: "a second scroll giving the list back",
    },
    // settings-in-force: the look, the text and the interface.
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "self.look.as_deref().filter(|look| built(look))",
        to: "self.look.as_deref()",
        what: "a look this build does not have taken at its word",
    },
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "None if self.theme == NeueTheme::Ink => \"dark\",",
        to: "None if self.theme != NeueTheme::Paper && self.look.is_none() => \"dark\",",
        what: "a look not built falling back to Light in the dark",
    },
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "if touch && !phone { TABLET_TEXT_SCALE }",
        to: "if touch { TABLET_TEXT_SCALE }",
        what: "a phone's words a size up, as a tablet's",
    },
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "pub const TABLET_TEXT_SCALE: f32 = 1.15;",
        to: "pub const TABLET_TEXT_SCALE: f32 = 1.125;",
        what: "a tablet's words at a step of the interface's",
    },
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "find(|step| *step > self.scale + SAME)",
        to: "find(|step| *step > self.scale)",
        what: "a scale a hair under a step stopping on it",
    },
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "find(|step| *step < self.scale - SAME)",
        to: "find(|step| *step <= self.scale - SAME * 3.0)",
        what: "two thousandths over a step held to be on it",
    },
    Mutant {
        lane: "settings-in-force",
        file: FORCE,
        from: "next.unwrap_or(SCALES[0])",
        to: "next.unwrap_or(self.scale)",
        what: "a size under the least one left where it is",
    },
    // material-ground: the arithmetic of the design's page.
    Mutant {
        lane: "material-ground",
        file: TABLES,
        from: "    let f = x.floor();\n    if x - f >= 0.5 { f + 1.0 } else { f }",
        to: "    x.round()",
        what: "a half below zero rounded away from it, as Rust rounds",
    },
    Mutant {
        lane: "material-ground",
        file: TABLES,
        from: "    sum.sqrt() * max\n",
        to: "    let _ = sum;\n    (x * x + y * y).sqrt()\n",
        what: "a plain hypotenuse for V8's",
    },
    Mutant {
        lane: "material-ground",
        file: TABLES,
        from: "    f64::from(h ^ (h >> 16)) / 4_294_967_296.0",
        to: "    f64::from((h ^ (h >> 16)).cast_signed()) / 4_294_967_296.0",
        what: "the specks' hash read with its sign",
    },
    Mutant {
        lane: "material-ground",
        file: TABLES,
        from: "narrow(if c <= 0.040_45 {",
        to: "narrow(if c <= 0.4 {",
        what: "the dark of sRGB read as a straight line",
    },
    Mutant {
        lane: "material-ground",
        file: TABLES,
        from: "    let mut s = 1337_u64;",
        to: "    let mut s = 1338_u64;",
        what: "another noise",
    },
    Mutant {
        lane: "material-ground",
        file: TABLES,
        from: "        let s = f * f * (3.0 - 2.0 * f);",
        to: "        let s = f;",
        what: "two sheets of noise mixed straight across",
    },
    // The field.
    Mutant {
        lane: "material-ground",
        file: FIELD,
        from: "if full || (count(j) & 1) == half {",
        to: "if full || (count(j) & 1) != half {",
        what: "the other half of the fine rows a step",
    },
    Mutant {
        lane: "material-ground",
        file: FIELD,
        from: "narrow(0.62 * slow + 0.38 * f64::from(self.fine[k]))",
        to: "narrow(0.38 * slow + 0.62 * f64::from(self.fine[k]))",
        what: "the fine octave the louder",
    },
    Mutant {
        lane: "material-ground",
        file: FIELD,
        from: "(((time / band.every) % 1.0 + 1.0) % 1.0) * (span",
        to: "(time / band.every) * (span",
        what: "a band that crosses once and never comes back",
    },
    Mutant {
        lane: "material-ground",
        file: FIELD,
        from: "0.0_f64.min(p1).min(p2.min(p3))",
        to: "0.0_f64",
        what: "a band slanted the other way starting inside the window",
    },
    // The tile.
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "int(js_round(settings.pixel * window.k)).max(1)",
        to: "int(settings.pixel * window.k).max(1)",
        what: "a pixel cut to a whole one, not rounded, on a phone",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "        let light_ink = ok_pack(settings.ground, 0.0, 0.0).1 < 0.18;",
        to: "        let light_ink = true;",
        what: "a light ground receding as a dark one does",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "clamp(1.0 - hypot(dx, dy) / 28.0, 0.0, 1.0)",
        to: "f64::from(u8::from(dx <= 0.0 && dy <= 0.0))",
        what: "a held rect with a hard edge",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "        self.held.fill(0.0);\n",
        to: "",
        what: "a menu's hold left behind when it closes",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "self.held[index(ri4) * self.c4 + index(ci4)]).max(self.recede)",
        to: "self.held[index(ri4) * self.c4 + index(ci4)])",
        what: "a receded ground as loud as before",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "        self.recede = if on { 0.7 } else { 0.0 };",
        to: "        self.recede = if on { 0.7 } else { self.recede };",
        what: "a ground that never comes back from a dialog",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "            c.off[2 * l + 1] += SPEED0[l] * heading.sin() * W_SPEED * gust * dt;",
        to: "            c.off[2 * l + 1] += SPEED0[l] * heading.cos() * W_SPEED * gust * dt;",
        what: "the layers drifting along the diagonal alone",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "        let gap = 8.0_f64.max(self.settings.react.wake.r / 4.0);",
        to: "        let gap = 0.0;",
        what: "every move of the pointer a point of its wake",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "            if p.trail.len() > TRAIL {\n                p.trail.pop_front();\n            }\n",
        to: "",
        what: "a wake with no end",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "p.inside && now - p.last_move < 3000.0;",
        to: "p.inside;",
        what: "the light burning on under a pointer at rest",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "        p.trail.retain(|point| now - point.2 < 1600.0);",
        to: "",
        what: "points long gone kept, so the wake's box never closes",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "(0.0, tau * 3.0)",
        to: "(0.0, tau)",
        what: "the light going out as fast as it comes",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "off[2 * l] += p.eased.0 * PART_DEPTH[l]",
        to: "off[2 * l] += p.n.0 * PART_DEPTH[l]",
        what: "the layers parting at once, not easing",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "let weight = trail.iter().fold",
        to: "let weight = trail.iter().take(1).fold",
        what: "a wake of one point",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "hi = hi.max(bright(cell)).max(bright(row + column(f64::from(self.nodes.dot_l[b]))));",
        to: "hi = hi.max(bright(cell));",
        what: "the brightest a step can draw read with its dots left out",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "            js_round(p.off[4] * s) + BIAS,",
        to: "            quantised(p.off[4] * s) + BIAS,",
        what: "the specks between two pixels",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "*pixel = if weight <= 0.02 {",
        to: "*pixel = if weight <= 0.2 {",
        what: "a dot a fifth over a pixel not drawn there",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "usize::from(passed >= 0.4) + usize::from(passed >= 0.75)",
        to: "usize::from(passed >= 0.4)",
        what: "specks at two strengths",
    },
    Mutant {
        lane: "material-ground",
        file: TILE,
        from: "                if h < chance {",
        to: "                {",
        what: "a speck drawn wherever a cell might hold one",
    },
];
