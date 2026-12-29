//! The program's own end, once everything owed is kept (B1411). What C and C++ do as a program exits is not done: Skia keeps the
//! fonts it shapes with until then and lets go of them there, and a thread that is still laying out words has them in its hands.
//! It crashed so, after everything was kept and the log had said that the app closed.

use std::io::Write;

/// The process ended with `code`, and no thread of its own waited for.
pub fn now(code: u8) -> ! {
    // The standard library's own words wait for a line's end, and nothing says them after this.
    let _ = std::io::stdout().flush();
    let code = i32::from(code);
    #[cfg(unix)]
    signal_hook::low_level::exit(code);
    // Windows ends every other thread first, and what was registered for C's own exit is not run by this.
    #[cfg(not(unix))]
    std::process::exit(code)
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::{Command, Output};
    use std::sync::Arc;

    use neue_host::last::Last;
    use neue_host::log::Log;
    use neue_kit::fonts::{Fonts, MONO};
    use neue_kit::text::{self, Raster};
    use neue_kit::tokens::TypeRole;
    use neue_profile::DataRoot;

    use crate::crashes;

    /// The folder of the child this process is.
    const CHILD: &str = "NEUE_ENDS_CHILD";
    const THREADS: usize = 3;

    /// Words laid out on threads of their own for as long as the process stands; back once each is at it.
    fn words_for_ever() {
        let (says, hears) = std::sync::mpsc::channel();
        for thread in 0..THREADS {
            let says = says.clone();
            std::thread::spawn(move || {
                let fonts = Fonts::new().expect("the fonts");
                let role = TypeRole {
                    font: MONO.to_string(),
                    weight: 400,
                    size: 14.0,
                    line_height: 20.0,
                    letter_spacing_thousandths_of_em: 0.0,
                };
                for n in 0_u64.. {
                    // Never the same words twice: those laid out already are remembered.
                    let words = format!("Lantern {thread} of {n}, and {} more", n.wrapping_mul(7919));
                    let _ = text::words(&fonts, &role, skia_safe::Color::BLACK, 1.0, Raster::compose(), &words);
                    if n == 20 {
                        let _ = says.send(());
                    }
                }
            });
        }
        (0..THREADS).for_each(|_| hears.recv().expect("it is at it"));
    }

    fn child(of: &str) -> Output {
        Command::new(std::env::current_exe().expect("this test"))
            .args(["--exact", "ends::tests::a_thread_at_its_words_is_no_crash_as_the_program_ends", "--nocapture"])
            .env(CHILD, of)
            .output()
            .expect("a child")
    }

    /// B1411. The code is the one asked for, what was half said is said, and the next start finds a run that closed.
    #[test]
    fn a_thread_at_its_words_is_no_crash_as_the_program_ends() {
        if let Some(folder) = std::env::var_os(CHILD) {
            crashes::begun(DataRoot::open_at(folder.as_ref()).expect("the folder"), "0.0.0", "a test");
            words_for_ever();
            crashes::closed(&Last::default());
            print!("half a line");
            super::now(7);
        }
        for turn in 0..10 {
            let dir = tempfile::tempdir().expect("a folder");
            let ended = child(dir.path().to_str().expect("its name"));
            let said = String::from_utf8_lossy(&ended.stdout);
            assert_eq!(ended.status.code(), Some(7), "{turn}: {:?}, {said}", ended.status);
            assert!(said.ends_with("half a line"), "{turn}: {said}");
            let next = Log::started(Arc::new(DataRoot::open_at(dir.path()).expect("the folder")), "the next start");
            assert!(next.previous.is_some_and(|last| last.closed), "{turn}");
            assert!(!dir.path().join(neue_host::crash::CRASH_FILE).exists(), "{turn}");
        }
    }

    /// Whichever way the app ends, it is after its close, and by the one way out.
    #[test]
    fn the_app_ends_here_alone_and_after_all_else() {
        let main = include_str!("main.rs");
        let of = main.split("\nfn main() {\n").nth(1).expect("it starts").split("\n}\n").next().expect("its end");
        assert!(of.ends_with("\n    ends::now(u8::from(ended != std::process::ExitCode::SUCCESS));"), "{of}");
        assert!(of.contains("let ended = run();"), "{of}");
        for (name, text) in
            [("main", main), ("crashes", include_str!("crashes.rs")), ("launch", include_str!("launch.rs"))]
        {
            let own = text.split("\n#[cfg(test)]\nmod tests").next().expect("its own");
            assert!(!own.contains("process::exit("), "{name}");
        }
    }
}
