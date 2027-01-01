//! The meta (`AiMeta`): YGOPRODeck's tournament lists, a player's record, a list read or imported, what tops by strategy, what the
//! field interrupts with, a deck against its strategy, a deck in numbers, and a past day's format. Lists are read off the window's
//! thread, a page a second; what others typed into the site goes to the model in its envelope.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::meta::field_builder::{self, FieldCluster};
use neue_core::ai::meta::field_store::{self, FieldSnapshot};
use neue_core::ai::meta::strategy_ratios::{self, StrategyRatios};
use neue_core::ai::meta::{deck_analysis, field_legality, field_profile, field_shares, field_words};
use neue_core::ai::rules::yugipedia::ATTRIBUTION;
use neue_core::ai::tool_spec;
use neue_core::ai::web::untrusted;
use neue_core::cards::banlist_store::page_url;
use neue_core::cards::banlist_words;
use neue_core::deck::{deck_groups_codec, legality};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::{CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::prep::dates;
use neue_core::remote::player_pages::{self, PlayerCareer, TournamentPlayer, Unread};
use neue_core::remote::real_lists;
use neue_core::remote::tournament_decks::{DAY_MS, DeckFormat, TournamentDeck};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::DeckWeb;
use neue_core::ydk::ydk_codec::YdkDocument;
use neue_store::decks;

use super::banlist::cite;
use super::decks::{Dated, errors, list_on, lists_of, open, stored};
use super::outside::away;
use super::webs::share_source;
use super::{Answer, Desk, Group, Reply, past};
use crate::banlists::Banlists;
use crate::field::{self, Site};
use crate::library::{self, now};
use crate::rules;
use crate::shell::App;
use crate::tournaments::{self, RecentDecks};
use crate::webs::Webs;

/// `YgoProDeckDecks.SITE`.
const SITE: &str = "https://ygoprodeck.com";
/// Where the lists come from, for the envelope round what people typed into the site.
const SOURCE: &str = "YGOPRODeck";
/// Pages a tier that `ygopro_tournament_decks` reads; page this and up reaches further back.
const RECENT_PAGES: i32 = 4;
/// Pages a tier that the field reads.
const FIELD_PAGES: i32 = 6;
/// Below this overlap a deck is not much like the strategy it is held against.
const CLOSE_ENOUGH: f64 = 0.3;
/// `FieldBuilder.SHARE_CAVEAT`.
const SHARE_CAVEAT: &str = "These shares are of top cuts (results weighted by placement and event size), not of the whole field: a strong deck tops more often than it is played, so it looks bigger here than at the tables, and a deck many people play but few top looks smaller. Where the field's shares matter (a web's shares, the expected win rate, what to practise), ask the person what their event's field looks like, or estimate it separately.";

/// Every list fetched while the app is open, by its number, so that one named in an answer can be read or imported in the next.
type Seen = Rc<RefCell<HashMap<i32, TournamentDeck>>>;

/// The tools of the meta.
#[derive(Default)]
pub(super) struct Meta {
    seen: Seen,
}

impl Group for Meta {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let app = &mut *desk.app;
        let seen = &self.seen;
        let number = tool_spec::int(i, "deck_number");
        Some(match name {
            "analyze_deck" => analyze(app, tool_spec::string(i, "deck_id")).into(),
            "ygopro_tournament_decks" => tournament_decks(app, seen, i),
            "ygopro_deck" => match number {
                Some(number) => numbered(app, seen, number, |_, d| read_deck(&d)),
                None => Answer::fail("deck_number is needed.").into(),
            },
            "ygopro_player" => match tool_spec::string(i, "name") {
                Some(name) => player(app, name.into(), tool_spec::string(i, "archetype").map(String::from)),
                None => Answer::fail("name is needed.").into(),
            },
            "import_ygopro_deck" => match number {
                Some(number) => {
                    let i = i.clone();
                    numbered(app, seen, number, move |app, d| import(app, &i, &d).into())
                }
                None => Answer::fail("deck_number is needed.").into(),
            },
            "ygopro_field_snapshot" => field_snapshot(app, seen, i),
            "field_profile" => field_profile_of(app, seen, i),
            "past_format" => past_format(app, i),
            "field_compare" => field_compare(app, seen, i),
            _ => return None,
        })
    }
}

/// The deck a call is about, the builder's or a kept one: its name and its cards.
fn deck_of(app: &App, id: Option<&str>) -> Result<(String, Deck), Reply> {
    if open(app, id) {
        return Ok((app.builder.named(), app.builder.deck.clone()));
    }
    let id = id.unwrap_or_default();
    match stored(app, id) {
        Ok(Some(s)) => Ok((s.entry.named(), s.entry.deck)),
        Ok(None) => Err(Answer::fail(format!("No deck {id}.")).into()),
        Err(why) => Err(Reply::Threw(why)),
    }
}

fn analyze(app: &App, id: Option<&str>) -> Result<Answer, String> {
    let state = &app.builder;
    let (name, deck, groups) = if open(app, id) {
        (state.named(), state.deck.clone(), state.groups.groups.clone())
    } else {
        let id = id.unwrap_or_default();
        let Some(s) = stored(app, id)? else { return Ok(Answer::fail(format!("No deck {id}."))) };
        (s.entry.named(), s.entry.deck, deck_groups_codec::read(s.extended.as_ref()).groups)
    };
    // With no pool nothing of it can be told, and each card would be a problem (B1014).
    if let Some(waits) = state.unjudged_of(&deck) {
        return Ok(Answer::fail(format!(
            "\u{201c}{name}\u{201d} is not checked yet: {waits}. Try again once the cards are here."
        )));
    }
    let find = |id: CardId| state.cards.by_id(id);
    let said = deck_analysis::describe(&deck, &find, state.format, &groups, Some(&state.rules()), &state.today);
    Ok(Answer::ok(format!("\u{201c}{name}\u{201d}\n{said}"), format!("Analysed \u{201c}{name}\u{201d}")))
}

