//! One log, startline.log in the data folder, kept under a megabyte by moving it to startline.log.1 when it grows past
//! that. Warnings and a few events always; details only with the verbose switch (the DWORD VerboseLogging = 1 under
//! HKCU\Software\Startline, or STARTLINE_VERBOSE_LOG=1). Never a token, key, password or anyone's content: callers
//! write what happened, not what was in it.

use std::io::Write;
use std::sync::{Mutex, OnceLock};

const MOST: u64 = 1024 * 1024;

fn verbose_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("STARTLINE_VERBOSE_LOG").is_ok_and(|v| v == "1")
            || crate::platform::reg_dword(windows::Win32::System::Registry::HKEY_CURRENT_USER, "Software\\Startline", "VerboseLogging").is_some_and(|v| v == 1) // i18n-ignore: registry names
    })
}

fn write(level: &str, line: &str) {
    static LOCK: Mutex<()> = Mutex::new(());
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = crate::config::data_dir().join("startline.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MOST) {
        let _ = std::fs::rename(&path, path.with_extension("log.1"));
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let t = crate::platform::local_time(secs);
    let now = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute, secs % 60);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{now} {level} {line}");
    }
}

pub fn warn(line: &str) {
    write("WARN", line); // i18n-ignore: a log level
}

pub fn info(line: &str) {
    write("INFO", line); // i18n-ignore: a log level
}

/// Only with the verbose switch on.
pub fn verbose(line: &str) {
    if verbose_on() {
        write("DEBUG", line); // i18n-ignore: a log level
    }
}
