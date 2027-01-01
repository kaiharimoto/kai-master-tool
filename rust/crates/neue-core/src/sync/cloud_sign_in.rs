//! `core/sync/CloudSignIn.kt`, with `CloudClients`: signing in to Google Drive in the system's own browser, by OAuth with
//! PKCE. The random parts are handed in from the platform's secure source, and the tokens are the caller's to keep in the
//! device's secret store.
//!
//! Parity lane: `sync-cloud`.

use super::cloud_stores::DRIVE_BOX;
use super::guide_merge::long;
use super::http::{Http, Request, field, form, json_object, url_decode, url_parameter};
use super::sha256;
use super::sync::SyncError;
use super::synced_prefs::GOOGLE_DRIVE;
use crate::kotlin;
use crate::kotlinx_class;
use crate::ydk::deck_exports::base64;

/// `Cloud`: a service signed in to.
#[derive(Debug, PartialEq, Eq)]
pub struct Cloud {
    /// Its id, which the settings name it by.
    pub id: &'static str,
    /// What the person calls it.
    pub label: &'static str,
    /// The page the browser opens.
    pub authorize: &'static str,
    /// Where a code becomes a token.
    pub token: &'static str,
    /// What is asked for: the app's own hidden folder and nothing else.
    pub scope: &'static str,
    /// Where the files are, said to the person.
    pub place: &'static str,
}

/// `Cloud.GOOGLE_DRIVE`.
pub const DRIVE: Cloud = Cloud {
    id: GOOGLE_DRIVE,
    label: "Google Drive",
    authorize: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    scope: "https://www.googleapis.com/auth/drive.appdata",
    place: "a hidden app folder in your Drive",
};

/// `Cloud.of(id)`.
#[must_use]
pub fn of(id: &str) -> Option<&'static Cloud> {
    (id == DRIVE.id).then_some(&DRIVE)
}

/// `CloudClients`: this app's registration with a service, which a release's build puts in and no other has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CloudClient<'a> {
    /// Its id; blank until the app is registered.
    pub id: &'a str,
    /// Google's secret for a desktop app, which it says is none.
    pub secret: &'a str,
}

impl CloudClient<'_> {
    /// `Cloud.ready`: the service is offered only once the app is registered with it.
    #[must_use]
    pub fn ready(&self) -> bool {
        !kotlin::is_blank(self.id)
    }
}

kotlinx_class! {
    /// `CloudTokens`: a signed-in account's, kept in the device's secret store.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CloudTokens {
        /// What a new access token is asked with.
        "refresh" => pub refresh: String = String::new(),
        /// What each call carries.
        "access" => pub access: String = String::new(),
        /// When that one runs out.
        "expiresAt" => pub expires_at: i64 = 0,
        /// Whose it is.
        "account" => pub account: String = String::new(),
    }
}

/// `CloudSignIn.PORT`.
pub const PORT: i32 = 53682;
/// `CloudSignIn.REDIRECT`: the one address the service sends the browser back to.
pub const REDIRECT: &str = "http://localhost:53682/";

/// `CloudSignIn.challenge(verifier)`: RFC 7636's `S256`.
#[must_use]
pub fn challenge(verifier: &str) -> String {
    let digest = sha256::digest(verifier.as_bytes());
    base64(&digest).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string()
}

