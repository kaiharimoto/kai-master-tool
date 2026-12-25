//! The wrong ports of deck profiles made from a guide, R7.7c: a figure that is not the list's, a reason given to the wrong
//! copy, something private where the room reads it, or a change nobody is told of.

use super::Mutant;

const PLAN: &str = "crates/neue-core/src/present/profile_plan.rs";
const EXAMPLES: &str = "crates/neue-core/src/present/profile_examples.rs";
const SLIDES: &str = "crates/neue-core/src/present/editorial_slides.rs";
const DETAIL: &str = "crates/neue-core/src/present/picture_detail.rs";
const GUIDE: &str = "crates/neue-core/src/present/guide_profile.rs";
const BRIEF: &str = "crates/neue-core/src/present/profile_brief.rs";
const REVIEW: &str = "crates/neue-core/src/present/profile_review.rs";
const REASONS: &str = "crates/neue-core/src/present/profile_reasons.rs";
const CUES: &str = "crates/neue-core/src/present/speaker_cues.rs";
const SHOW: &str = "crates/neue-core/src/present/play/present_show.rs";
const CHAPTERS: &str = "crates/neue-core/src/present/record/chapters.rs";
const REPORT: &str = "crates/neue-core/src/present/ai/present_report.rs";
const WRITER: &str = "crates/neue-core/src/present/ai/present_writer.rs";
const MODEL: &str = "crates/neue-core/src/present/present_model.rs";
const ENGINE: &str = "crates/neue-core/src/sync/sync_engine.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- present-codec -------------------------------------------------------------------------------------------------
    Mutant {
        lane: "present-codec",
        file: MODEL,
        from: "\"source\" => source: Option<ProfileSource> = None,",
        to: "\"sources\" => source: Option<ProfileSource> = None,",
        what: "what a slide rests on written under another name",
    },
    Mutant {
        lane: "present-codec",
        file: MODEL,
        from: "\"cardMedia\" => card_media: Map<i32, String> = Map::default(),",
        to: "\"card_media\" => card_media: Map<i32, String> = Map::default(),",
        what: "the prints a profile carries lost",
    },
    Mutant {
        lane: "present-codec",
        file: PLAN,
        from: "\"focus\" => focus: Option<i32> = None,",
        to: "\"focus\" => focus: Option<i32> = Some(0),",
        what: "a slide about no card said to be about one",
    },
    // ---- present-report ------------------------------------------------------------------------------------------------
    Mutant {
        lane: "present-report",
        file: REPORT,
        from: "let first = (start.max(1) - 1).min(all);",
        to: "let first = start.max(1).min(all);",
        what: "an outline that begins a slide late",
    },
    Mutant {
        lane: "present-report",
        file: REPORT,
        from: "let end = first + count.clamp(0, all - first);",
        to: "let end = first + count.clamp(0, all);",
        what: "an outline past the last slide",
    },
    Mutant {
        lane: "present-report",
        file: REPORT,
        from: ".filter(|w| w.encode_utf16().any(kotlin::is_letter_or_digit))",
        to: ".filter(|w| !w.is_empty())",
        what: "a plus and a dash counted as words",
    },
    Mutant {
        lane: "present-report",
        file: REPORT,
        from: "out.extend(show.cues(i).warning());",
        to: "",
        what: "cues that do not match their clicks not told",
    },
    // ---- present-writer ------------------------------------------------------------------------------------------------
    Mutant {
        lane: "present-writer",
        file: WRITER,
        from: "if about_a_card { &[\"title\", \"body\", \"left\"] } else { &[\"title\"] };",
        to: "&[\"title\", \"body\", \"left\"];",
        what: "a reason written over a generated count",
    },
    Mutant {
        lane: "present-writer",
        file: WRITER,
        from: "let heading = headings.next().filter(|e| headings.next().is_none() && profile_reasons::can_edit(Some(e)));",
        to: "let heading = headings.next();",
        what: "a locked title written over",
    },
    // ---- present-show --------------------------------------------------------------------------------------------------
    Mutant {
        lane: "present-show",
        file: SHOW,
        from: "r.focus == Some(copy.id) && r.zone == copy.section",
        to: "r.focus == Some(copy.id)",
        what: "a Side Deck copy led to the Main Deck's slide",
    },
    Mutant {
        lane: "present-show",
        file: SHOW,
        from: "let starts = |s: &Slide| !s.hidden && s.section",
        to: "let starts = |s: &Slide| s.section",
        what: "a part of the talk that begins on a hidden slide",
    },
    // ---- take-log ------------------------------------------------------------------------------------------------------
    Mutant {
        lane: "take-log",
        file: CHAPTERS,
        from: "if section.is_some() && last == section {",
        to: "if false {",
        what: "a chapter for every card of a part",
    },
    Mutant {
        lane: "take-log",
        file: CHAPTERS,
        from: "let sections = if p.profile.is_some() { section_starts(p) } else { Vec::new() };",
        to: "let sections = section_starts(p);",
        what: "a talk made by hand cut at its sections alone",
    },
    // ---- sync-engine ---------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if same && !held.contains(&m.device) {",
        to: "if same {",
        what: "a device named twice for one file",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if v.content().is_none() || !path.starts_with(\"present/\") {",
        to: "if !path.starts_with(\"present\") {",
        what: "a presentation thrown away said to be held",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "Some(held) => held.1 = m.called().to_string(),",
        to: "Some(_) => {}",
        what: "a device's older name kept",
    },
    // ---- profile-plan --------------------------------------------------------------------------------------------------
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "const PLAN: Config = Config { encode_defaults: true, pretty_print: true, ..Config::DEFAULT };",
        to: "const PLAN: Config = Config { encode_defaults: true, pretty_print: true, ignore_unknown_keys: true, ..Config::DEFAULT };",
        what: "an outline with a word nobody knows taken in, and the word lost",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "id.contains(['/', '\\\\'])",
        to: "id.contains('/')",
        what: "a deck by a path",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "plan.list_stamp.is_empty() || plan.list_stamp == self.list_stamp",
        to: "true",
        what: "an outline of another list compiled",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "get(&self.stamps, key) == Some(stamp)",
        to: "get(&self.stamps, key).is_some()",
        what: "an outline of a chapter that has changed compiled",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "let starts = !marker.is_empty() && marker != section;",
        to: "let starts = !marker.is_empty();",
        what: "a part of the talk begun again on every slide",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "if plan.complete {",
        to: "if false {",
        what: "a deck said to be told card by card with cards left out",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "        for key in ORDER {",
        to: "        for key in from.keys() {",
        what: "an outline written in another order",
    },
    Mutant {
        lane: "profile-plan",
        file: PLAN,
        from: "get(&self.chapters, id).is_some_and(|s| !kotlin::is_blank(s))",
        to: "get(&self.chapters, id).is_some()",
        what: "a source with a blank stamp taken for evidence",
    },
    // ---- profile-slides ------------------------------------------------------------------------------------------------
    Mutant {
        lane: "profile-slides",
        file: PLAN,
        from: "self.deck.section(&page.zone).contains(&id)",
        to: "true",
        what: "a card shown in a pile it is not in",
    },
    Mutant {
        lane: "profile-slides",
        file: PLAN,
        from: "require(self.example(t, m, prior, None).is_some(), || {",
        to: "require(true, || {",
        what: "a payment no Extra Deck here makes",
    },
    Mutant {
        lane: "profile-slides",
        file: PLAN,
        from: "require(distinct(&page.chapters).len() == page.chapters.len(), || \"A chapter is cited twice.\")?;",
        to: "",
        what: "a chapter cited twice",
    },
    Mutant {
        lane: "profile-slides",
        file: EXAMPLES,
        from: "if let Some(at) = already_out.and_then(|out| place(&pool, out)) {",
        to: "if let Some(at) = None::<usize> {",
        what: "the Xyz still banished paid with again",
    },
    Mutant {
        lane: "profile-slides",
        file: EXAMPLES,
        from: "let fusion = focus.filter(held).or(",
        to: "let fusion = None.filter(held).or(",
        what: "another Fusion shown than the one the slide is about",
    },
    Mutant {
        lane: "profile-slides",
        file: EXAMPLES,
        from: "tenths == 0 && probability > 0.0",
        to: "false",
        what: "a hand that may come said never to",
    },
    Mutant {
        lane: "profile-slides",
        file: EXAMPLES,
        from: "if (total - level) % 2 != 0 {",
        to: "if false {",
        what: "a total no pair adds up to",
    },
    Mutant {
        lane: "profile-slides",
        file: EXAMPLES,
        from: "(*first..=*last).map(",
        to: "totals.iter().copied().map(",
        what: "the totals it cannot pay left out",
    },
    Mutant {
        lane: "profile-slides",
        file: SLIDES,
        from: "let corner = zone.as_ref().is_none_or(|z| z.x >= 1360.0 && z.y >= 750.0);",
        to: "let corner = true;",
        what: "a slide drawn under a camera on the left",
    },
    Mutant {
        lane: "profile-slides",
        file: SLIDES,
        from: "let copies = copies_of(self.data.deck.section(&page.zone), *id);",
        to: "let copies = copies_of(&self.data.deck.main, *id);",
        what: "a Side Deck group counted in the Main Deck",
    },
    Mutant {
        lane: "profile-slides",
        file: SLIDES,
        from: "if w > best.1 {",
        to: "if w >= best.1 {",
        what: "a pile laid out in more columns than Kotlin does",
    },
    Mutant {
        lane: "profile-slides",
        file: SLIDES,
        from: "let returns = i == 2 || i == if paid.spare.is_none() { 0 } else { 3 };",
        to: "let returns = i == 2 || i == 0;",
        what: "the wrong Xyz sent back",
    },
    Mutant {
        lane: "profile-slides",
        file: SLIDES,
        from: "trigger: if self.has_track { Anim::WITH_PREVIOUS } else { Anim::ON_CLICK }.to_string(),",
        to: "trigger: Anim::ON_CLICK.to_string(),",
        what: "a click for every piece of one step",
    },
    Mutant {
        lane: "profile-slides",
        file: SLIDES,
        from: "copies_of(ids, id) <= copies_of(pile, id)",
        to: "copies_of(pile, id) > 0",
        what: "a swap of more copies than there are",
    },
    Mutant {
        lane: "profile-slides",
        file: DETAIL,
        from: "&& b.order == a.order.wrapping_add(1);",
        to: ";",
        what: "a pair whose builds were pulled apart taken for one crossfade",
    },
    Mutant {
        lane: "profile-slides",
        file: DETAIL,
        from: "kept.map_or(last.wrapping_add(1), |(leave, _)| leave.order)",
        to: "last.wrapping_add(1)",
        what: "a close-up reframed moved to the last click",
    },
    // ---- profile-guide -------------------------------------------------------------------------------------------------
    Mutant {
        lane: "profile-guide",
        file: PLAN,
        from: "notes_hash: String::new(), deck_print: String::new(), ..chapter.clone()",
        to: "..chapter.clone()",
        what: "a chapter said to have changed when only the app's stamp on it did",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "if candidates.iter().any(|c| c.zone == Some(zone)) {",
        to: "if false {",
        what: "a card's note given to neither pile",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "if remaining.next() != Some(&zone) || remaining.next().is_some() {",
        to: "if remaining.next() != Some(&zone) {",
        what: "a reason for the Main Deck copy said of the Side Deck too",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "found.retain(|_, sources| sources.len() == 1);",
        to: "",
        what: "one of two captions for a group taken",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "if block.comparison {",
        to: "if false {",
        what: "a card beside another in the guide taken for its reason",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "(18..limit).contains(&at)",
        to: "(0..limit).contains(&at)",
        what: "a sentence of a word put on a slide",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "&& !shortened(&upto(found.start))",
        to: "",
        what: "a sentence cut at e.g.",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "[\"e.g\", \"i.e\", \"vs\"]",
        to: "[\"e.g\", \"i.e\"]",
        what: "a sentence cut at vs.",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "                && !(at > 0 && kotlin::is_letter_or_digit(all[at - 1]))\n",
        to: "",
        what: "a word that only ends like vs. taken for it",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "body: if other { String::new() } else { line(quote, 142) },",
        to: "body: line(quote, 142),",
        what: "what the guide says of three copies on a slide that shows two",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "cards.len().div_ceil(parts)",
        to: "6",
        what: "nine cards laid out as eight and one",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "<= present_report::WORDS;",
        to: "< present_report::WORDS;",
        what: "a caption that just fits kept off the slide",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "if given.iter().filter(|(other, ..)| other == key).count() == 1 {",
        to: "if true {",
        what: "a short form that means two cards",
    },
    Mutant {
        lane: "profile-guide",
        file: BRIEF,
        from: "!matches!(b, Block::Unknown(_) | Block::Visual(_))",
        to: "!matches!(b, Block::Visual(_))",
        what: "a block nobody can vouch for handed to another assistant",
    },
    Mutant {
        lane: "profile-guide",
        file: BRIEF,
        from: "if plan.list_stamp != data.list_stamp ||",
        to: "if",
        what: "a brief of a list that has changed",
    },
    // ---- profile-review ------------------------------------------------------------------------------------------------
    Mutant {
        lane: "profile-review",
        file: BRIEF,
        from: "if slide.hidden {",
        to: "if false {",
        what: "a hidden slide's notes on the speaker's sheet",
    },
    Mutant {
        lane: "profile-review",
        file: REVIEW,
        from: "!s.hidden && source.is_some()",
        to: "source.is_some()",
        what: "a card counted as told on a hidden slide",
    },
    Mutant {
        lane: "profile-review",
        file: REVIEW,
        from: ".or_else(|| get(&origin.chapter_stamps, id))",
        to: "",
        what: "a slide with no stamp of its own said to be out of date",
    },
    Mutant {
        lane: "profile-review",
        file: REVIEW,
        from: "source.copies != Some(n) || n == 0 || said != Some(n.to_string())",
        to: "source.copies != Some(n) || n == 0",
        what: "a count changed by hand not seen",
    },
    Mutant {
        lane: "profile-review",
        file: REVIEW,
        from: "*z == zone && *of == id && *note == slide.notes",
        to: "*z == zone && *of == id",
        what: "a note already rewritten still questioned",
    },
    Mutant {
        lane: "profile-review",
        file: PLAN,
        from: "\"card\" | \"group\" => &[\"Copies\", \"Deck zone\"],",
        to: "\"card\" | \"group\" => &[\"Copies\", \"Deck zone\", \"Title\"],",
        what: "a headline rewritten taken for a figure changed",
    },
    Mutant {
        lane: "profile-review",
        file: REASONS,
        from: "held.or(source.copies)",
        to: "source.copies.or(held)",
        what: "a count remembered over the list",
    },
    Mutant {
        lane: "profile-review",
        file: REASONS,
        from: "        && styles.all(|s| Some(s) == style)",
        to: "",
        what: "bold words made plain by an answer",
    },
    Mutant {
        lane: "profile-review",
        file: REASONS,
        from: "if found.next().is_some() { None } else { one }",
        to: "one",
        what: "an answer written in the first of two explanations",
    },
    Mutant {
        lane: "profile-review",
        file: CUES,
        from: "self.blocks.len() > 1 && size(self.blocks.len()) == self.count",
        to: "self.blocks.len() > 1",
        what: "cues shown one at a time that do not match the clicks, and the last lost",
    },
    Mutant {
        lane: "profile-slides",
        file: GUIDE,
        from: "|| deck.arrangement == \"AS_IS\"",
        to: "|| deck.arrangement == \"SEPARATE\"",
        what: "a deck that lies as it is told in its groups' order",
    },
    Mutant {
        lane: "profile-slides",
        file: GUIDE,
        from: "let fitted = deck.fitted.iter().filter(|id| ids.contains(id));",
        to: "let fitted = deck.fitted.iter().filter(|_| false);",
        what: "the order a group's cards were put in lost",
    },
    Mutant {
        lane: "profile-slides",
        file: GUIDE,
        from: "rposition(|it| it.id == *g)).unwrap_or(usize::MAX)",
        to: "rposition(|it| it.id == *g)).unwrap_or(0)",
        what: "cards of no group told among the first group's",
    },
    Mutant {
        lane: "profile-guide",
        file: GUIDE,
        from: "let ids = distinct(reading_order(deck, zone));",
        to: "let ids = distinct(pile.iter().copied());",
        what: "a talk that goes through its cards in another order than its spread",
    },
    Mutant {
        lane: "profile-review",
        file: REVIEW,
        from: "if n == 1 {",
        to: "if n == 0 {",
        what: "one picture said as many",
    },
];
