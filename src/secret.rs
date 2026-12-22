//! Keeps tokens and keys in settings.json out of reach of other Windows accounts and other PCs.
use serde::{Deserialize, Deserializer, Serializer};

/// Scramble tokens and keys with the Windows account, so the settings file is
/// no use to anyone else.
#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(i: *const Blob, d: *const u16, e: *const Blob, r: *mut c_void, p: *mut c_void, f: u32, o: *mut Blob) -> i32;
        fn CryptUnprotectData(i: *const Blob, d: *mut *mut u16, e: *const Blob, r: *mut c_void, p: *mut c_void, f: u32, o: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(p: *mut c_void) -> *mut c_void;
    }

    const NO_UI: u32 = 1;

    pub fn run(data: &[u8], protect: bool) -> Option<Vec<u8>> {
        use std::ptr::{null, null_mut};
        let input = Blob { len: data.len() as u32, data: data.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: null_mut() };
        // SAFETY: both blobs outlive the call; Windows allocates `out`, freed below.
        unsafe {
            let ok = if protect {
                CryptProtectData(&input, null(), null(), null_mut(), null_mut(), NO_UI, &mut out)
            } else {
                CryptUnprotectData(&input, null_mut(), null(), null_mut(), null_mut(), NO_UI, &mut out)
            };
            if ok == 0 || out.data.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
            LocalFree(out.data as *mut c_void);
            Some(v)
        }
    }
}

#[cfg(not(windows))]
mod dpapi {
    pub fn run(data: &[u8], _protect: bool) -> Option<Vec<u8>> {
        Some(data.to_vec())
    }
}

pub fn protect(s: &str) -> Option<String> {
    if s.is_empty() {
        return Some(String::new());
    }
    Some(dpapi::run(s.as_bytes(), true)?.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn unprotect(s: &str) -> Option<String> {
    if s.is_empty() || s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    let raw: Option<Vec<u8>> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect();
    String::from_utf8(dpapi::run(&raw?, false)?).ok()
}

const MARK: &str = "protected:";

/// For `#[serde(with = "crate::secret")]`: saved scrambled. A plain token (from an earlier
/// version, or typed into the file) is still read, and scrambled at the next save.
pub fn serialize<S: Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> {
    if v.is_empty() {
        return s.serialize_str("");
    }
    let p = protect(v).ok_or_else(|| serde::ser::Error::custom("Windows couldn't protect the token"))?;
    s.serialize_str(&format!("{MARK}{p}"))
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    Ok(match v.strip_prefix(MARK) {
        Some(p) => unprotect(p).unwrap_or_default(),
        None => v,
    })
}

#[cfg(test)]
mod tests {
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct T {
        #[serde(with = "super")]
        token: String,
    }

    #[test]
    fn tokens_are_saved_scrambled_and_old_ones_still_read() {
        let t = T { token: "a-token é".into() };
        let text = serde_json::to_string(&t).unwrap();
        assert!(!text.contains("a-token"));
        assert_eq!(serde_json::from_str::<T>(&text).unwrap(), t);
        assert_eq!(serde_json::from_str::<T>(r#"{"token":"a-token é"}"#).unwrap(), t);
        assert_eq!(serde_json::to_string(&T { token: String::new() }).unwrap(), r#"{"token":""}"#);
    }
}
