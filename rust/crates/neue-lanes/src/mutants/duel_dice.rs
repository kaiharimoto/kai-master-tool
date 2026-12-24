//! R7.3d's wrong ports: the dice and the coin.

use super::Mutant;

const CLEAR: &str = "crates/neue-core/src/layout/clear_of.rs";
const FACES: &str = "crates/neue-core/src/duel/dice/faces.rs";
const MATH: &str = "crates/neue-core/src/duel/dice/math.rs";
const RUNS: &str = "crates/neue-core/src/duel/dice/runs.rs";
const SIM: &str = "crates/neue-core/src/duel/dice/sim.rs";
const STAGE: &str = "crates/neue-core/src/duel/dice/stage.rs";
const THROW: &str = "crates/neue-core/src/duel/dice/throw.rs";
const TOSS: &str = "crates/neue-core/src/duel/dice/toss.rs";

const fn wrong(
    lane: &'static str,
    file: &'static str,
    from: &'static str,
    to: &'static str,
    what: &'static str,
) -> Mutant {
    Mutant { lane, file, from, to, what }
}

/// These lanes' wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- duel-dice
    wrong(
        "duel-dice",
        MATH,
        "x: w * o.x + x * o.w + y * o.z - z * o.y,",
        "x: w * o.x + (x * o.w + y * o.z - z * o.y),",
        "a sum taken in another order, which is another number in the last place",
    ),
    wrong(
        "duel-dice",
        SIM,
        "    let along = |d: V3| mass(bodies, a, b, ra, rb, d);",
        "    let along = |d: V3| mass(bodies, a, None, ra, rb, d);",
        "the other die given no weight",
    ),
    wrong(
        "duel-dice",
        SIM,
        "        if at.x > ARENA_W - AHEAD {",
        "        if at.x > ARENA_W {",
        "the right wall met only once a corner is through it",
    ),
    wrong("duel-dice", SIM, "    corners(bodies, 1, 0, out);\n", "", "the second die's corners never met"),
    wrong(
        "duel-dice",
        SIM,
        "let arriving = depth < 0.0 && vn * DT < depth;",
        "let arriving = false;",
        "a corner about to cross a wall this step not bounced",
    ),
    wrong(
        "duel-dice",
        SIM,
        "    if step % FRAME_EVERY != 0 {",
        "    if false {",
        "the last steps before rest left out of the frames",
    ),
    wrong(
        "duel-dice",
        SIM,
        "        frame.dice = flat;",
        "        let _ = flat;",
        "the last frame a blend and not the rest itself",
    ),
    wrong(
        "duel-dice",
        SIM,
        "Self::Coin => 1.0 / (COIN_R * COIN_R / 3.0),",
        "Self::Coin => 6.0,",
        "a coin that spins as a die does",
    ),
    wrong(
        "duel-dice",
        SIM,
        "    let far = if reach.is_finite() { coerce_in(reach, INNER, ACROSS) } else { INNER };",
        "    let far = INNER;",
        "a throw across the table stopped at the middle row",
    ),
    wrong(
        "duel-dice",
        SIM,
        "    for _ in 0..12 {",
        "    for _ in 0..1 {",
        "two dice in a corner parted once and left one in the other",
    ),
    // ---- duel-die-faces
    wrong(
        "duel-die-faces",
        FACES,
        "if parity(&p) * sx * sy * sz != 1 {",
        "if parity(&p) * sx * sy * sz == 1 {",
        "a die turned inside out",
    ),
    wrong(
        "duel-die-faces",
        FACES,
        "if best.is_none_or(|(most, _)| kept > most) {",
        "if best.is_none_or(|(most, _)| kept >= most) {",
        "the last of two labels alike taken",
    ),
    wrong(
        "duel-die-faces",
        FACES,
        "let label = fits[(start + i) % fits.len()];",
        "let label = fits[i];",
        "every roll of a number showing the same sides",
    ),
    wrong(
        "duel-die-faces",
        FACES,
        "        NX => (z, y),",
        "        NX => (y, z),",
        "the pips of one side the wrong way round",
    ),
    wrong(
        "duel-die-faces",
        FACES,
        "6 => &[(-K, -K), (-K, 0.0), (-K, K), (K, -K), (K, 0.0), (K, K)],",
        "6 => &[(-K, -K), (0.0, -K), (K, -K), (-K, K), (0.0, K), (K, K)],",
        "a six lying on its side",
    ),
    // ---- duel-dice-stage
    wrong(
        "duel-dice-stage",
        STAGE,
        "turned: layout.two_sided && seat != layout.bottom,",
        "turned: layout.two_sided && seat == 1,",
        "the second seat turned round, whoever sits at the bottom",
    ),
    wrong(
        "duel-dice-stage",
        STAGE,
        "    let theirs = boxes(&|spot| on_field(spot, |s| s != a.seat));",
        "    let theirs = boxes(&|spot| on_field(spot, |s| s == a.seat));",
        "a throw folded onto the thrower's own field",
    ),
    wrong(
        "duel-dice-stage",
        STAGE,
        "        if k > 1.0 { 1.0 } else { k }",
        "        k",
        "a short throw stretched to the far edge",
    ),
    wrong(
        "duel-dice-stage",
        STAGE,
        "layout.inspector.map(|i| i.right()).filter(|right| *right <= ed.left).unwrap_or(0.0);",
        "0.0_f32;",
        "the die's home laid over the inspector",
    ),
    wrong(
        "duel-dice-stage",
        STAGE,
        "layout.log.filter(|l| l.left >= start).map_or(layout.width, |l| l.left);",
        "layout.width;",
        "the far seat's die laid over the log",
    ),
    wrong(
        "duel-dice-stage",
        STAGE,
        "        dx * dx + dy * dy <= r * r",
        "        dx.abs() <= r && dy.abs() <= r",
        "a coin pressed in the corners of its box",
    ),
    wrong(
        "duel-dice-stage",
        STAGE,
        "    let toward: f32 = if far { 1.0 } else { -1.0 };",
        "    let toward: f32 = -1.0;",
        "the far seat's coin farther from the middle than its die",
    ),
    // ---- duel-toss
    wrong(
        "duel-toss",
        TOSS,
        "let twist = heading.times(wobble + 4.0);",
        "let twist = heading.times(wobble);",
        "a die let go straight that never twists",
    ),
    wrong(
        "duel-toss",
        TOSS,
        "clamp_into(V3::of(at.x, at.y, HELD), COIN_R + 0.1, reach)",
        "clamp_into(V3::of(at.x, at.y, HELD), 0.9, reach)",
        "a coin kept as far from a wall as a die",
    ),
    wrong(
        "duel-toss",
        THROW,
        "let parted = if gap >= SPREAD * 0.95 {",
        "let parted = if gap >= 0.0 {",
        "two dice let go against a wall left one in the other",
    ),
    wrong(
        "duel-toss",
        TOSS,
        "coerce_in(p.y, -far + m, ARENA_D - m)",
        "coerce_in(p.y, m, ARENA_D - m)",
        "a throw let go over the other field put back on one's own",
    ),
    wrong(
        "duel-toss",
        RUNS,
        "pub const TOSSES_KEPT: usize = 6;",
        "pub const TOSSES_KEPT: usize = 4;",
        "too few of the table's throws kept",
    ),
    wrong(
        "duel-toss",
        RUNS,
        "        self.runs.insert(0, (key.clone(), run.clone()));",
        "        self.runs.push((key.clone(), run.clone()));",
        "the oldest throws kept and the newest let go",
    ),
    // ---- clear-of
    wrong(
        "clear-of",
        CLEAR,
        "down.abs() + 2.0 * across.abs()",
        "down.abs() + across.abs()",
        "a window as ready to go sideways as up or down",
    ),
    wrong(
        "clear-of",
        CLEAR,
        "a.left < b.right() && b.left < a.right()",
        "a.left <= b.right() && b.left <= a.right()",
        "boxes that only touch taken for one over the other",
    ),
    wrong(
        "clear-of",
        CLEAR,
        "if cost >= best_cost {",
        "if cost > best_cost {",
        "of two places as near, the last tried",
    ),
    wrong(
        "clear-of",
        CLEAR,
        "best.unwrap_or(want)",
        "best.unwrap_or(within)",
        "a window with nowhere clear thrown to the corner",
    ),
];
