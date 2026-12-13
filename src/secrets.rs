//! 配置敏感字段静态加密（Windows DPAPI）：models[].apiKey 与 mcpServers[].headers 值。
//! 存盘前加密（前缀 `dpapi:` + base64），加载时解密回内存明文；明文值向后兼容直读。
//! DPAPI 绑定当前 Windows 用户——密文拷到别的机器/别的账户解不开，密钥不落盘。
//! 加密失败回退明文（可用性优先）；`${ENV_VAR}` 引用值跳过加密（保留环境变量间接引用）。
//! 非 Windows 平台暂不加密（直存明文）。

pub const ENC_PREFIX: &str = "dpapi:";

pub fn is_encrypted(s: &str) -> bool {
    s.starts_with(ENC_PREFIX)
}

#[cfg(windows)]
pub fn encrypt(plain: &str) -> anyhow::Result<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use base64::Engine as _;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
    unsafe {
        let mut bytes = plain.as_bytes().to_vec();
        let mut input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_mut_ptr() };
        let descr: Vec<u16> = "nanuk-config\0".encode_utf16().collect();
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = CryptProtectData(
            &input,
            descr.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut out,
        );
        if ok == 0 {
            anyhow::bail!("CryptProtectData 失败");
        }
        let enc = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Ok(format!("{}{}", ENC_PREFIX, base64::engine::general_purpose::STANDARD.encode(enc)))
    }
}

#[cfg(windows)]
pub fn decrypt(enc: &str) -> anyhow::Result<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use base64::Engine as _;
    use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
    let b64 = enc.strip_prefix(ENC_PREFIX).ok_or_else(|| anyhow::anyhow!("缺少 dpapi: 前缀"))?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64)?;
    unsafe {
        let mut input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut out,
        );
        if ok == 0 {
            anyhow::bail!("CryptUnprotectData 失败（跨机器/跨用户的密文不可解，请重填密钥）");
        }
        let plain = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Ok(String::from_utf8_lossy(&plain).to_string())
    }
}

/// 存盘入口：空值 / 已加密 / ${ENV_VAR} 引用 原样透传，其余加密；加密失败回退明文。
#[cfg(windows)]
pub fn encrypt_if_plain(s: &str) -> String {
    if s.is_empty() || is_encrypted(s) || s.starts_with("${") {
        return s.to_string();
    }
    encrypt(s).unwrap_or_else(|_| s.to_string())
}

/// 加载入口：带前缀则解密（失败回退空串），明文原样。
#[cfg(windows)]
pub fn decrypt_if_enc(s: &str) -> String {
    if !is_encrypted(s) {
        return s.to_string();
    }
    decrypt(s).unwrap_or_default()
}

#[cfg(not(windows))]
pub fn encrypt_if_plain(s: &str) -> String {
    s.to_string()
}

#[cfg(not(windows))]
pub fn decrypt_if_enc(s: &str) -> String {
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn dpapi_round_trip() {
        let enc = encrypt("sk-secret-123").unwrap();
        assert!(enc.starts_with(ENC_PREFIX));
        assert!(!enc.contains("sk-secret"), "密文不得包含明文子串");
        assert_eq!(decrypt(&enc).unwrap(), "sk-secret-123");
    }

    #[test]
    fn prefix_and_guards() {
        assert!(is_encrypted("dpapi:xx"));
        assert!(!is_encrypted("sk-plain"));
        assert_eq!(encrypt_if_plain(""), "");
        assert_eq!(encrypt_if_plain("dpapi:x"), "dpapi:x", "已加密不再包一层");
        assert_eq!(encrypt_if_plain("${MY_KEY}"), "${MY_KEY}", "env 引用跳过加密");
    }

    #[test]
    #[cfg(windows)]
    fn encrypt_if_plain_wraps_plain_and_decrypts() {
        let enc = encrypt_if_plain("plain-key-abc");
        assert!(enc.starts_with(ENC_PREFIX));
        assert_eq!(decrypt_if_enc(&enc), "plain-key-abc");
    }

    #[test]
    #[cfg(windows)]
    fn decrypt_garbage_returns_empty_not_panic() {
        assert_eq!(decrypt_if_enc("dpapi:not-base64!!"), "");
        assert_eq!(decrypt_if_enc("dpapi:AAAA"), "");
    }
}
