//! Secrets of the person's own (API keys, calendar passwords) in Windows Credential Manager, as generic credentials of
//! this Windows account on this PC, named "Startline/<what>/<name>". Windows encrypts them; they never roam.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::Security::Credentials::{CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};
use windows::core::{HSTRING, PWSTR};

/// Credential Manager's limit for one secret.
const MOST: usize = 5 * 512;

fn target(kind: &str, name: &str) -> HSTRING {
    HSTRING::from(format!("Startline/{kind}/{name}")) // i18n-ignore: a credential's name
}

/// The secret kept under this name, if any.
pub fn get(kind: &str, name: &str) -> Option<String> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(&target(kind, name), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let cred = &*found;
        let bytes = std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize).to_vec();
        CredFree(found as *const _);
        String::from_utf8(bytes).ok().filter(|s| !s.is_empty())
    }
}

/// Keeps a secret, or forgets it when empty. False when Windows wouldn't keep it.
pub fn set(kind: &str, name: &str, secret: &str) -> bool {
    if secret.is_empty() {
        delete(kind, name);
        return true;
    }
    if secret.len() > MOST {
        crate::log::warn(&format!("a {kind} secret is too long for Credential Manager")); // i18n-ignore: a log line
        return false;
    }
    let target = target(kind, name);
    let user = HSTRING::from("Startline"); // i18n-ignore: a credential's user name
    let mut blob = secret.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Flags: CRED_FLAGS(0),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr() as *mut _),
        Comment: PWSTR::null(),
        LastWritten: FILETIME::default(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: PWSTR::null(),
        UserName: PWSTR(user.as_ptr() as *mut _),
    };
    let done = unsafe { CredWriteW(&cred, 0) }.is_ok();
    // The copy in memory goes as soon as Windows has it.
    blob.iter_mut().for_each(|b| *b = 0);
    if !done {
        crate::log::warn(&format!("Credential Manager didn't keep a {kind} secret")); // i18n-ignore: a log line
    }
    done
}

pub fn delete(kind: &str, name: &str) {
    let _ = unsafe { CredDeleteW(&target(kind, name), CRED_TYPE_GENERIC, None) };
}

/// Moves secrets an older copy kept in a DPAPI file (a JSON map of name to secret) into Credential Manager, and removes
/// the file once every one of them is there.
pub fn migrate_sealed_file(path: &std::path::Path, kind: &str) {
    if !path.exists() {
        return;
    }
    let old: std::collections::HashMap<String, String> = crate::calendars::read_sealed(path);
    let all_kept = old.iter().filter(|(_, secret)| !secret.is_empty()).all(|(name, secret)| get(kind, name).is_some() || set(kind, name, secret));
    if all_kept {
        let _ = std::fs::remove_file(path);
        crate::log::info(&format!("moved {} {kind} secrets into Credential Manager", old.len())); // i18n-ignore: a log line
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn secrets_go_to_credential_manager_and_away_again() {
        let name = format!("test-{}", std::process::id());
        assert!(super::set("test", &name, "sk-secret"));
        assert_eq!(super::get("test", &name).as_deref(), Some("sk-secret"));
        assert!(super::set("test", &name, "sk-other"), "overwritten");
        assert_eq!(super::get("test", &name).as_deref(), Some("sk-other"));
        assert!(super::set("test", &name, ""), "an empty one forgets it");
        assert_eq!(super::get("test", &name), None);
        assert!(!super::set("test", &name, &"x".repeat(3000)), "too long for Windows");

        // An older copy's DPAPI file moves over and is gone after.
        let file = std::env::temp_dir().join(format!("startline-secrets-{}.bin", std::process::id()));
        crate::calendars::write_sealed(&file, &std::collections::HashMap::from([(name.clone(), "from-file".to_string())]));
        super::migrate_sealed_file(&file, "test");
        assert_eq!(super::get("test", &name).as_deref(), Some("from-file"));
        assert!(!file.exists());
        super::delete("test", &name);
    }
}
