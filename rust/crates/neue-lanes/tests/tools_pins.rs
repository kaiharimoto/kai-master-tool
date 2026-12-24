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
    ("tools (policy, mod)", "AiHost.kt", "cd23f8ccb0059f2768f91b52c813dab6d4e4b777010e6706dba967f263560c4d"),
    (
        "tools (decks, edits, settings)",
        "AiDeckTools.kt",
        "fcfd54b0062306c21721a635ef3347e83b2bc6b7805c3e20df1498a1c1fb921d",
    ),
    ("tools::webs", "AiWebs.kt", "56486d6bb0ed635383639a84a30af4f54cf3cb2b50ab0a0cbdad279805e280cc"),
    ("tools::edits", "AiProposals.kt", "16db1eb6e44749ddf3b9cd15c829a770a805d6b594186850af700cd2771d271c"),
    (
        "tools::memory, tools::guide",
        "AiMemoryTools.kt",
        "c602b9b72490a0dd59c28b97e3ef1405144dd79b8004c76025b57912f2f097c1",
    ),
    ("tools::files", "AiFiles.kt", "5b061496b974c47fe03bae6f0a45ccf5cb53a86b178f5f139f7f1ab76ab1ee65"),
    (
        "tools::memory (what is in reach)",
        "AiMemoryRoom.kt",
        "5341a54fc51da7d7d546fb9acea5a8f24cb104098ee74da8dc87edf1f50599d7",
    ),
    (
        "tools::memory (how full it is)",
        "AiContext.kt",
        "ef82e661babc68690a8e594384524f6b93e39628f16a9af27434d39120ce4c1e",
    ),
    (
        "tools::numbers, tools::rulings, tools::outside",
        "AiHarness.kt",
        "5588562fb5b5734e3740fcc0778fe858e6a27ae4dea842a8edb85f69c5a5ac8b",
    ),
    (
        "tools::banlist, tools::decks (list_on)",
        "AiBanlist.kt",
        "a17c091ab894b1b597ef40cce01e3e74ca83eb6bf9ec8fdd8c5c0d3bbbc32cb0",
    ),
    ("tools::prep", "AiPrep.kt", "d252e94fb9cd521df96a61751c6d42117a63880bf40ba8e0b48a630f6f70511c"),
    ("tools::predict", "AiPredict.kt", "2ce44a1b1056b9662214c65dccd9b94653b1ebb371ebc961e4505c5f90f275b4"),
    (
        "tools::shootout, shootout::asks",
        "AiShootout.kt",
        "4785f1045b4eaf76e870fdc8579a031e7d3406745a1842472c0945143e1c67fd",
    ),
    ("tools::seminars", "AiSeminarTools.kt", "5ef5ce2e8ed802dbc072a850bde92b7995442b0862e840a3e821998605d0b104"),
    ("tools::world", "AiWorld.kt", "9a2ef014e640da8e5924d56399e46c3fb1f1651f212c93a1a35718b04f285c8c"),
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
    ("tools::mapper", "AiMapper.kt", "4a46e42681b927b33b78998e9c643f57bee304adaba51ef5dde64ac2d5361409"),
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
        "bacac2cfbb394d68ab3dc459c46753def57f1b72cccd4c7d61a1e8b2b4ec1ba4",
    ),
    (
        "tools::code, tools::roles, neue-ai's helping (the critic)",
        "AiCodeTools.kt",
        "9c6d1d5e30f9642f3024f2c91da90f9a8349be158a5bb731e6ede0dc7d6fa7f9",
    ),
    ("tools::roles", "crew/AiCrewTools.kt", "b14fa53cbe5f571ced944b38be7eb4a8efe6e57f1e581d125e839be5b698e401"),
    ("tools::duel", "AiDuel.kt", "6ff7530caac027fbfa1b0570b12aa5ac71c973daf779149d1eb97ef7e67c87ec"),
    (
        "tools::brain, tools::brains, tools::measure",
        "AiBrainTools.kt",
        "a90363b14f4b712ca29f067182f09874b1d3b71db6061d55467963e49433c9e4",
    ),
    (
        "tools::learn, playbooks (save)",
        "AiLearn.kt",
        "cb9beefb74fa7fff1d4e1e62cacee650b20e7d7d3706cfa863225b93802bf135",
    ),
    (
        "tools::learn (replays)",
        "course/ReplayShelf.kt",
        "76646b7c58c7012b623d59074920ad03f36cc67a4a3836ec4ab28d61a53aafab",
    ),
    (
        "tools::duel_words",
        "core/duel/search/SearchVersion.kt",
        "9c1f484cb5cb87ec1841d490ae323b8ca126e5cda8b9a0361c5849d67c07df5f",
    ),
    ("tools::meta", "AiMeta.kt", "5fa56b207dafd9b5b435c24e12c939c9f4793677fe0ba1ca982eb35232a5266c"),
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
