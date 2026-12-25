//! What a phone draws with GL held to what the desk draws without: Ai's faces, Chessy, the foil and a chart. The GL is Mesa's, in
//! software, on a surface in memory, with one sample a pixel as a phone's window has. A machine without it says so and holds
//! nothing, but where `NEUE_GL=must` is set.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
#![allow(unsafe_code)] // EGL's doors, as in `platform.rs`: opened once, below, for as long as the test runs.

use std::cell::RefCell;
use std::ffi::CString;
use std::num::NonZeroU32;
use std::path::Path;

use glutin::api::egl::config::Config;
use glutin::api::egl::context::PossiblyCurrentContext;
use glutin::api::egl::device::Device;
use glutin::api::egl::display::Display;
use glutin::api::egl::surface::Surface as EglSurface;
use glutin::config::{ConfigSurfaceTypes, ConfigTemplateBuilder};
use glutin::context::{ContextApi, ContextAttributesBuilder, Version};
use glutin::prelude::*;
use glutin::surface::{PbufferSurface, SurfaceAttributesBuilder};
use neue_android::TESSELLATES;
use neue_core::ai::avatar::avatar_rig::AvatarRig;
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chat::{AiSession, SESSION_JSON};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::{AiState, hands};
use neue_pages::ai_face;
use neue_pages::chessy::figure;
use neue_pages::chessy::pictures::{Assets, Pictures};
use neue_pages::desk::Input;
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::gpu::gl::{Format, FramebufferInfo, Interface};
use skia_safe::gpu::{ContextOptions, DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts, surfaces};
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, CubicResampler, Data, FilterMode, Image, ImageInfo, MipmapMode, Paint, Rect,
    SamplingOptions, Surface,
};

const SIZE: (i32, i32) = (1600, 1000);

/// A picture's pixels: red, green, blue and alpha.
type Pixels = Vec<u8>;

/// GL on a surface in memory, and Skia on that. Let go of in this order.
struct Gl {
    surface: Surface,
    skia: DirectContext,
    context: PossiblyCurrentContext,
    window: EglSurface<PbufferSurface>,
    display: Display,
    config: Config,
}

impl Gl {
    /// None where the machine has no EGL to draw in memory with.
    fn new(tessellates: bool) -> Option<Self> {
        let template =
            || ConfigTemplateBuilder::new().with_alpha_size(8).with_surface_type(ConfigSurfaceTypes::PBUFFER).build();
        Device::query_devices().ok()?.find_map(|device| {
            // SAFETY: a device's own display needs no window's handle, and everything made of it is let go of with this.
            let display = unsafe { Display::with_device(&device, None) }.ok()?;
            // SAFETY: the template names no window.
            let configs = unsafe { display.find_configs(template()) }.ok()?;
            // As `gl.rs` chooses: one sample a pixel, and the deepest stencil.
            let config = configs.min_by_key(|c| (c.num_samples(), u8::MAX - c.stencil_size()))?;
            let gles = ContextApi::Gles(Some(Version::new(3, 0)));
            let attributes = ContextAttributesBuilder::new().with_context_api(gles).build(None);
            // SAFETY: the config is this display's.
            let context = unsafe { display.create_context(&config, &attributes) }.ok()?;
            let window = in_memory(&display, &config)?;
            let context = context.make_current(&window).ok()?;
            let load = |name: &str| CString::new(name).map_or(std::ptr::null(), |n| display.get_proc_address(&n));
            let mut options = ContextOptions::default();
            options.disable_tessellation_path_renderer = !tessellates;
            let mut skia = direct_contexts::make_gl(Interface::new_load_with(load)?, Some(&options))?;
            let surface = wrapped(&mut skia, &config)?;
            Some(Gl { surface, skia, context, window, display, config })
        })
    }

    /// Its surface let go of and another made on the contexts kept, in the order of `gl.rs`'s `end` and `target`: the app put
    /// away and opened again. The new one holds a colour no page has.
    fn again(self) -> Self {
        let Gl { surface, mut skia, context, window, display, config } = self;
        drop(surface);
        skia.flush_and_submit();
        skia.free_gpu_resources();
        context.make_not_current_in_place().expect("let go of");
        drop(window);
        let window = in_memory(&display, &config).expect("another surface");
        context.make_current(&window).expect("made current");
        skia.reset(None);
        let mut surface = wrapped(&mut skia, &config).expect("Skia's surface on it");
        surface.canvas().clear(LEFT);
        Gl { surface, skia, context, window, display, config }
    }
}

