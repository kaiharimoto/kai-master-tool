//! Asks YGOPRODeck for the pool's version: a check that the preview's one way out reaches its host.
fn main() {
    match neue_net::pool_version() {
        Ok(version) => println!("pool version {version}"),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
    }
}
