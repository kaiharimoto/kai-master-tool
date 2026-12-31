//! The presentation checked before it is shown (`ProfileCheck.kt`): what is wrong with it, its slides in a list, the guide it was
//! written from, and why each card has its count. None of it is ever seen by an audience.

use std::sync::Arc;

use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::present::edit::present_edits;
use neue_core::present::play::present_show::CompiledShow;
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_core::present::profile_plan::{self, picture_cards, picture_names};
use neue_core::present::profile_reasons::{self, Choice as Reasoned};
use neue_core::present::profile_review::{self, Finding};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::Box as Zone;
use neue_core::present::themes;
use neue_kit::layout::kotlin_round;
use neue_kit::text::Raster;

use super::asked::{self, Asked, Asks, Foot, Kept};
use super::export::job;
use super::form::{Choice, Form, Hold, Voice, Wide, Word};
use super::{Start, export, reasons, said};
use crate::present::holder::Presentations;
use crate::present::paint::faces::SlideFaces;
use crate::present::paint::words::Setting;
use crate::present::service::{self, Live};
use crate::present::type_check;
use crate::reader::page;
use crate::reader::shelf::Books;
use crate::shell::{App, Held};
use crate::sync;
use crate::work::{Came, Work};

/// What a check found.
struct Found {
    findings: Vec<Finding>,
    /// Pictures that are not here.
    missing: Vec<String>,
    /// The deck and its guide as they are saved now.
    live: Option<Now>,
}

/// What the saved deck and its guide say of themselves.
struct Now {
    of: Arc<Live>,
    /// Each chapter as it stands.
    stamps: Vec<(String, String)>,
    list_stamp: String,
}

/// The last check, and the one under way.
struct Checked {
    of: Option<Arc<Presentation>>,
    /// The last sync before it: a later one may have brought a picture, or the deck or the guide as they are now.
    synced: Option<i64>,
    work: Option<Work<Found>>,
    found: Option<Found>,
}

impl Held for Checked {
    fn make(_: &App) -> Self {
        Checked { of: None, synced: None, work: None, found: None }
    }
}

fn check(p: &Presentation, live: Option<Arc<Live>>, intact: &dyn Fn(&str) -> bool) -> Result<Found, String> {
    let missing: Vec<String> = picture_names(p).into_iter().filter(|name| !intact(name)).collect();
    let here = |name: &str| !missing.iter().any(|it| it == name);
    let (mut findings, now) = match live {
        None => (profile_review::check(p, None, true, &here), None),
        Some(live) => live.clone().read(|data| {
            let findings = profile_review::check(p, Some(data), true, &here);
            (findings, Some(Now { of: live, stamps: data.stamps.0.clone(), list_stamp: data.list_stamp.clone() }))
        })?,
    };
    let (faces, theme, show) = (SlideFaces::embedded(), themes::of_presentation(p), CompiledShow::new(p.clone()));
    let set = Setting { faces: &faces, theme: &theme, raster: Raster::compose() };
    for (i, slide) in (0..).zip(&p.slides) {
        if !slide.hidden {
            findings.extend(type_check::findings(&type_check::measure(set, &show, i), i));
        }
    }
    findings = findings.iter().map(|finding| said::said(p, finding)).collect();
    findings.sort_by_key(|finding| finding.slide.unwrap_or(-1));
    Ok(Found { findings, missing, live: now })
}

/// The check follows the slides while its dialog is open. Whether anything drawn changed.
pub(super) fn follow(app: &mut App) -> bool {
    if !app.dialog_is::<Asked<Review>>() {
        return false;
    }
    let open = app.held::<Presentations>().and_then(|present| present.open().cloned());
    let Some(open) = open else {
        close(app);
        return true;
    };
    let synced = sync::last_at(app);
    let checked = app.held::<Checked>();
    let same = checked.and_then(|checked| checked.of.as_ref()).is_some_and(|of| Arc::ptr_eq(of, &open));
    if !same || checked.is_some_and(|checked| checked.synced != synced) {
        let live = service::live(app, &open).map(Arc::new);
        let (p, files) = (Arc::clone(&open), app.with(|present: &mut Presentations, _| present.files().clone()));
        let does = move || {
            check(&p, live, &|name| files.intact(name)).unwrap_or_else(|why| Found {
                findings: vec![Finding { slide: None, message: why }],
                missing: Vec::new(),
                live: None,
            })
        };
        let work = Work::begin("present: check", app.waker.clone(), move |_, tell| tell.say(does()));
        app.with(|checked: &mut Checked, _| {
            (checked.of, checked.synced) = (Some(open), synced);
            // What a sync may have changed of it is said until it is known otherwise.
            checked.found = checked.found.take().filter(|_| same);
            match work {
                Ok(work) => checked.work = Some(work),
                Err(why) => checked.found = Some(failed(why)),
            }
        });
        return true;
    }
    app.with(|checked: &mut Checked, _| {
        let Some(came) = checked.work.as_ref().and_then(Work::next) else { return false };
        match came {
            Came::Found(found) => checked.found = Some(found),
            Came::Died(why) => checked.found = Some(failed(why)),
            Came::Over => {}
        }
        checked.work = None;
        true
    })
}

