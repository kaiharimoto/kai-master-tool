//! A program and everything it began, ended together.
//!
//! On Linux and the Mac it runs in a session of its own, away from any terminal the app was opened from, and the session's
//! group is what a signal goes to: asked to end first, as Kotlin asks, and made to [`GRACE`] later. A small shell beside it
//! holds a pipe of the app's and nothing else; when the app is gone, crash or kill included, the pipe closes and the shell
//! ends the group. What leaves the group on purpose is out of reach.
//!
//! On Windows it runs in a job, joined before its first instruction. A job is ended whole, and the system ends it when the
//! app's handle to it closes, which a crash does too.

use std::io::{Read, Write};
use std::time::Duration;

#[cfg(not(target_os = "android"))]
pub(super) use desk::{Tree, begin};
#[cfg(target_os = "android")]
pub(super) use none::{Tree, begin};

/// How long what a program left running behind it may go on writing once it has ended itself.
pub(super) const LEFT: Duration = Duration::from_secs(2);

/// What a program is spoken with.
pub(super) struct Pipes {
    pub(super) stdin: Box<dyn Write + Send>,
    pub(super) stdout: Box<dyn Read + Send>,
    pub(super) stderr: Box<dyn Read + Send>,
}

#[cfg(target_os = "android")]
#[allow(clippy::unused_self)] // As the desk's.
mod none {
    use std::io;
    use std::sync::mpsc::Receiver;

    use super::Pipes;

    /// None is ever begun here.
    #[derive(Debug, Clone)]
    pub struct Tree;

    pub fn begin(_: &super::super::Launch, _: &std::ffi::OsStr) -> io::Result<(Tree, Pipes)> {
        Err(io::Error::other("it runs on the desktop app only"))
    }

    impl Tree {
        pub fn wait(&self, _: &Receiver<()>) -> i32 {
            -1
        }

        pub fn end(&self) {}

        pub fn kill(&self) {}
    }
}

#[cfg(not(target_os = "android"))]
mod desk {
    use std::ffi::OsStr;
    use std::io;
    use std::process::{Command, Stdio};
    use std::sync::mpsc::Receiver;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

    use process_wrap::std::{ChildWrapper, CommandWrap};

    use super::{LEFT, Pipes};
    use crate::programs::Launch;

    /// How long a program asked to end has to do it.
    #[cfg(unix)]
    const GRACE: std::time::Duration = std::time::Duration::from_millis(500);

    /// A program begun. Every copy is the same one.
    #[derive(Debug, Clone)]
    pub struct Tree(Arc<Its>);

    #[derive(Debug)]
    struct Its {
        system: system::System,
        /// The program, until its end is waited for.
        child: Mutex<Option<Box<dyn ChildWrapper>>>,
        state: Mutex<State>,
        changed: Condvar,
    }

    #[derive(Debug, Default)]
    struct State {
        /// It is being ended: nothing it left behind is waited for.
        ending: bool,
        /// It is gone and its number may be another's: nothing more is sent to it.
        over: bool,
    }

    fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
        lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(launch: &Launch, path: &OsStr) -> io::Result<(Tree, Pipes)> {
        let (program, args) = launch.args.split_first().ok_or(io::ErrorKind::InvalidInput)?;
        let mut command = Command::new(program);
        command.args(args).env("PATH", path).envs(launch.env.iter().map(|(k, v)| (k, v)));
        if let Some(folder) = &launch.work_dir {
            command.current_dir(folder);
        }
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = system::apart(CommandWrap::from(command)).spawn()?;
        let pipes = (child.stdin().take(), child.stdout().take(), child.stderr().take());
        let system = system::System::of(&*child);
        let (system, (Some(stdin), Some(stdout), Some(stderr))) = (system, pipes) else {
            let _ = child.start_kill();
            let _ = child.wait();
            return Err(io::Error::other("it could not be spoken with"));
        };
        let its = Its { system, child: Mutex::new(Some(child)), state: Mutex::default(), changed: Condvar::new() };
        let pipes = Pipes { stdin: Box::new(stdin), stdout: Box::new(stdout), stderr: Box::new(stderr) };
        Ok((Tree(Arc::new(its)), pipes))
    }

    impl Tree {
        /// Its end waited for, and its exit code. What it left running has [`LEFT`] to finish writing, which `read` says by
        /// coming to its own end, and is then ended too. Waited for once: a second asks nothing and is answered -1.
        pub fn wait(&self, read: &Receiver<()>) -> i32 {
            let Some(mut child) = held(&self.0.child).take() else { return -1 };
            self.0.system.ended(&mut *child);
            if !held(&self.0.state).ending {
                let _ = read.recv_timeout(LEFT);
            }
            let mut state = held(&self.0.state);
            self.0.system.kill();
            self.0.system.let_go();
            state.over = true;
            // Its number is another's to have only from here on.
            let status = system::reaped(&mut *child);
            drop(state);
            self.0.changed.notify_all();
            status.map_or(-1, system::code)
        }

