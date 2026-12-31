//! `RemoteDoor.jvm.kt`: the desk's switch for its remote: the server on this computer's home-network address while the
//! person keeps it open, and nothing listening otherwise. A phone has none: it is the remote.

use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed;
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_core::kotlin;
use neue_net::identity::Signs;
use neue_net::remote_server::{self, RemoteServer};

use super::desk::{self, App, RemoteDesk};
use super::{Files, mail_desk};

/// Under Ai's folder: the address the person picked, this desk's alone.
pub const CHOSEN: &str = "remote/interface";
/// Under Ai's folder: whether phones may come through the person's own door too ("on"), this desk's alone.
pub const THROUGH_DOOR: &str = "remote/through-door";

/// What the switch asks of the app round it.
pub trait Around: Send + Sync {
    /// `RemoteDoor.addresses()`: [`remote_server::addresses`].
    fn addresses(&self) -> Vec<(String, IpAddr)>;

    /// The desk's own identity, kept among the app's secrets (`Identity::kept`).
    ///
    /// # Errors
    ///
    /// None could be made.
    fn identity(&self) -> Result<Arc<dyn Signs>, String>;

    /// `DiagnosticLog.event`.
    fn log(&self, line: &str);

    /// Told of each phone as it is paired, off the window's thread.
    fn paired(&self, _: &RemoteDevice) {}

    /// The clock.
    fn now(&self) -> i64;
}

/// The desk's switch.
pub struct RemoteDoor {
    its: Its,
    open: Mutex<Option<(RemoteServer, IpAddr)>>,
}

#[derive(Clone)]
struct Its {
    app: Arc<dyn App>,
    files: Arc<dyn Files>,
    around: Arc<dyn Around>,
    /// Whether the door end is open, by which a phone is told where the person's own door is.
    through: Arc<AtomicBool>,
    /// The desk as its phones were to be shown it when that was last looked at.
    said: Arc<Mutex<Option<String>>>,
}

impl remote_server::Desk for Its {
    fn devices(&self) -> Vec<RemoteDevice> {
        remote_devices::read(self.files.read(remote_devices::PATH).as_deref())
    }

    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String> {
        let text = remote_devices::write(devices).map_err(|why| why.what)?;
        super::kept(&*self.files, remote_devices::PATH)?;
        self.files.write(remote_devices::PATH, Some(&text))
    }

    fn profiles(&self) -> Vec<String> {
        desk::profiles()
    }

    fn apply(&self, device: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        RemoteDesk::new(&*self.app, &*self.files).at(self.around.now()).apply(device, message)
    }

    fn log(&self, line: &str) {
        self.around.log(line);
    }

    fn paired(&self, device: &RemoteDevice) {
        self.around.paired(device);
    }

    fn feed(&self) -> String {
        remote_feed::encode(
            &RemoteDesk::new(&*self.app, &*self.files).through(self.through.load(Ordering::SeqCst)).feed(),
        )
        .unwrap_or_default()
    }

    fn now(&self) -> i64 {
        self.around.now()
    }
}

impl std::fmt::Debug for RemoteDoor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteDoor").field("open", &self.is_open()).finish_non_exhaustive()
    }
}

impl RemoteDoor {
    /// One that is shut.
    #[must_use]
    pub fn new(app: Arc<dyn App>, files: Arc<dyn Files>, around: Arc<dyn Around>) -> Self {
        Self { its: Its { app, files, around, through: Arc::default(), said: Arc::default() }, open: Mutex::default() }
    }

