//! The Kotlin files Ai's tools are read from (R6.7c), held whole: they are in `:neue`, where no lane can call them. What they
//! answer is held by `fixtures/tools/`, which Kotlin writes (`ToolsFixtureTest`) and `neue-pages/tests/tools.rs` asks of the
//! port; this says when one of them changed at all, so that a new branch of a tool is read, given a call in the fixture and
//! ported before its sum here is changed.
//!
//! A sum is of the file's lines without their margins, its imports, blank lines and lines that are comments alone.

use std::fs;
use std::path::PathBuf;

use neue_parity::sha256_hex;

const AI: &str = "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai";

/// What was ported from it, a Kotlin file, and its sum.
const PINS: &[(&str, &str, &str)] = &[
    ("tools (policy, mod)", "AiHost.kt", "c9fb596ed9641aeb26638028d979b05e4ef91b39204727cefda5dbca258639c4"),
    (
        "tools (decks, edits, settings)",
        "AiDeckTools.kt",
        "a673c6ceab2597dc5eb1c8a9db59219626aeec725eab757bc151b873bb321f52",
    ),
    ("tools::webs", "AiWebs.kt", "56486d6bb0ed635383639a84a30af4f54cf3cb2b50ab0a0cbdad279805e280cc"),
    ("tools::edits", "AiProposals.kt", "3256a5d510369bd498ee23947d7478e677eda9bcdebb9e49848818760eae0d15"),
    (
        "tools::memory, tools::guide",
        "AiMemoryTools.kt",
        "ec1f47b867e0a95d63f8366803db90d85d7d6d7898ac2ae386ff08b1c6b57255",
    ),
    ("tools::files", "AiFiles.kt", "78eb592b25c3ce6987cbfd870d4812102d9c53ac6fdc58d68d10c99bf01128fa"),
    (
        "tools::memory (what is in reach)",
        "AiMemoryRoom.kt",
        "5341a54fc51da7d7d546fb9acea5a8f24cb104098ee74da8dc87edf1f50599d7",
    ),
    (
        "tools::memory (how full it is)",
        "AiContext.kt",
        "59d38bef980259f7d60dbda902353c924726af5c6d18ed688fe4bd539edd5ebb",
    ),
    (
        "tools::numbers, tools::rulings, tools::outside",
        "AiHarness.kt",
        "89cfd32602fa005641d33e1b846e0c94080c39102b215134c5976a9acc7d6192",
    ),
    (
        "tools::banlist, tools::decks (list_on)",
        "AiBanlist.kt",
        "25b52f1a2d502c3fd45f775a03c22e11a05905a10c7a964d2527482988726f56",
    ),
    ("tools::prep", "AiPrep.kt", "007a0eb01fa6ad065b5ab1e33e87f68e2d984d16addb537245ddda67dc5577d3"),
    ("tools::predict", "AiPredict.kt", "0d7e10ecc55ec15dfbf340b7e0a72cc7cf213030a214230f89405ec0bbf545bc"),
    (
        "tools::shootout, shootout::asks",
        "AiShootout.kt",
        "4785f1045b4eaf76e870fdc8579a031e7d3406745a1842472c0945143e1c67fd",
    ),
    ("tools::seminars", "AiSeminarTools.kt", "5ef5ce2e8ed802dbc072a850bde92b7995442b0862e840a3e821998605d0b104"),
    ("tools::world", "AiWorld.kt", "822b54432eed19ffad8cf900858a3d510949fefa78d4c87e19d6a86746072cb4"),
    (
        "tools::world (world_open, world_read), tools::world_app",
        "AiWorldApps.kt",
        "c2a6226fd8472103d214d85dccb645e99d28904ae6ac24143943c3a9db7013e7",
    ),
    (
        "tools::world (what is on the desktop)",
        "../world/apps/DeskWords.kt",
        "a3d6d7ceb902c7aaa7fe8ed5e7616d0e2e436d3a9c2c2a45bec0d07ac102906d",
    ),
    (
        "tools::helpers, neue-ai's helper",
        "AiHelpers.kt",
        "0104a2cbdc0ff6d2d6bd4123c5b71830eb9ab185f40f17b0c88e67500b30f08e",
    ),
    (
        "tools::helpers, neue-ai's helping",
        "AiVideo.kt",
        "dac3d9e1c174e25f1ade2c187676ef59659586fcfee509576c9b619e02427cd6",
    ),
    ("tools::usage", "AiUsageTools.kt", "c1fe381baa3ceed3f1ea1e04bdb0026e98f3cd103242b328cf69972ba6b3b4c2"),
    (
        "tools::courses, tools::learn (courses)",
        "course/CourseStudies.kt",
        "632799d4760195ebbc83c348447ce87c7c55913600690994a40cf9cedfc20f6e",
    ),
    (
        "tools::roles, tools::code, neue-ai's helping (the critic)",
        "AiCodeTools.kt",
        "0bb9e81ad6045622d3935fd9c6f3a0f34087eb37dd492f67291c13845c2bc596",
    ),
    ("tools::roles", "crew/AiCrewTools.kt", "f54b438ded1f175c325e6031df087dd8b3dfcfb0296b691c34dc25a56dfa5903"),
    ("tools::duel", "AiDuel.kt", "7f74c114fef1f47ca9bd3b54ae27892173783efdcc634c41a6da93d5c6f207c3"),
    (
        "tools::brain, tools::brains, tools::measure",
        "AiBrainTools.kt",
        "dafb9ac666ab2aad585311d57abb62c0c8320aa79f6d8135070a53b637dd75c9",
    ),
    (
        "tools::learn, playbooks (save)",
        "AiLearn.kt",
        "d229201c77077ffc3d18815464e1154d50a015f2480eabcc22a7fce209dd6218",
    ),
    (
        "tools::learn (replays)",
        "course/ReplayShelf.kt",
        "84ff549b49991a1faaf54ffc74b21090ea8e88e91a0e14bc22ad9f208901a249",
    ),
    (
        "tools::duel_words",
        "core/duel/search/SearchVersion.kt",
        "9c1f484cb5cb87ec1841d490ae323b8ca126e5cda8b9a0361c5849d67c07df5f",
    ),
    ("tools::meta", "AiMeta.kt", "5ccf03572864e3d2b59b4766784f9405f1df3e536b452e34ec971545eba800d3"),
    (
        "tools::past",
        "core/ai/meta/FieldLegality.kt",
        "0df6775fe8d49156a31774ffcd7c4f868ba29708cfec250b0b616013e6f7e7a5",
    ),
    (
        "tournaments",
        "core/remote/YgoProDeckDecks.kt",
        "0c96b981d9d52ef61096076ff6b7806cebce8d6e139b1e694bfa608866a8a44b",
    ),
    ("tools::odds", "core/hand/CardSetOdds.kt", "125cf5deecae332d8f777361c86806d66ea5ff0e331274a363b04c6d41fd6c9d"),
    ("tools::Desk::proof", "ProofTurns.kt", "d98868f7644d380e8ac493935cc4f512489033123970dbf78b93b0a084473a6d"),
    (
        "tools::edits (steps_refused) and tools::Law",
        "OperatorDeckLaw.kt",
        "2dcc2824dff298cad05be1ea48e490075c2e04e2432476962ad8dd855c4a1c6f",
    ),
];

/// `:core`'s, where a tool reads one that no lane asks.
const CORE: &str = "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core";

fn sum(file: &str) -> String {
    let (folder, file) = file.strip_prefix("core/").map_or((AI, file), |file| (CORE, file));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(folder).join(file);
    let source = fs::read_to_string(&path).unwrap_or_else(|why| panic!("{file} cannot be read ({why})"));
    let code = |line: &&str| {
        !(line.is_empty()
            || line.starts_with("import ")
            || line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('*'))
    };
    let lines: Vec<&str> = source.lines().map(neue_core::kotlin::trim).filter(code).collect();
    sha256_hex(lines.join("\n").as_bytes())
}

#[test]
fn the_kotlin_files_the_tools_are_read_from_are_as_they_were() {
    let moved: Vec<String> = PINS
        .iter()
        .map(|(port, file, was)| (port, file, was, sum(file)))
        .filter(|(_, _, was, now)| *was != now)
        .map(|(port, file, _, now)| format!("{file} (port: {port}) is now {now}"))
        .collect();
    assert!(moved.is_empty(), "read what changed, ask it in the fixture, port it, then pin it:\n{}", moved.join("\n"));
}
