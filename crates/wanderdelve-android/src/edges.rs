//! The bottom of the screen's sides, taken back from the phone's back swipe for the stick, jump and
//! the last register, which sit there.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use jni::objects::{JObject, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};
use wanderdelve_client::touch::{KEPT, SIDE};
use winit::platform::android::activity::AndroidApp;

/// Which edges it's taken.
#[derive(Default)]
pub struct Edges {
    /// The size of the screen it last took them on, wide and tall in one number, or 0.
    taken: Arc<AtomicU64>,
}

impl Edges {
    /// Takes the bottom of each side, if it hasn't on a screen of this size and turn. Where the
    /// window can't yet, the next asking tries again.
    pub fn keep(&self, android: &AndroidApp) {
        let Some(window) = android.native_window() else {
            return;
        };
        let (w, h) = (window.width(), window.height());
        let size = (w as u64) << 32 | h as u64;
        // Dots to one of the phone's points, as its density over the plain one.
        let Some(scale) = android.config().density().map(|d| d as f32 / 160.0) else {
            return;
        };
        if self.taken.swap(size, Ordering::Relaxed) == size {
            return;
        }
        let side = (SIDE * scale).round() as i32;
        let top = (h - (KEPT * scale) as i32).max(0);
        let rects = [[0, top, side, h], [w - side, top, w, h]];
        let (app, taken) = (android.clone(), self.taken.clone());
        // The window's is for the thread its interface runs on.
        android.run_on_java_main_thread(Box::new(move || {
            // SAFETY: the glue keeps the Java machine's pointer good for as long as the app runs.
            #[allow(unsafe_code)]
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
            match vm.attach_current_thread(|env| env.with_local_frame(16, |env| take(env, &app, &rects))) {
                Ok(()) => tracing::info!(?rects, "took the bottom of the screen's sides"),
                Err(e) => {
                    tracing::warn!("couldn't take the bottom of the screen's sides: {e}");
                    taken.store(0, Ordering::Relaxed);
                }
            }
        }));
    }
}

/// Keeps the phone's swipes out of `rects`, each the window's pixels as left, top, right and
/// bottom.
fn take(env: &mut Env, android: &AndroidApp, rects: &[[i32; 4]]) -> jni::errors::Result<()> {
    let activity = crate::share::activity(env, android)?;
    let window = env
        .call_method(
            &activity,
            jni_str!("getWindow"),
            jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;
    let list: JObject = env.new_object(jni_str!("java/util/ArrayList"), jni_sig!("()V"), &[])?;
    for rect in rects {
        let sides = rect.map(JValue::Int);
        let rect = env.new_object(jni_str!("android/graphics/Rect"), jni_sig!("(IIII)V"), &sides)?;
        env.call_method(
            &list,
            jni_str!("add"),
            jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::Object(&rect)],
        )?;
    }
    env.call_method(
        &window,
        jni_str!("setSystemGestureExclusionRects"),
        jni_sig!("(Ljava/util/List;)V"),
        &[JValue::Object(&list)],
    )?;
    Ok(())
}