/// Genesys is played on the TCG's region, so it is asked for by name.
fn format_of(app: &App, word: Option<&str>) -> DeckFormat {
    match word.map(|w| kotlin::lowercase(kotlin::trim(w))).as_deref() {
        Some("ocg") => DeckFormat::Ocg,
        Some("genesys") => DeckFormat::Genesys,
        Some("tcg") => DeckFormat::Tcg,
        _ if app.builder.rules().genesys_cap.is_some() => DeckFormat::Genesys,
        _ if app.builder.format == Format::Ocg => DeckFormat::Ocg,
        _ => DeckFormat::Tcg,
    }
}

/// Today where the app is, since 1970.
fn today(app: &App) -> i64 {
    let at = now();
    at.saturating_add((app.zone)(at)).div_euclid(DAY_MS)
}

// ---- a past day ----------------------------------------------------------------------------------------------------

/// A past format: the day the window ends, and the list in force then in the lists' region; none for Genesys, which has none.
struct AsOf {
    day: String,
    list: Option<(Format, Dated)>,
}

/// The day asked for and its region's list, then `then`; none when no day was asked for.
fn as_of(
    app: &mut App,
    i: &Object,
    format: DeckFormat,
    then: impl FnOnce(&mut App, Result<Option<AsOf>, String>) -> Reply + 'static,
) -> Reply {
    let Some(day) = tool_spec::string(i, "as_of").map(|d| kotlin::trim(d).to_string()) else {
        return then(app, Ok(None));
    };
    if !legality::is_date(&day) {
        return then(app, Err(format!("as_of is a day, yyyy-MM-dd (it was \u{201c}{day}\u{201d}).")));
    }
    if day > dates::iso(today(app)) {
        let day = legality::readable(&day);
        return then(app, Err(format!("as_of is {day}, after today: there are no results from then yet.")));
    }
    let Some(region) = field_legality::format_of(format) else {
        return then(app, Ok(Some(AsOf { day, list: None })));
    };
    let on = day.clone();
    // Whoever asks may reach outside, or the call was refused.
    list_on(app, region, &on, false, move |app, dated| {
        then(app, dated.map(|dated| Some(AsOf { day, list: Some((region, dated)) })))
    })
}

/// The lists of `at`'s day kept, and what was left out and the list it was judged by, in words.
fn judged(cards: &CardIndex, all: Vec<TournamentDeck>, at: &AsOf) -> (Vec<TournamentDeck>, String) {
    let Some((region, dated)) = &at.list else {
        let none = "Genesys has no Forbidden & Limited list, so the lists are read for the window alone.";
        return (all, none.into());
    };
    let (kept, mut words) = past::as_of(&all, cards, *region, &at.day, &dated.list);
    let list = &dated.list.list;
    words.push(format!(
        "Legal as of {}: the {} ({}) and the cards released in the {} by then. {}",
        legality::readable(&at.day),
        list.title,
        banlist_words::span(list),
        legality::word(*region),
        cite(list)
    ));
    let unmatched = dated.list.unmatched.len();
    if unmatched > 0 {
        let (name, was) = if unmatched == 1 { ("name", "it was") } else { ("names", "they were") };
        words.push(format!(
            "({unmatched} {name} on that list matched no card in the app's pool, so {was} not checked; banlist names them.)"
        ));
    }
    words.extend(dated.note.clone());
    (kept, words.join("\n"))
}

/// What reads the part of a past window that was cut: an earlier day.
fn earlier(read: &RecentDecks, otherwise: &str) -> String {
    match read.earlier().filter(|_| read.as_of.is_some()) {
        Some(day) => format!("ask again with as_of {day} to read the days before"),
        None => otherwise.into(),
    }
}

// ---- lists ---------------------------------------------------------------------------------------------------------

fn line(d: &TournamentDeck) -> String {
    let when = d.date.clone().unwrap_or_else(|| match d.days_ago {
        0 => "today".into(),
        999.. => "date unknown".into(),
        n => format!("{n}d ago"),
    });
    format!(
        "#{} | {} | {} of {} at {} | {} | {} | {when}",
        d.number,
        d.name,
        d.placement,
        players(d),
        d.event,
        d.pilot.as_deref().unwrap_or("pilot unknown"),
        kotlin::lowercase(d.format.name())
    )
}

fn players(d: &TournamentDeck) -> String {
    d.players.map_or_else(|| "?".into(), |n| n.to_string())
}

fn remember(seen: &Seen, all: &[TournamentDeck]) {
    seen.borrow_mut().extend(all.iter().map(|d| (d.number, d.clone())));
}

/// How `ygopro_tournament_decks` is asked.
struct Lists {
    tier: i32,
    format: DeckFormat,
    /// The days asked for, when they were.
    days: Option<i32>,
    archetype: Option<String>,
    event: Option<String>,
    pilot: Option<String>,
    page: i32,
}

impl Lists {
    fn window(&self) -> i32 {
        self.days.unwrap_or(60).clamp(1, 365)
    }
}

fn tournament_decks(app: &mut App, seen: &Seen, i: &Object) -> Reply {
    let small = |key: &str| tool_spec::string(i, key).map(kotlin::lowercase);
    let asked = Lists {
        tier: tool_spec::int(i, "tier").unwrap_or(2).clamp(1, 4),
        format: format_of(app, tool_spec::string(i, "format")),
        days: tool_spec::int(i, "days"),
        archetype: small("archetype"),
        event: small("event"),
        pilot: tool_spec::string(i, "player").map(String::from),
        page: tool_spec::int(i, "page").unwrap_or(0),
    };
    let seen = seen.clone();
    as_of(app, i, asked.format, move |app, at| {
        let at = match at {
            Ok(at) => at,
            Err(why) => return Answer::fail(why).into(),
        };
        let site = field::site(app);
        let (tier, days, format, page) = (asked.tier, asked.window(), asked.format, asked.page);
        let (given, day) = (asked.days.is_some(), at.as_ref().map(|at| at.day.clone()));
        // A past format is a window ending on its day, found by searching back; page does not apply to it.
        let paged = page > 0 && at.is_none();
        let reads = move |_: &super::outside::Reader<'_>| {
            if !paged {
                let asking = (tier, days, Some(format), RECENT_PAGES);
                let one = |t, p| site.page(t, p);
                return Ok(tournaments::recent_as_of(asking, day.as_deref(), site.now(), one));
            }
            let mut decks = Vec::new();
            for t in tier..=4 {
                decks.extend(site.page(t, page).map_err(|why| {
                    format!("Could not read YGOPRODeck's tournament decks (tier {t}, page {page}). {why}")
                })?);
            }
            decks.retain(|d| d.format == format && (!given || d.days_ago <= days));
            Ok(RecentDecks::default().sorted(decks))
        };
        away(app, "tournament lists", reads, move |app, read: Result<RecentDecks, String>| match read {
            Ok(read) => lists_said(app, &seen, &asked, at.as_ref(), read, paged).into(),
            Err(why) => Answer::fail(why).into(),
        })
    })
}

