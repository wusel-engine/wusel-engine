//! Android: the game in a NativeActivity (`main`, called by the
//! `android_main` of `android/`, which builds `libwusel_engine.so`).
//!
//! The game data is the player's own install, copied to the device. Looked for
//! in the app's own external folder (`Android/data/<package>/files/S4`, needs no
//! permission) and in a few shared-storage folders (need "all files access"),
//! or where the player says (the system's window for folders).
//! The other games: folders `S1`, `S2` and `S3` in the same places.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::{AndroidApp, WindowManagerFlags};
use wusel_match::{GameId, files, folders};

/// Where the game data may be (first match wins).
pub fn data_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(ext) = std::env::var_os("WUSEL_EXTERNAL").map(PathBuf::from) {
        v.push(ext.join("S4"));
        v.push(ext.clone());
    }
    for d in ["WuselEngine", "Wusel Engine", "S4", "Download/S4", "Download/WuselEngine", "Settlers4"] {
        v.push(storage().join(d));
    }
    v.extend(crate::platform::get().data_folders());
    v
}

/// Folders that may hold any of the games, or one folder for each.
pub fn games_folders() -> Vec<PathBuf> {
    let shared = storage();
    let mut v: Vec<PathBuf> = std::env::var_os("WUSEL_EXTERNAL").map(PathBuf::from).into_iter().collect();
    v.extend(["WuselEngine", "Wusel Engine", "Download/WuselEngine"].map(|d| shared.join(d)));
    let own = ["S1", "S2", "S3", "Settlers1", "Settlers2", "Settlers3"];
    v.extend(own.iter().flat_map(|d| [shared.join(d), shared.join("Download").join(d)]));
    v.extend(crate::platform::get().data_folders());
    v.retain(|p| p.is_dir());
    v
}

/// Look for the games in all these places, and use the first folder that holds
/// Settlers IV; false if none. A folder that also holds `S4_Main.exe` wins
/// over one without it.
pub fn locate_data() -> bool {
    let places = games_folders();
    files::add_folders(places.clone());
    let inside = places.iter().flat_map(|p| folders::games_in(p)).filter(|(g, _)| *g == GameId::S4).map(|(_, p)| p);
    let found: Vec<PathBuf> = data_candidates().into_iter().filter(|p| GameId::S4.is_in(p)).chain(inside).collect();
    let best = found
        .iter()
        .find(|p| wusel_formats::install::exe_path(p).is_some())
        .or(found.first())
        .cloned();
    match best {
        Some(p) => {
            log::info!("game data: {}", p.display());
            files::choose(GameId::S4, p);
            true
        }
        None => false,
    }
}

/// The game data was found but `S4_Main.exe` is not in it: the interface
/// reads the names of its texts and buttons from the executable, so without
/// it tabs, build buttons and many texts do not work.
pub fn exe_missing() -> Option<PathBuf> {
    let d = files::folder(GameId::S4)?;
    wusel_formats::install::exe_path(&d).is_none().then_some(d)
}

/// The folders of the games and the player's own computer players are still to be read.
static UNREAD: AtomicBool = AtomicBool::new(false);

/// Read what `main` has left for later: until its event loop runs, the system waits.
pub fn read_later() {
    if UNREAD.swap(false, Ordering::Relaxed) {
        read_places();
    }
}

fn read_places() {
    let begun = std::time::Instant::now();
    locate_data();
    crate::home::window::use_folders();
    crate::home::minds::install();
    log::info!("looked for the games in {:?}", begun.elapsed());
}

/// A property of the system (`adb shell setprop`), if it is set.
fn property(name: &std::ffi::CStr) -> Option<String> {
    unsafe extern "C" {
        fn __system_property_get(name: *const std::ffi::c_char, value: *mut std::ffi::c_char) -> std::ffi::c_int;
    }
    // (PROP_VALUE_MAX, with the zero at the end)
    let mut value = [0u8; 92];
    // SAFETY: both end with a zero, and there is room for the longest value
    let n = unsafe { __system_property_get(name.as_ptr(), value.as_mut_ptr().cast()) };
    let n = usize::try_from(n).ok().filter(|n| *n > 0)?;
    Some(String::from_utf8_lossy(value.get(..n)?).into_owned())
}

