//! Where the phone's camera cuts into its screen, as the window's insets say.

use jni::objects::JValue;
use jni::{Env, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

/// The cutouts' rectangles, in the screen's pixels as left, top, right and bottom: none when
/// the screen has none, or the window can't say yet.
pub fn of(android: &AndroidApp) -> Vec<[f32; 4]> {
    // SAFETY: the glue keeps the Java machine's pointer good for as long as the app runs.
    #[allow(unsafe_code)]
    let vm = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
    let found = vm.attach_current_thread(|env| {
        env.with_local_frame(16, |env| -> jni::errors::Result<Vec<[f32; 4]>> {
            find(env, android)
        })
    });
    found.unwrap_or_else(|e| {
        tracing::warn!("couldn't find the screen's cutouts: {e}");
        Vec::new()
    })
}

fn find(env: &mut Env, android: &AndroidApp) -> jni::errors::Result<Vec<[f32; 4]>> {
    let activity = crate::share::activity(env, android)?;
    let window = env
        .call_method(
            &activity,
            jni_str!("getWindow"),
            jni_sig!("()Landroid/view/Window;"),
            &[],
        )?
        .l()?;
    let decor = env
        .call_method(
            &window,
            jni_str!("getDecorView"),
            jni_sig!("()Landroid/view/View;"),
            &[],
        )?
        .l()?;
    let insets = env
        .call_method(
            &decor,
            jni_str!("getRootWindowInsets"),
            jni_sig!("()Landroid/view/WindowInsets;"),
            &[],
        )?
        .l()?;
    if insets.is_null() {
        return Ok(Vec::new());
    }
    let cutout = env
        .call_method(
            &insets,
            jni_str!("getDisplayCutout"),
            jni_sig!("()Landroid/view/DisplayCutout;"),
            &[],
        )?
        .l()?;
    if cutout.is_null() {
        return Ok(Vec::new());
    }
    let rects = env
        .call_method(
            &cutout,
            jni_str!("getBoundingRects"),
            jni_sig!("()Ljava/util/List;"),
            &[],
        )?
        .l()?;
    let n = env
        .call_method(&rects, jni_str!("size"), jni_sig!("()I"), &[])?
        .i()?;
    let mut found = Vec::new();
    for k in 0..n {
        let rect = env
            .call_method(
                &rects,
                jni_str!("get"),
                jni_sig!("(I)Ljava/lang/Object;"),
                &[JValue::Int(k)],
            )?
            .l()?;
        let mut side =
            |name| -> jni::errors::Result<f32> { Ok(env.get_field(&rect, name, jni_sig!("I"))?.i()? as f32) };
        found.push([
            side(jni_str!("left"))?,
            side(jni_str!("top"))?,
            side(jni_str!("right"))?,
            side(jni_str!("bottom"))?,
        ]);
    }
    Ok(found)
}
