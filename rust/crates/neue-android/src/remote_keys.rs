//! `PhoneKeys.kt` and `RemoteKeys.android.kt`: the phone's two keys for the remote, kept in Android's Keystore by
//! `apk/.../PhoneKeys.java`, which this asks by its class: the app's classes are found by no thread of Rust's own. Every
//! approval is signed inside a prompt of its own, which shows exactly the words it is handed.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use jni::errors::Result as Jni;
use jni::objects::{Global, JByteArray, JClass, JObject, JString, JValue, JValueOwned};
use jni::signature::MethodSignature;
use jni::strings::JNIStr;
use jni::{Env, JavaVM, jni_sig, jni_str};

use neue_ai::remote::phone_remote::Keys;
use neue_core::ai::remote::approval_key_plan::{self, ApprovalKeyPlan, NO_LOCK};
use neue_net::identity::Signs;

struct Java {
    keys: Global<JClass<'static>>,
    context: Global<JObject<'static>>,
}

static JAVA: OnceLock<Java> = OnceLock::new();
/// The one prompt that may wait, by its number.
static WAITS: Mutex<Option<(i64, Sender<Answer>)>> = Mutex::new(None);
static ASKS: AtomicI64 = AtomicI64::new(1);

type Answer = Result<Vec<u8>, String>;

/// Java's class and the app's context, handed over as the activity starts.
pub(crate) fn kept_by(keys: Global<JClass<'static>>, context: Global<JObject<'static>>) {
    let _ = JAVA.set(Java { keys, context });
}

fn waits() -> MutexGuard<'static, Option<(i64, Sender<Answer>)>> {
    WAITS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The owner's answer to the prompt `ask`; one to a prompt nobody waits on any more is let go of.
pub(crate) fn answered(ask: i64, answer: Answer) {
    if let Some((_, to)) = waits().take_if(|(waits, _)| *waits == ask) {
        let _ = to.send(answer);
    }
}

/// `does` on Java's class, on whichever thread asks.
fn java<T>(does: impl FnOnce(&mut Env<'_>, &Java) -> Jni<T>) -> Result<T, String> {
    let java = JAVA.get().ok_or("Open Neue first.")?;
    let vm = JavaVM::singleton().map_err(|why| why.to_string())?;
    crate::platform::attached(&vm, |env| does(env, java)).map_err(|why: jni::errors::Error| why.to_string())
}

/// A static method of the class.
fn call<'e>(
    env: &mut Env<'e>,
    java: &Java,
    name: &JNIStr,
    takes: &MethodSignature<'_, '_>,
    with: &[JValue<'_>],
) -> Jni<JValueOwned<'e>> {
    env.call_static_method(&java.keys, name, takes, with)
}

/// Bytes Java answers with; none for its null.
fn bytes(name: &JNIStr) -> Option<Vec<u8>> {
    java(|env, java| {
        let made = call(env, java, name, &jni_sig!("()[B"), &[])?.l()?;
        given(env, made)
    })
    .ok()?
}

fn given(env: &mut Env<'_>, made: JObject<'_>) -> Jni<Option<Vec<u8>>> {
    if made.is_null() {
        return Ok(None);
    }
    let made = env.cast_local::<JByteArray>(made)?;
    env.convert_byte_array(&made).map(Some)
}

/// The desk followed while the app is out of sight, said by a title and a line; or let go of (`DeskFollow.java`).
pub fn follow(following: Option<(&str, &str)>) {
    let _ = java(|env, java| {
        let context = JValue::Object(&java.context);
        let Some((title, line)) = following else {
            return call(env, java, jni_str!("letGo"), &jni_sig!("(Landroid/content/Context;)V"), &[context]).map(drop);
        };
        let (title, line) = (JString::from_str(env, title)?, JString::from_str(env, line)?);
        let takes = jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V");
        let with = [context, JValue::Object(&title), JValue::Object(&line)];
        call(env, java, jni_str!("follow"), &takes, &with).map(drop)
    });
}

/// A notification of the desk's: a later one of the same `key` takes its place.
pub fn notice(key: &str, title: &str, line: &str) {
    let _ = java(|env, java| {
        let key = JString::from_str(env, key)?;
        let (title, line) = (JString::from_str(env, title)?, JString::from_str(env, line)?);
        let takes = jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V");
        let with = [JValue::Object(&java.context), JValue::Object(&key), JValue::Object(&title), JValue::Object(&line)];
        call(env, java, jni_str!("notice"), &takes, &with).map(drop)
    });
}

/// Whether Android shows this app's notifications; or, `newly`, whether they are off that were on, asked and answered so once
/// (`PhoneKeys.notices`). On, where it does not say: nothing is said of it then.
pub fn notices(newly: bool) -> bool {
    let said = java(|env, java| {
        let with = [JValue::Object(&java.context), JValue::Bool(newly)];
        call(env, java, jni_str!("notices"), &jni_sig!("(Landroid/content/Context;Z)Z"), &with)?.z()
    });
    said.unwrap_or(!newly)
}