/// How much stack this thread has, to see in the log: whoever makes it here gives it 2 MB.
fn stack() -> usize {
    unsafe extern "C" {
        fn pthread_self() -> usize;
        fn pthread_getattr_np(thread: usize, attributes: *mut u64) -> i32;
        fn pthread_attr_getstacksize(attributes: *const u64, size: *mut usize) -> i32;
    }
    // (more than the system's own takes)
    let (mut attributes, mut size) = ([0; 16], 0);
    // SAFETY: both only write into what they are given
    unsafe {
        if pthread_getattr_np(pthread_self(), attributes.as_mut_ptr()) == 0 {
            pthread_attr_getstacksize(attributes.as_ptr(), &mut size);
        }
    }
    size
}

/// Run the game in the activity of `app` (a platform's own `android_main`
/// installs its `Platform` first, then calls this).
pub fn main(app: AndroidApp) {
    let notes = android_logger::AndroidLogger::new(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("wusel-engine")
            .with_filter(
                android_logger::FilterBuilder::new()
                    .parse("info,wgpu_core=warn,wgpu_hal=warn,naga=warn,symphonia_bundle_mp3=error")
                    .build(),
            ),
    );
    crate::report::notes::begin(Box::new(notes), log::LevelFilter::Info);
    log::info!("the program begins, with {} KB of stack", stack() >> 10);
    crate::crash::install();
    let _ = APP.set(app.clone());
    // SAFETY: still single-threaded here.
    unsafe {
        if let Some(p) = app.internal_data_path() {
            std::env::set_var("WUSEL_HOME", &p);
            std::env::set_var("HOME", &p);
        }
        if let Some(p) = app.external_data_path() {
            std::env::set_var("WUSEL_EXTERNAL", &p);
        }
        if property(c"debug.wusel.places").is_some_and(|v| v != "0") {
            std::env::set_var("WUSEL_PLACES", "1");
        }
    }
    // the platform's start (a launcher's extras become arguments)
    let launch_args = crate::platform::get().android_start();
    let clean = property(c"debug.wusel.clean").is_some_and(|v| v != "0").then(|| "--clean".to_string());
    crate::fresh::clean(launch_args.iter().cloned().chain(clean));
    crate::platform::get().init();
    crate::fresh::begin();
    // (all pages can wait for the games; a launcher's game cannot)
    if launch_args.is_empty() {
        UNREAD.store(true, Ordering::Relaxed);
    } else {
        read_places();
    }
    let el = match winit::event_loop::EventLoop::builder()
        .with_android_app(app)
        .build()
    {
        Ok(el) => el,
        Err(e) => {
            log::error!("event loop: {e}");
            crate::crash::report("failed to start", &format!("event loop: {e}"));
            return;
        }
    };
    log::info!("vanilla mode: {}", crate::vanilla());
    // a downloaded update goes to the system installer; then look for the next
    crate::updater::android_install(false);
    crate::updater::start();
    let args = match crate::parse_args_from(launch_args.into_iter()) {
        Ok(a) => a,
        Err(e) => {
            log::error!("{e:#}");
            return;
        }
    };
    if let Err(e) = crate::run_window(el, args) {
        log::error!("{e:#}");
        crate::crash::report(&format!("failed to start: {e}"), &format!("{e:#}"));
    }
    crate::fresh::run_again();
    quit();
}

