//! R7.7a's lanes, a take, in the shapes `ParityTakes.kt` wrote Kotlin's answers: `take-log` and `take-media`.
//!
//! A picture is held by the SHA-256 of its bytes.

use neue_core::kotlin;
use neue_core::present::play::present_show::Cursor;
use neue_core::present::present_model::Presentation;
use neue_core::present::record::camera_names::{self, Device};
use neue_core::present::record::chapters;
use neue_core::present::record::take::{self, Point, Take, TakeEvent, TakeState};
use neue_core::present::record::take_log::{self, PresenterView, TakeLog};
use neue_core::present::record::take_paths;
use neue_core::present::record::take_rate;
use neue_core::present::record::wav::{self, Info};
use neue_core::present::record::{camera_fit, encoder_pick, render_plan, synthetic_camera, yuv420};
use neue_core::stored::generated::RecordPrefs;
use neue_parity::{double_bits, from_hex, sha256_hex, to_hex};
use serde_json::{Value, json};

use crate::present::{answered, every, field, int, line, list, numbers, read, text, texts, written};

fn long_of(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("{v} is not a Long"))
}

fn longs(input: &Value, key: &str) -> Vec<i64> {
    list(input, key).iter().map(long_of).collect()
}

fn whole<T: std::str::FromStr>(word: &str) -> T {
    word.parse().unwrap_or_else(|_| panic!("{word:?} is not a whole number"))
}

/// Words parted by spaces, as whole numbers.
fn wholes(words: &str) -> Vec<i64> {
    words.split(' ').map(whole).collect()
}

fn narrow(n: i64) -> i32 {
    i32::try_from(n).expect("an Int")
}

// ---- take-log --------------------------------------------------------------------------------------------------------

fn point_line((x, y): Point) -> String {
    format!("{},{}", written(x), written(y))
}

fn event_line(e: &TakeEvent) -> String {
    format!("{} {} {}:{} {} '{}'", e.at, e.kind, e.slide, e.step, point_line((e.x, e.y)), e.text)
}

fn ink_line(ink: &[Vec<Point>]) -> String {
    line(ink.iter().map(|s| line(s.iter().map(|p| point_line(*p)), ";")), "|")
}

fn state_line(s: &TakeState) -> String {
    let place = |c: Cursor| format!("{}:{}", c.slide, c.step);
    let or_null = |s: Option<String>| s.unwrap_or("null".to_string());
    format!(
        "{} from {} {} {} {} {} {} {} [{}]",
        place(s.cursor),
        or_null(s.from.map(place)),
        s.since,
        s.back,
        s.overview,
        s.overview_since,
        or_null(s.blank.clone()),
        or_null(s.laser.map(point_line)),
        ink_line(&s.ink)
    )
}

fn point_of(written: &str) -> Point {
    let v = numbers(written);
    (v[0], v[1])
}

/// A look as the exporter wrote it: `ms slide:build overview blank laser ink`.
fn view_of(written: &str) -> (i64, PresenterView) {
    let words: Vec<&str> = written.splitn(6, ' ').collect();
    let (slide, step) = words[1].split_once(':').expect("a cursor");
    let stroke = |s: &str| if s.is_empty() { Vec::new() } else { s.split(';').map(point_of).collect() };
    let view = PresenterView {
        cursor: Cursor::new(whole(slide), whole(step)),
        overview: words[2] == "true",
        blank: Some(words[3]).filter(|b| *b != "-").map(String::from),
        laser: Some(words[4]).filter(|l| *l != "-").map(point_of),
        ink: if words[5].is_empty() { Vec::new() } else { words[5].split('|').map(stroke).collect() },
    };
    (whole(words[0]), view)
}

fn show(input: &Value) -> Value {
    let views: Vec<(i64, PresenterView)> = texts(input, "views").into_iter().map(view_of).collect();
    let mut log = TakeLog::default();
    for (i, (at, view)) in views.iter().enumerate() {
        log.observe(*at, view.clone());
        if i == 1 {
            log.mark(at + 1, "Here");
        }
    }
    let end = views.last().expect("a look").0;
    let mut moments: Vec<i64> = views.iter().flat_map(|(at, _)| [at - 1, *at]).chain([end + 50, 0]).collect();
    moments.sort_unstable();
    moments.dedup();
    let start = Cursor::new(0, 0);
    let state = |at: &i64| format!("{at}: {}", state_line(&take::state_at(log.events(), *at, start)));
    json!({
        "events": log.events().iter().map(event_line).collect::<Vec<_>>(),
        "states": moments.iter().map(state).collect::<Vec<_>>(),
        "slides": take::slides(log.events(), 0).iter().map(|(at, i)| format!("{at}:{i}")).collect::<Vec<_>>(),
    })
}

