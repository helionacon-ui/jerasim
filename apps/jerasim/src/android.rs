//! Android: the activity as the app's platform (content rect, keyboard, Download/JeraSim through
//! MediaStore, files handed over with «Abrir con»/«Compartir») and the NativeActivity entry point.

use winit::platform::android::activity::AndroidApp;

struct Activity(AndroidApp);

impl crate::Platform for Activity {
    fn content_rect(&self) -> Option<[i32; 4]> {
        let r = self.0.content_rect();
        Some([r.left, r.top, r.right, r.bottom])
    }
    fn soft_keyboard(&self, show: bool) {
        if show { self.0.show_soft_input(true) } else { self.0.hide_soft_input(true) }
    }
    fn has_downloads(&self) -> bool {
        true
    }
    fn export_to_downloads(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
        dl::export(&self.0, name, bytes)
    }
    fn list_downloads(&self) -> Vec<String> {
        dl::list(&self.0).unwrap_or_default()
    }
    fn read_download(&self, name: &str) -> Result<Vec<u8>, String> {
        dl::read(&self.0, name)
    }
    fn take_opened_file(&self) -> Option<(String, Vec<u8>)> {
        dl::take_new_opened(&self.0)
    }
    fn open_url(&self, url: &str) -> bool {
        match dl::open_url(&self.0, url) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("open_url: {e}");
                false
            }
        }
    }
}

/// Copies files to and from the device's public Download/JeraSim folder with MediaStore, so
/// any file manager can see them and no storage permission is needed. All through JNI, since
/// MediaStore is a Java API; each call attaches to the JVM for the current thread.
#[allow(unsafe_code)]
mod dl {
    use jni::JavaVM;
    use jni::objects::{JObject, JValue};
    use winit::platform::android::activity::AndroidApp;

    const REL: &str = "Download/JeraSim";
    const REL_SLASH: &str = "Download/JeraSim/";

    fn e2s<E: std::fmt::Display>(e: E) -> String {
        e.to_string()
    }

