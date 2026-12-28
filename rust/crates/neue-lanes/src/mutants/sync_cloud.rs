//! The wrong ports of `sync-cloud`: each a sign-in taken that is not this app's, a file written to another's name, or an
//! answer of a server said wrongly.

use super::Mutant;

const SIGN: &str = "crates/neue-core/src/sync/cloud_sign_in.rs";
const STORES: &str = "crates/neue-core/src/sync/cloud_stores.rs";
const DAV: &str = "crates/neue-core/src/sync/web_dav_store.rs";
const HTTP: &str = "crates/neue-core/src/sync/http.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- sync-cloud ----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "let till = hrefs.get(i + 1).map_or(said.len(), |next| places[next.start]);",
        to: "let till = said.len();",
        what: "a file's length read off the next one",
    },
    Mutant {
        lane: "sync-cloud",
        file: SIGN,
        from: "base64(&digest).replace('+', \"-\").replace('/', \"_\").trim_end_matches('=').to_string()",
        to: "base64(&digest).trim_end_matches('=').to_string()",
        what: "the challenge in the alphabet of files",
    },
    Mutant {
        lane: "sync-cloud",
        file: SIGN,
        from: "if find(\"state\").as_deref() != Some(state) {",
        to: "if find(\"state\").is_none() {",
        what: "another page's sign-in taken for this app's",
    },
    Mutant {
        lane: "sync-cloud",
        file: SIGN,
        from: "expires.wrapping_sub(60).wrapping_mul(1000)",
        to: "expires.wrapping_mul(1000)",
        what: "a token used in its last minute",
    },
    Mutant {
        lane: "sync-cloud",
        file: SIGN,
        from: "field(&o, \"refresh_token\")?.unwrap_or(kept)",
        to: "field(&o, \"refresh_token\")?.unwrap_or(\"\")",
        what: "a device signed out at its first refresh",
    },
    Mutant {
        lane: "sync-cloud",
        file: SIGN,
        from: "cloud.scope.split(' ').any(|asked| !granted.split(' ').any(|g| g == asked))",
        to: "cloud.scope.split(' ').any(|asked| !granted.contains(asked))",
        what: "a longer permission taken for the one asked",
    },
    Mutant {
        lane: "sync-cloud",
        file: SIGN,
        from: "let last = query.rsplit('&')",
        to: "let last = query.split('&')",
        what: "the first of two values taken",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "order.then_with(|| kotlin::compare(held, id)).is_ge()",
        to: "order.is_ge()",
        what: "two files of one name and time told apart by the order they came",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "Some(next) => page = format!(\"&pageToken={}\", url_parameter(next)),\n                None => return Ok(out),",
        to: "_ => return Ok(out),",
        what: "a store read by its first page alone",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "self.sums.borrow_mut().remove(name);\n        if let Some(known)",
        to: "if let Some(known)",
        what: "a manifest's old stamp kept after it was written",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "reasons.extend(e.as_object().and_then(|e| content(e.get(\"reason\"))));",
        to: "",
        what: "Google's own reasons passed over",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "if r.status != 404 {\n            self.check(&r, \"delete a file\")?;\n        }",
        to: "self.check(&r, \"delete a file\")?;",
        what: "a file already gone refused to be deleted",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "let Some(sum) = sums.get(name) else { return Ok(None) };",
        to: "let Some(sum) = sums.get(name) else { continue };",
        what: "a device with no stamp not looked at",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "if r.status == 409 || r.status == 404 {",
        to: "if r.status == 409 {",
        what: "a folder gone missing never made again",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "if of.trim_end_matches('/') == own.trim_end_matches('/') {",
        to: "if of == own {",
        what: "the folder itself listed as one of its files",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "![200, 201, 204, 301, 405].contains(&r.status)",
        to: "![200, 201, 204, 405].contains(&r.status)",
        what: "a folder a server answers for with 301 refused",
    },
    Mutant {
        lane: "sync-cloud",
        file: HTTP,
        from: "let word = |text: &str| url_parameter(text).replace(\"%20\", \"+\");",
        to: "let word = url_parameter;",
        what: "a space in a form written as in an address",
    },
    Mutant {
        lane: "sync-cloud",
        file: HTTP,
        from: "b'+' if plus_is_space => out.push(b' '),",
        to: "b'+' => out.push(b' '),",
        what: "a plus in a file name read as a space",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "if r.status != 401 {",
        to: "if r.status != 0 {",
        what: "a token refused before its hour never asked for anew",
    },
    Mutant {
        lane: "sync-cloud",
        file: STORES,
        from: "request.headers[at].1 = format!(\"Bearer {fresh}\");",
        to: "",
        what: "a request sent again with the token that was refused",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "        whole(&said)?;\n",
        to: "",
        what: "a page to sign in on taken for an empty folder",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "        whole(&said)?;\n",
        to: "        whole(&said)?;\n        if r.status != 207 {\n            return Err(SyncError::said(PAGE));\n        }\n",
        what: "a list refused that a server answered with 200",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "s.min(WAIT_MOST_MS / 1000) * 1000",
        to: "s * 1000",
        what: "a server left alone for as long as it likes",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "{}{SOON}",
        to: "{}{AGAIN}",
        what: "a server that is not kept said to be tried again",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: r"multistatus(?:\s[^>]*)?/>",
        to: r"multistatus(?:\s[^>]*)?>",
        what: "a list that was only begun taken for whole",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: r#".filter(|_| !about.contains("propstat"))"#,
        to: "",
        what: "a property the folder lacks taken for a folder that is not there",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: "code if code >= 400 => return",
        to: "code if code >= 600 => return",
        what: "a folder that may not be read taken for an empty one",
    },
    Mutant {
        lane: "sync-cloud",
        file: DAV,
        from: r"href(?:\s[^>]*)?>([^<]+)",
        to: r"href>([^<]+)",
        what: "an address whose mark names its namespace passed over",
    },
];