fn failed(why: String) -> Found {
    Found { findings: vec![Finding { slide: None, message: why }], missing: Vec::new(), live: None }
}

/// The parts of the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Check,
    Outline,
    Guide,
    Reasons,
}

/// What the dialog is at.
pub(super) struct Review {
    pane: Pane,
    /// What the outline is searched for.
    query: String,
    /// Only the cards nothing is said of.
    unanswered: bool,
    /// The chapter read, once one is chosen.
    chapter: Option<String>,
    /// The person's own pictures shown.
    inspect: bool,
}

/// Opens it, checking afresh.
pub(super) fn open(app: &mut App) {
    app.with(|checked: &mut Checked, _| *checked = Checked { of: None, synced: None, work: None, found: None });
    let review = Review { pane: Pane::Check, query: String::new(), unanswered: false, chapter: None, inspect: false };
    asked::open(app, review);
}

fn close(app: &mut App) {
    app.shut::<Asked<Review>>();
}

fn say(words: &str) -> Hold {
    Hold::Say(words.to_string(), Voice::Plain)
}

fn quiet(words: &str) -> Hold {
    Hold::Say(words.to_string(), Voice::Quiet)
}

fn medium(words: &str) -> Hold {
    Hold::Say(words.to_string(), Voice::Medium)
}

/// The slide numbered `i` in the editor, and the dialog gone.
fn to_slide(app: &mut App, i: usize) {
    app.with(|present: &mut Presentations, _| {
        let id = present.open().and_then(|p| Some(p.slides.get(i)?.id.clone()));
        if id.is_some() {
            present.selection.clear();
            present.picked.clear();
            present.writing = None;
            present.camera_picked = false;
            present.turn_to(id.as_deref());
        }
    });
    close(app);
}

/// `readChapter(id)`: the guide of `p`'s deck over the window at `id`, this put away first. A list never saved has none.
fn reads(p: &Presentation, id: &str) -> impl Fn(&mut App) + 'static + use<> {
    let (deck, id) = (p.deck.as_ref().and_then(|deck| deck.deck_id.clone()), id.to_string());
    move |app| {
        let Some(deck) = deck.clone() else { return };
        let at = app.held::<Presentations>().map_or(0, Presentations::slide_index);
        to_slide(app, at);
        app.with(|books: &mut Books, _| books.landing.insert(deck.clone(), id.clone()));
        page::open(app, Some(&deck));
    }
}

/// The chapter `id` as a slide after the one in view.
fn insert(app: &mut App, live: &Live, id: &str) {
    let made = app.with(|present: &mut Presentations, _| {
        let p = present.open().cloned().ok_or("Nothing is open.")?;
        let (fresh, origin) = live.read(|data| {
            let page = neue_core::present::guide_profile::chapter(data, id)?;
            let slide = data.make(&page, &p.webcam, &neue_core::kotlinx::Map::default(), present.random())?;
            Ok::<_, String>((slide, data.origin(false)))
        })??;
        let (at, turned) = (i32::try_from(present.slide_index()).ok(), fresh.id.clone());
        let next = present_edits::add_slide((*p).clone(), fresh, at);
        let profile = p.profile.clone().or(Some(origin));
        present.commit(Presentation { profile, ..next }, "Add guide chapter", None);
        present.seal();
        present.selection.clear();
        present.picked.clear();
        present.turn_to(Some(&turned));
        Ok::<(), String>(())
    });
    match made {
        Ok(()) => close(app),
        Err(why) => app.open_dialog(super::ask::Wrong(why)),
    }
}

/// A slide's title, or its first words.
fn called(slide: &Slide) -> String {
    let said = |words: String| (!kotlin::is_blank(&words)).then_some(words);
    said(slide.title.clone())
        .or_else(|| slide.elements.iter().map(Element::plain_text).find_map(said))
        .unwrap_or_else(|| "Untitled".into())
}

