use super::{auth::Device, bad, invalid};
use crate::domain::Result;
use windows_sys::Win32::Security::Credentials::*;
impl Device {
    fn target(&self) -> Vec<u16> {
        format!("YourBrain/{}/{}\0", self.project, self.uid)
            .encode_utf16()
            .collect()
    }
    pub(super) fn store(&self, secret: &str) -> Result<()> {
        if secret.is_empty() || secret.len() > 2560 {
            return Err(bad("Invalid Firebase refresh credential."));
        }
        let mut target = self.target();
        let mut username: Vec<u16> = format!("{}\0", self.uid).encode_utf16().collect();
        let mut bytes = secret.as_bytes().to_vec();
        let entry = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            UserName: username.as_mut_ptr(),
            CredentialBlob: bytes.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // CredWriteW copies the buffers before returning.
        let ok = unsafe { CredWriteW(&entry, 0) };
        bytes.fill(0);
        if ok == 0 {
            return Err(bad(
                "Windows Credential Manager could not save the device credential.",
            ));
        }
        Ok(())
    }
    pub(super) fn read(&self) -> Result<String> {
        let mut ptr = std::ptr::null_mut();
        let target = self.target();
        // CredReadW owns this allocation until the matching CredFree.
        unsafe {
            if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
                return Err(bad(
                    "Credential unavailable. Disconnect and pair this PC again.",
                ));
            }
            if (*ptr).CredentialBlob.is_null() || (*ptr).CredentialBlobSize == 0 {
                CredFree(ptr.cast());
                return Err(bad("The saved credential is empty. Reconnect this PC."));
            }
            let data = std::slice::from_raw_parts(
                (*ptr).CredentialBlob,
                (*ptr).CredentialBlobSize as usize,
            )
            .to_vec();
            CredFree(ptr.cast());
            String::from_utf8(data).map_err(|_| invalid())
        }
    }
    pub fn forget(&self) -> Result<()> {
        let target = self.target();
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
            && std::io::Error::last_os_error().raw_os_error() != Some(1168)
        {
            return Err(bad("Windows could not remove this device credential."));
        }
        Ok(())
    }
}