fn take_of(input: &Value) -> Take {
    take::decode(Some(text(input, "take"))).expect("a take")
}

fn frames(input: &Value) -> Value {
    let t = take_of(input);
    let walk = render_plan::walk(&t, t.fps, Cursor::new(0, 0)).expect("frames a second");
    let mut out = Vec::new();
    for f in walk {
        let alone = render_plan::frame(&t, f.n, t.fps).expect("frames a second");
        assert_eq!(f, alone, "a frame walked to is the frame replayed alone");
        out.push(format!("{} {} {} {} {}", f.n, f.at_ms, f.since_move(), f.since_overview(), state_line(&f.state)));
    }
    json!(out)
}

fn odd(input: &Value) -> Value {
    let t = take_of(input);
    let start = Cursor::new(int(input, "slide"), int(input, "step"));
    let walk = render_plan::walk(&t, 60, start).expect("frames a second");
    let state = |at: i64| state_line(&take::state_at(&t.events, at, start));
    json!({
        "walk": walk.map(|f| format!("{} {}", f.n, state_line(&f.state))).collect::<Vec<_>>(),
        "states": ([-10, 0, 10, 29, 50, 100].map(state)),
        "slides": take::slides(&t.events, start.slide).iter().map(|(at, i)| format!("{at}:{i}")).collect::<Vec<_>>(),
    })
}

fn arithmetic(length: &str) -> Value {
    let v = wholes(length);
    let (ms, fps) = (v[0], narrow(v[1]));
    let t = Take { duration_ms: ms, ..Take::new("t", "p") };
    let all = |xs: Vec<Result<i64, neue_core::present::Thrown>>| {
        let made: Result<Vec<String>, _> = xs.into_iter().map(|x| x.map(|n| n.to_string())).collect();
        answered(made.map(|xs| json!(xs)))
    };
    let walks = render_plan::walk(&t, fps, Cursor::new(0, 0)).map(|w| json!(w.take(3).count()));
    json!({
        "frames": take::frames(ms, fps),
        "planned": render_plan::frames(&t, fps),
        "ms": all([0, 1, 29, 100_000, -3].map(|n| take::ms_of(n, fps)).into()),
        "samples": all([0, 1, 29, 1_000_000, i32::MAX].map(|n| render_plan::samples_through(n, fps, 48_000)).into()),
        "length": answered(render_plan::length_ms(90, fps).map(|n| json!(n))),
        "one": answered(render_plan::frame(&t, 3, fps).map(|f| json!(f.at_ms))),
        "walks": answered(walks),
    })
}

fn camera(input: &Value) -> Value {
    let asked = longs(input, "asked");
    let of = |stamps: &Value| {
        let stamps: Vec<i64> = stamps.as_array().expect("moments").iter().map(long_of).collect();
        line(
            asked
                .iter()
                .map(|at| render_plan::camera_frame(&stamps, *at).map_or("null".to_string(), |i| i.to_string())),
            " ",
        )
    };
    json!({
        "frame": list(input, "stamps").iter().map(of).collect::<Vec<_>>(),
        "advance": asked.iter().map(|at| if render_plan::advance_camera(Some(43), *at) { '1' } else { '0' }).collect::<String>(),
        "none": render_plan::advance_camera(None, 5),
    })
}

fn chaptered(input: &Value) -> Value {
    let (p, t): (Presentation, Take) = (read(text(input, "doc")), take_of(input));
    let of = |ms: i64| {
        let made = chapters::of(&p, &t.events, ms);
        let titles = line(made.iter().map(|c| format!("{} {}", c.at_ms, c.title)), "; ");
        format!("{titles}\n{}", chapters::text(&made))
    };
    json!([of(100_000), of(99_999), of(4_000_000), of(0)])
}

/// The parts without sound, and what is said of them.
fn parts(events: &[TakeEvent], ms: i64) -> Vec<String> {
    let parts = take::silences(events, ms).into_iter().map(|(from, to)| format!("{from}-{to}"));
    parts.chain(take_paths::told(events, ms)).collect()
}