/// Whether the words say `query`, however either is cased.
fn holds(words: &str, query: &str) -> bool {
    kotlin::lowercase(words).contains(&kotlin::lowercase(query))
}

fn px(v: f32) -> i32 {
    kotlin_round(v)
}

impl Review {
    fn outline(&self, kept: &Kept<Self>, p: &Presentation, current: usize, form: &mut Form) {
        let put = kept.puts(|review: &mut Self, words: &str| review.query = words.to_string());
        let find = form.field(None, &self.query, "Find a slide, chapter or speaker cue", put);
        let query = kotlin::trim(&self.query).to_string();
        let mut lines = vec![find];
        let mut section = String::new();
        let mut any = false;
        for (i, slide) in p.slides.iter().enumerate() {
            let begins = slide.section.as_deref().filter(|name| !kotlin::is_blank(name));
            if let Some(begins) = begins {
                section = begins.to_string();
            }
            let words: Vec<String> = slide.elements.iter().map(Element::plain_text).collect();
            let credit = slide.source.as_ref().map_or("", |source| source.credit.as_str());
            let said = [&section, &slide.title, &slide.notes, credit, &words.join(" ")];
            if !query.is_empty() && !said.iter().any(|said| holds(said, &query)) {
                continue;
            }
            any = true;
            lines.extend(begins.map(medium));
            let number = form.word(&format!("{:02}", i + 1), move |app| to_slide(app, i)).on(i == current);
            let number = number.caption(&format!("Edit slide {}", i + 1));
            let name = Hold::Say(called(slide), if slide.hidden { Voice::Quiet } else { Voice::Plain });
            let end = if slide.hidden {
                quiet("Hidden")
            } else {
                let show = move |app: &mut App| {
                    to_slide(app, i);
                    super::present(app, Start { at: i, ..Start::default() });
                };
                Hold::Flow(vec![form.word("Present", show)])
            };
            lines.push(Hold::Along(vec![(Hold::Flow(vec![number]), Wide::Own), (name, Wide::Rest), (end, Wide::Own)]));
        }
        if !any {
            lines.push(quiet("No slides match."));
        }
        form.alone(lines);
    }

    fn guide(&self, kept: &Kept<Self>, (p, at): (&Presentation, usize), found: Option<&Found>, form: &mut Form) {
        let Some(found) = found else { return form.alone(vec![say("Checking sources")]) };
        let live = found.live.as_ref();
        let chapters = live.and_then(|now| Some((now, now.of.guide.as_ref()?)));
        let Some((now, book)) = chapters.filter(|(_, book)| !book.chapters.is_empty()) else {
            let none = "No linked guide on this device. Sync the saved deck and guide to check the sources.";
            return form.alone(vec![say(none)]);
        };
        let Some(slide) = p.slides.get(at) else { return };
        let of = |id: &str| book.chapters.iter().find(|chapter| chapter.id == id);
        let stamp = |id: &str| now.stamps.iter().find(|(of, _)| of == id).map(|(_, stamp)| stamp.clone());
        let source = slide.source.as_ref();
        let mut lines = vec![medium(&format!("Slide {}    {}", at + 1, slide.title))];
        let linked: Vec<_> = source.iter().flat_map(|source| &source.chapters).filter_map(|id| of(id)).collect();
        if linked.is_empty() {
            lines.push(quiet("No chapter linked to this slide."));
        }
        for chapter in linked {
            let topic = source.map(|source| source.topic.as_str());
            let topic = chapter.sections.iter().find(|section| Some(section.id.as_str()) == topic);
            let label = std::iter::once(&chapter.title).chain(topic.map(|topic| &topic.title));
            let label: Vec<&str> = label.map(String::as_str).collect();
            let reads = reads(p, topic.map_or(&chapter.id, |topic| &topic.id));
            lines.push(Hold::Flow(vec![form.word(&label.join("   /   "), reads).goes()]));
            let wrote = source.and_then(|source| stamped(&source.chapter_stamps.0, &chapter.id));
            let wrote = wrote.or_else(|| stamped(&p.profile.as_ref()?.chapter_stamps.0, &chapter.id));
            if wrote != stamp(&chapter.id) {
                lines.push(quiet("The source has changed since this slide was written."));
                let (id, stands) = (chapter.id.clone(), stamp(&chapter.id).unwrap_or_default());
                let mark = move |app: &mut App| reviewed(app, &id, &stands);
                lines.push(Hold::Flow(vec![form.word("Mark this slide reviewed", mark)]));
            }
        }
        lines
            .extend(source.map(|source| &source.credit).filter(|said| !kotlin::is_blank(said)).map(|said| quiet(said)));
        form.alone(lines);
        let cited = source.iter().flat_map(|source| &source.chapters).find_map(|id| of(id));
        let read = self.chapter.as_deref().and_then(of).or(cited).unwrap_or(&book.chapters[0]);
        let options = book.chapters.iter().map(|chapter| {
            let id = chapter.id.clone();
            let deed = kept.does(move |review: &mut Self| review.chapter = Some(id.clone()));
            Choice { label: chapter.title.clone(), chosen: chapter.id == read.id, deed: std::rc::Rc::new(deed) }
        });
        let options = options.collect();
        let mut lines = vec![medium("Player\u{2019}s guide"), form.menu("Chapter", options)];
        if !kotlin::is_blank(&read.summary) {
            lines.push(quiet(&read.summary));
        }
        let (deck, saved) = (p.deck.as_ref(), &now.of.deck);
        let alike = deck.is_some_and(|deck| {
            deck == saved || deck.main == saved.main && deck.side == saved.side && deck.extra == saved.extra
        }) || p.profile.as_ref().is_some_and(|profile| profile.list_stamp == now.list_stamp);
        let (live, id) = (Arc::clone(&now.of), read.id.clone());
        let puts = form.word(&format!("Insert after slide {}", at + 1), move |app| insert(app, &live, &id));
        let puts = puts.unless((!alike).then_some("The builder and presentation have different lists."));
        let opens = form.word("Open chapter", reads(p, &read.id)).goes();
        lines.push(Hold::Flow(vec![opens, puts]));
        form.alone(lines);
    }

