//! The lock that has a phone's Wi-Fi pass on what's sent to everyone on it, such as a game saying
//! it's there, which it otherwise leaves out to save its battery.

use std::sync::{Arc, Mutex};

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

/// The lock, held while it's wanted and the app's in front.
#[derive(Clone)]
pub struct Multicast {
    android: AndroidApp,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    wanted: bool,
    in_front: bool,
    held: Option<Global<JObject<'static>>>,
}

impl Multicast {
    pub fn new(android: &AndroidApp) -> Multicast {
        Multicast {
            android: android.clone(),
            state: Arc::default(),
        }
    }

    /// Says whether the app's listening for games.
    pub fn want(&self, wanted: bool) {
        self.change(|state| state.wanted = wanted);
    }

    /// Says whether the app's in front.
    pub fn in_front(&self, front: bool) {
        self.change(|state| state.in_front = front);
    }

    /// Makes `change`, and takes or lets go of the lock as that asks.
    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.state.lock().unwrap();
        change(&mut state);
        let hold = state.wanted && state.in_front;
        if hold == state.held.is_some() {
            return;
        }
        // SAFETY: the glue keeps the Java machine's pointer good for as long as the app runs.
        #[allow(unsafe_code)]
        let vm = unsafe { JavaVM::from_raw(self.android.vm_as_ptr().cast()) };
        let held = state.held.take();
        let changed = vm.attach_current_thread(|env| {
            env.with_local_frame(16, |env| -> jni::errors::Result<_> {
                match held {
                    Some(lock) => release(env, &lock).map(|()| None),
                    None => acquire(env, &self.android).map(Some),
                }
            })
        });
        match changed {
            Ok(held) => {
                tracing::info!(held = held.is_some(), "the Wi-Fi's multicast lock");
                state.held = held;
            }
            Err(e) => tracing::warn!("couldn't change the Wi-Fi's multicast lock: {e}"),
        }
    }
}

fn acquire(env: &mut Env, android: &AndroidApp) -> jni::errors::Result<Global<JObject<'static>>> {
    let activity = crate::share::activity(env, android)?;
    // Its Wi-Fi manager is to come from the app, not its activity.
    let app = env
        .call_method(
            &activity,
            jni_str!("getApplicationContext"),
            jni_sig!("()Landroid/content/Context;"),
            &[],
        )?
        .l()?;
    let name = env.new_string("wifi")?;
    let wifi = env
        .call_method(
            &app,
            jni_str!("getSystemService"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    let tag = env.new_string("wanderdelve")?;
    let lock = env
        .call_method(
            &wifi,
            jni_str!("createMulticastLock"),
            jni_sig!("(Ljava/lang/String;)Landroid/net/wifi/WifiManager$MulticastLock;"),
            &[JValue::Object(&tag)],
        )?
        .l()?;
    env.call_method(&lock, jni_str!("acquire"), jni_sig!("()V"), &[])?;
    env.new_global_ref(&lock)
}

fn release(env: &mut Env, lock: &JObject) -> jni::errors::Result<()> {
    env.call_method(lock, jni_str!("release"), jni_sig!("()V"), &[])?;
    Ok(())
}
