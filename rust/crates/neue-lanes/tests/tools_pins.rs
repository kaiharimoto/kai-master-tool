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
    ("tools (policy, mod)", "AiHost.kt", "3e5251d9e3b04388c3a4bb089278a04f94517a4802254d1fccf42efcc956aee7"),
    (
        "tools (decks, edits, settings)",
        "AiDeckTools.kt",
        "33fd3c094d0184aea1e5a2c00cb766b3f3dd013fc2a3c8b6913bc3678e2616bb",
    ),
    ("tools::webs", "AiWebs.kt", "95b88072931a198e6104aaa1164ab319934e58409cd682f114be526a8452c8e4"),
    ("study::shelf", "course/ReplayShelf.kt", "87afa5d9270232eca9411e0c2dbc95661a611e3e29110ae5b58bc053602f3a89"),
    (
        "study (engine, run, watch, tools, mod), tools::courses",
        "course/CourseStudies.kt",
        "619396fb2984075962f3676254da07285cc8f4ab5b69ccd08380e4520ee3d6d3",
    ),
    ("study::step (Its)", "course/StudyRun.kt", "cfa205cb428e751e1a6048d01e31d4d86d156328b90b2f25f02ebd3d5f2a02c9"),
    ("study::step", "course/StudyStep.kt", "7a630da15c185def135fea2ada18779a694e46513035c3729896d3689932c821"),
    ("study::monitor", "course/StudyMonitor.kt", "3f67a10c2d4205233349b711bd33eff9bc2468f23a3012ad12e2d0f3ab0ae52d"),
    ("study::exams", "course/CourseExams.kt", "6e1c06530fcea2d3785e445e375f83316e11e6d595abe462a21e12bb4fc8c8b0"),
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
    ("lab::host", "lab/LabHost.kt", "9686af8964b0057bdb820a7c8b498ec52356757d8f2c20af6a0d6905c47b6d97"),
    ("neue-ai scores", "AiEval.kt", "4dfde9033c872f5f0203a314719d245aac0b60bd62160fad8e9be10d6e8ba728"),
    ("neue-ai trials", "AiCrewTrial.kt", "3c9485a64d15a995ccc75cbabc5f559984a05d7f1eb531c518b86d09244d25ac"),
    ("neue-ai trials", "AiAdvisorTrial.kt", "41555e81a7040d83da781229c4ba1ae465149d11ad29eea29b754405fe98e341"),
    ("eval_pictures", "EvalPictures.kt", "3d1674a8629df6eaa3d79b55d2099ef0b1a58b7e0520fed53afcc264c614a92f"),
    ("ai::playbook_series", "PlaybookSeries.kt", "a7ee504ee536cb98d12b2431aff34b2292eba3fe8cf4ebd57bc6947598ba53c9"),
    (
        "seminars (mod, record, listen, files)",
        "../seminar/Seminars.kt",
        "5d8518c6c41669d0a3e2e346ca93b7267fa12a1a5a2fef2ccb61b42dcf03a4d9",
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
    ("tools::edits", "AiProposals.kt", "2f969ecd4b97fc8ecb7964667ceb83c6f913eb700473960fd8454157ae823d8e"),
    (
        "tools::memory, tools::guide",
        "AiMemoryTools.kt",
        "07649bd367ddc0a5802335c21a2175fa89f953251e610dd5d5cb09d396e45db5",
    ),
    ("tools::files", "AiFiles.kt", "846ae9d398bc11891c45f6ba2fac1d798146b41f88a057cd065befb139e6bcb7"),
    (
        "tools::memory (what is in reach)",
        "AiMemoryRoom.kt",
        "5341a54fc51da7d7d546fb9acea5a8f24cb104098ee74da8dc87edf1f50599d7",
    ),
    (
        "tools::memory (how full it is)",
        "AiContext.kt",
        "8781ef829ee8f581026cdb220cb1cc3915abc23cfbd8cf45f3b40bfddf3c0332",
    ),
    (
        "tools::numbers, tools::rulings, tools::outside",
        "AiHarness.kt",
        "e2e3baa458a96ba3f9dd0e826c140bade3e78112362efbec884414bcce8f8024",
    ),
    (
        "tools::banlist, tools::decks (list_on)",
        "AiBanlist.kt",
        "a17c091ab894b1b597ef40cce01e3e74ca83eb6bf9ec8fdd8c5c0d3bbbc32cb0",
    ),
    ("tools::present", "AiPresent.kt", "2db661cc7defb0e0884b1618340e90ca07eb3ca1a6742a062db089153282a294"),
    ("tools::prep", "AiPrep.kt", "df11ce24e0517b93b1d59ccbe6e493bc7a34667fbbe8d7e1d5c8cbd5a0b3afb7"),
    ("tools::predict", "AiPredict.kt", "34858e9d520e2977767eeb2fab987e93913a23672e22aba373fc3f24945f419f"),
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
        "61d245f9b6e829852d819201efc64624014b9098e981e924802b36836b8e7953",
    ),
    ("tools::mapper", "AiMapper.kt", "e00d66786c2a2fa7445a91ae8d5e91f88ce6b3e88e3df618766962b27aa25c3c"),
    ("tools::effects", "AiEffects.kt", "c94dc1e0b1338cedaee4c99dc0af7b5f8a92eda03b01f9b486777b5fc449223c"),
    ("tools::training", "AiTrain.kt", "252c7b79ef23950ea28326d476fc2f7b377f68ed17f6a71bdd79565e39c9711c"),
    ("tools::usage", "AiUsageTools.kt", "c1fe381baa3ceed3f1ea1e04bdb0026e98f3cd103242b328cf69972ba6b3b4c2"),
    (
        "tools::roles, tools::code, neue-ai's helping (the critic)",
        "AiCodeTools.kt",
        "30b1503325b4a3cf804ba5b41f210bfa2d720a19ce627b9d84c02ed10b85fa98",
    ),
    ("tools::roles", "crew/AiCrewTools.kt", "b14fa53cbe5f571ced944b38be7eb4a8efe6e57f1e581d125e839be5b698e401"),
    ("tools::duel", "AiDuel.kt", "6ec48086762b2c28cfbc99e5511d8724b45bfe6da1d81c6bbdf3a46d764a2130"),
    (
        "tools::brain, tools::brains, tools::measure",
        "AiBrainTools.kt",
        "c5c75214a035920e114b066c6a02c4e303d14d67b1cb9d37414fffa51d9e6c8b",
    ),
    (
        "tools::learn, playbooks (save)",
        "AiLearn.kt",
        "2c9541df99ab3a98261f4e7cb517dacab4b0a8c65871913fda2a79424028f61d",
    ),
    (
        "tools::learn (replays)",
        "course/ReplayShelf.kt",
        "87afa5d9270232eca9411e0c2dbc95661a611e3e29110ae5b58bc053602f3a89",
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
