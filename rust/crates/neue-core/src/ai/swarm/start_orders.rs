//! `core/ai/swarm/StartOrders.kt`: the start card's two orders, who decides and who writes: every connection in order, each on
//! or off, with an optional model.
//!
//! Parity lane: `swarm-campaign`.

use super::campaign::RouteStep;
use super::keep::keeper_pick;
use crate::ai::distinct;
use crate::kotlin;
use crate::stored::generated::AiConnection;

/// `StartOrders.Row`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The connection's id.
    pub connection: String,
    /// Whether it is on.
    pub on: bool,
    /// Its model; empty for its own.
    pub model: String,
}

/// `StartOrders.default(connections, panel)`: the panel's connection first, then the rest, every one on.
#[must_use]
pub fn default(connections: &[AiConnection], panel: Option<&str>) -> Vec<Row> {
    let row = |c: &AiConnection| Row { connection: c.id.clone(), on: true, model: String::new() };
    let (first, rest): (Vec<_>, Vec<_>) = connections.iter().partition(|c| Some(c.id.as_str()) == panel);
    first.into_iter().chain(rest).map(row).collect()
}

/// `StartOrders.steps(rows)`: the ones on, in order, as the campaign keeps them.
#[must_use]
pub fn steps(rows: &[Row]) -> Vec<RouteStep> {
    rows.iter().filter(|r| r.on).map(|r| RouteStep::new(&r.connection, kotlin::trim(&r.model))).collect()
}

/// `StartOrders.only(rows, connection)`: one click for "this one alone".
#[must_use]
pub fn only(rows: &[Row], connection: &str) -> Vec<Row> {
    rows.iter().map(|r| Row { on: r.connection == connection, ..r.clone() }).collect()
}

/// `StartOrders.move(rows, at, by)`: a row moved by so many places. With no rows at all Kotlin throws, which no card asks;
/// here they stay as they are.
#[must_use]
pub fn moved(rows: &[Row], at: usize, by: isize) -> Vec<Row> {
    let mut out = rows.to_vec();
    if at < rows.len() {
        let to = at.saturating_add_signed(by).min(rows.len() - 1);
        let row = out.remove(at);
        out.insert(to, row);
    }
    out
}

/// `StartOrders.oneMaker(decides, connections)`: whether every connection that may decide is of one maker, so that a draft
/// that read outside the app cannot have two advisors of different makers.
#[must_use]
pub fn one_maker(decides: &[RouteStep], connections: &[AiConnection]) -> bool {
    let makers = decides.iter().filter_map(|s| {
        let c = connections.iter().find(|c| c.id == s.connection)?;
        let model = if kotlin::is_blank(&s.model) { &c.model } else { &s.model };
        Some(keeper_pick::maker(&c.provider, model))
    });
    distinct(makers).len() <= 1
}

/// `StartOrders.ONE_MAKER`: said on the card when [`one_maker`].
pub const ONE_MAKER: &str = "Every advisor here is of one maker, so a draft written from outside sources waits for you: an outside-sourced draft needs two advisors of different makers.";
