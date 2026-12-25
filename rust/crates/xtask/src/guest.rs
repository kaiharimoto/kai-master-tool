//! `cargo xtask guest`: nothing of the app is in the Lounge's page but what a friend comes to (`docs/rust/LOUNGE-PAGE.md`).
//!
//! What the page holds is what its linker keeps, so that is what is read: the page is built for this machine with
//! `GUESTS_ALONE` true, without a browser's toolchain, and its functions are counted by the part of the app they are of. No
//! name of a call has to be known for it, however it is written: a method, a function handed on, a dialog's. Where a part is
//! in it that has no business there, it is linked once more to ask the linker what leads to it, and the road is said.
//!
//! The first build takes some eight minutes on four cores, and one after a change to `neue-pages` two and a half. Only Linux
//! on x86-64 links with a linker that can say the road, so it runs there alone. The size a browser is sent is
//! `tools/lounge/page.sh`'s to hold: this counts before anything is packed.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// The parts a friend comes to, or that draw what they come to. Any other holds no more than [`CRUMBS`].
const FRIENDS: &[&str] = &[
    "art_crop",
    "banlists",
    "builder",
    "card_menu",
    "cursor",
    "faces",
    "foil",
    "ground",
    "inspector",
    "light",
    "lounge",
    "pages::duel",
    "shell",
    "showcase",
    "viewer",
    "zen",
];

/// What a part no friend comes to may leave behind, in bytes: an empty holder, a word or two of its own. One let in whole
/// is a hundred thousand and more.
const CRUMBS: u64 = 40_000;

/// How many parts, and how many steps of a road, are told.
const TOLD: usize = 3;

/// One function the linker kept: its name to the linker, to a person, and its bytes.
struct Kept {
    symbol: String,
    name: String,
    bytes: u64,
}

/// Runs it.
///
/// # Errors
///
/// The page did not build or could not be read, or holds a part a friend never comes to.
pub fn run(rust: &Path) -> Result<(), String> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err("guest: only Linux on x86-64 has the linker this asks".to_string());
    }
    build(rust, None)?;
    let kept = read(&rust.join("target/guest/guest/neue-guest"))?;
    let parts = parts(&kept);
    if !parts.contains_key("lounge") || !parts.contains_key("pages::duel") {
        return Err("guest: the page has no lounge or no table in it, so nothing was read".to_string());
    }
    let mut over: Vec<(&str, u64)> = parts
        .iter()
        .map(|(part, bytes)| (part.as_str(), *bytes))
        .filter(|(part, bytes)| lets_in(part, *bytes))
        .collect();
    over.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    if over.is_empty() {
        println!("guest: {} parts of the app are in the page, none that a friend never comes to", parts.len());
        return Ok(());
    }
    let mut said = String::from("guest: the Lounge's page holds what no friend comes to:\n");
    for (part, bytes) in &over {
        said.push_str(&format!("  {part}: {bytes} bytes\n"));
    }
    for (part, _) in over.iter().take(TOLD) {
        let largest = kept.iter().filter(|k| part_of(&k.name).as_deref() == Some(*part)).max_by_key(|k| k.bytes);
        if let Some(largest) = largest {
            said.push_str(&format!("The road to {part}, from its end:\n"));
            // What was found is said, whether or not the linker answers.
            match build(rust, Some(&largest.symbol)) {
                Ok(told) => road(&told).iter().for_each(|step| said.push_str(&format!("  {step}\n"))),
                Err(why) => said.push_str(&format!("  not found: {why}\n")),
            }
        }
    }
    said.push_str("Begin the first of a road that a friend never comes to with `if crate::GUESTS_ALONE`.");
    Err(said)
}

/// Whether a part with this many bytes is one let in.
fn lets_in(part: &str, bytes: u64) -> bool {
    bytes > CRUMBS && !FRIENDS.contains(&part)
}

/// The page built, and what the build said; asked of the linker what leads to `symbol`, where one is given. That is asked of
/// the last crate alone, so nothing else is built again for it.
fn build(rust: &Path, symbol: Option<&str>) -> Result<String, String> {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo.current_dir(rust).args([
        "rustc",
        "--locked",
        "--color=never",
        "--profile",
        "guest",
        "--package",
        "neue-guest",
    ]);
    // A folder of its own: the flag is of every crate, and would have the app's own builds begin again.
    cargo.args([
        "--target-dir",
        "target/guest",
        "--config",
        r#"target."cfg(all())".rustflags=["--cfg","guests_alone"]"#,
    ]);
    cargo.env_remove("RUSTFLAGS").env_remove("CARGO_ENCODED_RUSTFLAGS");
    if let Some(symbol) = symbol {
        cargo.args(["--", &format!("-Clink-arg=-Wl,--why-live={symbol}")]);
    }
    let out = cargo.output().map_err(|e| format!("cargo: {e}"))?;
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.status.success() { Ok(said) } else { Err(format!("guest: the page did not build\n{said}")) }
}