    fn recording(&self, kept: &Kept<Self>, app: &App, p: &Presentation, found: Option<&Found>, form: &mut Form) {
        let mut lines = vec![medium("Recording")];
        let (cards, media) = (picture_cards(p), &p.card_media.0);
        let gone = found.map(|found| &found.missing[..]).unwrap_or_default();
        let attached = |id: &&i32| media.iter().any(|(of, name)| of == *id && !gone.contains(name));
        let attached = cards.iter().filter(attached).count();
        if !cards.is_empty() {
            let mut line = vec![(say(&format!("{attached} of {} card pictures attached", cards.len())), Wide::Rest)];
            if attached < cards.len() {
                let mend = form.word("Attach pictures", |app| job(app, |present, app| service::repair(app, present)));
                line.push((Hold::Flow(vec![mend]), Wide::Own));
            }
            lines.push(Hold::Along(line));
        }
        lines.extend(self.custom(kept, app, (p, &cards), form));
        let live = found.and_then(|found| found.live.as_ref());
        if found.is_some() && live.is_none() && p.deck.as_ref().is_some_and(|deck| deck.deck_id.is_some()) {
            lines.push(say("The saved deck is missing here. Only the embedded list can be checked."));
        }
        let visible = || p.slides.iter().filter(|slide| !slide.hidden);
        if let Some(book) = live.and_then(|now| now.of.guide.as_ref()) {
            let cites = |id: &String| {
                visible().any(|slide| slide.source.as_ref().is_some_and(|source| source.chapters.contains(id)))
            };
            let read = book.chapters.iter().filter(|chapter| cites(&chapter.id)).count();
            lines.push(quiet(&format!("{read} of {} guide chapters cited", book.chapters.len())));
        }
        if !app.android && visible().next().is_some() {
            lines.push(quiet("In OBS, capture Neue Master Tool \u{b7} Slides. Notes stay in the presenter window."));
            let mut zones: Vec<Option<Zone>> = Vec::new();
            for zone in visible().map(|slide| slide_camera::zone(p, slide)) {
                if !zones.contains(&zone) {
                    zones.push(zone);
                }
            }
            if let [Some(zone)] = &zones[..] {
                let (w, h, left, top) = (px(zone.w), px(zone.h), px(zone.x), px(zone.y));
                let place = format!("{w} \u{d7} {h} px    Left {left}    Top {top}");
                lines.push(quiet(&format!("Camera on a 1920 \u{d7} 1080 canvas    {place}")));
            } else if zones.len() > 1 {
                lines.push(say("The camera area changes during this show. Check the overlay on each slide."));
            }
            let show = form.word("Present for OBS", |app| {
                close(app);
                super::present(app, Start { recorder: true, ..Start::default() });
            });
            lines.push(Hold::Flow(vec![show.caption("From the start with a private presenter window")]));
        }
        form.alone(lines);
    }