fn lists_said(app: &App, seen: &Seen, asked: &Lists, at: Option<&AsOf>, mut read: RecentDecks, paged: bool) -> Answer {
    let (days, format) = (asked.window(), asked.format.name());
    let all = std::mem::take(&mut read.decks);
    let nothing = all.is_empty();
    // As of a day, only the lists legal then: that day's list and the cards out by then.
    let (decks, legal) = match at {
        Some(at) => judged(&app.builder.cards, all, at),
        None => (all, String::new()),
    };
    // The window said is the one really read: every tier cut to the same date when one stopped short.
    let window = if paged && asked.days.is_none() {
        format!("page {} of each tier, any age", asked.page)
    } else {
        let page = if paged { format!(", page {}", asked.page) } else { String::new() };
        format!("{}{page}", read.window_words(days))
    };
    remember(seen, &decks);
    let fits = |d: &&TournamentDeck| {
        asked.archetype.as_ref().is_none_or(|a| kotlin::lowercase(&d.name).contains(a))
            && asked.event.as_ref().is_none_or(|e| kotlin::lowercase(&d.event).contains(e))
            && asked.pilot.as_ref().is_none_or(|p| player_pages::names(p, d.pilot.as_deref()))
    };
    let mut shown: Vec<&TournamentDeck> = decks.iter().filter(fits).collect();
    let day = today(app);
    shown.sort_by_key(|d| tournaments::age_of(d, day));
    let further = earlier(&read, &format!("ask again with page {RECENT_PAGES} and up to read further back"));
    let cut = read.cut_words(days, &further) + &read.ends_words() + &real_lists::left_words(&read.left);
    let ignored = if asked.page > 0 && at.is_some() {
        " (page is not used with as_of: an earlier as_of reads further back.)"
    } else {
        ""
    };
    let on_a_line = |words: &str| if words.is_empty() { String::new() } else { format!("\n{words}") };
    let problems = read.problems.join("; ");
    if shown.is_empty() {
        let why = if problems.is_empty() { String::new() } else { format!(" YGOPRODeck: {problems}.") };
        if !problems.is_empty() && nothing {
            return Answer::fail(format!("Could not read YGOPRODeck's tournament decks.{why}"));
        }
        let whole = asked
            .pilot
            .as_ref()
            .map(|p| format!(" These are only the recent pages; ygopro_player reads {p}'s whole record."));
        return Answer::ok(
            format!(
                "No {format} tournament decks match (tier {}+, {window}).{why}{cut}{ignored}{}{}",
                asked.tier,
                on_a_line(&legal),
                whole.unwrap_or_default()
            ),
            "No matching tournament decks",
        );
    }
    let n = shown.len();
    let lines: Vec<String> = shown.iter().take(60).map(|d| line(d)).collect();
    let more = if n > 60 {
        format!("\n({} more not shown: narrow with archetype, event or days.)", n - 60)
    } else {
        String::new()
    };
    let failed = if problems.is_empty() { String::new() } else { format!("\n(Some pages failed: {problems})") };
    let short = if cut.is_empty() { String::new() } else { format!("\n({})", kotlin::trim(&cut)) };
    Answer::ok(
        format!(
            "{n} {format} tournament decks, tier {} and up, {window} (YGOPRODeck):\n{}{more}{}{failed}{short}{ignored}",
            asked.tier,
            untrusted::wrap(SOURCE, &lines.join("\n")),
            on_a_line(&legal)
        ),
        format!("Read {n} tournament decks from YGOPRODeck{}", as_of_words(at)),
    )
}

fn as_of_words(at: Option<&AsOf>) -> String {
    at.map(|at| format!(" as of {}", legality::readable(&at.day))).unwrap_or_default()
}

/// A list by its number, one read before or its own page on the site; then `then`.
fn numbered(
    app: &mut App,
    seen: &Seen,
    number: i32,
    then: impl FnOnce(&mut App, TournamentDeck) -> Reply + 'static,
) -> Reply {
    let known = seen.borrow().get(&number).cloned();
    if let Some(d) = known {
        return then(app, d);
    }
    let (site, seen) = (field::site(app), seen.clone());
    let reads = move |_: &super::outside::Reader<'_>| {
        let read = |page: &str| player_pages::read_deck(page, "", number).map_err(|why| unread(&why));
        let read = site.read(&format!("{SITE}/deck/{number}"), read)?;
        read.ok_or_else(|| format!("YGOPRODeck has no list numbered {number}."))
    };
    away(app, "a list", reads, move |app, read: Result<TournamentDeck, String>| match read {
        Ok(d) => {
            remember(&seen, std::slice::from_ref(&d));
            then(app, d)
        }
        Err(why) => Answer::fail(format!("Could not read deck #{number}. {why}")).into(),
    })
}

/// `Unreachable.of(SITE, …)` of a page that was reached and not read.
fn unread(why: &Unread) -> String {
    let (kind, own) = match why {
        Unread::Layout(_) => ("LayoutChanged", true),
        Unread::Number(_) => ("NumberFormatException", false),
    };
    let fault = neue_core::ai::wire::unreachable::Fault {
        kind: Some(kind.into()),
        message: Some(why.message()),
        illegal_state: own,
        cause: None,
    };
    neue_core::ai::wire::unreachable::of(SITE, &fault)
}

