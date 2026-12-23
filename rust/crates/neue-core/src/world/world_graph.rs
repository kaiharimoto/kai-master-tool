//! `core/world/WorldShow.kt`'s `WorldGraph`: a web of cards, or of anything, and who leads to whom.
//!
//! Parity lanes: `world-boards`, `world-shaken`.

use crate::ai::text::chat_chart::Unread;
use crate::ai::{distinct, distinct_by};
use crate::json::{self, Element, Object};
use crate::kotlin;

use super::desk::geometry::{at_least, at_most};
use super::world_show::{content, double, entries, list, number, object, said, words};

/// `WorldGraph.Node`.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Its id.
    pub id: String,
    /// What it says.
    pub label: String,
    /// Its colour's group.
    pub group: String,
    /// Its size, 1 plain.
    pub weight: f64,
    /// A card's art is drawn in it.
    pub card: bool,
}

/// `WorldGraph.Edge`.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// From this node,
    pub from: String,
    /// to this one.
    pub to: String,
    /// What it says.
    pub label: String,
    /// How thick, 1 plain.
    pub weight: f64,
}

/// `WorldGraph`.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldGraph {
    /// Its title.
    pub title: String,
    /// The nodes, then those only an edge names.
    pub nodes: Vec<Node>,
    /// The edges.
    pub edges: Vec<Edge>,
}

/// `WorldGraph.MAX_NODES`.
pub const MAX_NODES: usize = 150;
/// `WorldGraph.MAX_EDGES`.
pub const MAX_EDGES: usize = 400;

impl Node {
    /// `Node(id)`.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self { id: id.to_string(), label: id.to_string(), group: String::new(), weight: 1.0, card: false }
    }
}

fn edge(e: &Element) -> Result<Edge, Unread> {
    match e {
        Element::Array(at) => {
            let (Some(from), Some(to)) = (content(at.first()), content(at.get(1))) else {
                return said("an edge is [from, to, label]");
            };
            let label = content(at.get(2)).unwrap_or_default().to_string();
            Ok(Edge { from: from.to_string(), to: to.to_string(), label, weight: 1.0 })
        }
        Element::Object(o) => {
            let from = words(o, &["from", "source"]);
            if from.is_empty() {
                return said("an edge needs from");
            }
            let to = words(o, &["to", "target"]);
            if to.is_empty() {
                return said("an edge needs to");
            }
            let weight = number(o.get("weight")).unwrap_or(1.0);
            Ok(Edge { from, to, label: words(o, &["label", "verb"]), weight })
        }
        _ => said("an edge is [from, to, label] or {from, to, label}"),
    }
}

fn node(e: &Element) -> Result<Node, Unread> {
    let o: &Object = match e {
        Element::Null => return Ok(Node::new("")),
        Element::Primitive { content, .. } => return Ok(Node::new(content)),
        Element::Object(o) => o,
        Element::Array(_) => return said("a node is a name or {id, label, group}"),
    };
    let id = words(o, &["id", "name"]);
    if id.is_empty() {
        return said("a node needs an id");
    }
    let label = Some(words(o, &["label"])).filter(|l| !l.is_empty()).unwrap_or_else(|| id.clone());
    let weight = number(o.get("weight")).or_else(|| number(o.get("size"))).unwrap_or(1.0);
    Ok(Node {
        id,
        label,
        group: words(o, &["group", "role"]),
        weight: at_most(at_least(weight, 0.2), 5.0),
        card: content(o.get("card")) == Some("true"),
    })
}

impl WorldGraph {
    /// `WorldGraph.parse(body)`.
    ///
    /// # Errors
    ///
    /// Why it does not read.
    pub fn parse(body: &str) -> Result<Self, Unread> {
        let o = object(body)?;
        let given = list(o.get("edges").or_else(|| o.get("links"))).unwrap_or_default();
        let mut edges = given.iter().map(edge).collect::<Result<Vec<_>, _>>()?;
        edges.retain(|e| !kotlin::is_blank(&e.from) && !kotlin::is_blank(&e.to));
        let given = list(o.get("nodes")).unwrap_or_default();
        let mut nodes = given.iter().map(node).collect::<Result<Vec<_>, _>>()?;
        nodes.retain(|n| !kotlin::is_blank(&n.id));
        let mut nodes = distinct_by(nodes, |n| n.id.clone());
        let ends = distinct(edges.iter().map(|e| &e.from).chain(edges.iter().map(|e| &e.to)));
        let implied: Vec<Node> =
            ends.into_iter().filter(|id| nodes.iter().all(|n| n.id != **id)).map(|id| Node::new(id)).collect();
        nodes.extend(implied);
        if nodes.is_empty() {
            return said("a graph needs nodes or edges");
        }
        if nodes.len() > MAX_NODES {
            return said(format!("at most {MAX_NODES} nodes"));
        }
        if edges.len() > MAX_EDGES {
            return said(format!("at most {MAX_EDGES} edges"));
        }
        Ok(Self { title: words(&o, &["title"]), nodes, edges })
    }

    /// `WorldGraph.encode(g)`.
    #[must_use]
    #[allow(clippy::float_cmp)] // `weight != 1.0`: a plain one is left out.
    pub fn encode(&self) -> String {
        let text = |s: &str| Element::string(s);
        let node = |n: &Node| {
            let mut out = vec![("id", text(&n.id))];
            if n.label != n.id {
                out.push(("label", text(&n.label)));
            }
            if !n.group.is_empty() {
                out.push(("group", text(&n.group)));
            }
            if n.weight != 1.0 {
                out.push(("weight", double(n.weight)));
            }
            if n.card {
                out.push(("card", text("true")));
            }
            entries(out)
        };
        let edge = |e: &Edge| {
            let mut out = vec![("from", text(&e.from)), ("to", text(&e.to))];
            if !e.label.is_empty() {
                out.push(("label", text(&e.label)));
            }
            if e.weight != 1.0 {
                out.push(("weight", double(e.weight)));
            }
            entries(out)
        };
        json::to_text(&entries([
            ("title", text(&self.title)),
            ("nodes", Element::Array(self.nodes.iter().map(node).collect())),
            ("edges", Element::Array(self.edges.iter().map(edge).collect())),
        ]))
    }
}
