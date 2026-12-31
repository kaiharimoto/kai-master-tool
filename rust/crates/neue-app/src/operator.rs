//! Claude at your desk in this window ([`neue_operator`]): begun with the app, made to match its switches as they are at every
//! launch and after every change, and answered what only the window knows. Never a scene's.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use neue_core::stored::generated::OperatorPrefs;
use neue_host::Host;
use neue_net::knock::knock;
use neue_net::tunnel::Tunnel;
use neue_operator::center::{Center, Outside};
use neue_operator::desk::{CrewRuns, CrewWrites};
use neue_operator::window::{About, Window};
use neue_pages::lounge;
use neue_pages::operator::{self, AtDesk};
use neue_pages::shell::{App, Waker};
use neue_store::secrets::Secrets;
use winit::event_loop::EventLoopProxy;

use crate::launch::Launches;
use crate::versions::Versions;
use crate::{AppEvent, VERSION, crashes, zone};

/// The operator, while the app runs.
pub struct Operator {
    center: Arc<Center>,
    window: Window,
    tunnel: Tunnel,
    /// The switches as they were last made to match, and whether there was a token for the tunnel.
    applied: Option<(OperatorPrefs, bool)>,
    began: Instant,
    system: String,
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// What the operator shares with the page and the phones; none where nothing of it runs.
type Shared<T> = Option<Arc<T>>;

/// The app's operator, on its own folder; none where it has none. Nothing is opened until [`Operator::follow`].
/// `crews` keeps the crews' writes for the whole app, `runs` is the crews themselves, and `tunnel` is the one the Lounge's door has
/// too.
pub fn begin(
    app: &mut App,
    proxy: &EventLoopProxy<AppEvent>,
    secrets: Secrets,
    tunnel: Tunnel,
    (crews, runs): (Shared<dyn CrewWrites>, Shared<dyn CrewRuns>),
) -> Option<Operator> {
    let root = app.folder.clone()?;
    let kept = root.clone();
    let waker = Waker::default();
    let proxy = Mutex::new(proxy.clone());
    waker.bind(move || {
        // The window may have closed; then nobody answers.
        let _ = proxy.lock().unwrap_or_else(PoisonError::into_inner).send_event(AppEvent::Woken);
    });
    let window = Window::new(waker);
    let shown = app.waker.clone();
    let center = Center::new(Outside {
        secrets,
        root,
        version: VERSION.to_string(),
        now,
        zone: zone::ahead,
        says: Arc::new(crashes::event),
        window: window.clone(),
        tunnel: Some(tunnel.clone()),
        knocks: knock,
        crews,
        launch: Some(Arc::new(Launches::new(kept.clone()))),
        releases: Some(Arc::new(Versions { root: kept, version: VERSION })),
        runs,
        changed: Box::new(move || shown.wake()),
    });
    operator::stands(app, Arc::clone(&center) as Arc<dyn AtDesk>);
    Some(Operator {
        center,
        window,
        tunnel,
        applied: None,
        began: Instant::now(),
        system: format!("{} ({})", std::env::consts::OS, crate::memory::system()),
    })
}

impl Operator {
    /// What tells Claude of the app.
    pub fn center(&self) -> Arc<Center> {
        Arc::clone(&self.center)
    }

    /// Between two events: the server made to match the switches where they changed, and whatever it asked answered.
    pub fn follow(&mut self, host: &mut Host) {
        // A token pasted for the Lounge is this door's too.
        let now = (host.app.settings().operator.clone(), lounge::center::has_token(&host.app));
        if self.applied.as_ref() != Some(&now) {
            self.center.apply(&now.0);
            self.applied = Some(now);
        }
        let about = || About {
            version: VERSION.to_string(),
            system: self.system.clone(),
            ran: i64::try_from(self.began.elapsed().as_millis()).unwrap_or(i64::MAX),
            memory: crashes::health(),
            machine: crashes::machine(),
            tunnel: self.tunnel.runs().then(|| self.tunnel.wanting()),
        };
        self.window.answer(host, &about);
    }

    /// The app is closing.
    pub fn close(&self) {
        self.center.close();
    }
}