fn read_deck(d: &TournamentDeck) -> Reply {
    // Filled in on the window, where the pool is.
    let d = d.clone();
    Reply::Waits(Box::new(move |app| {
        let cards = &app.builder.cards;
        let section = |ids: &[CardId]| {
            let mut counts: Vec<(CardId, usize)> = Vec::new();
            for id in ids {
                match counts.iter_mut().find(|(have, _)| have == id) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((*id, 1)),
                }
            }
            let name = |id: CardId| cards.by_id(id).map_or_else(|| format!("card {}", id.0), |c| c.name.clone());
            counts.into_iter().map(|(id, n)| format!("{n} {}", name(id))).collect::<Vec<_>>().join("\n")
        };
        let Deck { main, extra, side } = &d.deck;
        let said = format!(
            "{}\nPilot: {} \u{b7} {}\n\nMain ({}):\n{}\n\nExtra ({}):\n{}\n\nSide ({}):\n{}",
            line(&d),
            d.pilot.as_deref().unwrap_or("unknown"),
            d.url,
            main.len(),
            section(main),
            extra.len(),
            section(extra),
            side.len(),
            section(side)
        );
        let said = untrusted::wrap(&format!("{SOURCE} deck #{}", d.number), &said);
        std::task::Poll::Ready(Answer::ok(said, format!("Read #{}, {}", d.number, d.name)).into())
    }))
}

/// What the notes of a deck that came whole from the site begin with.
pub(crate) const FROM: &str = "From YGOPRODeck:";

fn import(app: &mut App, i: &Object, d: &TournamentDeck) -> Result<Answer, String> {
    let name = tool_spec::string(i, "name").map(String::from);
    let name = name.unwrap_or_else(|| format!("{} ({}, {})", d.name, d.placement, d.event));
    let when = d.date.as_ref().map(|date| format!(" ({date})")).unwrap_or_default();
    let notes = format!(
        "{FROM} {} \u{2014} {} of {} at {}{when}, piloted by {}.",
        d.url,
        d.placement,
        players(d),
        d.event,
        d.pilot.as_deref().unwrap_or("?")
    );
    // What people typed into the site is outside text in the answer; the notes kept with the deck stay plain.
    let said = untrusted::wrap(&format!("{SOURCE} deck #{}", d.number), &format!("\u{201c}{name}\u{201d}\n{notes}"));
    if let Some(web) = tool_spec::string(i, "web_id") {
        let document = YdkDocument { deck: d.deck.clone(), ..YdkDocument::default() };
        let into = app.with(|webs: &mut Webs, _| webs.library().by_id(Some(web)).map(DeckWeb::named));
        let Some(into) = into else { return Ok(Answer::fail(format!("No web {web}."))) };
        let id = app.with(|webs: &mut Webs, app| -> Result<String, String> {
            let id = webs.add(app, web, &name, &document, &notes)?;
            if let Some(share) = tool_spec::int(i, "share") {
                webs.share_from(app, web, &id, Some(share), share_source(i));
            }
            Ok(id)
        })?;
        library::begins(app, &id);
        library::reread(app);
        return Ok(Answer::ok(
            format!("Added it to \u{201c}{into}\u{201d} as deck {id}:\n{said}"),
            format!("Imported #{} into \u{201c}{into}\u{201d}", d.number),
        ));
    }
    let id = library::new_id();
    let library = app.library.as_deref().ok_or("there is no library to keep it in")?;
    decks::save(library, &id, &name, &d.deck, None, &notes, now()).map_err(|why| format!("{why}"))?;
    library::begins(app, &id);
    library::reread(app);
    Ok(Answer::ok(
        format!("Saved it to the library as deck {id}:\n{said}"),
        format!("Imported #{} to the library", d.number),
    ))
}

// ---- a player ------------------------------------------------------------------------------------------------------

/// `players(query)`: the players the site's search finds. When only one matches, the site sends on to that player's own page,
/// so a page that is a player's is that player.
fn players_called(site: &Site, query: &str) -> Result<Vec<TournamentPlayer>, String> {
    let words = player_pages::player_path(query);
    let words = words.rsplit('/').next().unwrap_or_default().to_string();
    site.read(&format!("{SITE}/tournaments/player-search/?search={words}"), |body| players_on(site, body))
}

/// The players a page of the site's search names.
fn players_on(site: &Site, body: &str) -> Result<Vec<TournamentPlayer>, String> {
    let found = player_pages::search(body);
    if !found.is_empty() {
        return Ok(found);
    }
    let career = player_pages::career(body).filter(|c| !c.results.is_empty());
    if let Some(PlayerCareer { name, country, results, .. }) = career {
        let path = player_pages::player_path(&name);
        site.also(&format!("{SITE}{path}"), body);
        let last_seen = results.into_iter().next().map(|r| r.date).unwrap_or_default();
        return Ok(vec![TournamentPlayer { name, country, last_seen, path }]);
    }
    if player_pages::no_matches(body) || player_pages::not_found(body, "") {
        return Ok(Vec::new());
    }
    Err(unread(&Unread::Layout("player search")))
}

/// Each path once.
fn paths<'a>(all: impl Iterator<Item = &'a TournamentPlayer>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for p in all {
        if !out.contains(&p.path.as_str()) {
            out.push(&p.path);
        }
    }
    out
}

fn player(app: &mut App, name: String, archetype: Option<String>) -> Reply {
    let site = field::site(app);
    let reads = move |_: &super::outside::Reader<'_>| {
        let found = match players_called(&site, &name) {
            Ok(found) => found,
            Err(why) => return Answer::fail(format!("Could not search YGOPRODeck's players. {why}")),
        };
        if found.is_empty() {
            return Answer::ok(
                format!(
                    "YGOPRODeck has no tournament player named like \u{201c}{name}\u{201d}. Try part of the name, or another spelling."
                ),
                format!("No player \u{201c}{name}\u{201d}"),
            );
        }
        let whole = player_pages::fold(&name);
        let path = match paths(found.iter()).as_slice() {
            [only] => Some(*only),
            _ => match paths(found.iter().filter(|p| player_pages::fold(&p.name) == whole)).as_slice() {
                [only] => Some(*only),
                _ => None,
            },
        };
        let Some(path) = path else { return which(&name, &found) };
        let career = site.read(&format!("{SITE}{path}"), |body| {
            let read = player_pages::read_career(body, "").map_err(|why| unread(&why))?;
            Ok(read.filter(|c| !c.results.is_empty()))
        });
        match career {
            Err(why) => Answer::fail(format!("Could not read the player's page. {why}")),
            Ok(None) => Answer::ok(
                format!("YGOPRODeck lists no results for \u{201c}{name}\u{201d}."),
                format!("No results for \u{201c}{name}\u{201d}"),
            ),
            Ok(Some(career)) => record(&career, path, archetype.as_deref()),
        }
    };
    away(app, "a player", reads, |_, answer: Answer| answer.into())
}