/// Ai answered with nobody looking: one notification, which the next takes the place of.
pub fn told(title: &str, line: &str) {
    let _ = java(|env, java| {
        let (title, line) = (JString::from_str(env, title)?, JString::from_str(env, line)?);
        let takes = jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V");
        let with = [JValue::Object(&java.context), JValue::Object(&title), JValue::Object(&line)];
        call(env, java, jni_str!("answered"), &takes, &with).map(drop)
    });
}

/// The app is looked at again: that notification has done its work.
pub fn seen() {
    let _ = java(|env, java| {
        let context = JValue::Object(&java.context);
        call(env, java, jni_str!("seen"), &jni_sig!("(Landroid/content/Context;)V"), &[context]).map(drop)
    });
}

/// The phone's keys.
#[derive(Debug, Clone, Copy, Default)]
pub struct PhoneKeys;

impl Keys for PhoneKeys {
    fn plan(&self) -> (ApprovalKeyPlan, Option<&'static str>) {
        let asks = |name: &JNIStr| {
            let said = java(|env, java| {
                let context = JValue::Object(&java.context);
                call(env, java, name, &jni_sig!("(Landroid/content/Context;)I"), &[context])?.i()
            });
            // Neither a no nor a yes is one that could not say.
            said.ok().filter(|said| *said >= 0).map(|said| said == 1)
        };
        let api = java(|env, java| call(env, java, jni_str!("api"), &jni_sig!("()I"), &[])?.i()).unwrap_or(0);
        approval_key_plan::read(api, || asks(jni_str!("lock")), || asks(jni_str!("biometric")))
    }

    fn make(&self) -> Result<(), String> {
        let (plan, why) = self.plan();
        if plan == ApprovalKeyPlan::Refuse {
            return Err(why.unwrap_or(NO_LOCK).to_string());
        }
        let not = java(|env, java| {
            let plan = JString::from_str(env, plan.name())?;
            let takes = jni_sig!("(Ljava/lang/String;)Ljava/lang/String;");
            let why = call(env, java, jni_str!("make"), &takes, &[JValue::Object(&plan)])?.l()?;
            if why.is_null() { Ok(None) } else { env.cast_local::<JString>(why)?.try_to_string(env).map(Some) }
        })?;
        not.map_or(Ok(()), Err)
    }

    fn approval_public(&self) -> Option<Vec<u8>> {
        bytes(jni_str!("approvalPublic"))
    }

    fn tls(&self) -> Option<Arc<dyn Signs>> {
        Some(Arc::new(Tls(bytes(jni_str!("tlsCertificate"))?)))
    }

    /// Waits for the owner, who may take their time. One prompt at a time: a second is refused while the first waits.
    fn sign(&self, words: &str, data: &[u8]) -> Result<Vec<u8>, String> {
        let (plan, why) = self.plan();
        if plan == ApprovalKeyPlan::Refuse {
            return Err(why.unwrap_or(NO_LOCK).to_string());
        }
        let ask = ASKS.fetch_add(1, Ordering::SeqCst);
        let (to, answer) = channel();
        {
            let mut waits = waits();
            if waits.is_some() {
                return Err("Another approval waits on this phone: answer it first.".to_string());
            }
            *waits = Some((ask, to));
        }
        let asked = java(|env, java| {
            let (plan, words) = (JString::from_str(env, plan.name())?, JString::from_str(env, words)?);
            let data = env.byte_array_from_slice(data)?;
            let with = [JValue::Long(ask), JValue::Object(&plan), JValue::Object(&words), JValue::Object(&data)];
            let takes = jni_sig!("(JLjava/lang/String;Ljava/lang/String;[B)V");
            call(env, java, jni_str!("approve"), &takes, &with).map(drop)
        });
        if let Err(why) = asked {
            answered(ask, Err(why));
        }
        answer.recv().unwrap_or_else(|_| Err("Not approved.".to_string()))
    }

    fn forget(&self) {
        let _ = java(|env, java| call(env, java, jni_str!("forget"), &jni_sig!("()V"), &[]).map(drop));
    }
}

/// Who the phone is to its desk: the Keystore's certificate, and its key's signature asked for each time.
#[derive(Debug)]
struct Tls(Vec<u8>);

impl Signs for Tls {
    fn certificate(&self) -> &[u8] {
        &self.0
    }

    fn sign(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        let signed = java(|env, java| {
            let data = env.byte_array_from_slice(data)?;
            let made = call(env, java, jni_str!("tlsSign"), &jni_sig!("([B)[B"), &[JValue::Object(&data)])?.l()?;
            given(env, made)
        })?;
        signed.ok_or_else(|| "This phone has no remote identity yet.".to_string())
    }
}
