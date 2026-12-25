// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the notes of the program go (`log`). On Windows it has no console window of its own: it
//! uses the one it was started from, and without one the notes of this run are in `log.txt` beside
//! the settings.

#[cfg(windows)]
pub fn begin(notes: &mut env_logger::Builder) {
    const PARENT: u32 = u32::MAX;
    const ERRORS: u32 = -12i32 as u32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
        fn GetStdHandle(which: u32) -> isize;
    }
    // (somebody may have sent the notes to a file: then they go there)
    // SAFETY: plain calls without pointers
    let heard = unsafe { !matches!(GetStdHandle(ERRORS), 0 | -1) || AttachConsole(PARENT) != 0 };
    if !heard {
        notes.target(env_logger::Target::Pipe(file::begin()));
    }
}

#[cfg(not(windows))]
pub fn begin(_: &mut env_logger::Builder) {}

/// The folder for our data is known from now on.
pub fn open() {
    #[cfg(windows)]
    file::open();
}

#[cfg(windows)]
mod file {
    use std::fs::File;
    use std::io::{Result, Write};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    enum To {
        /// The notes go to a console.
        Unused,
        /// Before the folder is known.
        Waits(Vec<u8>),
        File(File),
        Nowhere,
    }

    static TO: Mutex<To> = Mutex::new(To::Unused);

    fn to() -> MutexGuard<'static, To> {
        TO.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub struct Notes;

    pub fn begin() -> Box<Notes> {
        *to() = To::Waits(Vec::new());
        Box::new(Notes)
    }

    impl Write for Notes {
        fn write(&mut self, text: &[u8]) -> Result<usize> {
            match &mut *to() {
                To::Waits(all) => all.extend(text),
                To::File(file) => return file.write(text),
                To::Unused | To::Nowhere => {}
            }
            Ok(text.len())
        }

        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }

    pub fn open() {
        let mut to = to();
        let To::Waits(before) = &*to else { return };
        let name = crate::savegame::slot("log") + ".txt";
        *to = match File::create(crate::paths::user_dir().join(name)).and_then(|mut f| f.write_all(before).map(|()| f)) {
            Ok(file) => To::File(file),
            Err(_) => To::Nowhere,
        };
    }
}