fn which(name: &str, found: &[TournamentPlayer]) -> Answer {
    let n = found.len();
    let most = if n >= 25 {
        " (the site shows at most 25 matches, so the one meant may not be among these \u{2014} use more of the name)"
    } else {
        ""
    };
    let one = |p: &TournamentPlayer| {
        let from = p.country.as_ref().map(|c| format!(" ({c})")).unwrap_or_default();
        format!("- {}{from}, last top {}", p.name, p.last_seen)
    };
    let lines: Vec<String> = found.iter().take(30).map(one).collect();
    Answer::ok(
        format!(
            "{n} players on YGOPRODeck match \u{201c}{name}\u{201d}; ask again with one full name{most}:\n{}",
            untrusted::wrap(&format!("{SOURCE} player search"), &lines.join("\n"))
        ),
        format!("{n} players match \u{201c}{name}\u{201d}"),
    )
}

/// A player's results, newest first. Their name, events and decks are what people typed into the site.
fn record(career: &PlayerCareer, path: &str, archetype: Option<&str>) -> Answer {
    let played =
        |archetypes: &[String]| archetype.is_none_or(|a| archetypes.iter().any(|b| player_pages::names(a, Some(b))));
    let results: Vec<_> = career.results.iter().filter(|r| played(&r.archetypes)).collect();
    let from = career.country.as_ref().map(|c| format!(" ({c})")).unwrap_or_default();
    let tally = if career.tally.is_empty() { String::new() } else { format!(" \u{2014} {}", career.tally.join("; ")) };
    let with = archetype.map(|a| format!(" with {a}")).unwrap_or_default();
    let n = results.len();
    let mut said = format!("{}{from} on YGOPRODeck{tally}. {n} results{with}, newest first:\n", career.name);
    for r in results.iter().take(60) {
        let decks = r.archetypes.join(" / ");
        let decks = if decks.is_empty() { "?" } else { &decks };
        let list = r.deck_number.map_or_else(|| "no list published".into(), |n| format!("list #{n}"));
        said += &format!("{} | {} | {} | {decks} | {list}\n", r.date, r.placement, r.event);
    }
    let page = player_pages::absolute(path);
    Answer::ok(
        format!("{}\nRead a list with ygopro_deck and its number. Source: {page}", untrusted::wrap(&page, &said)),
        format!("Read {}'s {n} results", career.name),
    )
}

// ---- the field -----------------------------------------------------------------------------------------------------

/// The field as the snapshot, the profile and the comparison read it.
struct FieldRead {
    decks: Vec<TournamentDeck>,
    format: DeckFormat,
    at: Option<AsOf>,
    window: String,
    cut: String,
    dropped: String,
    problems: Vec<String>,
    /// By placement and size alone, as before the budget.
    by_results: bool,
}

/// `FieldShares.weigher(decks, weighting)`.
fn weigher(decks: &[TournamentDeck], by_results: bool) -> Box<dyn Fn(&TournamentDeck) -> f64> {
    if by_results { Box::new(TournamentDeck::weight) } else { Box::new(field_shares::budget(decks)) }
}

fn weighting(by_results: bool) -> String {
    let words = if by_results { field_shares::RESULTS_WORDS } else { field_shares::BUDGET_WORDS };
    format!("Weighting: {words}.")
}

/// Why there is no field: said plainly where there are no results in the window or none legal, else a failure.
enum NoField {
    None(String),
    Failed(String),
}

impl From<NoField> for Reply {
    fn from(why: NoField) -> Reply {
        match why {
            NoField::None(why) => Answer::ok(why, "No field to read").into(),
            NoField::Failed(why) => Answer::fail(why).into(),
        }
    }
}

/// The field a call asks for, then `then`: a past day read before comes from its kept copy, the same lists again.
fn read_field(
    app: &mut App,
    seen: &Seen,
    i: &Object,
    then: impl FnOnce(&mut App, FieldRead) -> Reply + 'static,
) -> Reply {
    let tier = tool_spec::int(i, "tier").unwrap_or(2).clamp(1, 4);
    let format = format_of(app, tool_spec::string(i, "format"));
    let days = tool_spec::int(i, "days").unwrap_or(45).clamp(7, 365);
    let weighting = tool_spec::string(i, "weighting").map(|w| kotlin::lowercase(kotlin::trim(w)));
    let by_results = weighting.as_deref() == Some("results");
    let seen = seen.clone();
    as_of(app, i, format, move |app, at| {
        let at = match at {
            Ok(at) => at,
            Err(why) => return NoField::Failed(why).into(),
        };
        if let Some(day) = at.as_ref().map(|at| at.day.clone()) {
            let key = field_store::pick(&field::archived(app), &day, format.name(), Some(tier), Some(days));
            let key = key.filter(|k| k.day == day && k.tier == tier && k.days == days);
            let kept = key.and_then(|key| field::archived_as(app, &key)).map(|s| s.decks());
            if let (Some(kept), Some(of)) = (kept.filter(|k| !k.is_empty()), &at) {
                let (decks, dropped) = judged(&app.builder.cards, kept, of);
                if decks.is_empty() {
                    let list = the_list(at.as_ref(), "that day's list");
                    return NoField::None(format!(
                        "Every {} list kept for that day is illegal under {list}. {dropped}",
                        format.name()
                    ))
                    .into();
                }
                let window = format!("{days} days to {}, from the copy kept on this device", legality::readable(&day));
                let (cut, problems) = (String::new(), Vec::new());
                return then(app, FieldRead { decks, format, at, window, cut, dropped, problems, by_results });
            }
        }
        let (site, day) = (field::site(app), at.as_ref().map(|at| at.day.clone()));
        let reads = move |_: &super::outside::Reader<'_>| {
            let one = |t, p| site.page(t, p);
            tournaments::recent_as_of((tier, days, Some(format), FIELD_PAGES), day.as_deref(), site.now(), one)
        };
        away(app, "the field", reads, move |app, read: RecentDecks| {
            remember(&seen, &read.decks);
            match kept_field(app, (tier, days, format), at, read) {
                Ok(field) => then(app, FieldRead { by_results, ..field }),
                Err(why) => why.into(),
            }
        })
    })
}