/// The functions in the program at `at`, by binutils' `nm`: once by the linker's names and once by a person's, in one order.
fn read(at: &Path) -> Result<Vec<Kept>, String> {
    let nm = |more: &[&str]| -> Result<String, String> {
        let out = Command::new("nm").args(["--defined-only", "-S", "-p"]).args(more).arg(at).output();
        let out = out.map_err(|e| format!("nm: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err("nm failed".into())
        }
    };
    let (symbols, names): (String, String) = (nm(&[])?, nm(&["-C"])?);
    Ok(symbols.lines().zip(names.lines()).filter_map(|(symbol, name)| kept(symbol, name)).collect())
}

/// One line of each list: where it is, how long, what kind it is and its name. None for what is not a function.
fn kept(symbol: &str, name: &str) -> Option<Kept> {
    let mut words = symbol.splitn(4, ' ');
    let (_, bytes, kind, symbol) = (words.next()?, words.next()?, words.next()?, words.next()?);
    if !matches!(kind, "t" | "T") {
        return None;
    }
    let name = name.splitn(4, ' ').nth(3)?.to_string();
    Some(Kept { symbol: symbol.to_string(), name, bytes: u64::from_str_radix(bytes, 16).ok()? })
}

/// Every part's bytes.
fn parts(kept: &[Kept]) -> BTreeMap<String, u64> {
    let mut all = BTreeMap::new();
    for one in kept {
        if let Some(part) = part_of(&one.name) {
            *all.entry(part).or_default() += one.bytes;
        }
    }
    all
}

/// The part of the app a function is of: a module of `neue_pages`, a page being one each. What only lets a value go is of
/// none: a holder of the app's names every part's, and nothing is ever in them here.
fn part_of(name: &str) -> Option<String> {
    let rest = name.trim_start_matches(['<', '&']).strip_prefix("neue_pages::")?;
    let mut names = rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':')).next()?.split("::");
    let first = names.next()?;
    Some(if first == "pages" { format!("pages::{}", names.next()?) } else { first.to_string() })
}

/// The functions the linker names on the way to one, from that one on. Its lines name a file and, in brackets at the end, what
/// in it; a piece of data has no name of its own there.
fn road(said: &str) -> Vec<String> {
    let steps = said.lines().filter(|line| line.contains("live symbol: ") || line.contains(">>> referenced by: "));
    let named = steps.filter_map(|line| {
        let (_, name) = line.split_once(".o):(").or_else(|| line.split_once(".o:("))?;
        let name = name.strip_suffix(" (entry point)").unwrap_or(name);
        let name = name.strip_suffix(')').unwrap_or(name);
        (!name.starts_with("anon.") && !name.starts_with(".data"))
            .then(|| name.split(" (.llvm.").next().unwrap_or(name).to_string())
    });
    named.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_is_of_the_part_its_name_begins_with() {
        let of = |name: &str| part_of(name);
        assert_eq!(of("neue_pages::tools::units").as_deref(), Some("tools"));
        assert_eq!(of("<neue_pages::tools::Host as neue_pages::shell::app::Held>::make").as_deref(), Some("tools"));
        assert_eq!(of("<<neue_pages::pages::duel::Duel>::after::{closure#0} as x>::y").as_deref(), Some("pages::duel"));
        assert_eq!(of("core::ptr::drop_glue::<neue_pages::tools::Host>"), None);
        assert_eq!(of("neue_core::duel::state::f"), None);
    }

    #[test]
    fn a_line_of_each_list_is_one_function() {
        let one =
            kept("0000000000001000 0000000000000147 t _RNvX", "0000000000001000 0000000000000147 t neue_pages::a::b c")
                .expect("a function");
        assert_eq!((one.symbol.as_str(), one.name.as_str(), one.bytes), ("_RNvX", "neue_pages::a::b c", 0x147));
        assert!(kept("0000000000001000 0000000000000147 r _RNvX", "0000000000001000 0000000000000147 r x").is_none());
        assert!(kept("0000000000001000 T _start", "0000000000001000 T _start").is_none());
    }

    #[test]
    fn a_part_let_in_is_told_from_what_it_leaves_behind() {
        assert!(lets_in("tools", 1_500_000) && !lets_in("tools", 327) && !lets_in("pages::duel", 553_816));
    }

    #[test]
    fn a_road_is_read_out_of_what_the_linker_says() {
        let said = "warning: linker stdout: live symbol: /x/a.rlib(a.cgu.24.rcgu.o):(<a::Host as a::Held>::make)\n   \
                    >>> referenced by: /x/a.rlib(a.cgu.02.rcgu.o):(anon.eed4.28.llvm.11)\n   \
                    >>> referenced by: /x/a.rlib(a.cgu.59.rcgu.o):(<a::Shell>::menu_of (.llvm.12))\n   \
                    >>> in live section: /x/a.rlib(a.cgu.59.rcgu.o):(.text._RNv)\n   \
                    >>> referenced by: /x/g.rcgu.o:(main)\n   >>> referenced by: /y/Scrt1.o:(_start) (entry point)\n";
        assert_eq!(road(said), ["<a::Host as a::Held>::make", "<a::Shell>::menu_of", "main", "_start"]);
    }
}
