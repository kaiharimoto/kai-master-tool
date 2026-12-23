//! The wrong ports of `site-publish`: each would put up what is not for the page, or write over a file nobody here wrote.

use super::Mutant;

const HEAD: &str = "crates/neue-core/src/site/site_head.rs";
const SITE: &str = "crates/neue-core/src/site/site_publish.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- site-publish --------------------------------------------------------------------------------------------------
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "swarm_book::shared(book)",
        to: "book.clone()",
        what: "the campaign's chapters put up",
    },
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "if of(ours, name) == Some(sha) {\n            return false;\n        }",
        to: "",
        what: "the page as it stands asked about",
    },
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "None if **name == PAGE => kotlin::is_blank(&state.page_hash),\n",
        to: "",
        what: "the first page written over with no question",
    },
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "Some(known) => sha != known,",
        to: "Some(_) => false,",
        what: "a page changed by hand written over",
    },
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "!repo.ends_with(\"/.\") && !repo.ends_with(\"/..\")",
        to: "!repo.ends_with(\"/.\")",
        what: "a repository named as the folder above",
    },
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "!kotlin::is_blank(&state.deck) && book_updated_at > state.book_at",
        to: "book_updated_at > state.book_at",
        what: "a site with no guide said to be behind",
    },
    Mutant {
        lane: "site-publish",
        file: SITE,
        from: "content.retain(|c| !kotlin::is_whitespace_char(c));",
        to: "",
        what: "GitHub's broken lines not joined",
    },
    Mutant {
        lane: "site-publish",
        file: HEAD,
        from: "!page.contains(MARK)",
        to: "!page.contains(\"neue-site-head\")",
        what: "a page given its head twice",
    },
    Mutant {
        lane: "site-publish",
        file: HEAD,
        from: "text.replace('&', \"&amp;\").replace('\"', \"&quot;\")",
        to: "text.replace('\"', \"&quot;\").replace('&', \"&amp;\")",
        what: "a quotation mark in a title spelt out",
    },
    Mutant {
        lane: "site-publish",
        file: HEAD,
        from: "if at.starts_with(\"https://\") {",
        to: "if !at.is_empty() {",
        what: "a picture named by an address that is none",
    },
];