fn the_list(at: Option<&AsOf>, otherwise: &str) -> String {
    let list = at.and_then(|at| at.list.as_ref());
    list.map_or_else(|| otherwise.into(), |(_, dated)| format!("the {}", dated.list.list.title))
}

/// Lists just read: judged, and kept on this device by their day, every one of them; today's as the field too.
fn kept_field(
    app: &mut App,
    (tier, days, format): (i32, i32, DeckFormat),
    at: Option<AsOf>,
    mut read: RecentDecks,
) -> Result<FieldRead, NoField> {
    let all = std::mem::take(&mut read.decks);
    let window = read.window_words(days);
    let further = earlier(&read, "a shorter days window reads all of it");
    let cut = read.cut_words(days, &further) + &read.ends_words() + &real_lists::left_words(&read.left);
    let name = format.name();
    if all.is_empty() {
        return Err(if read.problems.is_empty() {
            NoField::None(format!("No {name} results at tier {tier}+ in the {window}.{cut}"))
        } else {
            let why = read.problems.join("; ");
            NoField::Failed(format!("Could not read YGOPRODeck's tournament decks: {why}"))
        });
    }
    let cards = &app.builder.cards;
    let (decks, dropped) = match (&at, field_legality::format_of(format)) {
        (Some(at), _) => judged(cards, all.clone(), at),
        (None, Some(region)) => past::today(&all, cards, region),
        (None, None) => (all.clone(), String::new()),
    };
    let snapshot = |decks: &[TournamentDeck]| {
        let as_of = at.as_ref().map(|at| at.day.clone());
        FieldSnapshot { as_of, ..FieldSnapshot::of(now(), format, tier, days, decks) }
    };
    if at.is_none() && !decks.is_empty() {
        field::keep(app, snapshot(&decks), &all);
    } else {
        field::archive(app, &snapshot(&all));
    }
    if decks.is_empty() {
        let list = the_list(at.as_ref(), "today's list");
        return Err(NoField::None(format!(
            "Every {name} list read at tier {tier}+ in the {window} is illegal under {list}. {dropped}"
        )));
    }
    Ok(FieldRead { decks, format, at, window, cut, dropped, problems: read.problems, by_results: false })
}

fn named(cards: &CardIndex, id: CardId, otherwise: &str) -> String {
    cards.by_id(id).map_or_else(|| format!("{otherwise}{}", id.0), |c| c.name.clone())
}

/// `toInt()` of a share or a change already rounded.
fn whole(x: f64) -> i64 {
    kotlin::round_to_long(x.round_ties_even())
}

/// `FieldWords.pct`.
fn percent(x: f64) -> String {
    format!("{}%", whole(x * 100.0))
}

fn strategies(clusters: &[FieldCluster], read: &FieldRead, cards: &CardIndex) -> String {
    let presence = field_shares::presence(clusters, &*weigher(&read.decks, read.by_results));
    let mut said = String::new();
    for (n, c) in clusters.iter().enumerate() {
        if n > 0 {
            said += "\n";
        }
        let converts = presence.iter().rfind(|p| p.name == c.name).map(|p| {
            let by = kotlin::double_to_string((p.conversion() * 10.0).round_ties_even() / 10.0);
            format!(", {} of the lists, converts \u{d7}{by}", percent(p.presence))
        });
        let r = &c.representative;
        said += &format!(
            "{}. {} \u{2014} {}% ({} lists{}). Representative: #{} ({}, {} at {}).\n",
            n + 1,
            c.name,
            c.share,
            c.decks.len(),
            converts.unwrap_or_default(),
            r.number,
            r.name,
            r.placement,
            r.event
        );
        let best = |d: &TournamentDeck| format!("{} of {} at {}", d.placement, players(d), d.event);
        let mut first: Vec<&TournamentDeck> = c.decks.iter().collect();
        first.sort_by(|a, b| b.weight().total_cmp(&a.weight()));
        said += &format!("   Best: {}\n", first.into_iter().take(3).map(best).collect::<Vec<_>>().join("; "));
        if !c.core.is_empty() {
            let core: Vec<String> = c.core.iter().take(10).map(|id| named(cards, *id, "")).collect();
            said += &format!("   Core: {}\n", core.join(", "));
        }
    }
    said
}

fn field_snapshot(app: &mut App, seen: &Seen, i: &Object) -> Reply {
    let top = tool_spec::int(i, "top").unwrap_or(12).clamp(3, 30);
    let top = usize::try_from(top).unwrap_or(3);
    let trend = tool_spec::bool(i, "trend") == Some(true);
    let tier = tool_spec::int(i, "tier").unwrap_or(2).clamp(1, 4);
    let days = tool_spec::int(i, "days").unwrap_or(45).clamp(7, 365);
    let before = dates::iso(today(app) - i64::from(days));
    let remembered = seen.clone();
    read_field(app, seen, i, move |app, read| {
        let region = field_legality::format_of(read.format);
        let lists = region.and_then(|r| app.held::<Banlists>()?.of(r)).and_then(|lists| lists.history.clone());
        let lists: Vec<String> = lists.map(|h| h.lists().iter().map(|l| l.start.clone()).collect()).unwrap_or_default();
        // What a list named in the older window may play is not known until it is read: the whole pool goes with it.
        let cards = if trend {
            CardIndex::build(app.builder.cards.cards().to_vec())
        } else {
            field::of_pool(&app.builder.cards, read.decks.iter().flat_map(|d| field::codes(&d.deck)))
        };
        let site = field::site(app);
        let reads = move |_: &super::outside::Reader<'_>| {
            let weigh = weigher(&read.decks, read.by_results);
            let clusters = field_builder::build(&read.decks, top, &|id| cards.by_id(id), &*weigh);
            let mut said = format!(
                "What topped in {} from {} tournament decks ({}, YGOPRODeck), by strategy; share is of top cuts.\n{}\n",
                read.format.name(),
                read.decks.len(),
                read.window,
                weighting(read.by_results)
            );
            if !read.dropped.is_empty() {
                said += &format!("{}\n", read.dropped);
            }
            let table = strategies(&clusters, &read, &cards);
            let covered = clusters.iter().map(|c| c.share).fold(0, i32::wrapping_add);
            said += &format!(
                "{SHARE_CAVEAT}\n{}\n\nThese {} strategies are {covered}% of the weighted top cuts.",
                untrusted::wrap(&format!("{SOURCE} field"), &table),
                clusters.len()
            );
            if !read.problems.is_empty() {
                said += &format!(" (Some pages failed: {}.)", read.problems.join("; "));
            }
            said += &read.cut;
            let mut older = Vec::new();
            if trend {
                let words = trend_words(&site, &read, &cards, (tier, days, &before), (top, &lists), &mut older);
                said += &format!("\n\n{words}");
            }
            let first: Vec<String> = clusters.iter().take(3).map(|c| format!("{} {}%", c.name, c.share)).collect();
            let summary = format!(
                "Read what topped in {}{}: {} of top cuts",
                read.format.name(),
                as_of_words(read.at.as_ref()),
                first.join(", ")
            );
            (Answer::ok(said, summary), older)
        };
        away(app, "strategies", reads, move |_, (answer, older): (Answer, Vec<TournamentDeck>)| {
            remember(&remembered, &older);
            answer.into()
        })
    })
}