/// What a new surface holds before anything is drawn on it.
const LEFT: Color = Color::MAGENTA;

/// A surface in memory.
fn in_memory(display: &Display, config: &Config) -> Option<EglSurface<PbufferSurface>> {
    let (wide, high) = (NonZeroU32::new(SIZE.0 as u32)?, NonZeroU32::new(SIZE.1 as u32)?);
    let size = SurfaceAttributesBuilder::<PbufferSurface>::new().build(wide, high);
    // SAFETY: the config is this display's.
    unsafe { display.create_pbuffer_surface(config, &size) }.ok()
}

/// Skia's surface on the one that is current.
fn wrapped(skia: &mut DirectContext, config: &Config) -> Option<Surface> {
    let framebuffer = FramebufferInfo { fboid: 0, format: Format::RGBA8.into(), ..Default::default() };
    let samples = (usize::from(config.num_samples()), usize::from(config.stencil_size()));
    let target = backend_render_targets::make_gl(SIZE, samples.0, samples.1, framebuffer);
    surfaces::wrap_backend_render_target(skia, &target, SurfaceOrigin::BottomLeft, ColorType::RGBA8888, None, None)
}

fn read(surface: &mut Surface) -> Pixels {
    let info = ImageInfo::new(SIZE, ColorType::RGBA8888, AlphaType::Premul, None);
    let row = SIZE.0 as usize * 4;
    let mut pixels = vec![0; row * SIZE.1 as usize];
    assert!(surface.read_pixels(&info, &mut pixels, row, (0, 0)), "read back");
    pixels
}

/// The same drawn by GL and without it.
fn both(gl: &mut Gl, draws: impl FnMut(&Canvas)) -> (Pixels, Pixels) {
    let draws = RefCell::new(draws);
    each(gl, |canvas| draws.borrow_mut()(canvas), |canvas| draws.borrow_mut()(canvas))
}

/// What `by_gl` draws by GL, and what `plainly` draws without it.
fn each(gl: &mut Gl, by_gl: impl Fn(&Canvas), plainly: impl Fn(&Canvas)) -> (Pixels, Pixels) {
    gl.surface.canvas().clear(Color::WHITE);
    by_gl(gl.surface.canvas());
    gl.skia.flush_and_submit();
    let mut plain = skia_safe::surfaces::raster_n32_premul(SIZE).expect("a surface");
    plain.canvas().clear(Color::WHITE);
    plainly(plain.canvas());
    (read(&mut gl.surface), read(&mut plain))
}

/// How far apart the two are in `[left, top, right, foot]`: the most two pixels differ by, and how many differ by more than 48.
fn apart((a, b): &(Pixels, Pixels), [left, top, right, foot]: [usize; 4]) -> (u8, usize) {
    let (mut most, mut many) = (0, 0);
    for y in top..foot {
        let row = |of: &Pixels| of[(y * SIZE.0 as usize + left) * 4..(y * SIZE.0 as usize + right) * 4].to_vec();
        for (p, q) in row(a).chunks_exact(4).zip(row(b).chunks_exact(4)) {
            let by = p.iter().zip(q).map(|(p, q)| p.abs_diff(*q)).max().unwrap_or(0);
            most = most.max(by);
            many += usize::from(by > 48);
        }
    }
    (most, many)
}

/// The pixels of the boxes that are not paper.
fn drawn(of: &Pixels) -> usize {
    of.chunks_exact(4).filter(|p| p[..3].iter().any(|c| *c < 200)).count()
}

/// Ai's twenty faces, as a mark's glyph and whole.
fn faces(canvas: &Canvas) {
    for (at, worn) in Expression::ENTRIES.into_iter().enumerate() {
        for (row, (size, glyph)) in [(74.0, true), (315.0, false), (110.0, false)].into_iter().enumerate() {
            if row == 1 && at >= 5 {
                continue;
            }
            let mut rig = AvatarRig::new(glyph, 7, false);
            rig.show(worn);
            let frame = rig.step(0.4, f32::NAN, f32::NAN, 0.0).clone();
            let (step, y) = [(78.0, 5.0), (319.0, 90.0), (156.0, 420.0)][row];
            let (x, y) =
                if row == 2 { ((at % 10) as f32 * step, y + (at / 10) as f32 * 160.0) } else { (at as f32 * step, y) };
            canvas.save();
            canvas.translate((x, y));
            ai_face::draw(canvas, (size, size), &frame, glyph);
            canvas.restore();
        }
    }
}

