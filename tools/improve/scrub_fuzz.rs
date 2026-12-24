use neue_core::files::key_scrub;
fn read(h: &str) -> String {
    let u: Vec<u16> = (0..h.len() / 4).map(|i| u16::from_str_radix(&h[i * 4..i * 4 + 4], 16).unwrap()).collect();
    String::from_utf16_lossy(&u)
}
#[test]
fn the_same_as_kotlin() {
    let all = std::fs::read_to_string("/tmp/fuzz.txt").unwrap();
    let (mut n, mut wrong, mut changed) = (0, 0, 0);
    for l in all.lines() {
        let f: Vec<String> = l.split(' ').map(read).collect();
        n += 1;
        changed += usize::from(f[0] != f[1]);
        let (a, b) = (key_scrub::scrub(&f[0]), key_scrub::line(&f[0], 600));
        if a != f[1] || b != f[2] {
            wrong += 1;
            if wrong < 12 && f[0].len() < 300 { println!("IN {:?}\n K {:?}\n R {:?}\n KL {:?}\n RL {:?}", f[0], f[1], a, f[2], b); }
        }
    }
    println!("{n} texts, {changed} scrubbed, {wrong} differ");
    for (name, t) in [("dashes", "-".repeat(1_000_000)), ("addresses", "://a".repeat(250_000)), ("ats", "://a:@".repeat(200_000)), ("key=", "key=".repeat(250_000)), ("eyJ", "eyJ".repeat(330_000)), ("spaces", format!("key{}", " ".repeat(1_000_000))), ("keys", "key ".repeat(250_000)), ("json", "JSON input:".repeat(90_000)), ("quotes", "key=\"".repeat(200_000)), ("esc", "key\\\":\\\"".repeat(120_000)), ("auth", "authorization ".repeat(70_000)), ("--key ", "--key ".repeat(160_000)), ("kept", "\"a:".repeat(330_000)), ("words", "a".repeat(1_000_000))] {
        let at = std::time::Instant::now();
        let _ = key_scrub::scrub(&t);
        let took = at.elapsed();
        if took.as_millis() > 700 { println!("SLOW {name}: {took:?}"); }
    }
    assert_eq!(wrong, 0);
}