    /// The cards drawn with a picture of the person's own, and the way back to the default for this talk alone.
    fn custom(&self, kept: &Kept<Self>, app: &App, (p, cards): (&Presentation, &[i32]), form: &mut Form) -> Vec<Hold> {
        let arts = p.deck.as_ref().map(|deck| &deck.arts.0[..]).unwrap_or_default();
        let own = |id: &&i32| arts.iter().any(|(of, choice)| of == *id && *choice < 0);
        let own: Vec<i32> = cards.iter().filter(own).copied().collect();
        if own.is_empty() {
            return Vec::new();
        }
        let label = if self.inspect { "Hide custom pictures" } else { "Review custom pictures" };
        let turn = form.word(label, kept.does(|review: &mut Self| review.inspect = !review.inspect));
        let mut lines = vec![Hold::Flow(vec![turn])];
        if !self.inspect {
            return lines;
        }
        lines.push(quiet("Use a default picture throughout this presentation. The Builder keeps your artwork."));
        for id in own {
            let title = app.builder.cards.by_id(CardId(id)).map_or_else(|| id.to_string(), |card| card.name.clone());
            let name = p.card_media.0.iter().find(|(of, _)| *of == id).map(|(_, name)| name.clone());
            let usual = move |app: &mut App| job(app, |present, app| service::use_print(app, present, id));
            let usual = form.word("Use default", usual).caption(&format!("Change {title} in these slides only"));
            let mut line = vec![(say(&title), Wide::Rest), (Hold::Flow(vec![usual]), Wide::Own)];
            if let Some(name) = name {
                line.insert(0, (Hold::Picture { name, label: title }, Wide::Of(70.0)));
            }
            lines.push(Hold::Along(line));
        }
        lines
    }

    fn check(&self, kept: &Kept<Self>, app: &App, p: &Presentation, found: Option<&Found>, form: &mut Form) {
        self.recording(kept, app, p, found, form);
        let blanks = profile_reasons::choices(p).iter().filter(|choice| choice.unanswered()).count();
        if blanks > 0 {
            let label =
                if blanks == 1 { "Explain one card choice".into() } else { format!("Explain {blanks} card choices") };
            let go = kept.does(|review: &mut Self| (review.pane, review.unanswered) = (Pane::Reasons, true));
            let go = form.word(&label, go).goes();
            form.alone(vec![Hold::Flow(vec![go])]);
        }
        let mut ways = Vec::new();
        if sync::on(app) {
            ways.push(form.word("Sync now", sync::sync_now).unless(sync::running(app).then_some("Syncing")));
        }
        ways.push(form.word("Export travel copy", |app| export::ask(app, export::What::Travel)).opens());
        form.alone(vec![medium("On another device"), say(&sync::presentation_status(app, p)), Hold::Flow(ways)]);
        let mut lines = vec![medium("Before presenting")];
        match found.map(|found| &found.findings) {
            None => lines.push(say("Checking slides")),
            Some(none) if none.is_empty() => {
                lines.push(say("No issues found in the automatic checks. Review the strategy and rulings separately."));
            }
            Some(findings) => {
                for finding in findings {
                    let mut line = vec![(say(&finding.message), Wide::Rest)];
                    if let Some(i) = finding.slide.and_then(|i| usize::try_from(i).ok()) {
                        let to = form.word(&format!("Slide {}", i + 1), move |app| to_slide(app, i));
                        line.insert(0, (Hold::Flow(vec![to]), Wide::Own));
                    }
                    lines.push(Hold::Along(line));
                }
            }
        }
        form.alone(lines);
    }