/// Leave the app for good (Exit, or Back on the main menu). Android keeps the
/// process alive after `android_main` returns and calls it again on the next
/// launch, where winit refuses a second event loop ("EventLoop can't be
/// recreated"). So close the activity and its task, then end the process: the
/// next launch starts fresh.
pub fn quit() {
    with_activity(|env, activity| {
        env.call_method(activity, jni::jni_str!("finishAndRemoveTask"), jni::jni_sig!("()V"), &[])?;
        Ok(())
    });
    // give the system a moment to take the window down; a pending crash
    // report is sent on its own thread
    std::thread::sleep(std::time::Duration::from_millis(500));
    std::process::exit(0);
}

// ---- Java side (JNI): launcher extras, system settings -------------------

use jni::objects::{JObject, JObjectArray, JString, JValue};
use jni::{Env, JavaVM};

/// The application's package name.
pub fn package() -> String {
    static P: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        with_activity(|env, activity| {
            let s = env.call_method(activity, jni::jni_str!("getPackageName"), jni::jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
            let s = unsafe { JString::from_raw(env, s.into_raw()) };
            s.try_to_string(env)
        })
        .unwrap_or_default()
    })
    .clone()
}

/// Run `f` with the activity (JNI).
pub fn with_activity<T>(
    f: impl for<'j> FnOnce(&mut Env<'j>, &JObject<'j>) -> jni::errors::Result<T>,
) -> Option<T> {
    // ndk-context holds the Application (android-activity 0.6), not the
    // activity: take the activity from the AndroidApp
    let Some(app) = APP.get() else {
        log::warn!("jni: no activity yet");
        return None;
    };
    let ptr = app.activity_as_ptr();
    let ctx = ndk_context::android_context();
    // SAFETY: android-activity put the VM into ndk-context; `ptr` is its
    // global reference to the activity, valid while the AndroidApp lives.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) };
    let r = vm.attach_current_thread(|env: &mut Env<'_>| {
        let activity = unsafe { JObject::from_raw(env, ptr as jni::sys::jobject) };
        let r = f(env, &activity);
        // the activity reference is global and not ours to delete
        let _ = activity.into_raw();
        if r.is_err() {
            // a Java exception must not stay pending
            let _ = env.exception_clear();
        }
        r
    });
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            log::warn!("jni: {e}");
            None
        }
    }
}

/// A string extra of an intent.
pub fn string_extra(env: &mut Env<'_>, intent: &JObject<'_>, name: &str) -> jni::errors::Result<Option<String>> {
    let key = env.new_string(name)?;
    let v = env
        .call_method(
            intent,
            jni::jni_str!("getStringExtra"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&key)],
        )?
        .l()?;
    if v.is_null() {
        return Ok(None);
    }
    let s = unsafe { JString::from_raw(env, v.into_raw()) };
    Ok(Some(s.try_to_string(env)?))
}

/// A string-array extra of the activity's current intent.
pub fn string_array_extra(name: &str) -> Vec<String> {
    with_activity(|env, activity| {
        let intent = env
            .call_method(activity, jni::jni_str!("getIntent"), jni::jni_sig!("()Landroid/content/Intent;"), &[])?
            .l()?;
        if intent.is_null() {
            return Ok(Vec::new());
        }
        let key = env.new_string(name)?;
        let arr = env
            .call_method(
                &intent,
                jni::jni_str!("getStringArrayExtra"),
                jni::jni_sig!("(Ljava/lang/String;)[Ljava/lang/String;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        let mut out = Vec::new();
        if !arr.is_null() {
            let arr = unsafe { JObjectArray::<JObject>::from_raw(env, arr.into_raw()) };
            for i in 0..arr.len(env)? {
                let s = arr.get_element(env, i)?;
                if !s.is_null() {
                    let s = unsafe { JString::from_raw(env, s.into_raw()) };
                    out.push(s.try_to_string(env)?);
                }
            }
        }
        Ok(out)
    })
    .unwrap_or_default()
}

/// A string extra of the activity's current intent.
pub fn intent_string(name: &str) -> Option<String> {
    with_activity(|env, activity| {
        let intent = env
            .call_method(activity, jni::jni_str!("getIntent"), jni::jni_sig!("()Landroid/content/Intent;"), &[])?
            .l()?;
        if intent.is_null() {
            return Ok(None);
        }
        string_extra(env, &intent, name)
    })
    .flatten()
}

/// The activity got a new intent while running (`onNewIntent` in
/// `MainActivity.java`); checked at most a few times a second.
pub fn take_new_intent() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
            return false;
        }
        *last = Some(Instant::now());
    }
    with_activity(|env, activity| env.call_method(activity, jni::jni_str!("takeNewIntent"), jni::jni_sig!("()Z"), &[])?.z())
        .unwrap_or(false)
}

