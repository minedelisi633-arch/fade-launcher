//! Hicbir gizli deger duz metin olarak diske yazilmaz.
//! Windows DPAPI kullanilir: sifreleme anahtari isletim sistemi tarafindan
//! kullanici hesabina baglanir, launcher kendi anahtarini saklamaz.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use std::ptr;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
};

use crate::error::AppError;

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

/// Duz metni DPAPI ile sifreler ve base64 olarak dondurur.
pub fn protect(plain: &str) -> Result<String, AppError> {
    unsafe {
        let input = blob(plain.as_bytes());
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        let ok = CryptProtectData(
            &input,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );

        if ok == 0 {
            return Err(AppError::Other(format!(
                "Token sifrelenemedi: {}",
                std::io::Error::last_os_error()
            )));
        }

        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as *mut _);
        Ok(BASE64.encode(bytes))
    }
}

/// DPAPI ile sifrelenmis base64 metni cozer.
pub fn unprotect(encoded: &str) -> Result<String, AppError> {
    let raw = BASE64
        .decode(encoded.trim())
        .map_err(|_| AppError::Other("Sifreli kayit bozuk".to_string()))?;

    unsafe {
        let input = blob(&raw);
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        let ok = CryptUnprotectData(
            &input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );

        if ok == 0 {
            return Err(AppError::Other(format!(
                "Token cozulemedi: {}",
                std::io::Error::last_os_error()
            )));
        }

        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as *mut _);

        String::from_utf8(bytes).map_err(|_| AppError::Other("Token metni bozuk".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_text() {
        let secret = "{\"accessToken\":\"abc\",\"x\":1}";
        let sealed = protect(secret).expect("sifreleme");
        assert_ne!(sealed, secret);
        assert_eq!(unprotect(&sealed).expect("cozme"), secret);
    }
}