/// `CloudSignIn.authorizeUrl(cloud, verifier, state)`: the page the browser opens.
#[must_use]
pub fn authorize_url(cloud: &Cloud, client: &CloudClient, verifier: &str, state: &str) -> String {
    let challenge = challenge(verifier);
    let params = [
        ("client_id", client.id),
        ("redirect_uri", REDIRECT),
        ("response_type", "code"),
        ("state", state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("scope", cloud.scope),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    let query: Vec<String> = params.iter().map(|(k, v)| format!("{k}={}", url_parameter(v))).collect();
    format!("{}?{}", cloud.authorize, query.join("&"))
}

/// `CloudSignIn.codeFrom(query, state)`: the code the browser came back with.
///
/// # Errors
///
/// The person said no, the service did, or the answer is to a sign-in this app did not begin.
pub fn code_from(query: &str, state: &str) -> Result<String, SyncError> {
    let query = query.strip_prefix('?').unwrap_or(query);
    let find = |key: &str| {
        let last = query.rsplit('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == key);
        last.map(|(_, v)| url_decode(v, true).unwrap_or_else(|| v.to_string()))
    };
    if let Some(error) = find("error") {
        return Err(SyncError::said(if error == "access_denied" {
            "Signing in was cancelled.".to_string()
        } else {
            format!("The service refused the sign-in ({error}).")
        }));
    }
    if find("state").as_deref() != Some(state) {
        return Err(SyncError::said("The sign-in did not come from this app. Try again."));
    }
    find("code").ok_or_else(|| SyncError::said("The service sent no sign-in code. Try again."))
}

/// `CloudSignIn.exchange(http, cloud, code, verifier, now)`: the code made into tokens.
///
/// # Errors
///
/// The service could not be reached or would not, or the person left its permission unticked.
pub fn exchange(
    http: &dyn Http,
    cloud: &Cloud,
    client: &CloudClient,
    code: &str,
    verifier: &str,
    now: i64,
) -> Result<CloudTokens, SyncError> {
    let fields =
        [("grant_type", "authorization_code"), ("code", code), ("redirect_uri", REDIRECT), ("code_verifier", verifier)];
    tokens(http, cloud, client, now, None, &fields)
}

/// `CloudSignIn.refresh(http, cloud, t, now)`: a new access token; the refresh token stays when the service sends no other.
///
/// # Errors
///
/// As [`exchange`], or the device was signed out.
pub fn refresh(
    http: &dyn Http,
    cloud: &Cloud,
    client: &CloudClient,
    t: &CloudTokens,
    now: i64,
) -> Result<CloudTokens, SyncError> {
    tokens(http, cloud, client, now, Some(t), &[("grant_type", "refresh_token"), ("refresh_token", &t.refresh)])
}

fn tokens(
    http: &dyn Http,
    cloud: &Cloud,
    client: &CloudClient,
    now: i64,
    old: Option<&CloudTokens>,
    asked: &[(&str, &str)],
) -> Result<CloudTokens, SyncError> {
    let mut fields = vec![("client_id", client.id)];
    if !kotlin::is_blank(client.secret) {
        fields.push(("client_secret", client.secret));
    }
    fields.extend(asked);
    let request = Request::new("POST", cloud.token.to_string())
        .with("application/x-www-form-urlencoded; charset=UTF-8", form(&fields).into_bytes());
    let answer = http.send(&request).map_err(|_| unreached(cloud))?;
    let read = json_object(&answer.text()).ok();
    let o = match read {
        Some(o) if answer.ok() => o,
        refused => {
            let why = refused.as_ref().map(|o| field(o, "error")).transpose()?.flatten();
            if why == Some("invalid_grant") {
                return Err(SyncError::SignIn(format!(
                    "{} has signed this device out. Sign in again in Settings › Data & offline › Device sync.",
                    cloud.label
                )));
            }
            let status = answer.status.to_string();
            return Err(SyncError::said(format!("{} would not sign in ({}).", cloud.label, why.unwrap_or(&status))));
        }
    };
    // Google lets the person untick the permission on its page: the token then opens nothing, and it is said now.
    if let Some(granted) = field(&o, "scope")?
        && cloud.scope.split(' ').any(|asked| !granted.split(' ').any(|g| g == asked))
    {
        return Err(SyncError::said(format!(
            "{} was not given leave to keep the app's files. Sign in again and tick {DRIVE_BOX}.",
            cloud.label
        )));
    }
    let access = field(&o, "access_token")?.unwrap_or("").to_string();
    field(&o, "expires_in")?;
    let expires = long(o.get("expires_in")).unwrap_or(3600);
    let kept = old.map_or("", |t| &t.refresh);
    Ok(CloudTokens {
        refresh: field(&o, "refresh_token")?.unwrap_or(kept).to_string(),
        access,
        // A minute early, so a token never runs out in the middle of a sync.
        expires_at: now.wrapping_add(expires.wrapping_sub(60).wrapping_mul(1000)),
        account: old.map(|t| t.account.clone()).unwrap_or_default(),
    })
}

pub(super) fn unreached(cloud: &Cloud) -> SyncError {
    SyncError::said(format!("{} could not be reached. Check that this device is online.", cloud.label))
}

/// `CloudSignIn.account(http, cloud, access)`: who signed in; empty when the service will not say.
#[must_use]
pub fn account(http: &dyn Http, access: &str) -> String {
    let mut request =
        Request::new("GET", "https://www.googleapis.com/drive/v3/about?fields=user(emailAddress)".to_string());
    request.headers.push(("Authorization", format!("Bearer {access}")));
    let said = || -> Option<String> {
        let o = json_object(&http.send(&request).ok()?.text()).ok()?;
        field(o.get("user")?.as_object()?, "emailAddress").ok()?.map(str::to_string)
    };
    said().unwrap_or_default()
}
