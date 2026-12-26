//! The Android app's native library (`libwusel_engine.so`, a NativeActivity).

/// Before the thread of [`android_main`] begins, which `android-activity` makes.
#[cfg(target_os = "android")]
#[used]
#[unsafe(link_section = ".init_array")]
static STACK: extern "C" fn() = wusel_engine::android::roomy;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    wusel_engine::android::main(app);
}
