// Put this at the end of rust/crates/neue-host/tests/rest.rs. It prints what an awake face costs; at 201b35bde the open panel draws 80 frames a second.
fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let f: Vec<&str> = s.rsplit(')').next().unwrap().split_whitespace().collect();
    (f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap()) / 100.0
}

#[test]
fn attack_cost_of_an_awake_face() {
    let (_dir, root) = root();
    for (w, h, d) in [(1920u32, 1080u32, 1.0f32)] {
        for (what, panel, chessy, held) in [("held, panel shut", false, false, true), ("bar's face", false, false, false), ("panel open, greeting", true, false, false), ("Chessy, panel open", true, true, false)] {
            let (mut host, _) = open(&root, ("desk", w, h, d, false));
            let mut surface = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
            hold_still(&mut host.app, held);
            host.app.update_settings(|s| { s.ai.panel_open = panel; s.ai.enabled = true; let c: neue_core::stored::generated::AiConnection = neue_core::kotlinx::decode(r#"{"id":"c-1","provider":"compatible","label":"Paper","model":"m"}"#, &neue_core::ai::chat::SESSION_JSON).expect("c"); s.ai.active = Some(c.id.clone()); s.ai.connections = vec![c]; s.ai.persona = if chessy { "chessy" } else { "ai" }.into(); });
            host.dispatch(Input::Moved(900.0, 500.0));
            let run = |host: &mut Host, surface: &mut Surface, secs: u64| {
                let (mut frames, mut laid, mut painted) = (0, 0, Duration::ZERO);
                let until = Instant::now() + Duration::from_secs(secs);
                while Instant::now() < until {
                    let next = host.tick();
                    if host.take_redraw() {
                        let from = Instant::now();
                        host.lay_out().expect("a page");
                        laid += 1;
                        host.paint(surface.canvas());
                        painted += from.elapsed();
                        frames += 1;
                    }
                    let wait = next.map_or(Duration::from_millis(50), |at| at.saturating_duration_since(Instant::now()));
                    std::thread::sleep(wait.min(Duration::from_millis(50)));
                }
                (frames, laid, painted)
            };
            run(&mut host, &mut surface, 5);
            let from = cpu();
            let (frames, _, painted) = run(&mut host, &mut surface, 10);
            println!("shown {:?}", host.shell.wakes(&host.app, host.now()).is_some()); println!("COST {w}x{h} {what}: {:.1} frames/s, {:.1} ms a frame, cpu {:.0}% of a core", frames as f32 / 10.0, painted.as_secs_f64() * 1000.0 / f64::from(frames.max(1)), (cpu() - from) * 10.0);
        }
    }
}
