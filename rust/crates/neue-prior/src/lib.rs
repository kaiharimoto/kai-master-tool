//! The Mapper's trainer on the desktop: the person's own Python running it ([`Desk`]), and the network it makes run on the
//! processor one position at a time ([`load`], `OnnxNet.kt`), the graph it exported as ONNX behind [`PriorNet`]. The desktop's
//! app hands both to the Mapper; the core and the lanes never see this crate, and a phone trains nothing and runs no network.
//!
//! Every search that asks it loads its own, so its threads are the search's: a run here is on the caller's thread alone. What
//! it answers is held to ONNX Runtime's within a thousandth, which is the trainer's own bound for it against `PyTorch`.

mod desk;
pub mod files;
mod metadata;
mod process;

use std::cell::RefCell;
use std::fmt::Display;
use std::path::Path;
use std::rc::Rc;

use neue_core::duel::mapper::train::net_prior::{NetBatch, NetOut, PriorNet};
use tract::prelude::*;

pub use desk::Desk;

/// What the graph is asked, in its order.
const INPUTS: [&str; 5] = ["tokens", "token_mask", "step", "moves", "move_mask"];
/// What it answers.
const OUTPUTS: [&str; 2] = ["policy_logits", "value"];

/// A trained network, ready to be asked.
struct Net {
    version: i32,
    vocab_hash: String,
    heads: Vec<String>,
    head_mean: Vec<f64>,
    /// None once it is let go of.
    graph: RefCell<Option<Runnable>>,
}

/// `OnnxNet.load(file, version)`: the network in `file`, as the ladder numbers it.
///
/// # Errors
///
/// Why it cannot be run: no file, a graph this cannot read, or one that does not say what it was trained on.
pub fn load(file: &Path, version: i32) -> Result<Rc<dyn PriorNet>, String> {
    let name = file.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let bytes = std::fs::read(file).map_err(|_| format!("Network {version}'s file is missing: {name}."))?;
    let said =
        metadata::read(&bytes).ok_or_else(|| format!("Network {version} could not be read: {name} is cut short."))?;
    let of = |key: &str| said.iter().rev().find(|(k, _)| k == key).map_or("", |(_, v)| v.as_str());
    let heads: Vec<String> = of("heads").split(',').filter(|h| !h.is_empty()).map(String::from).collect();
    let vocab_hash = of("vocab_hash").to_string();
    if vocab_hash.is_empty() || heads.is_empty() {
        return Err(format!("Network {version} says nothing of what it was trained on."));
    }
    let mean: Vec<f64> = of("head_mean").split(',').filter_map(|m| m.trim_ascii().parse().ok()).collect();
    let head_mean = if mean.len() == heads.len() { mean } else { vec![0.0; heads.len()] };
    let graph = ready(&bytes).map_err(|why| format!("Network {version} could not be read: {why}"))?;
    let net = Net { version, vocab_hash, heads, head_mean, graph: RefCell::new(Some(graph)) };
    // Asked once here, so a graph that does not run is refused as it is loaded and never in the middle of a search.
    net.ask(&least()).map_err(|why| format!("Network {version} does not run: {why}"))?;
    Ok(Rc::new(net))
}

/// The engine's own words for what went wrong, and why, on one line.
fn plain(why: impl Display) -> String {
    format!("{why:#}").replace('\n', " ")
}

/// The graph made ready to run, its inputs and its answers in the order they are used here.
fn ready(bytes: &[u8]) -> Result<Runnable, String> {
    let mut graph = tract::onnx().map_err(plain)?.load_buffer(bytes).map_err(plain)?;
    let asks = graph.input_count().map_err(plain)?;
    let inputs = (0..asks).map(|i| graph.input_name(i).map_err(plain)).collect::<Result<Vec<_>, _>>()?;
    if inputs != INPUTS {
        return Err(format!("it asks for {}, not {}", inputs.join(", "), INPUTS.join(", ")));
    }
    let outputs = graph.output_count().map_err(plain)?;
    if outputs != OUTPUTS.len() {
        return Err(format!("it answers {outputs} things, not {}", OUTPUTS.join(" and ")));
    }
    graph.analyse().map_err(plain)?;
    let model = graph.into_model().map_err(plain)?;
    tract::runtime_for_name("default").and_then(|runtime| runtime.prepare(model)).map_err(plain)
}

/// One position of one card and one move, all of it padding's zeros but for its marks.
fn least() -> NetBatch {
    NetBatch {
        size: 1,
        token_count: 1,
        move_count: 1,
        tokens: vec![0; 5],
        token_mask: vec![true],
        step: vec![0.0],
        moves: vec![0; 4],
        move_mask: vec![true],
    }
}

impl Net {
    fn ask(&self, batch: &NetBatch) -> Result<NetOut, String> {
        let graph = self.graph.borrow();
        let graph = graph.as_ref().ok_or("it was let go of")?;
        let (b, t, m) = (batch.size, batch.token_count, batch.move_count);
        let inputs = [
            Tensor::from_slice(&[b, t, 5], &batch.tokens),
            Tensor::from_slice(&[b, t], &batch.token_mask),
            Tensor::from_slice(&[b], &batch.step),
            Tensor::from_slice(&[b, m, 4], &batch.moves),
            Tensor::from_slice(&[b, m], &batch.move_mask),
        ];
        let inputs = inputs.into_iter().map(|input| input.map_err(plain)).collect::<Result<Vec<_>, _>>()?;
        let answers = graph.run(inputs).map_err(plain)?;
        let floats = |i: usize, long: usize| -> Result<Vec<f32>, String> {
            let answer = answers.get(i).ok_or_else(|| format!("it did not answer {}", OUTPUTS[i]))?;
            let said = answer.as_slice::<f32>().map_err(plain)?;
            let wrong = || format!("it answered {} numbers for {}, not {long}", said.len(), OUTPUTS[i]);
            (said.len() == long).then(|| said.to_vec()).ok_or_else(wrong)
        };
        Ok(NetOut { policy: floats(0, b * m)?, value: floats(1, b * self.heads.len())? })
    }
}

impl PriorNet for Net {
    fn version(&self) -> i32 {
        self.version
    }

    fn vocab_hash(&self) -> &str {
        &self.vocab_hash
    }

    fn heads(&self) -> &[String] {
        &self.heads
    }

    fn head_mean(&self) -> &[f64] {
        &self.head_mean
    }

    /// # Panics
    ///
    /// The graph ran when it was loaded and does not now, where Kotlin's session throws: the search that asked ends, and says so.
    fn run(&self, batch: &NetBatch) -> NetOut {
        self.ask(batch).unwrap_or_else(|why| panic!("Network {} did not run: {why}", self.version))
    }

    fn close(&self) {
        *self.graph.borrow_mut() = None;
    }
}
