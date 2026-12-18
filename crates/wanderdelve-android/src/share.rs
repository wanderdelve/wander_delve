//! Android's share sheet, for sending a log somewhere from a phone. A file goes into Downloads
//! first, where it's kept, and the sheet sends it from there.

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str};
use winit::platform::android::activity::AndroidApp;

/// Opens the share sheet with `text`, to send with whichever app is picked.
pub fn text(android: &AndroidApp, text: &str) {
    in_java(android, |env| send(env, android, Sent::Text(text)));
}

/// Saves `bytes` in Downloads as `name`, of the MIME type `kind`, and opens the share sheet with
/// it.
pub fn file(android: &AndroidApp, name: &str, kind: &str, bytes: &[u8]) {
    in_java(android, |env| {
        let saved = save(env, android, name, kind, bytes)?;
        send(env, android, Sent::File(kind, &saved))
    });
}

/// Runs `then` on the Java machine, saying if it failed.
fn in_java(android: &AndroidApp, then: impl FnOnce(&mut Env) -> jni::errors::Result<()>) {
    // SAFETY: the glue keeps the Java machine's pointer good for as long as the app runs.
    #[allow(unsafe_code)]
    let vm = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
    if let Err(e) = vm.attach_current_thread(then) {
        tracing::warn!("couldn't share: {e}");
    }
}

/// What's shared.
enum Sent<'a, 'local> {
    Text(&'a str),
    /// A saved file's MIME type and address.
    File(&'a str, &'a JObject<'local>),
}

/// The app's activity.
pub(crate) fn activity<'local>(
    env: &mut Env<'local>,
    android: &AndroidApp,
) -> jni::errors::Result<JObject<'local>> {
    let raw = android.activity_as_ptr() as jni::sys::jobject;
    // SAFETY: it's the activity's global reference, which lasts as long as `android` does, and
    // this only borrows it to make a local reference of its own.
    #[allow(unsafe_code)]
    let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
    env.new_local_ref(&*activity)
}

/// Writes `bytes` to a new file `name` in Downloads, and gives its address.
fn save<'local>(
    env: &mut Env<'local>,
    android: &AndroidApp,
    name: &str,
    kind: &str,
    bytes: &[u8],
) -> jni::errors::Result<JObject<'local>> {
    let activity = activity(env, android)?;
    let resolver = env
        .call_method(
            &activity,
            jni_str!("getContentResolver"),
            jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )?
        .l()?;
    let values = env.new_object(jni_str!("android/content/ContentValues"), jni_sig!("()V"), &[])?;
    for (key, value) in [("_display_name", name), ("mime_type", kind)] {
        let (key, value) = (env.new_string(key)?, env.new_string(value)?);
        env.call_method(
            &values,
            jni_str!("put"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
    }
    let downloads = env
        .get_static_field(
            jni_str!("android/provider/MediaStore$Downloads"),
            jni_str!("EXTERNAL_CONTENT_URI"),
            jni_sig!("Landroid/net/Uri;"),
        )?
        .l()?;
    let saved = env
        .call_method(
            &resolver,
            jni_str!("insert"),
            jni_sig!("(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;"),
            &[JValue::Object(&downloads), JValue::Object(&values)],
        )?
        .l()?;
    let out = env
        .call_method(
            &resolver,
            jni_str!("openOutputStream"),
            jni_sig!("(Landroid/net/Uri;)Ljava/io/OutputStream;"),
            &[JValue::Object(&saved)],
        )?
        .l()?;
    let array = env.byte_array_from_slice(bytes)?;
    env.call_method(
        &out,
        jni_str!("write"),
        jni_sig!("([B)V"),
        &[JValue::Object(&array)],
    )?;
    env.call_method(&out, jni_str!("close"), jni_sig!("()V"), &[])?;
    Ok(saved)
}

/// Starts an `Intent.ACTION_SEND` of what's `sent` from the app's activity.
fn send(env: &mut Env, android: &AndroidApp, sent: Sent<'_, '_>) -> jni::errors::Result<()> {
    let activity = activity(env, android)?;
    let action = env.new_string("android.intent.action.SEND")?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&action)],
    )?;
    let kind = env.new_string(match sent {
        Sent::Text(_) => "text/plain",
        Sent::File(kind, _) => kind,
    })?;
    env.call_method(
        &intent,
        jni_str!("setType"),
        jni_sig!("(Ljava/lang/String;)Landroid/content/Intent;"),
        &[JValue::Object(&kind)],
    )?;
    match sent {
        Sent::Text(text) => {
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
        }
        Sent::File(_, saved) => {
            let extra = env.new_string("android.intent.extra.STREAM")?;
            env.call_method(
                &intent,
                jni_str!("putExtra"),
                jni_sig!("(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;"),
                &[JValue::Object(&extra), JValue::Object(saved)],
            )?;
            // FLAG_GRANT_READ_URI_PERMISSION: the app picked may read the file.
            env.call_method(
                &intent,
                jni_str!("addFlags"),
                jni_sig!("(I)Landroid/content/Intent;"),
                &[JValue::Int(1)],
            )?;
        }
    }
    let sheet = env.call_static_method(
        jni_str!("android/content/Intent"),
        jni_str!("createChooser"),
        jni_sig!("(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;"),
        &[JValue::Object(&intent), JValue::Object(&JObject::null())],
    )?;
    let sheet = sheet.l()?;
    env.call_method(
        &activity,
        jni_str!("startActivity"),
        jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::Object(&sheet)],
    )?;
    Ok(())
}