/// The trend: the window before this one read as of its first day and clustered with it, each strategy's share of the lists in
/// each with the change's 95 % range, and the banlists that started between them.
fn trend_words(
    site: &Site,
    read: &FieldRead,
    cards: &CardIndex,
    (tier, days, before): (i32, i32, &str),
    (top, lists): (usize, &[String]),
    older: &mut Vec<TournamentDeck>,
) -> String {
    if read.at.is_some() {
        return "(No trend as of a past day: ask without as_of.)".into();
    }
    let asking = (tier, days, Some(read.format), FIELD_PAGES);
    *older = tournaments::recent_as_of(asking, Some(before), site.now(), |t, p| site.page(t, p)).decks;
    if older.is_empty() {
        return format!("Trend: no results in the {days} days before this window to compare with.");
    }
    let trend = field_shares::trend(older, &read.decks, &|id| cards.by_id(id), top, lists);
    let row = |r: &field_shares::TrendRow| {
        let ((low, high), change) = (r.range(), r.moved_by());
        format!(
            "- {}: {} \u{2192} {} of the lists ({}{} points, 95% {} to {}){}",
            r.name,
            percent(r.was()),
            percent(r.now()),
            if change >= 0.0 { "+" } else { "\u{2212}" },
            whole(change).abs(),
            whole(low),
            whole(high),
            if r.moved() { "" } else { ", within noise" }
        )
    };
    let rows = trend.rows.iter().map(row).collect::<Vec<_>>().join("\n");
    let between: Vec<String> = trend.banlists.iter().map(|day| legality::readable(day)).collect();
    let between = if between.is_empty() {
        String::new()
    } else {
        format!("\nBanlists that started between them: {}.", between.join(", "))
    };
    format!(
        "Trend: the {days} days before ({} lists, legality not re-read for then) against this window ({} lists), each strategy's share of the lists \u{2014} counted, never explained:\n{}{between}",
        older.len(),
        read.decks.len(),
        untrusted::wrap(&format!("{SOURCE} field"), &rows)
    )
}

fn field_profile_of(app: &mut App, seen: &Seen, i: &Object) -> Reply {
    let top = usize::try_from(tool_spec::int(i, "top").unwrap_or(8).clamp(3, 30)).unwrap_or(3);
    read_field(app, seen, i, move |app, read| {
        let cards = field::of_pool(&app.builder.cards, read.decks.iter().flat_map(|d| field::codes(&d.deck)));
        let reads = move |_: &super::outside::Reader<'_>| {
            let weigh = weigher(&read.decks, read.by_results);
            let find = |id: CardId| cards.by_id(id);
            let clusters = field_builder::build(&read.decks, top, &find, &*weigh);
            let profile = field_profile::of(&clusters, &find, &*weigh);
            let words = field_words::profile(&profile, &|id| named(&cards, id, "#"), SHOWN);
            let dropped = if read.dropped.is_empty() { String::new() } else { format!("{}\n", read.dropped) };
            Answer::ok(
                format!(
                    "From {} {} tournament decks ({}, YGOPRODeck). {}\n{dropped}{SHARE_CAVEAT}\n{}{}",
                    read.decks.len(),
                    read.format.name(),
                    read.window,
                    weighting(read.by_results),
                    untrusted::wrap(&format!("{SOURCE} field"), &words),
                    read.cut
                ),
                format!(
                    "Read the field's interaction: at least one {} going first, {} going second",
                    percent(profile.field.one5),
                    percent(profile.field.one6)
                ),
            )
        };
        away(app, "the field's interaction", reads, |_, answer: Answer| answer.into())
    })
}

/// `FieldWords.profile`'s own.
const SHOWN: usize = 6;