/// Start again in a fresh process with the launcher's new intent (winit
/// cannot make a second event loop in this one): `MainActivity` hands it
/// to `Restarter` (its own process), which ends this one and starts us.
pub fn restart() {
    let asked = with_activity(|env, activity| {
        env.call_method(activity, jni::jni_str!("restartWithIntent"), jni::jni_sig!("()V"), &[])?;
        Ok(())
    });
    if asked.is_some() {
        // Restarter ends this process
        std::thread::sleep(std::time::Duration::from_secs(3));
        log::warn!("restart: still running, leaving instead");
    }
    quit();
}

/// A web page in the browser.
pub fn open_web(url: &str) -> bool {
    let opened = with_activity(|env, activity| {
        let action = env.new_string("android.intent.action.VIEW")?;
        let url = env.new_string(url)?;
        let uri = env
            .call_static_method(
                jni::jni_str!("android/net/Uri"),
                jni::jni_str!("parse"),
                jni::jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&url)],
            )?
            .l()?;
        let intent = env.new_object(
            jni::jni_str!("android/content/Intent"),
            jni::jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            activity,
            jni::jni_str!("startActivity"),
            jni::jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
    opened.is_some()
}

/// `Context.getSystemService("clipboard")`.
fn clipboard_manager<'j>(env: &mut Env<'j>, activity: &JObject<'j>) -> jni::errors::Result<JObject<'j>> {
    let name = env.new_string("clipboard")?;
    env.call_method(
        activity,
        jni::jni_str!("getSystemService"),
        jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&name)],
    )?
    .l()
}