/// Another app that takes the microphone (`+`) and lets go of it (`-`), and the app gone out of sight (`!`), written down.
fn silent(said: &str) -> Value {
    let mut log = TakeLog::default();
    for one in said.split(' ').filter(|one| !one.is_empty()) {
        let (at, what) = one.split_at(one.len() - 1);
        let at = at.parse().expect("a moment");
        if what == "!" { log.left(at) } else { log.silenced(at, what == "+") }
    }
    let read = [100_000, 4_000_000, 0].map(|ms| parts(log.events(), ms));
    json!({ "events": log.events().iter().map(event_line).collect::<Vec<_>>(), "read": read })
}

/// `take-log`: a take's file, its log and its replay, its chapters and where it lives.
pub fn take_log(input: &Value) -> Value {
    let reread = |text: Option<&str>| json!(take::decode(text).map(|t| take::encode(&t).expect("a take writes")));
    match text(input, "op") {
        "constants" => json!(vec![
            TakeEvent::GO.to_string(),
            TakeEvent::OVERVIEW.to_string(),
            TakeEvent::OVERVIEW_OFF.to_string(),
            TakeEvent::BLANK.to_string(),
            TakeEvent::LASER.to_string(),
            TakeEvent::LASER_OFF.to_string(),
            TakeEvent::INK_START.to_string(),
            TakeEvent::INK.to_string(),
            TakeEvent::INK_CLEAR.to_string(),
            TakeEvent::MARK.to_string(),
            TakeEvent::MIC_OFF.to_string(),
            TakeEvent::MIC_ON.to_string(),
            TakeEvent::LEFT.to_string(),
            Take::FILE.to_string(),
            Take::PRESENTATION.to_string(),
            Take::CAMERA.to_string(),
            Take::CAMERA_FRAMES.to_string(),
            Take::AUDIO.to_string(),
            take_log::LASER_MS.to_string(),
            chapters::MIN_MS.to_string(),
            chapters::MIN_COUNT.to_string(),
            take_paths::FOLDER.to_string(),
            take_paths::TAKEN.to_string(),
        ]),
        "property" => {
            let file = text(input, "file");
            let given = |v: &str| reread(Some(&file.replace("<>", v)));
            json!({
                "without": reread(Some(text(input, "without"))),
                "read": texts(input, "values").into_iter().map(given).collect::<Vec<_>>(),
            })
        }
        "files" => json!(list(input, "files").iter().map(|f| reread(f.as_str())).collect::<Vec<_>>()),
        "defaults" => json!(every(&take::decode(Some(text(input, "take"))).expect("a take"))),
        "show" => show(input),
        "frames" => frames(input),
        "odd" => odd(input),
        "silent" => silent(text(input, "said")),
        "stray" => {
            let t = take::decode(Some(text(input, "take"))).expect("a take");
            json!(parts(&t.events, t.duration_ms))
        }
        "arithmetic" => json!(texts(input, "lengths").into_iter().map(arithmetic).collect::<Vec<_>>()),
        "camera" => camera(input),
        "chapters" => chaptered(input),
        "sizes" => {
            let times = longs(input, "times");
            json!({
                "length": times.iter().map(|t| take_paths::length(*t)).collect::<Vec<_>>(),
                "short": times.iter().map(|t| chapters::stamp(*t, false)).collect::<Vec<_>>(),
                "long": times.iter().map(|t| chapters::stamp(*t, true)).collect::<Vec<_>>(),
                "size": longs(input, "sizes").into_iter().map(take_paths::size).collect::<Vec<_>>(),
            })
        }
        "syncs" => {
            let folder = take_paths::folder("p1", "t1");
            let syncs = |p: &str| if take_paths::syncs(p) { '1' } else { '0' };
            json!({
                "syncs": texts(input, "places").into_iter().map(syncs).collect::<String>(),
                "folder": folder,
                "syncsFolder": take_paths::syncs(&format!("{folder}/{}", Take::FILE)),
                "ids": ([0, 0, 2, -1].map(|salt| take_paths::id(5, salt))),
            })
        }
        "fileNames" => {
            json!(texts(input, "names").into_iter().map(|n| take_paths::file_name(n, "mp4")).collect::<Vec<_>>())
        }
        "names" => {
            let next = |taken: &Value| {
                let taken = taken.as_array().expect("names").iter().map(|n| n.as_str().expect("a name").to_string());
                take_paths::next_name(&taken.collect::<Vec<_>>())
            };
            json!(list(input, "taken").iter().map(next).collect::<Vec<_>>())
        }
        "prefs" => {
            let held = |n: i32| {
                let prefs = RecordPrefs { fps: n, countdown: n, ..read::<RecordPrefs>("{}") };
                format!("{} {}", take_paths::render_fps(&prefs), take_paths::count_in(&prefs))
            };
            json!([-1, 0, 3, 10, 11, 30, 59, 60, 61, 120].map(held).to_vec())
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- take-media ------------------------------------------------------------------------------------------------------

fn device_line(d: &Device) -> String {
    format!("{} = {}", d.name, d.input)
}

fn device_lines(ds: &[Device]) -> Vec<String> {
    ds.iter().map(device_line).collect()
}

fn covered(input: &Value) -> Value {
    let zones: Vec<Vec<f32>> = texts(input, "zones").into_iter().map(numbers).collect();
    let of = |picture: &str| {
        let (w, h) = picture.split_once(',').expect("a picture");
        let cover = |z: &Vec<f32>| line(camera_fit::cover(whole(w), whole(h), z[0], z[1]), ",");
        json!({ "ok": zones.iter().map(cover).collect::<Vec<_>>() })
    };
    json!(texts(input, "pictures").into_iter().map(of).collect::<Vec<_>>())
}

fn encoders(input: &Value) -> Value {
    let systems = [encoder_pick::MAC, encoder_pick::WINDOWS, encoder_pick::LINUX];
    let codecs = texts(input, "codecs");
    let mut picked = Vec::new();
    for c in &codecs {
        picked.extend(systems.map(|os| encoder_pick::pick(os, |it| it == *c)));
    }
    picked.push(encoder_pick::pick(encoder_pick::WINDOWS, |it| it != "h264_mf"));
    let described = |c: &&str| {
        let options = line(encoder_pick::options(c).iter().map(|(k, v)| format!("{k}={v}")), ", ");
        format!(
            "{} {} {} {} {} {{{options}}}",
            encoder_pick::is_h264(c),
            encoder_pick::container(c),
            encoder_pick::audio_codec(c),
            encoder_pick::describe(c),
            encoder_pick::pixel_format(c)
        )
    };
    let rates = [
        (1920, 1080, 30),
        (1920, 1080, 60),
        (640, 360, 30),
        (3840, 2160, 60),
        (1280, 720, 24),
        (i32::MAX, i32::MAX, 2),
        (0, 0, 0),
    ];
    let all = [systems.as_slice(), &["LATER"]].concat();
    json!({
        "os": texts(input, "names").into_iter().map(encoder_pick::os_of).collect::<Vec<_>>(),
        "order": all.iter().map(|os| encoder_pick::order(os).join(" ")).collect::<Vec<_>>(),
        "pick": picked,
        "codecs": codecs.iter().map(described).collect::<Vec<_>>(),
        "bitrate": (rates.map(|(w, h, fps)| encoder_pick::bitrate(w, h, fps).to_string())),
    })
}

fn picture(px: &[u32]) -> String {
    sha256_hex(&synthetic_camera::bgra(px))
}

fn synthetic(input: &Value) -> Value {
    let mut frames = Vec::new();
    for size in texts(input, "sizes").into_iter().map(wholes) {
        for n in [0, 1, 29, 30, 59, 60, 255, 256, -1] {
            let px = synthetic_camera::frame(n, narrow(size[2]), narrow(size[0]), narrow(size[1]));
            frames.push(picture(&px.expect("frames a second")));
        }
    }
    let whole = synthetic_camera::frame(77, 30, synthetic_camera::WIDTH, synthetic_camera::HEIGHT);
    json!({
        "frames": frames,
        "whole": picture(&whole.expect("frames a second")),
        "still": answered(synthetic_camera::frame(1, 0, 4, 4).map(|px| json!(picture(&px)))),
    })
}

fn planes(px: &[u32], width: usize, height: usize) -> String {
    let small = yuv420::chroma_width(width) * yuv420::chroma_height(height);
    let (mut y, mut u, mut v) = (vec![0; width * height], vec![0; small], vec![0; small]);
    yuv420::convert(px, (width, height), &mut y, &mut u, &mut v).expect("planes large enough");
    line([y, u, v].map(|plane| to_hex(&plane)), " ")
}

fn argb(input: &Value) -> Vec<u32> {
    longs(input, "argb").into_iter().map(|c| u32::try_from(c).expect("a colour")).collect()
}

fn headers_read(input: &Value) -> Value {
    let head = from_hex(text(input, "head")).expect("bytes");
    let info = |i: Info| {
        json!(format!("{} {} {} {} {} {}", i.rate, i.channels, i.data_start, i.data_bytes, i.frames(), i.duration_ms()))
    };
    let own = i64::try_from(head.len()).expect("a short head");
    json!([own, 1_000_044, 0, 451].map(|n| answered(wav::read(&head, n).map(|i| i.map_or(Value::Null, info)))).to_vec())
}

/// `take-media`: the camera's picture and names, the encoder and its pixels, a sound's header, and a take judged.
pub fn take_media(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(vec![
            synthetic_camera::WIDTH.to_string(),
            synthetic_camera::HEIGHT.to_string(),
            yuv420::MATRIX.to_string(),
            wav::HEADER.to_string(),
            encoder_pick::MAC.to_string(),
            encoder_pick::WINDOWS.to_string(),
            encoder_pick::LINUX.to_string(),
            encoder_pick::VP9.to_string(),
            encoder_pick::MEDIACODEC.to_string(),
            encoder_pick::NEVER.join(", "),
            encoder_pick::AUDIO_RATE.to_string(),
            encoder_pick::AUDIO_BITRATE.to_string(),
            kotlin::double_to_string(take_rate::DEAD),
            take_rate::GAP_MS.to_string(),
        ]),
        "cover" => covered(input),
        "encoders" => encoders(input),
        "printed" => {
            let log = text(input, "log");
            json!({
                "cameras": device_lines(&camera_names::dshow(log, false)),
                "microphones": device_lines(&camera_names::dshow(log, true)),
                "mac": device_lines(&camera_names::avfoundation(log)),
            })
        }
        "nodes" => {
            let word = |v: &Value| v.as_str().expect("a word").to_string();
            let nodes: Vec<(String, String)> =
                list(input, "nodes").iter().map(|n| (word(&n[0]), word(&n[1]))).collect();
            let devices = camera_names::video4linux(&nodes);
            let choose = |wanted| camera_names::choose(&devices, wanted).map(|d| d.name.clone());
            json!({
                "devices": device_lines(&devices),
                "choose": ([None, Some("Later Eye"), Some("gone")].map(choose)),
                "none": camera_names::choose(&[], Some("x")).map(|d| d.name.clone()),
            })
        }
        "synthetic" => synthetic(input),
        "yuv" => {
            let side = |key| usize::try_from(int(input, key)).expect("a side");
            json!(planes(&argb(input), side("width"), side("height")))
        }
        "plain" => {
            json!(
                argb(input)
                    .into_iter()
                    .map(|c| format!("{} {}", yuv420::luma(c), planes(&[c; 4], 2, 2)))
                    .collect::<Vec<_>>()
            )
        }
        "small" => {
            let tried = |(n, y, u, v): (usize, usize, usize, usize)| {
                let (mut y, mut u, mut v) = (vec![0; y], vec![0; u], vec![0; v]);
                answered(yuv420::convert(&vec![0; n], (2, 2), &mut y, &mut u, &mut v).map(|()| json!("made")))
            };
            let sizes = [(3, 4, 1, 1), (4, 3, 1, 1), (4, 4, 0, 0), (4, 4, 1, 1), (4, 4, 0, 1), (4, 4, 1, 0)];
            json!(sizes.map(tried).to_vec())
        }
        "headers" => {
            let header = |s: Vec<i64>| to_hex(&wav::header(narrow(s[0]), narrow(s[1]), s[2]));
            json!(texts(input, "sounds").into_iter().map(wholes).map(header).collect::<Vec<_>>())
        }
        "read" => headers_read(input),
        "noRate" => {
            let info = |rate, channels| Info { rate, channels, data_start: 44, data_bytes: 100 };
            json!([info(0, 1), info(10, 0)].map(|i| format!("{} {}", i.frames(), i.duration_ms())).to_vec())
        }
        "judge" => {
            let (stamps, ms) = (longs(input, "stamps"), long_of(field(input, "ms")));
            let said = |baseline: f64| {
                let v = take_rate::judge(&stamps, ms, baseline);
                format!("{} {}", v.ok, v.words)
            };
            let count = i32::try_from(stamps.len()).expect("few pictures");
            json!({
                "said": ([0.0, 7.849_999, 28.0].map(said)),
                "rate": double_bits(take_rate::rate(count, ms)),
                "gap": take_rate::longest_gap(&stamps),
            })
        }
        "said" => {
            let double = |v: &Value| {
                let bits = field(v, "bits").as_str().expect("bits");
                f64::from_bits(u64::from_str_radix(bits, 16).expect("a double's bits"))
            };
            let said = |v: &Value| [1, 2, 3].map(|places| take_rate::said(double(v), places));
            json!(list(input, "numbers").iter().flat_map(said).collect::<Vec<_>>())
        }
        other => panic!("no op {other:?}"),
    }
}
