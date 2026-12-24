//! `core/ai/web/UrlGuard.kt`: which addresses Ai may read: public https pages, and nothing on the person's own computer or
//! network. It reads the address alone, never a name's records. Following a redirect asks [`refusal`] of every place it is
//! sent, and is the harness's: it opens the connection, and connects only to an address [`address_refused`] lets by.
//!
//! Parity lane: `web-guard`.


use crate::kotlin;

const LOCAL_SUFFIXES: [&str; 6] = [".localhost", ".local", ".internal", ".lan", ".home.arpa", ".localdomain"];

const BENCHMARKING: (i64, u32) = (0xC612_0000, 15);

/// The IPv4 blocks no web page lives in: the first address and the prefix's length.
const REFUSED_V4: [(i64, u32); 14] = [
    // "This network".
    (0x0000_0000, 8),
    // Private.
    (0x0A00_0000, 8),
    // Shared, behind a carrier's translation.
    (0x6440_0000, 10),
    // Loopback.
    (0x7F00_0000, 8),
    // Link-local, and the cloud's metadata service.
    (0xA9FE_0000, 16),
    // Private.
    (0xAC10_0000, 12),
    // IETF protocol assignments.
    (0xC000_0000, 24),
    // Documentation.
    (0xC000_0200, 24),
    // The old 6to4 relays.
    (0xC058_6300, 24),
    // Private.
    (0xC0A8_0000, 16),
    BENCHMARKING,
    // Documentation, twice.
    (0xC633_6400, 24),
    (0xCB00_7100, 24),
    // Multicast, reserved and broadcast: 224.0.0.0 and up.
    (0xE000_0000, 3),
];

/// `UrlGuard.refusal(url)`: why it may not be read, in plain words; none when it may.
#[must_use]
pub fn refusal(url: &str) -> Option<String> {
    let u = kotlin::trim(url);
    let because = |why: &str| Some(format!("{why}: \u{201c}{u}\u{201d}."));
    let Some(rest) = after_scheme(u) else { return because("Only https pages") };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('\\') {
        return because("A backslash in the address's host is refused");
    }
    if authority.contains('@') {
        return because("An address with a name or password before its host is refused");
    }
    if authority.chars().any(|c| kotlin::is_whitespace_char(c) || c.is_control()) {
        return because("That address has spaces in its host");
    }
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if let Some(inside) = authority.strip_prefix('[') {
        let Some((host, after)) = inside.split_once(']') else {
            return because("That address's host is not readable");
        };
        if !(after.is_empty() || after.strip_prefix(':').is_some_and(digits)) {
            return because("That address's port is not readable");
        }
        return ipv6_refusal(host, u);
    }
    let (host, port) = authority.split_once(':').map_or((authority, None), |(h, p)| (h, Some(p)));
    if port.is_some_and(|p| p.is_empty() || !digits(p)) {
        return because("That address's port is not readable");
    }
    if host.is_empty() {
        return because("That address has no host");
    }
    if !host.is_ascii() {
        return because("Write the address's host in plain letters (its xn-- form)");
    }
    if host.contains('%') {
        return because("A percent-escape in the address's host is refused");
    }
    let lower = host.to_ascii_lowercase();
    let name = lower.trim_end_matches('.');
    if name.is_empty() {
        return because("That address has no host");
    }
    if name == "localhost" || LOCAL_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return Some(local(u));
    }
    // A label in the xn-- form that ends in a hyphen codes no letter, and no page has one.
    if name.split('.').any(|label| label.starts_with("xn--") && label.ends_with('-')) {
        return because("That address's host is not a readable name");
    }
    // A host whose last label is a number is an IPv4 address to every resolver, in whatever spelling.
    let last = name.rsplit_once('.').map_or(name, |(_, last)| last);
    if digits(last) || last.strip_prefix("0x").is_some_and(is_hex) {
        return match ipv4(name) {
            Some(a) if v4_refused(a) => Some(local(u)),
            // Programs differ on every other spelling (is 010 eight or ten?): only the one they agree on is read.
            Some(a) if host == plain(a) => None,
            Some(_) => because("Write the numbers of the address's host plainly, as in 8.8.8.8"),
            None => because("That address's host is not a readable number"),
        };
    }
    None
}

