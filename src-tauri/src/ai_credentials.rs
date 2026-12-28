use crate::domain::{AppError, Result};

fn unavailable() -> AppError {
    AppError::new(
        "ai_key",
        "Windows Credential Manager could not access the OpenRouter key. Try saving it again.",
    )
}

#[cfg(windows)]
pub fn read() -> Result<Option<String>> {
    use windows_sys::Win32::Security::Credentials::*;
    let target: Vec<u16> = "YourBrain/OpenRouter\0".encode_utf16().collect();
    let mut ptr = std::ptr::null_mut();
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return if std::io::Error::last_os_error().raw_os_error() == Some(1168) {
                Ok(None)
            } else {
                Err(unavailable())
            };
        }
        let entry = &mut *ptr;
        let result = if entry.CredentialBlob.is_null() || entry.CredentialBlobSize == 0 {
            Err(unavailable())
        } else {
            let bytes = std::slice::from_raw_parts_mut(
                entry.CredentialBlob,
                entry.CredentialBlobSize as usize,
            );
            let result = String::from_utf8(bytes.to_vec())
                .map(Some)
                .map_err(|_| unavailable());
            bytes.fill(0);
            result
        };
        CredFree(ptr.cast());
        result
    }
}

#[cfg(windows)]
pub fn write(key: &str) -> Result<()> {
    use windows_sys::Win32::Security::Credentials::*;
    let mut target: Vec<u16> = "YourBrain/OpenRouter\0".encode_utf16().collect();
    let mut username: Vec<u16> = "OpenRouter\0".encode_utf16().collect();
    let mut bytes = key.as_bytes().to_vec();
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        UserName: username.as_mut_ptr(),
        CredentialBlob: bytes.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let ok = unsafe { CredWriteW(&entry, 0) };
    bytes.fill(0);
    if ok == 0 {
        Err(unavailable())
    } else {
        Ok(())
    }
}

#[cfg(windows)]
pub fn remove() -> Result<()> {
    use windows_sys::Win32::Security::Credentials::*;
    let target: Vec<u16> = "YourBrain/OpenRouter\0".encode_utf16().collect();
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
        && std::io::Error::last_os_error().raw_os_error() != Some(1168)
    {
        return Err(unavailable());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn read() -> Result<Option<String>> {
    Ok(None)
}
#[cfg(not(windows))]
pub fn write(_: &str) -> Result<()> {
    Err(unavailable())
}
#[cfg(not(windows))]
pub fn remove() -> Result<()> {
    Ok(())
}