/// The window on the made-up deck, all of its cards foiled, with what is said of it put on Ai's panel.
fn window(chessy: bool, foil: &str) -> Host {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui");
    let loaded = builder::load(&builder::Source::Scene(fixtures.join("builder").display().to_string())).expect("loads");
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    host.set_window(SIZE.0 as u32, SIZE.1 as u32, 1.0);
    let talk = std::fs::read_to_string(fixtures.join("ai/charts.talk.json")).expect("a conversation");
    let talk: serde_json::Value = serde_json::from_str(&talk).expect("JSON");
    let connection: AiConnection = kotlinx::decode(&talk["connection"].to_string(), &SESSION_JSON).expect("made up");
    let session: AiSession = kotlinx::decode(&talk["session"].to_string(), &SESSION_JSON).expect("made up");
    host.app.update_settings(|s| {
        s.foil = foil.into();
        s.ai.enabled = true;
        s.ai.active = Some(connection.id.clone());
        s.ai.connections = vec![connection];
        if chessy {
            s.ai.persona = "chessy".into();
        }
    });
    hands::set_open(&mut host.app, true);
    host.app.with(|ai: &mut AiState, _| ai.show(if chessy { None } else { Some(session) }));
    for _ in 0..1_500 {
        host.dispatch(Input::Tick);
        host.lay_out();
        if !chessy || host.app.held::<Pictures>().is_some_and(|pictures| pictures.here().is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    neue_pages::ai::face::hold_still(&mut host.app, true);
    host
}

fn gl(tessellates: bool) -> Option<Gl> {
    let gl = Gl::new(tessellates);
    assert!(gl.is_some() || std::env::var("NEUE_GL").as_deref() != Ok("must"), "there is no GL here to draw with");
    if gl.is_none() {
        eprintln!("no EGL on this machine: what GL draws is held to nothing");
    }
    gl
}

const ALL: [usize; 4] = [0, 0, SIZE.0 as usize, SIZE.1 as usize];

#[test]
fn a_face_is_drawn_with_gl_as_it_is_without() {
    let Some(mut one) = gl(TESSELLATES) else { return };
    let made = both(&mut one, faces);
    let (most, many) = apart(&made, ALL);
    assert!(drawn(&made.1) > 50_000 && drawn(&made.0).abs_diff(drawn(&made.1)) < 200, "something of them is lost");
    assert!(many < 150, "{many} pixels differ, by {most} at the most");
    drop(one);
    // What was wrong is seen by this: by tessellating, every edge of a curve is a step.
    let Some(mut other) = gl(true) else { return };
    let (_, steps) = apart(&both(&mut other, faces), ALL);
    assert!(
        steps > 500 && steps > 5 * many.max(1),
        "{steps}: Skia smooths them now, and the choice may be looked at again"
    );
}

/// The most that two squares of eight pixels a side differ by, their pixels taken together: what is drawn, whatever its edges.
/// Chessy's picture made small is smoother by GL, which has smaller copies of it to draw from.
fn squares((a, b): &(Pixels, Pixels)) -> u32 {
    let (wide, high) = (SIZE.0 as usize, SIZE.1 as usize);
    let mean = |of: &Pixels, x: usize, y: usize, c: usize| {
        (0..64).map(|k| u32::from(of[((y * 8 + k / 8) * wide + x * 8 + k % 8) * 4 + c])).sum::<u32>() / 64
    };
    let mut most = 0;
    for (x, y) in (0..high / 8).flat_map(|y| (0..wide / 8).map(move |x| (x, y))) {
        most = (0..3).map(|c| mean(a, x, y, c).abs_diff(mean(b, x, y, c))).fold(most, u32::max);
    }
    most
}

/// The builder with its foiled deck, and beside it Ai with charts, then Chessy.
#[test]
fn the_window_is_drawn_with_gl_as_it_is_without() {
    let Some(mut one) = gl(TESSELLATES) else { return };
    for (chessy, foil) in [(false, "off"), (false, "holo"), (true, "off")] {
        let mut host = window(chessy, foil);
        let made = both(&mut one, |canvas| host.paint(canvas));
        let ((most, many), apart) = (apart(&made, ALL), squares(&made));
        let of =
            format!("chessy {chessy}, foil {foil}: {many} pixels differ, by {most} at the most; squares by {apart}");
        assert!(apart < 32 && drawn(&made.0) > 200_000, "{of}");
    }
}

/// The app put away and opened again (`shell.rs`, `end` and `begin`): a frame is asked for with nobody touching anything, though the
/// app has no focus yet, and that first frame covers all of the new surface with what stood there before.
#[test]
fn a_surface_made_again_is_drawn_whole_and_unasked() {
    let Some(mut one) = gl(TESSELLATES) else { return };
    for look in ["light", "dark", "material"] {
        let mut host = window(false, "off");
        host.app.update_settings(|s| {
            s.look = Some(look.into());
            s.material_motion = false;
        });
        host.invalidate();
        // As `Shell::draw` draws.
        let frame = |host: &mut Host, gl: &mut Gl| {
            let paper = host.lay_out().expect("laid out").kit.colors.paper;
            neue_kit::grounds::page(gl.surface.canvas(), paper, None);
            host.paint(gl.surface.canvas());
            gl.skia.flush_and_submit();
            read(&mut gl.surface)
        };
        frame(&mut host, &mut one);
        let before = frame(&mut host, &mut one);
        host.set_focused(false);
        host.take_redraw();
        host.set_hidden(true);
        assert!(!host.take_redraw(), "{look}: nothing is drawn out of sight");
        one = one.again();
        host.set_hidden(false);
        assert!(host.take_redraw(), "{look}: nobody asked for the first frame");
        host.invalidate();
        let after = frame(&mut host, &mut one);
        let left = after.chunks_exact(4).filter(|p| p[..3] == [LEFT.r(), LEFT.g(), LEFT.b()]).count();
        let (most, many) = apart(&(before, after), ALL);
        assert!(left == 0 && most == 0, "{look}: {left} pixels never drawn, {many} drawn otherwise, by {most}");
    }
}

/// Kotlin's window samples her pictures by the graphics card, which sees how small a bent picture is drawn. Without one Skia does
/// not: her lines broke up, and her mouth was lost.
#[test]
fn chessy_is_drawn_small_without_gl_as_kotlins_window_draws_her() {
    let Some(mut gl) = gl(TESSELLATES) else { return };
    let (ours, kotlins) = (Assets::read().expect("her pictures"), Assets::read().expect("her pictures"));
    kotlins.as_kotlin_asks();
    let draws = |all: &Assets, size: f32, canvas: &Canvas| {
        for (at, worn) in Expression::ENTRIES.into_iter().take(8).enumerate() {
            canvas.save();
            canvas.translate(((at % 4) as f32 * 350.0, (at / 4) as f32 * 480.0));
            figure::still(canvas, size, all, worn, false);
            canvas.restore();
        }
    };
    // From the least she is ever drawn at.
    for size in [104.0, 132.0, 165.0, 198.0, 264.0, 330.0] {
        let made = each(&mut gl, |canvas| draws(&kotlins, size, canvas), |canvas| draws(&ours, size, canvas));
        let (most, many) = apart(&made, ALL);
        let of = format!("{size}: {many} pixels differ, by {most} at the most; squares by {}", squares(&made));
        assert!(squares(&made) < 6 && many < 30 && drawn(&made.0) > 8_000, "{of}");
    }
}

/// A picture put down flat, as every card is: Kotlin names the part it draws, and Skia then uses no mipmap either way.
#[test]
fn a_card_is_drawn_small_without_gl_as_it_is_with_it() {
    const BACK: &[u8] = include_bytes!("../../../../app/table/src/commonMain/composeResources/drawable/card_back.png");
    let Some(mut gl) = gl(TESSELLATES) else { return };
    let back = Image::from_encoded(Data::new_copy(BACK)).and_then(|b| b.make_raster_image(None, None)).expect("a card");
    let whole = Rect::from_iwh(back.width(), back.height());
    // `FilterQuality.Low`, `Medium` and `High`.
    let ways = [
        SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
        SamplingOptions::new(FilterMode::Linear, MipmapMode::Nearest),
        SamplingOptions::from(CubicResampler::mitchell()),
    ];
    for how in ways {
        let made = both(&mut gl, |canvas| {
            let mut left = 10.0;
            for wide in [40.0, 74.0, 102.0, 150.0, 210.0, 420.0] {
                let to = Rect::from_xywh(left, 20.0, wide, wide * 86.0 / 59.0);
                let part = Some((&whole, SrcRectConstraint::Strict));
                canvas.draw_image_rect_with_sampling_options(&back, part, to, how, &Paint::default());
                left += wide + 12.0;
            }
        });
        let (most, many) = apart(&made, ALL);
        assert!(many == 0 && squares(&made) < 4 && drawn(&made.0) > 100_000, "{how:?}: {most}, {}", squares(&made));
    }
}
