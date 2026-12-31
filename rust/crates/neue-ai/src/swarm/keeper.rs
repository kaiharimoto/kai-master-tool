//! The advisor's reading of one draft (`SwarmKeeper.kt`): with one tool, `swarm_verdict`, and nothing else in reach. Every call of
//! it is kept and read by code; anything but one well-formed call is a Hold. Traced like every run of Ai.

use neue_core::ai::chat::{MODE_KEEPER, Usage};
use neue_core::ai::crew::agent_role;
use neue_core::ai::swarm::keep::chapter;
use neue_core::ai::swarm::keep::draft::{Draft, Who};
use neue_core::ai::swarm::keep::keeper_brief;
use neue_core::ai::swarm::keep::keeper_verdict::{self, Facts, Outcome, Verdict};
use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::Swarms;
use crate::asking::{Asker, Asking, Calls};
use crate::crews::hosted::Stopped;

/// `KeeperRun`: what one advisor's run came to.
#[derive(Debug, Clone, PartialEq)]
pub struct KeeperRun {
    /// What it said, as code read it.
    pub verdict: Verdict,
    /// Whether the advisor itself failed: a provider's error, not a Hold it chose. The draft then waits for the next one.
    pub failed: bool,
    /// What its rounds used.
    pub usage: Usage,
    /// Whether that can be priced.
    pub priced: bool,
}

impl KeeperRun {
    pub(super) fn failed(why: String, keeper: Who, usage: Usage, priced: bool) -> Self {
        let verdict = Verdict {
            outcome: Outcome::Hold,
            sure: 0,
            reasons: Vec::new(),
            relied: Vec::new(),
            contradicts: Map::default(),
            void: why,
            keeper,
            pick: String::new(),
        };
        Self { verdict, failed: true, usage, priced }
    }
}

impl Swarms {
    /// `keepVerdict(d, brief, connection)`.
    pub(super) fn verdict(
        &self,
        d: &Draft,
        (brief, facts): &(String, Facts),
        connection: &AiConnection,
        stop: &Stop,
    ) -> Result<KeeperRun, Stopped> {
        let who = Who::new(&connection.id, &connection.provider, &connection.model);
        let calls = Calls::of(keeper_verdict::TOOL, "One verdict");
        let tools = vec![keeper_verdict::SPEC.clone()];
        let cannot = "the advisor's tool could not be opened";
        let asker = Asker::new(&self.0.crews, connection, (tools.clone(), &calls), cannot, stop);
        let mut asker = match asker {
            Ok(asker) => asker,
            Err(why) => {
                let why = if why == cannot { why } else { format!("the advisor could not start: {why}") };
                return Ok(KeeperRun::failed(why, who, Usage::default(), true));
            }
        };
        let role = agent_role::keeper();
        let trace = format!("keeper-{}-{}", d.campaign, d.id);
        let of = Asking {
            mode: MODE_KEEPER,
            system: if chapter::is(d) { chapter::SYSTEM } else { keeper_brief::SYSTEM },
            user: brief,
            tools,
            effort: &role.effort,
            steps: usize::try_from(role.steps).unwrap_or(0),
            trace: &trace,
        };
        let came = asker.ask(of, &mut calls.clone())?;
        let mut used = came.used;
        if let Some(why) = came.failed {
            let why = if kotlin::is_blank(&why) { "no reason given" } else { &why };
            return Ok(KeeperRun::failed(format!("the advisor failed: {why}"), who, used, came.measured));
        }
        let all = |u: &Usage| u.input.wrapping_add(u.output);
        if let Some(whole) = came.whole.filter(|whole| all(whole) > all(&used)) {
            used = whole;
        }
        let verdict = keeper_verdict::read(&calls.all(), facts, &who);
        Ok(KeeperRun { verdict, failed: false, usage: used, priced: came.measured })
    }
}