fn field_compare(app: &mut App, seen: &Seen, i: &Object) -> Reply {
    let (name, deck) = match deck_of(app, tool_spec::string(i, "deck_id")) {
        Ok(found) => found,
        Err(why) => return why,
    };
    if deck.main.is_empty() {
        return Answer::fail(format!("\u{201c}{name}\u{201d} has no Main Deck to compare.")).into();
    }
    let asked = tool_spec::string(i, "strategy").map(|s| kotlin::trim(s).to_string());
    read_field(app, seen, i, move |app, read| {
        let ids = read.decks.iter().flat_map(|d| field::codes(&d.deck)).chain(field::codes(&deck));
        let cards = field::of_pool(&app.builder.cards, ids);
        let reads = move |_: &super::outside::Reader<'_>| {
            let weigh = weigher(&read.decks, read.by_results);
            let find = |id: CardId| cards.by_id(id);
            let clusters = field_builder::build(&read.decks, 30, &find, &*weigh);
            let (cluster, alike) = if let Some(asked) = &asked {
                let same = clusters.iter().find(|c| kotlin::equals_ignore_case(&c.name, asked));
                let like = || clusters.iter().find(|c| kotlin::contains_ignore_case(&c.name, asked));
                let Some(cluster) = same.or_else(like) else {
                    let names: Vec<&str> = clusters.iter().map(|c| c.name.as_str()).collect();
                    let no = format!("No strategy called \u{201c}{asked}\u{201d} in this field");
                    let said = format!("{no}. They are:\n{}", untrusted::wrap("YGOPRODeck field", &names.join(", ")));
                    return Answer { is_error: true, ..Answer::ok(said, no) };
                };
                (cluster, None)
            } else {
                match strategy_ratios::closest(&clusters, &deck, &find) {
                    Some((cluster, alike)) => (cluster, Some(alike)),
                    None => return Answer::fail("No strategy to compare with."),
                }
            };
            let ratios = StrategyRatios::of(&cluster.name, &cluster.decks, Some(&deck), &find, &*weigh);
            let words = field_words::compare(&ratios, &name, alike, &|id| named(&cards, id, "#"));
            let far = alike.filter(|alike| *alike < CLOSE_ENOUGH).map(|alike| {
                format!(
                    "\n(\u{201c}{name}\u{201d} is not much like any strategy here: the closest is only {} alike, so read this as a far comparison.)",
                    percent(alike)
                )
            });
            Answer::ok(
                format!(
                    "{}{}\n{}{}",
                    untrusted::wrap(&format!("{SOURCE} field"), &words),
                    far.unwrap_or_default(),
                    weighting(read.by_results),
                    read.cut
                ),
                format!("Compared \u{201c}{name}\u{201d} with {} {} lists", ratios.lists, cluster.name),
            )
        };
        away(app, "a comparison", reads, |_, answer: Answer| answer.into())
    })
}

// ---- a past format -------------------------------------------------------------------------------------------------

/// `past_format`: the list in force on a past day, whether a deck was legal then, and the fields kept here for days before it.
fn past_format(app: &mut App, i: &Object) -> Reply {
    let day = tool_spec::string(i, "date").map(|d| kotlin::trim(d).to_string()).unwrap_or_default();
    if !legality::is_date(&day) {
        return Answer::fail("date is a day, yyyy-MM-dd.").into();
    }
    if day > dates::iso(today(app)) {
        return Answer::fail(format!("{} is after today.", legality::readable(&day))).into();
    }
    let format = format_of(app, tool_spec::string(i, "format"));
    let (name, deck) = match deck_of(app, tool_spec::string(i, "deck_id")) {
        Ok(found) => found,
        Err(why) => return why,
    };
    // The format asked, never the builder's: its region's list that day, or Genesys, played on the TCG's region.
    let region = field_legality::format_of(format).unwrap_or(Format::Tcg);
    if format == DeckFormat::Genesys {
        return past_said(app, &day, (format, region), (&name, &deck)).into();
    }
    lists_of(app, region, move |app, _| past_said(app, &day, (format, region), (&name, &deck)).into())
}

fn past_said(
    app: &App,
    day: &str,
    (format, region): (DeckFormat, Format),
    (name, deck): (&str, &Deck),
) -> Result<Answer, String> {
    let genesys = format == DeckFormat::Genesys;
    let rules = rules::of_day(app, day, region, genesys).ok_or("the lists went away")?;
    let cards = &app.builder.cards;
    let issues = rules.validate(deck, |id| cards.by_id(id), day);
    let names = field::archived(app);
    let kept: Vec<_> = names.iter().filter_map(|n| field_store::key(n)).collect();
    let mut kept: Vec<_> = kept.into_iter().filter(|k| kotlin::equals_ignore_case(&k.format, format.name())).collect();
    kept.sort_by(|a, b| b.day.cmp(&a.day));
    let (on, format) = (legality::readable(day), format.name());
    let mut said: Vec<String> = Vec::new();
    match (&rules.genesys_cap, &rules.list_name) {
        (Some(cap), _) => {
            said.push(format!(
                "{on}, {format}: no Forbidden & Limited list; a deck is held to its points cap ({cap})."
            ));
        }
        (None, None) => said.push(format!("{on}, {format}: the list in force that day.")),
        (None, Some(title)) => {
            // The list's name is Yugipedia's page title: outside text, in its envelope.
            said.push(format!("{on}, {format}: the list in force that day, as Yugipedia names it:"));
            said.push(untrusted::wrap(&format!("Yugipedia: {title}"), title));
            said.push(format!("{ATTRIBUTION} {}", page_url(title)));
        }
    }
    said.extend(rules.note.clone());
    let wrong = errors(&issues);
    said.push(if deck.main.is_empty() {
        format!("\u{201c}{name}\u{201d} has no Main Deck to check.")
    } else if let Some(waits) = app.builder.unjudged_of(deck) {
        // Every card would be one nobody knows (B1014).
        format!("\u{201c}{name}\u{201d} is not checked yet: {waits}.")
    } else if wrong.is_empty() {
        format!("\u{201c}{name}\u{201d} was legal that day.")
    } else {
        // The list's name stays in its envelope above: here it is "that list".
        let plain = |e: &&str| match &rules.list_name {
            Some(title) => e.replace(&format!("the {title}"), "that list").replace(title, "that list"),
            None => (*e).to_string(),
        };
        let wrong: Vec<String> = wrong.iter().map(plain).collect();
        format!("\u{201c}{name}\u{201d} was not legal that day: {}", wrong.join("; "))
    });
    said.push(match field_store::pick(&names, day, format, None, None) {
        Some(near) if near.day == day => format!(
            "A field is kept for that very day (tier {}+, {} days): field_profile or ygopro_field_snapshot with as_of {day} reads it again, offline.",
            near.tier, near.days
        ),
        Some(near) => format!(
            "The nearest field kept before it is {} (tier {}+, {} days); field_profile with as_of {day} reads that day's from YGOPRODeck and keeps it.",
            legality::readable(&near.day),
            near.tier,
            near.days
        ),
        None => format!(
            "No field is kept for that day or before: field_profile with as_of {day} reads it from YGOPRODeck and keeps it on this device."
        ),
    });
    if !kept.is_empty() {
        let some: Vec<String> = kept.iter().take(12).map(|k| format!("{} t{}+ {}d", k.day, k.tier, k.days)).collect();
        said.push(format!("Fields kept ({}): {}", kept.len(), some.join(", ")));
    }
    Ok(Answer::ok(kotlin::trim(&said.join("\n")), format!("Read the format as of {on}")))
}