    /// `ReasonList`: every card's slide with what is said of its count.
    fn reasons(&self, kept: &Kept<Self>, choices: &[Reasoned<'_>], form: &mut Form) {
        let blanks = choices.iter().filter(|choice| choice.unanswered()).count();
        let mut which = |label: String, only: bool| -> Word {
            form.word(&label, kept.does(move |review: &mut Self| review.unanswered = only)).on(self.unanswered == only)
        };
        let which =
            vec![which(format!("All ({})", choices.len()), false), which(format!("Unanswered ({blanks})"), true)];
        let mut lines = vec![
            Hold::Flow(which),
            quiet("Explain the count in each pile. Keep longer examples in the speaker notes."),
        ];
        if self.unanswered && blanks == 0 {
            lines.push(say("Every card slide has text or notes."));
        }
        let mut pile = "";
        for choice in choices.iter().filter(|choice| !self.unanswered || choice.unanswered()) {
            if pile != choice.zone {
                pile = choice.zone;
                lines.push(medium(profile_plan::zone_name(pile)));
            }
            let status = if choice.unanswered() {
                "Add reason"
            } else if kotlin::is_blank(&choice.answer()) {
                "Notes only"
            } else if kotlin::is_blank(&choice.slide.notes) {
                "Slide only"
            } else {
                "Edit"
            };
            let (title, number) = (choice.title(), choice.index + 1);
            let opens = |id: &str, unanswered: bool| {
                let id = id.to_string();
                move |app: &mut App| reasons::open(app, &id, unanswered)
            };
            let edit = opens(&choice.slide.id, self.unanswered);
            let first = form.word(&format!("{number:02}"), edit).caption(&format!("Slide {number}"));
            let edit = opens(&choice.slide.id, self.unanswered);
            let last = form.word(status, edit).caption(&format!("Edit {title}"));
            lines.push(Hold::Along(vec![
                (Hold::Flow(vec![first]), Wide::Own),
                (say(&format!("{} \u{d7} {title}", choice.copies)), Wide::Rest),
                (Hold::Flow(vec![last]), Wide::Own),
            ]));
        }
        form.alone(lines);
    }
}

fn stamped(stamps: &[(String, String)], id: &str) -> Option<String> {
    stamps.iter().find(|(of, _)| of == id).map(|(_, stamp)| stamp.clone())
}

/// The slide in view was read against its chapter as it stands now.
fn reviewed(app: &mut App, chapter: &str, stamp: &str) {
    app.with(|present: &mut Presentations, _| {
        let Some(id) = present.slide().map(|slide| slide.id.clone()) else { return };
        present.edit("Review source", None, |p, _| {
            present_edits::update_slide(p, &id, |mut slide| {
                if let Some(source) = &mut slide.source {
                    let stamps = &mut source.chapter_stamps.0;
                    match stamps.iter_mut().find(|(of, _)| of == chapter) {
                        Some((_, kept)) => kept.clone_from(&stamp.to_string()),
                        None => stamps.push((chapter.to_string(), stamp.to_string())),
                    }
                }
                slide
            })
        });
        present.seal();
    });
}

impl Asks for Review {
    fn title(&self) -> String {
        "Presentation check".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let p = app.held::<Presentations>()?.open()?;
        let visible = p.slides.iter().filter(|slide| !slide.hidden);
        let noted = visible.clone().filter(|slide| !kotlin::is_blank(&slide.notes)).count();
        let camera = if p.webcam.enabled { "camera space reserved" } else { "no camera space" };
        Some(format!("{} visible slides \u{b7} {noted} with notes \u{b7} {camera}", visible.count()))
    }

    fn width(&self) -> f32 {
        760.0
    }

    fn form(&self, kept: &Kept<Self>, app: &App) -> Form {
        let mut form = Form::default();
        let Some(present) = app.held::<Presentations>() else { return form };
        let Some(p) = present.open() else { return form };
        let choices = profile_reasons::choices(p);
        let mut panes = vec![("Review", Pane::Check), ("Outline", Pane::Outline), ("Guide", Pane::Guide)];
        if !choices.is_empty() {
            panes.push(("Card choices", Pane::Reasons));
        }
        let panes = panes.into_iter().map(|(label, pane)| {
            form.word(label, kept.does(move |review: &mut Self| review.pane = pane)).on(self.pane == pane)
        });
        let panes = Hold::Flow(panes.collect());
        form.alone(vec![panes]);
        let checked = app.held::<Checked>();
        let found = checked.and_then(|checked| checked.found.as_ref());
        match self.pane {
            Pane::Check => self.check(kept, app, p, found, &mut form),
            Pane::Outline => self.outline(kept, p, present.slide_index(), &mut form),
            Pane::Guide => self.guide(kept, (p, present.slide_index()), found, &mut form),
            Pane::Reasons => self.reasons(kept, &choices, &mut form),
        }
        form
    }

    fn foot(&self, _: &App) -> Vec<Foot<Self>> {
        vec![Foot::new("Done", None).first(None)]
    }
}
