//! Every wrong port still names one place in the code.
//!
//! A slice's own gate tries the wrong ports of the lanes it reaches, not all of them, which take the CI's eight
//! machines. Code it adds to a file it shares can hold another lane's words a second time, and that wrong port is then
//! refused as stale only there. Read as text, every one of them is asked here in a moment.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use neue_lanes::mutants;

#[test]
fn every_wrong_port_names_one_place() {
    let rust = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut read: BTreeMap<&str, String> = BTreeMap::new();
    let mut wrong = Vec::new();
    for mutant in mutants::all() {
        let text = read.entry(mutant.file).or_insert_with(|| {
            fs::read_to_string(rust.join(mutant.file)).unwrap_or_else(|why| panic!("{}: {why}", mutant.file))
        });
        let places = text.matches(mutant.from).count();
        if places != 1 {
            wrong.push(format!("{} · {}: in {} {places} times", mutant.lane, mutant.what, mutant.file));
        }
    }
    assert!(wrong.is_empty(), "wrong ports that name no one place:\n{}", wrong.join("\n"));
    assert!(read.len() > 20, "the wrong ports of {} files", read.len());
}