    /// A Java String as a local object, ready to pass as an argument.
    fn jstr(env: &mut jni::JNIEnv, s: &str) -> Result<JObject<'static>, String> {
        let j = env.new_string(s).map_err(e2s)?;
        Ok(unsafe { JObject::from_raw(j.into_raw()) })
    }

    /// A Java String[] with the given elements.
    fn jstr_array(env: &mut jni::JNIEnv, items: &[&str]) -> Result<JObject<'static>, String> {
        let first = jstr(env, items.first().copied().unwrap_or(""))?;
        let arr = env.new_object_array(items.len() as i32, "java/lang/String", &first).map_err(e2s)?;
        for (i, s) in items.iter().enumerate().skip(1) {
            let v = jstr(env, s)?;
            env.set_object_array_element(&arr, i as i32, &v).map_err(e2s)?;
        }
        Ok(unsafe { JObject::from_raw(arr.into_raw()) })
    }

    fn put_string(env: &mut jni::JNIEnv, values: &JObject, key: &str, val: &str) -> Result<(), String> {
        let k = jstr(env, key)?;
        let v = jstr(env, val)?;
        env.call_method(values, "put", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&k), JValue::Object(&v)]).map_err(e2s)?;
        Ok(())
    }

    /// Attaches to the JVM and gives the content resolver and the Downloads collection URI.
    fn resolver_and_collection<'a>(env: &mut jni::JNIEnv<'a>, app: &AndroidApp) -> Result<(JObject<'a>, JObject<'a>), String> {
        let ctx = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let resolver = env.call_method(&ctx, "getContentResolver", "()Landroid/content/ContentResolver;", &[]).map_err(e2s)?.l().map_err(e2s)?;
        let collection = env
            .get_static_field("android/provider/MediaStore$Downloads", "EXTERNAL_CONTENT_URI", "Landroid/net/Uri;")
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        Ok((resolver, collection))
    }

    pub fn export(app: &AndroidApp, name: &str, bytes: &[u8]) -> Result<String, String> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
        let mut env = vm.attach_current_thread().map_err(e2s)?;
        let (resolver, collection) = resolver_and_collection(&mut env, app)?;
        // Replace a file of the same name instead of letting MediaStore make "name (1)".
        let _ = delete_named(&mut env, &resolver, &collection, name);
        let values = env.new_object("android/content/ContentValues", "()V", &[]).map_err(e2s)?;
        put_string(&mut env, &values, "_display_name", name)?;
        put_string(&mut env, &values, "relative_path", REL)?;
        put_string(&mut env, &values, "mime_type", "application/octet-stream")?;
        let uri = env
            .call_method(
                &resolver,
                "insert",
                "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
                &[JValue::Object(&collection), JValue::Object(&values)],
            )
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        if uri.is_null() {
            return Err("MediaStore no aceptó el archivo".into());
        }
        let os = env
            .call_method(&resolver, "openOutputStream", "(Landroid/net/Uri;)Ljava/io/OutputStream;", &[JValue::Object(&uri)])
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        let arr = env.byte_array_from_slice(bytes).map_err(e2s)?;
        let arr_obj = unsafe { JObject::from_raw(arr.into_raw()) };
        env.call_method(&os, "write", "([B)V", &[JValue::Object(&arr_obj)]).map_err(e2s)?;
        env.call_method(&os, "flush", "()V", &[]).map_err(e2s)?;
        env.call_method(&os, "close", "()V", &[]).map_err(e2s)?;
        Ok(REL.into())
    }

    fn delete_named(env: &mut jni::JNIEnv, resolver: &JObject, collection: &JObject, name: &str) -> Result<(), String> {
        let sel = jstr(env, "relative_path=? AND _display_name=?")?;
        let args = jstr_array(env, &[REL_SLASH, name])?;
        env.call_method(
            resolver,
            "delete",
            "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I",
            &[JValue::Object(collection), JValue::Object(&sel), JValue::Object(&args)],
        )
        .map_err(e2s)?;
        Ok(())
    }

    pub fn list(app: &AndroidApp) -> Result<Vec<String>, String> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
        let mut env = vm.attach_current_thread().map_err(e2s)?;
        let (resolver, collection) = resolver_and_collection(&mut env, app)?;
        let proj = jstr_array(&mut env, &["_display_name"])?;
        let sel = jstr(&mut env, "relative_path=?")?;
        let args = jstr_array(&mut env, &[REL_SLASH])?;
        let null = JObject::null();
        let cursor = env
            .call_method(
                &resolver,
                "query",
                "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                &[JValue::Object(&collection), JValue::Object(&proj), JValue::Object(&sel), JValue::Object(&args), JValue::Object(&null)],
            )
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        if cursor.is_null() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        loop {
            let has = env.call_method(&cursor, "moveToNext", "()Z", &[]).map_err(e2s)?.z().map_err(e2s)?;
            if !has {
                break;
            }
            let s = env.call_method(&cursor, "getString", "(I)Ljava/lang/String;", &[JValue::Int(0)]).map_err(e2s)?.l().map_err(e2s)?;
            if !s.is_null() {
                let js = unsafe { jni::objects::JString::from_raw(s.into_raw()) };
                let text: String = env.get_string(&js).map_err(e2s)?.into();
                out.push(text);
            }
        }
        env.call_method(&cursor, "close", "()V", &[]).map_err(e2s)?;
        Ok(out)
    }

    pub fn read(app: &AndroidApp, name: &str) -> Result<Vec<u8>, String> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
        let mut env = vm.attach_current_thread().map_err(e2s)?;
        let (resolver, collection) = resolver_and_collection(&mut env, app)?;
        let proj = jstr_array(&mut env, &["_id"])?;
        let sel = jstr(&mut env, "relative_path=? AND _display_name=?")?;
        let args = jstr_array(&mut env, &[REL_SLASH, name])?;
        let null = JObject::null();
        let cursor = env
            .call_method(
                &resolver,
                "query",
                "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                &[JValue::Object(&collection), JValue::Object(&proj), JValue::Object(&sel), JValue::Object(&args), JValue::Object(&null)],
            )
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        if cursor.is_null() {
            return Err(format!("no se encontró {name}"));
        }
        let has = env.call_method(&cursor, "moveToNext", "()Z", &[]).map_err(e2s)?.z().map_err(e2s)?;
        if !has {
            env.call_method(&cursor, "close", "()V", &[]).map_err(e2s)?;
            return Err(format!("no se encontró {name}"));
        }
        let id = env.call_method(&cursor, "getLong", "(I)J", &[JValue::Int(0)]).map_err(e2s)?.j().map_err(e2s)?;
        env.call_method(&cursor, "close", "()V", &[]).map_err(e2s)?;
        // uri = ContentUris.withAppendedId(collection, id)
        let uri = env
            .call_static_method(
                "android/content/ContentUris",
                "withAppendedId",
                "(Landroid/net/Uri;J)Landroid/net/Uri;",
                &[JValue::Object(&collection), JValue::Long(id)],
            )
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        let is = env
            .call_method(&resolver, "openInputStream", "(Landroid/net/Uri;)Ljava/io/InputStream;", &[JValue::Object(&uri)])
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        if is.is_null() {
            return Err(format!("no se pudo abrir {name}"));
        }
        read_stream(&mut env, &is)
    }

    /// Reads a Java InputStream to the end and closes it.
    fn read_stream(env: &mut jni::JNIEnv, is: &JObject) -> Result<Vec<u8>, String> {
        let buf = env.new_byte_array(8192).map_err(e2s)?;
        let buf_obj = unsafe { JObject::from_raw(buf.as_raw()) };
        let mut out = Vec::new();
        loop {
            let n = env.call_method(is, "read", "([B)I", &[JValue::Object(&buf_obj)]).map_err(e2s)?.i().map_err(e2s)?;
            if n < 0 {
                break;
            }
            if n > 0 {
                let mut chunk = vec![0i8; n as usize];
                env.get_byte_array_region(&buf, 0, &mut chunk).map_err(e2s)?;
                out.extend(chunk.into_iter().map(|b| b as u8));
            }
        }
        env.call_method(is, "close", "()V", &[]).map_err(e2s)?;
        Ok(out)
    }

    /// Hands a web address to whatever app opens links (the browser): an ACTION_VIEW intent.
    pub fn open_url(app: &AndroidApp, url: &str) -> Result<(), String> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(e2s)?;
        let mut env = vm.attach_current_thread().map_err(e2s)?;
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let jurl = jstr(&mut env, url)?;
        let uri = env
            .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&jurl)])
            .map_err(e2s)?
            .l()
            .map_err(e2s)?;
        let action = jstr(&mut env, "android.intent.action.VIEW")?;
        let intent = env
            .new_object("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", &[JValue::Object(&action), JValue::Object(&uri)])
            .map_err(e2s)?;
        let started = env.call_method(&activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&intent)]);
        if started.is_err() {
            // No app for links, or the call threw: clear it so later calls still work.
            let _ = env.exception_clear();
            return Err("no hay ninguna app que abra enlaces".into());
        }
        Ok(())
    }

    fn string_of(env: &mut jni::JNIEnv, obj: JObject) -> Option<String> {
        if obj.is_null() {
            return None;
        }
        let js = unsafe { jni::objects::JString::from_raw(obj.into_raw()) };
        env.get_string(&js).ok().map(|s| s.into())
    }

    /// A content URI's display name (the file name), via the OpenableColumns query.
    fn display_name(env: &mut jni::JNIEnv, resolver: &JObject, uri: &JObject) -> Option<String> {
        let proj = jstr_array(env, &["_display_name"]).ok()?;
        let null = JObject::null();
        let cursor = env
            .call_method(
                resolver,
                "query",
                "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                &[JValue::Object(uri), JValue::Object(&proj), JValue::Object(&null), JValue::Object(&null), JValue::Object(&null)],
            )
            .ok()?
            .l()
            .ok()?;
        if cursor.is_null() {
            return None;
        }
        let has = env.call_method(&cursor, "moveToNext", "()Z", &[]).ok()?.z().ok()?;
        let name = if has {
            let s = env.call_method(&cursor, "getString", "(I)Ljava/lang/String;", &[JValue::Int(0)]).ok()?.l().ok()?;
            string_of(env, s)
        } else {
            None
        };
        let _ = env.call_method(&cursor, "close", "()V", &[]);
        name
    }

    /// The URI of the last file opened, so a file isn't re-imported every frame.
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

    /// If a NEW file has been handed to the app («Abrir con» or «Compartir»), returns its name
    /// and bytes. Checked every frame, so it catches files opened while the app is running too
    /// (MainActivity.onNewIntent keeps getIntent() up to date).
    pub fn take_new_opened(app: &AndroidApp) -> Option<(String, Vec<u8>)> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let intent = env.call_method(&activity, "getIntent", "()Landroid/content/Intent;", &[]).ok()?.l().ok()?;
        if intent.is_null() {
            return None;
        }
        let action = env.call_method(&intent, "getAction", "()Ljava/lang/String;", &[]).ok()?.l().ok()?;
        let action = string_of(&mut env, action);
        // «Abrir con» passes the file as the intent's data; «Compartir» passes it as EXTRA_STREAM.
        let uri = match action.as_deref() {
            Some("android.intent.action.VIEW") => env.call_method(&intent, "getData", "()Landroid/net/Uri;", &[]).ok()?.l().ok()?,
            Some("android.intent.action.SEND") => {
                let key = jstr(&mut env, "android.intent.extra.STREAM").ok()?;
                env.call_method(&intent, "getParcelableExtra", "(Ljava/lang/String;)Landroid/os/Parcelable;", &[JValue::Object(&key)])
                    .ok()?
                    .l()
                    .ok()?
            }
            _ => return None,
        };
        if uri.is_null() {
            return None;
        }
        // Only act on a URI we haven't handled yet.
        let uri_str = env
            .call_method(&uri, "toString", "()Ljava/lang/String;", &[])
            .ok()
            .and_then(|v| v.l().ok())
            .and_then(|o| string_of(&mut env, o))
            .unwrap_or_default();
        {
            let mut last = LAST.lock().ok()?;
            if *last == uri_str || uri_str.is_empty() {
                return None;
            }
            *last = uri_str;
        }
        let resolver = env.call_method(&activity, "getContentResolver", "()Landroid/content/ContentResolver;", &[]).ok()?.l().ok()?;
        let name = display_name(&mut env, &resolver, &uri).unwrap_or_else(|| "importado.jsim".to_string());
        let is = env.call_method(&resolver, "openInputStream", "(Landroid/net/Uri;)Ljava/io/InputStream;", &[JValue::Object(&uri)]).ok()?.l().ok()?;
        if is.is_null() {
            return None;
        }
        let bytes = read_stream(&mut env, &is).ok()?;
        Some((name, bytes))
    }
}

/// The entry point NativeActivity calls (`android.app.lib_name` in the manifest).
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("JeraSim"));
    // The app's own external storage (no permission needed, which is what Google Play allows):
    // <storage>/Android/data/<package>/files, reachable over USB and, on Samsung, from «Mis
    // archivos». The files go in a JeraSim folder inside it.
    let data_dir = app.external_data_path().or_else(|| app.internal_data_path()).unwrap_or_else(|| std::path::PathBuf::from("."));
    let store = crate::files::Store::app_folder(&data_dir);
    let settings = app.internal_data_path().map(|d| d.join("settings.ron"));
    let options = eframe::NativeOptions { android_app: Some(app.clone()), persistence_path: settings, ..Default::default() };
    // A file opened with «Abrir con»/«Compartir» is picked up every frame (see logic()).
    let result =
        eframe::run_native(crate::APP_ID, options, Box::new(move |cc| Ok(Box::new(crate::App::with_store(cc, Box::new(Activity(app)), store)))));
    if let Err(e) = result {
        log::error!("JeraSim stopped: {e}");
    }
}