/// `UrlGuard.resolved(at, location)`: where a page at `at` sends its reader, as RFC 3986 (5.2) resolves it: the query and the
/// fragment are the new address's own, or none. Only one that names no path and no query is the same page, its query with it.
#[must_use]
pub fn resolved(at: &str, location: &str) -> String {
    let to = kotlin::trim(location);
    if has_scheme(to) {
        return to.to_string();
    }
    let base = kotlin::trim(at);
    let base = base.split_once('#').map_or(base, |(before, _)| before);
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if to.starts_with("//") {
        return format!("{scheme}:{to}");
    }
    let (authority, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let path = path.split_once('?').map_or(path, |(before, _)| before);
    if to.is_empty() || to.starts_with('#') {
        return format!("{base}{to}");
    }
    if to.starts_with('?') {
        return format!("{scheme}://{authority}{}{to}", if path.is_empty() { "/" } else { path });
    }
    let (own, after) = to.split_at(to.find(['?', '#']).unwrap_or(to.len()));
    let folder = path.rsplit_once('/').map_or("", |(before, _)| before);
    let whole = if own.starts_with('/') { own.to_string() } else { format!("{folder}/{own}") };
    format!("{scheme}://{authority}{}{after}", straight(&whole))
}

fn has_scheme(to: &str) -> bool {
    to.split_once(':').is_some_and(|(name, _)| {
        name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    })
}

/// `path`, which begins with `/`, with its `.` and `..` taken as the steps they are.
fn straight(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut last = "";
    for step in path[1..].split('/') {
        last = step;
        match step {
            "." => {}
            ".." => {
                out.pop();
            }
            _ => out.push(step),
        }
    }
    if last == "." || last == ".." {
        out.push("");
    }
    format!("/{}", out.join("/"))
}

/// What follows `https://`, in whatever case Kotlin takes for it.
fn after_scheme(u: &str) -> Option<&str> {
    let end = u.char_indices().nth("https://".len()).map_or(u.len(), |(at, _)| at);
    kotlin::equals_ignore_case(&u[..end], "https://").then(|| &u[end..])
}

fn is_hex(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn local(u: &str) -> String {
    format!("That address is on this computer or its own network, which Ai may not read: \u{201c}{u}\u{201d}.")
}

/// `UrlGuard.ipv4(host)`: `host` as an IPv4 address the way `inet_aton` reads it, one to four parts, each decimal, `0x`
/// hex or `0`-led octal, the last filling the bytes left. A part before the last may carry a sign, as Kotlin reads one. `host` is
/// ASCII, which [`refusal`] sees to: Kotlin alone would read another script's digits here.
#[must_use]
pub fn ipv4(host: &str) -> Option<i64> {
    let values = host.split('.').map(part).collect::<Option<Vec<i64>>>()?;
    let (tail, head) = values.split_last()?;
    if head.len() > 3 || head.iter().any(|v| *v > 255) {
        return None;
    }
    let shift = |place: usize| u32::try_from(8 * place).ok();
    if *tail >= 1_i64 << shift(4 - head.len())? {
        return None;
    }
    let mut all = *tail;
    for (i, v) in head.iter().enumerate() {
        all |= v << shift(3 - i)?;
    }
    Some(all)
}

fn part(p: &str) -> Option<i64> {
    let (digits, radix) = if let Some(hex) = p.strip_prefix("0x") {
        (hex, 16)
    } else if p.len() > 1 && p.starts_with('0') {
        (&p[1..], 8)
    } else {
        (p, 10)
    };
    if digits.is_empty() {
        return (radix == 16).then_some(0);
    }
    if kotlin::length(digits) > 12 {
        return None;
    }
    // A sign is read, and alone is none: `toLongOrNull(radix)`.
    i64::from_str_radix(digits, radix).ok().filter(|v| *v <= 0xFFFF_FFFF)
}

fn within(a: i64, (base, bits): (i64, u32)) -> bool {
    let block = |n: i64| n.cast_unsigned() >> (32 - bits);
    block(a) == block(base)
}

fn v4_refused(a: i64) -> bool {
    REFUSED_V4.iter().any(|b| within(a, *b))
}

fn plain(a: i64) -> String {
    [24, 16, 8, 0].map(|bits| (a >> bits & 0xFF).to_string()).join(".")
}

fn joined(high: u16, low: u16) -> i64 {
    (i64::from(high) << 16) | i64::from(low)
}

/// `UrlGuard.addressRefused(bytes)`: whether a name looked up to these bytes (four or sixteen, first byte first) may not be
/// connected to. The benchmarking block is let through here alone: some VPN and proxy programs answer every name with an
/// address of it and carry the connection themselves, and nothing on a home network has one.
#[must_use]
pub fn address_refused(bytes: &[u8]) -> bool {
    if let Ok(four) = <[u8; 4]>::try_from(bytes) {
        let a = i64::from(u32::from_be_bytes(four));
        return v4_refused(a) && !within(a, BENCHMARKING);
    }
    <[u8; 16]>::try_from(bytes).map_or(true, |all| v6_refused(&std::net::Ipv6Addr::from(all).segments()))
}

fn ipv6_refusal(host: &str, u: &str) -> Option<String> {
    let because = |why: &str| Some(format!("{why}: \u{201c}{u}\u{201d}."));
    if host.contains('%') {
        return because("An IPv6 address with a zone is refused");
    }
    let Some(g) = ipv6(&kotlin::lowercase(host)) else {
        return because("That address's IPv6 host is not readable");
    };
    v6_refused(&g).then(|| local(u))
}

/// Whether the address of these groups is one no public page has, or carries a refused IPv4 one.
fn v6_refused(g: &[u16; 8]) -> bool {
    let none = |part: &[u16]| part.iter().all(|x| *x == 0);
    let last = v4_refused(joined(g[6], g[7]));
    // ISATAP: the second half is `0:5efe:a.b.c.d`, or `200:5efe:a.b.c.d`.
    let tunnelled = g[4] & 0xFDFF == 0 && g[5] == 0x5EFE;
    if (none(&g[..5]) && (g[5] == 0xFFFF || g[5] == 0)) || (g[0] == 0x64 && g[1] == 0xFF9B && none(&g[2..6])) {
        // An IPv4 address inside: mapped, compatible (unspecified and loopback with it) or translated.
        last
    } else if g[0] & 0xE000 != 0x2000 {
        // Every other public address is in 2000::/3: the rest is a network's own, multicast, or set aside.
        true
    } else if (g[0] == 0x2001 && (g[1] < 0x200 || g[1] == 0xDB8)) || (g[0] == 0x3FFF && g[1] < 0x1000) {
        // Protocols' own blocks, Teredo's among them, and documentation's two.
        true
    } else {
        // 6to4 carries one in its second and third groups.
        (g[0] == 0x2002 && v4_refused(joined(g[1], g[2]))) || (tunnelled && last)
    }
}

/// `UrlGuard.ipv6(host)`: eight groups of sixteen bits, with `::` and a dotted IPv4 tail; none when it is no IPv6 address.
#[must_use]
pub fn ipv6(host: &str) -> Option<[u16; 8]> {
    if host.matches(':').count() < 2 || host.contains(":::") || host.find("::") != host.rfind("::") {
        return None;
    }
    let all = if let Some((head, tail)) = host.split_once("::") {
        let (head, tail) = (groups(head)?, groups(tail)?);
        let left = 7_usize.checked_sub(head.len() + tail.len())? + 1;
        head.into_iter().chain(std::iter::repeat_n(0, left)).chain(tail).collect()
    } else {
        groups(host)?
    };
    all.try_into().ok()
}

fn groups(s: &str) -> Option<Vec<u16>> {
    if s.is_empty() {
        return Some(Vec::new());
    }
    let pieces: Vec<&str> = s.split(':').collect();
    let mut out = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        if i + 1 == pieces.len() && p.contains('.') {
            // A dotted IPv4 tail, strictly four decimal parts: two groups.
            let byte = |b: &str| {
                let plain = b.bytes().all(|x| x.is_ascii_digit()) && (b.len() == 1 || !b.starts_with('0'));
                plain.then(|| b.parse::<u16>().ok()).flatten().filter(|n| *n <= 255)
            };
            let [one, two, three, four] = p.split('.').map(byte).collect::<Option<Vec<u16>>>()?.try_into().ok()?;
            out.push((one << 8) | two);
            out.push((three << 8) | four);
        } else {
            if !(1..=4).contains(&p.len()) || !is_hex(p) {
                return None;
            }
            out.push(u16::from_str_radix(p, 16).ok()?);
        }
    }
    Some(out)
}