/// Puts a text on the system's clipboard. False: it is not there.
pub fn copy(text: &str) -> bool {
    let copied = with_activity(|env, activity| {
        let clipboard = clipboard_manager(env, activity)?;
        if clipboard.is_null() {
            return Ok(false);
        }
        let (label, text) = (env.new_string("Wusel Engine")?, env.new_string(text)?);
        let clip = env
            .call_static_method(
                jni::jni_str!("android/content/ClipData"),
                jni::jni_str!("newPlainText"),
                jni::jni_sig!("(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"),
                &[JValue::Object(&label), JValue::Object(&text)],
            )?
            .l()?;
        env.call_method(
            &clipboard,
            jni::jni_str!("setPrimaryClip"),
            jni::jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(true)
    });
    copied.unwrap_or(false)
}

/// The text on the system's clipboard, whoever has put it there. The system shows it only to the
/// app that the player is using.
pub fn paste() -> Option<String> {
    with_activity(|env, activity| {
        let clipboard = clipboard_manager(env, activity)?;
        if clipboard.is_null() {
            return Ok(None);
        }
        let clip = env
            .call_method(&clipboard, jni::jni_str!("getPrimaryClip"), jni::jni_sig!("()Landroid/content/ClipData;"), &[])?
            .l()?;
        if clip.is_null() || env.call_method(&clip, jni::jni_str!("getItemCount"), jni::jni_sig!("()I"), &[])?.i()? == 0 {
            return Ok(None);
        }
        let item = env
            .call_method(
                &clip,
                jni::jni_str!("getItemAt"),
                jni::jni_sig!("(I)Landroid/content/ClipData$Item;"),
                &[JValue::Int(0)],
            )?
            .l()?;
        // (chats copy with bold letters and the like: only the text of it)
        let text = env
            .call_method(
                &item,
                jni::jni_str!("coerceToText"),
                jni::jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                &[JValue::Object(activity)],
            )?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        let text = env.call_method(&text, jni::jni_str!("toString"), jni::jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        let text = unsafe { JString::from_raw(env, text.into_raw()) };
        Ok(Some(text.try_to_string(env)?))
    })
    .flatten()
}

/// The player has not allowed us yet to see their files.
pub fn needs_all_files_access() -> bool {
    with_activity(|env, activity| {
        Ok(!env.call_method(activity, jni::jni_str!("seesFiles"), jni::jni_sig!("()Z"), &[])?.z()?)
    })
    .unwrap_or(false)
}

/// Ask for it: Android 11+ has a page in its settings, older ones a question.
pub fn ask_files_access() {
    with_activity(|env, activity| {
        env.call_method(activity, jni::jni_str!("askForFiles"), jni::jni_sig!("()V"), &[])?;
        Ok(())
    });
}

/// Show the system's window for folders; false if there is none.
pub fn choose_folder() -> bool {
    with_activity(|env, activity| env.call_method(activity, jni::jni_str!("chooseFolder"), jni::jni_sig!("()Z"), &[])?.z())
        .unwrap_or(false)
}

/// The address of the folder chosen there, once; empty if the window was
/// closed without one, `None` while there is no answer.
pub fn take_folder() -> Option<String> {
    answer(jni::jni_str!("takeFolder"))
}

/// What a method of the activity without arguments says: a text or nothing.
fn answer(method: &'static jni::strings::JNIStr) -> Option<String> {
    with_activity(|env, activity| {
        let s = env.call_method(activity, method, jni::jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        if s.is_null() {
            return Ok(None);
        }
        let s = unsafe { JString::from_raw(env, s.into_raw()) };
        Ok(Some(s.try_to_string(env)?))
    })
    .flatten()
}

/// Show the system's window for files; false if there is none.
pub fn choose_files() -> bool {
    with_activity(|env, activity| env.call_method(activity, jni::jni_str!("chooseFiles"), jni::jni_sig!("()Z"), &[])?.z())
        .unwrap_or(false)
}

/// The files chosen there, once: copies that are ours. Empty if the window was
/// closed without any, `None` while there is no answer.
pub fn take_files() -> Option<Vec<PathBuf>> {
    answer(jni::jni_str!("takeFiles")).map(|all| all.lines().map(PathBuf::from).collect())
}

/// Copies of files that another app opened with the game or shared with it;
/// asked for at most a few times a second.
pub fn take_handed() -> Vec<PathBuf> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if last.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
        return Vec::new();
    }
    *last = Some(Instant::now());
    answer(jni::jni_str!("takeHanded")).map_or_else(Vec::new, |all| all.lines().map(PathBuf::from).collect())
}

/// The storage that the player sees in a file manager.
pub fn storage() -> PathBuf {
    static STORAGE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    STORAGE
        .get_or_init(|| {
            let asked = with_activity(|env, _| {
                let f = env
                    .call_static_method(
                        jni::jni_str!("android/os/Environment"),
                        jni::jni_str!("getExternalStorageDirectory"),
                        jni::jni_sig!("()Ljava/io/File;"),
                        &[],
                    )?
                    .l()?;
                let p = env.call_method(&f, jni::jni_str!("getAbsolutePath"), jni::jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
                let p = unsafe { JString::from_raw(env, p.into_raw()) };
                p.try_to_string(env)
            });
            asked.filter(|p| p.starts_with('/')).unwrap_or_else(|| "/storage/emulated/0".into()).into()
        })
        .clone()
}

/// The app's cache folder (downloaded updates go there for the installer).
pub fn cache_dir() -> Option<PathBuf> {
    with_activity(|env, activity| {
        let f = env.call_method(activity, jni::jni_str!("getCacheDir"), jni::jni_sig!("()Ljava/io/File;"), &[])?.l()?;
        let p = env.call_method(&f, jni::jni_str!("getAbsolutePath"), jni::jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        let p = unsafe { JString::from_raw(env, p.into_raw()) };
        Ok(PathBuf::from(p.try_to_string(env)?))
    })
}

/// Ask the system to install `name` from the cache's `updates` folder (the player confirms).
/// The activity does it: a thread of ours finds no classes of the app by their names.
pub fn install_update(name: &str) {
    let asked = with_activity(|env, activity| {
        let n = env.new_string(name)?;
        env.call_method(activity, jni::jni_str!("installUpdate"), jni::jni_sig!("(Ljava/lang/String;)Z"), &[JValue::Object(&n)])?.z()
    });
    if asked != Some(true) {
        log::warn!("update: the installer of the system did not open");
    }
}

static APP: std::sync::OnceLock<AndroidApp> = std::sync::OnceLock::new();

/// The system's keyboard on the screen. A view of the app has it and the text of the field; the
/// rules are in `wusel_input::entry`.
pub mod keyboard {
    use super::{answer, with_activity};
    use jni::objects::JValue;
    use wusel_input::entry::{Kind, Order, Said};

    /// How things are, if anything has changed since the last time.
    pub fn said() -> Option<Said> {
        Said::read(&answer(jni::jni_str!("takeTyped"))?)
    }

    pub fn tell(order: &Order) {
        let done = with_activity(|env, activity| {
            match order {
                Order::Show { turn, text, most, kind } => {
                    let kind = match kind {
                        Kind::Words => 0,
                        Kind::Code => 1,
                        Kind::Secret => 2,
                    };
                    let text = env.new_string(text)?;
                    let how = [JValue::Object(&text), JValue::Int(*turn), JValue::Int(*most as i32), JValue::Int(kind)];
                    env.call_method(activity, jni::jni_str!("showKeyboard"), jni::jni_sig!("(Ljava/lang/String;III)V"), &how)?;
                }
                Order::Correct { turn, text, seen } => {
                    let text = env.new_string(text)?;
                    let how = [JValue::Object(&text), JValue::Int(*turn), JValue::Int(*seen)];
                    env.call_method(activity, jni::jni_str!("correctKeyboard"), jni::jni_sig!("(Ljava/lang/String;II)V"), &how)?;
                }
                Order::Hide => _ = env.call_method(activity, jni::jni_str!("hideKeyboard"), jni::jni_sig!("()V"), &[])?,
            }
            Ok(())
        });
        if done.is_none() {
            log::warn!("the keyboard of the system did not hear {order:?}");
        }
    }
}

/// For work that lets the window wait, such as opening a match: until this is dropped, no finger
/// reaches the window. Android ends an app that leaves one unanswered for five seconds, and a slow
/// phone opens a large map for longer than that while its player presses the button once more.
pub struct Busy(());

impl Busy {
    pub fn new() -> Self {
        if let Some(app) = APP.get() {
            app.set_window_flags(WindowManagerFlags::NOT_TOUCHABLE, WindowManagerFlags::empty());
        }
        Self(())
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        if let Some(app) = APP.get() {
            app.set_window_flags(WindowManagerFlags::empty(), WindowManagerFlags::NOT_TOUCHABLE);
        }
    }
}

/// A short tick under the finger (follows the system's touch feedback setting).
pub fn haptic_tick() {
    with_activity(|env, activity| {
        let window = env
            .call_method(activity, jni::jni_str!("getWindow"), jni::jni_sig!("()Landroid/view/Window;"), &[])?
            .l()?;
        let view = env
            .call_method(&window, jni::jni_str!("getDecorView"), jni::jni_sig!("()Landroid/view/View;"), &[])?
            .l()?;
        // HapticFeedbackConstants.VIRTUAL_KEY = 1
        env.call_method(
            &view,
            jni::jni_str!("performHapticFeedback"),
            jni::jni_sig!("(I)Z"),
            &[JValue::Int(1)],
        )?;
        Ok(())
    });
}
