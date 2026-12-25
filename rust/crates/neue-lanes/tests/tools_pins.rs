//! The Kotlin files Ai's tools are read from (R6.7c), held whole: they are in `:neue`, where no lane can call them. What they
//! answer is held by `fixtures/tools/`, which Kotlin writes (`ToolsFixtureTest`) and `neue-pages/tests/tools.rs` asks of the
//! port; this says when one of them changed at all, so that a new branch of a tool is read, given a call in the fixture and
//! ported before its sum here is changed. A course's study is held so by `fixtures/study/` (`StudyFixtureTest`,
//! `neue-pages/tests/study.rs`), and the harness lab's trials by `fixtures/lab/` (`LabFixtureTest`, `neue-pages/tests/lab.rs`), and Test scores by `fixtures/scores/` (`ScoreFixtureTest`, `neue-ai/tests/scores.rs`).
//!
//! A sum is of the file's lines without their margins, its imports, blank lines and lines that are comments alone.

use std::fs;
use std::path::PathBuf;

use neue_parity::sha256_hex;

const AI: &str = "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai";

/// What was ported from it, a Kotlin file, and its sum.
const PINS: &[(&str, &str, &str)] = &[
    ("tools (policy, mod)", "AiHost.kt", "40c994ffc01f65e04b8f48bfd4cce48193ec940fc00ea21b88ac1a515eb54363"),
    (
        "tools (decks, edits, settings)",
        "AiDeckTools.kt",
        "4d869d6b783a93bbcc77c64943a6d72908205cab46e061eca6e393687431d0d9",
    ),
    ("tools::webs", "AiWebs.kt", "95b88072931a198e6104aaa1164ab319934e58409cd682f114be526a8452c8e4"),
    ("study::shelf", "course/ReplayShelf.kt", "76646b7c58c7012b623d59074920ad03f36cc67a4a3836ec4ab28d61a53aafab"),
    (
        "study (engine, run, watch, tools, mod), tools::courses",
        "course/CourseStudies.kt",
        "69843b518d86cd758804753eecaac03ded3b44d43d8bf59782036f787863d6d0",
    ),
    ("study::step (Its)", "course/StudyRun.kt", "cfa205cb428e751e1a6048d01e31d4d86d156328b90b2f25f02ebd3d5f2a02c9"),
    ("study::step", "course/StudyStep.kt", "7a630da15c185def135fea2ada18779a694e46513035c3729896d3689932c821"),
    ("study::monitor", "course/StudyMonitor.kt", "3f67a10c2d4205233349b711bd33eff9bc2468f23a3012ad12e2d0f3ab0ae52d"),
    ("study::exams", "course/CourseExams.kt", "e83da9072592f3e3f252bfd7ea08053a3c06615b8785ba156c35f62a776006cb"),
    ("study::shelf (play)", "course/ReplayPlay.kt", "249d54ea2a7b9252d4d285655ca460762f7be0d292e0fb9ecb0eb148dfbf0714"),
    (
        "lab (mod, bench, files, judged, guide), run::Walk",
        "lab/Labs.kt",
        "ee6442802ab11afcb3cc8d2161b01c4876864384930f397c3a5a766d36ebc0c0",
    ),
    ("ai::lab::pick", "lab/LabPickDialog.kt", "612112d94791c97ef71a035de792a2fd9340148cbcace7783a1e06034e5484ac"),
    ("pages::settings::lab", "lab/LabSettings.kt", "f63b88b4e8aed4e75b5415b6347730b498350af746823e8808f77d23dd437286"),
    ("lab::desk", "../operator/OperatorLab.kt", "1eb6511a5816092bb25fbe2d02b339fe505df3d39a0cc9454907cf2447d6f89e"),
    ("lab::run", "lab/LabRun.kt", "2e13870522c4eb6b371d88ce73fefd03d7a7a0e956c6534d09c51b5e4dc31fed"),
    ("lab::host", "lab/LabHost.kt", "c8aa8d61c95e1f9b173395c0ff14c8c6faa2d0eeafc2ef65268d73460dc9a9e4"),
    ("neue-ai scores", "AiEval.kt", "c90fb43bc9f82bd63651b2302dfcdeb0ca0146c85d89018b3dd6e5590900c496"),
    ("neue-ai trials", "AiCrewTrial.kt", "3c9485a64d15a995ccc75cbabc5f559984a05d7f1eb531c518b86d09244d25ac"),
    ("neue-ai trials", "AiAdvisorTrial.kt", "41555e81a7040d83da781229c4ba1ae465149d11ad29eea29b754405fe98e341"),
    ("eval_pictures", "EvalPictures.kt", "3d1674a8629df6eaa3d79b55d2099ef0b1a58b7e0520fed53afcc264c614a92f"),
    ("ai::playbook_series", "PlaybookSeries.kt", "a7ee504ee536cb98d12b2431aff34b2292eba3fe8cf4ebd57bc6947598ba53c9"),
    (
        "seminars (mod, record, listen, files)",
        "../seminar/Seminars.kt",
        "ab5ec79420a67dbedeaecc5903571c23faf17f383221a4824b43ea2596861708",
    ),
    (
        "seminars::wave",
        "../../../../../../../../core/src/jvmMain/kotlin/com/kaiharimoto/mastertool/core/ai/seminar/SeminarAudio.kt",
        "22589a9a3b01263efb27ed188b16e78fbfbd359e73e07e141f1171842b5388d1",
    ),
    (
        "seminars::wave",
        "../../../../../../../../core/src/jvmMain/kotlin/com/kaiharimoto/mastertool/core/present/record/WavFiles.kt",
        "60283d09ae028f65739be2879254e3a29e4744e452bf0747d98bc97baae2bf2e",
    ),
    ("tools::seminars", "AiSeminarTools.kt", "5ef5ce2e8ed802dbc072a850bde92b7995442b0862e840a3e821998605d0b104"),
    ("tools::edits", "AiProposals.kt", "a708624e134b339a6121e02b069971a6fb858855bb1cc2d81d509e5c4a0b6b6f"),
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
        "e36e540c4d3d27b04201d3d8c864187706d5ceb9a8c0b3ba68a5a93b60352ac2",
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
    ("tools::present", "AiPresent.kt", "2db661cc7defb0e0884b1618340e90ca07eb3ca1a6742a062db089153282a294"),
    ("tools::prep", "AiPrep.kt", "d252e94fb9cd521df96a61751c6d42117a63880bf40ba8e0b48a630f6f70511c"),
    ("tools::predict", "AiPredict.kt", "2ce44a1b1056b9662214c65dccd9b94653b1ebb371ebc961e4505c5f90f275b4"),
    (
        "tools::shootout, shootout::asks",
        "AiShootout.kt",
        "fcb9cae2f73ad506557cc6eab3f87ba1b468469a571b267def3377b5fecc8d75",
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
    ("tools::mapper", "AiMapper.kt", "38e34443903bd9e6b947d5181187b00be716df16310d9d40ae23468ee1189bea"),
    ("tools::effects", "AiEffects.kt", "c94dc1e0b1338cedaee4c99dc0af7b5f8a92eda03b01f9b486777b5fc449223c"),
    ("tools::training", "AiTrain.kt", "252c7b79ef23950ea28326d476fc2f7b377f68ed17f6a71bdd79565e39c9711c"),
    ("tools::usage", "AiUsageTools.kt", "c1fe381baa3ceed3f1ea1e04bdb0026e98f3cd103242b328cf69972ba6b3b4c2"),
    (
        "tools::roles, tools::code, neue-ai's helping (the critic)",
        "AiCodeTools.kt",
        "c8a412790d7d516b8972b897f2c8334c9a6d915b5a56c5329fc37418bb01db87",
    ),
    ("tools::roles", "crew/AiCrewTools.kt", "b14fa53cbe5f571ced944b38be7eb4a8efe6e57f1e581d125e839be5b698e401"),
    ("tools::duel", "AiDuel.kt", "9d37cebc540a2a5207af05516fda051afda4de6bd9b97d42038ee7edfca5fa48"),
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
        "ae5245c4b688377db9c16a1cc252420073830d3364ddaaeaa30b5a2f1f31874f",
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