        /// `destroy()` of it and all it began: asked to end, and made to if it does not. Nobody waits for it here.
        pub fn end(&self) {
            #[cfg(unix)]
            {
                let mut state = held(&self.0.state);
                if state.over {
                    return;
                }
                state.ending = true;
                self.0.system.ask();
                drop(state);
                let its = self.clone();
                let begun = crate::programs::named("a command-line app's last moment", move || {
                    let state = held(&its.0.state);
                    let waited = its.0.changed.wait_timeout_while(state, GRACE, |state| !state.over);
                    drop(waited);
                    its.kill();
                });
                if begun.is_err() {
                    self.kill();
                }
            }
            #[cfg(windows)]
            self.kill();
        }

        /// `destroyForcibly()` of it and all it began.
        pub fn kill(&self) {
            let mut state = held(&self.0.state);
            state.ending = true;
            // Once it is over its number may be another's. No test holds this line: none can have the system give the
            // number out again.
            if !state.over {
                self.0.system.kill();
            }
        }
    }

    #[cfg(unix)]
    mod system {
        use std::io;
        use std::os::unix::process::ExitStatusExt;
        use std::process::{Child, Command, ExitStatus, Stdio};
        use std::sync::Mutex;

        use process_wrap::std::{ChildWrapper, CommandWrap, ProcessSession};
        use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

        /// The shell beside it: it waits for the end of a pipe nobody writes to, then ends the group.
        const WATCH: &str = "read -r _; kill -s KILL -- \"-$1\"";

        #[derive(Debug)]
        pub struct System {
            group: Option<Pid>,
            watch: Mutex<Option<Child>>,
        }

        pub fn apart(mut command: CommandWrap) -> CommandWrap {
            command.wrap(ProcessSession);
            command
        }

        impl System {
            pub fn of(child: &dyn ChildWrapper) -> Self {
                let id = child.id().to_string();
                let mut watch = Command::new("/bin/sh");
                watch.args(["-c", WATCH, "neue-watch", &id]).env_clear().current_dir("/");
                watch.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
                // Away from the app's own terminal too, whose Ctrl C would end it with the app.
                std::os::unix::process::CommandExt::process_group(&mut watch, 0);
                let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
                Self { group, watch: Mutex::new(watch.spawn().ok()) }
            }

            /// Waited for without letting go of its number.
            pub fn ended(&self, child: &mut dyn ChildWrapper) {
                let Some(id) = self.group else { return };
                while let Err(why) = waitid(WaitId::Pid(id), WaitIdOptions::EXITED | WaitIdOptions::NOWAIT) {
                    if why != rustix::io::Errno::INTR {
                        let _ = child.try_wait();
                        return;
                    }
                }
            }

            pub fn ask(&self) {
                self.signal(Signal::TERM);
            }

            pub fn kill(&self) {
                self.signal(Signal::KILL);
            }

            fn signal(&self, signal: Signal) {
                if let Some(group) = self.group {
                    let _ = kill_process_group(group, signal);
                }
            }

            /// The shell beside it is ended, and never acts on a number that is somebody else's.
            pub fn let_go(&self) {
                if let Some(mut watch) = super::held(&self.watch).take() {
                    let _ = watch.kill();
                    let _ = watch.wait();
                }
            }
        }

        pub fn reaped(child: &mut dyn ChildWrapper) -> io::Result<ExitStatus> {
            child.wait()
        }

        /// `exitValue()`: a signal is 128 and its number.
        pub fn code(status: ExitStatus) -> i32 {
            status.code().or_else(|| status.signal().map(|s| 128 + s)).unwrap_or(-1)
        }
    }

    #[cfg(windows)]
    #[allow(clippy::unused_self)] // As the other systems'.
    mod system {
        use std::any::Any;
        use std::io;
        use std::process::ExitStatus;

        use process_wrap::std::{
            ChildWrapper, CommandWrap, CreationFlags, JobObject, JobObjectChild, JobObjectHandle, KillOnDrop,
        };

        /// `CREATE_NO_WINDOW`.
        const NO_WINDOW: u32 = 0x0800_0000;

        #[derive(Debug)]
        pub struct System {
            job: Option<JobObjectHandle>,
        }

        pub fn apart(mut command: CommandWrap) -> CommandWrap {
            // The job is told by `KillOnDrop` to end with its last handle.
            command.wrap(CreationFlags(NO_WINDOW)).wrap(JobObject).wrap(KillOnDrop);
            command
        }

        impl System {
            pub fn of(child: &dyn ChildWrapper) -> Self {
                let job: &dyn Any = child.inner();
                Self { job: job.downcast_ref::<JobObjectChild>().map(|job| job.job_handle().clone()) }
            }

            /// The program itself waited for: what it began may go on for a moment.
            pub fn ended(&self, child: &mut dyn ChildWrapper) {
                let _ = child.inner_mut().inner_mut().wait();
            }

            pub fn kill(&self) {
                if let Some(job) = &self.job {
                    let _ = job.terminate(1);
                }
            }

            pub fn let_go(&self) {}
        }

        pub fn reaped(child: &mut dyn ChildWrapper) -> io::Result<ExitStatus> {
            // The one handle of its own keeps the code it ended with.
            child.inner_mut().inner_mut().wait()
        }

        pub fn code(status: ExitStatus) -> i32 {
            status.code().unwrap_or(-1)
        }
    }
}
