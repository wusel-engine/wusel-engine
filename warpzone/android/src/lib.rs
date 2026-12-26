//! The Warpzone APK's native library (`libwusel_engine_wz.so`): the engine with the
//! Warpzone platform installed.

/// Before the thread of [`android_main`] begins, which `android-activity` makes.
#[cfg(target_os = "android")]
#[used]
#[unsafe(link_section = ".init_array")]
static STACK: extern "C" fn() = wusel_engine::android::roomy;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    wusel_engine::platform::install(Box::new(wusel_warpzone::Warpzone::new()));
    wusel_engine::android::main(app);
}
