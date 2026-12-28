//! Per-Windows-user DPAPI storage. Never serialize credentials into deck or game files.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
static ROOT: OnceLock<PathBuf> = OnceLock::new();
static WRITE: Mutex<()> = Mutex::new(());
const ERROR: &str = "无法读写本机模型凭据";
pub fn init(root: PathBuf) {
    let _ = ROOT.set(root.join("model-access"));
}
#[cfg(windows)]
fn protect(bytes: &mut [u8], encrypt: bool) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().map_err(|_| ERROR)?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // Both functions allocate their result with LocalAlloc. No UI or machine-wide key.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err(ERROR.into());
        }
        let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(data)
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
fn protect(_: &mut [u8], _: bool) -> Result<Vec<u8>, String> {
    Err(ERROR.into())
}
#[cfg(not(target_os = "macos"))]
fn file(slot: &str) -> Result<PathBuf, String> {
    Ok(ROOT.get().ok_or(ERROR)?.join(format!("{slot}.bin")))
}
#[cfg(not(target_os = "macos"))]
fn store(path: &Path, bytes: Option<Vec<u8>>) -> Result<(), String> {
    let _guard = WRITE.lock().map_err(|_| ERROR)?;
    let Some(mut raw) = bytes else {
        return match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(ERROR.into()),
        };
    };
    let sealed = protect(&mut raw, true)?;
    fs::create_dir_all(path.parent().ok_or(ERROR)?).map_err(|_| ERROR)?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, sealed)
        .and_then(|_| fs::rename(&temp, path))
        .map_err(|_| ERROR.to_owned())
}
#[cfg(not(target_os = "macos"))]
pub fn save(slot: &str, bytes: Option<Vec<u8>>) -> Result<(), String> {
    store(&file(slot)?, bytes)
}
#[cfg(not(target_os = "macos"))]
pub fn read(slot: &str) -> Result<Option<Vec<u8>>, String> {
    match fs::read(file(slot)?) {
        Ok(mut b) => protect(&mut b, false).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => Err(ERROR.into()),
    }
}
// Generic passwords are stored in the user's login Keychain.
#[cfg(target_os = "macos")]
const SERVICE: &str = "local.olddays.hearthstone.model-access";
#[cfg(target_os = "macos")]
pub fn save(slot: &str, bytes: Option<Vec<u8>>) -> Result<(), String> {
    use security_framework::passwords::{delete_generic_password, set_generic_password};
    let _guard = WRITE.lock().map_err(|_| ERROR)?;
    match bytes {
        Some(raw) => set_generic_password(SERVICE, slot, &raw).map_err(|_| ERROR.into()),
        None => match delete_generic_password(SERVICE, slot) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == -25300 => Ok(()), // errSecItemNotFound
            Err(_) => Err(ERROR.into()),
        },
    }
}
#[cfg(target_os = "macos")]
pub fn read(slot: &str) -> Result<Option<Vec<u8>>, String> {
    match security_framework::passwords::get_generic_password(SERVICE, slot) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.code() == -25300 => Ok(None),
        Err(_) => Err(ERROR.into()),
    }
}
#[tauri::command]
pub fn model_preferences(
    slot: String,
    value: Option<Value>,
    write: bool,
) -> Result<Option<Value>, String> {
    if !matches!(slot.as_str(), "battle" | "deck") {
        return Err(ERROR.into());
    }
    if write {
        save(&slot, value.map(|v| v.to_string().into_bytes()))?;
        return Ok(None);
    }
    read(&slot)?
        .map(|v| serde_json::from_slice(&v).map_err(|_| ERROR.to_string()))
        .transpose()
}
#[cfg(all(test, windows))]
#[test]
fn windows_credentials_roundtrip_and_forget() {
    let file = std::env::temp_dir().join(format!("synthetic-vault-{}.bin", std::process::id()));
    for key in ["first-secret", "second-secret"] {
        store(&file, Some(key.as_bytes().to_vec())).unwrap();
        let mut data = fs::read(&file).unwrap();
        assert!(!data.windows(key.len()).any(|s| s == key.as_bytes()));
        assert_eq!(protect(&mut data, false).unwrap(), key.as_bytes());
        data[0] ^= 1;
        assert!(protect(&mut data, false).is_err());
    }
    store(&file, None).unwrap();
    assert!(!file.exists());
    assert!(model_preferences("plan".into(), None, false).is_err());
}
