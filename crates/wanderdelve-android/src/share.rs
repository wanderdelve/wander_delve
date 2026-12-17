//! Android's share sheet, for sending a log somewhere from a phone.

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

/// Opens the share sheet with `text`, to send with whichever app is picked.
pub fn text(android: &AndroidApp, text: &str) {
    // SAFETY: the glue keeps the Java machine's pointer good for as long as the app runs.
    #[allow(unsafe_code)]
    let vm = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
    if let Err(e) = vm.attach_current_thread(|env| send(env, android, text)) {
        tracing::warn!("couldn't open the share sheet: {e}");
    }
}

/// Starts an `Intent.ACTION_SEND` of `text` from the app's activity.
fn send(env: &mut Env, android: &AndroidApp, text: &str) -> jni::errors::Result<()> {
    let raw = android.activity_as_ptr() as jni::sys::jobject;
    // SAFETY: it's the activity's global reference, which lasts as long as `android` does, and
    // this only borrows it.
    #[allow(unsafe_code)]
    let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
    let action = env.new_string("android.intent.action.SEND")?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    let kind = env.new_string("text/plain")?;
    env.call_method(
        &intent,
        jni_str!("setType"),
        jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&kind)],
    )?;
    let (extra, text) = (
        env.new_string("android.intent.extra.TEXT")?,
        env.new_string(text)?,
    );
    env.call_method(
        &intent,
        jni_str!("putExtra"),
        jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&extra), JValue::Object(&text)],
    )?;
    let sheet = env.call_static_method(
        jni_str!("android/content/Intent"),
        jni_str!("createChooser"),
        jni_sig!("(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;"),
        &[JValue::Object(&intent), JValue::Object(&JObject::null())],
    )?;
    let sheet = sheet.l()?;
    env.call_method(
        &*activity,
        jni_str!("startActivity"),
        jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::Object(&sheet)],
    )?;
    Ok(())
}