    fn held(&self) -> MutexGuard<'_, Option<(RemoteServer, IpAddr)>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `open`: whether it listens.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.held().is_some()
    }

    /// `addresses()`: each network's words, and its address.
    #[must_use]
    pub fn addresses(&self) -> Vec<(String, String)> {
        self.its.around.addresses().into_iter().map(|(words, at)| (words, at.to_string())).collect()
    }

    /// `chosen(ai)`: the address the person picked.
    #[must_use]
    pub fn chosen(&self) -> Option<String> {
        let text = self.its.files.read(CHOSEN)?;
        Some(kotlin::trim(&text).to_string()).filter(|t| !t.is_empty())
    }

    /// `choose(ai, address)`.
    ///
    /// # Errors
    ///
    /// It was not kept.
    pub fn choose(&self, address: &str) -> Result<(), String> {
        self.its.files.write(CHOSEN, Some(address))
    }

    /// `remoteMailDesk()`: the letters its phones sent through sync read, judged and done, and what they are shown written for
    /// them, after each sync. Whether anything was answered, for which the desk syncs again. It waits for the disk.
    ///
    /// # Errors
    ///
    /// As [`mail_desk::take`]'s.
    pub fn take_letters(&self) -> Result<bool, String> {
        let Its { app, files, around, through, .. } = &self.its;
        let now = around.now();
        let mut desk = RemoteDesk::new(&**app, &**files).through(through.load(Ordering::SeqCst)).at(now);
        mail_desk::take(&**files, &mut desk, || around.identity(), now)
    }

    /// `remoteTells(whole, now)`: before each sync, and each look whether one is needed: where the desk is another than it was at the last, what
    /// its phones are shown is written, so that this sync carries it. At rest nothing else would say so (B1190). It asks no network.
    /// Unless `whole`, how far the work has come is no news: it would call a sync of its own.
    ///
    /// # Errors
    ///
    /// As [`mail_desk::show`]'s.
    pub fn tells(&self, whole: bool) -> Result<(), String> {
        let Its { app, files, around, through, said } = &self.its;
        if !app.ai_on() || remote_devices::read(files.read(remote_devices::PATH).as_deref()).is_empty() {
            return Ok(());
        }
        let mut desk = RemoteDesk::new(&**app, &**files).through(through.load(Ordering::SeqCst));
        let words = remote_feed::encode(&desk.feed()).map_err(|why| why.what)?;
        let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
        if !whole && remote_mail::feed_rests(said.as_deref(), &words, around.now()) {
            return Ok(());
        }
        mail_desk::show(&**files, &mut desk, &*around.identity()?, around.now(), whole)?;
        *said = Some(words);
        Ok(())
    }

    /// `open(ai)`: listens on the address chosen, or the only one there is.
    ///
    /// # Errors
    ///
    /// Ai is off, there is no such address, or it cannot be listened on; the door is then shut.
    pub fn open(&self) -> Result<(), String> {
        let mut open = self.held();
        *open = None;
        self.its.through.store(false, Ordering::SeqCst);
        if !self.its.app.ai_on() {
            return Err(desk::AI_OFF.to_string());
        }
        let all = self.its.around.addresses();
        // One address: that one. Several: the person's choice, never a guess at which the phone shares.
        let at = match all.as_slice() {
            [] => {
                return Err(
                    "This computer has no private network address (Wi-Fi or a cable at home) to listen on.".to_string()
                );
            }
            [(_, only)] => *only,
            several => {
                let chosen = self.chosen();
                let pick = several.iter().find(|(_, at)| Some(at.to_string()) == chosen);
                pick.ok_or(
                    "This computer is on several networks: choose the one your phone is on, then open the door.",
                )?
                .1
            }
        };
        let not = |why: String| format!("The door could not open: {why}");
        let server = RemoteServer::new(self.its.around.identity().map_err(not)?, Box::new(self.its.clone()));
        server.start(at, 0).map_err(not)?;
        if self.through_door() {
            server.start_door_end().map_err(not)?;
            self.its.through.store(true, Ordering::SeqCst);
        }
        *open = Some((server, at));
        Ok(())
    }

    /// `throughDoor(ai)`: whether paired phones may also come through the person's own door. Off until they say so.
    #[must_use]
    pub fn through_door(&self) -> bool {
        self.its.files.read(THROUGH_DOOR).is_some_and(|t| kotlin::trim(&t) == "on")
    }

    /// `setThroughDoor(ai, on)`: at once either way: turned off, whoever came through it is let go of as the door opens
    /// afresh.
    ///
    /// # Errors
    ///
    /// Why the door could not open so; or it was not kept, and a door that could not be told to stay at home is shut.
    pub fn set_through_door(&self, on: bool) -> Result<(), String> {
        if let Err(why) = self.its.files.write(THROUGH_DOOR, Some(if on { "on" } else { "off" })) {
            if !on {
                self.close();
            }
            return Err(why);
        }
        {
            let open = self.held();
            let Some((server, _)) = &*open else { return Ok(()) };
            if on {
                let end = server.start_door_end();
                self.its.through.store(end.is_ok(), Ordering::SeqCst);
                return end.map(drop).map_err(|why| format!("The door end could not open: {why}"));
            }
        }
        self.open()
    }

    /// `doorEnd`: the port the person's own door hands a phone's connection to, while both are open.
    #[must_use]
    pub fn door_end(&self) -> Option<u16> {
        self.held().as_ref().and_then(|(server, _)| server.door_port())
    }

    /// `close()`: nothing listens and nobody is left in. Called too as Ai is turned off.
    pub fn close(&self) {
        *self.held() = None;
        self.its.through.store(false, Ordering::SeqCst);
    }

    /// `pairingCode()`: a window for one phone, and its code's words.
    ///
    /// # Errors
    ///
    /// The door is shut.
    pub fn pairing_code(&self) -> Result<String, String> {
        let open = self.held();
        let (server, at) = open.as_ref().ok_or("Open the door first.")?;
        server.open_window(*at)
    }

    /// `windowLeft()`: the seconds that window has left.
    #[must_use]
    pub fn window_left(&self) -> i64 {
        self.held().as_ref().map_or(0, |(server, _)| server.window_left())
    }

    /// `devices(ai)`: the phones paired.
    #[must_use]
    pub fn devices(&self) -> Vec<RemoteDevice> {
        remote_server::Desk::devices(&self.its)
    }

    /// `revoke(ai, fingerprint)`: a phone let go, its connections with it.
    ///
    /// # Errors
    ///
    /// It could not be taken out of what is kept, and may come back.
    pub fn revoke(&self, fingerprint: &str) -> Result<(), String> {
        if let Some((server, _)) = &*self.held() {
            return server.revoke(fingerprint);
        }
        let left = remote_devices::revoke(&self.devices(), fingerprint);
        remote_server::Desk::save(&self.its, &left)
    }
}
