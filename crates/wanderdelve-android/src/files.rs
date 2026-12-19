//! Picking files with the OS's own picker, which the app's activity shows
//! (`java/com/wanderdelve/game/GameActivity.java`).

use std::path::PathBuf;

use jni::objects::{JString, JValue};
use jni::{JavaVM, jni_sig, jni_str};
use wanderdelve_client::pick::Files;
use winit::platform::android::activity::AndroidApp;

pub struct Picker(pub AndroidApp);

impl Files for Picker {
    fn pick(&self, many: bool) -> Result<Vec<PathBuf>, String> {
        // SAFETY: the glue keeps the Java machine's pointer good for as long as the app runs.
        #[allow(unsafe_code)]
        let vm = unsafe { JavaVM::from_raw(self.0.vm_as_ptr().cast()) };
        let paths = vm.attach_current_thread(|env| {
            env.with_local_frame(16, |env| -> jni::errors::Result<String> {
                let activity = crate::share::activity(env, &self.0)?;
                let paths = env
                    .call_method(
                        &activity,
                        jni_str!("pick"),
                        jni_sig!("(Z)Ljava/lang/String;"),
                        &[JValue::Bool(many)],
                    )?
                    .l()?;
                env.cast_local::<JString>(paths)?.try_to_string(env)
            })
        });
        match paths {
            Ok(paths) => Ok(paths.lines().map(PathBuf::from).collect()),
            Err(e) => {
                tracing::warn!("couldn't pick a file: {e}");
                Err(e.to_string())
            }
        }
    }
}
