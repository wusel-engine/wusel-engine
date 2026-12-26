//! The Android app's native library (`libwusel_engine.so`, a NativeActivity).

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    wusel_engine::android::main(app);
}
