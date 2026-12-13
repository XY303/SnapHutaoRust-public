//! 米哈游 / HoYoLAB 公共协议基础设施：区服、Cookie 解析、DS 签名、RSA 加密与端点路由。

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use md5::{Digest, Md5};
use pkcs8::DecodePublicKey;
use rand::Rng;
use rsa::{Pkcs1v15Encrypt, RsaPublicKey};
use serde::{Deserialize, Serialize};

use super::{AppError, AppResult};

pub const CN_VERSION: &str = "2.119.0";
pub const OS_VERSION: &str = "4.20.0";
pub const PASSPORT_SDK_VERSION: &str = "2.44.0";
pub const HOYOPLAY_USER_AGENT: &str = "HYPContainer/1.1.4.133";

pub const HOYOPLAY_APP_ID_CN: &str = "ddxf5dufpuyo";
pub const HOYOPLAY_APP_ID_OVERSEA: &str = "ddxf6vlr1reo";
pub const HOYOLAB_APP_ID_OVERSEA: &str = "c9oqaq3s3gu8";
pub const CN_LUNA_ACT_ID: &str = "e202311201442471";
pub const OS_SOL_ACT_ID: &str = "e202102251931481";

pub const CN_PASSPORT_PUBLIC_KEY: &str = "-----BEGIN PUBLIC KEY-----\nMIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDDvekdPMHN3AYhm/vktJT+YJr7\ncI5DcsNKqdsx5DZX0gDuWFuIjzdwButrIYPNmRJ1G8ybDIF7oDW2eEpm5sMbL9zs\n9ExXCdvqrn51qELbqj0XxtMTIpaCHFSI50PfPpTFV9Xt/hmyVwokoOXFlAEgCn+Q\nCgGs52bFoYMtyi+xEQIDAQAB\n-----END PUBLIC KEY-----";
pub const OS_PASSPORT_PUBLIC_KEY: &str = "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA4PMS2JVMwBsOIrYWRluY\nwEiFZL7Aphtm9z5Eu/anzJ09nB00uhW+ScrDWFECPwpQto/GlOJYCUwVM/raQpAj\n/xvcjK5tNVzzK94mhk+j9RiQ+aWHaTXmOgurhxSp3YbwlRDvOgcq5yPiTz0+kSeK\nZJcGeJ95bvJ+hJ/UMP0Zx2qB5PElZmiKvfiNqVUk8A8oxLJdBB5eCpqWV6CUqDKQ\nKSQP4sM0mZvQ1Sr4UcACVcYgYnCbTZMWhJTWkrNXqI8TMomekgny3y+d6NX/cFa6\n6jozFIF4HCX5aW8bp8C8vq2tFvFbleQ/Q3CU56EWWKMrOcpmFtRmC18s9biZBVR/\n8QIDAQAB\n-----END PUBLIC KEY-----";

/// 游戏服务器区服。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Region {
    CnGf01,
    CnQd01,
    OsUsa,
    OsEuro,
    OsAsia,
    OsCht,
}

impl Region {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CnGf01 => "cn_gf01",
            Self::CnQd01 => "cn_qd01",
            Self::OsUsa => "os_usa",
            Self::OsEuro => "os_euro",
            Self::OsAsia => "os_asia",
            Self::OsCht => "os_cht",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::CnGf01 => "天空岛 (官服)",
            Self::CnQd01 => "世界树 (B服/渠道)",
            Self::OsUsa => "America (美服)",
            Self::OsEuro => "Europe (欧服)",
            Self::OsAsia => "Asia (亚服)",
            Self::OsCht => "TW/HK/MO (港澳台)",
        }
    }

    pub fn from_region_str(s: &str) -> AppResult<Self> {
        match s.trim() {
            "cn_gf01" => Ok(Self::CnGf01),
            "cn_qd01" => Ok(Self::CnQd01),
            "os_usa" => Ok(Self::OsUsa),
            "os_euro" => Ok(Self::OsEuro),
            "os_asia" => Ok(Self::OsAsia),
            "os_cht" => Ok(Self::OsCht),
            other => Err(AppError::invalid_argument(format!("不支持的区服：{other}"))),
        }
    }

    pub fn from_uid(uid: &str) -> AppResult<Self> {
        let trimmed = uid.trim();
        let len = trimmed.len();
        if len < 9 {
            return Err(AppError::invalid_argument(format!("UID 格式无效：{uid}")));
        }
        let first = trimmed.as_bytes()[len - 9] as char;
        match first {
            '1'..='4' => Ok(Self::CnGf01),
            '5' => Ok(Self::CnQd01),
            '6' => Ok(Self::OsUsa),
            '7' => Ok(Self::OsEuro),
            '8' => Ok(Self::OsAsia),
            '9' => Ok(Self::OsCht),
            _ => Err(AppError::invalid_argument(format!("无法识别 UID 所属区服：{uid}"))),
        }
    }

    pub fn is_oversea(&self) -> bool {
        matches!(self, Self::OsUsa | Self::OsEuro | Self::OsAsia | Self::OsCht)
    }

    pub fn game_biz(&self) -> &'static str {
        if self.is_oversea() { "hk4e_global" } else { "hk4e_cn" }
    }

    pub fn timezone_offset_secs(&self) -> i32 {
        match self {
            Self::OsUsa => -5 * 3600,
            Self::OsEuro => 3600,
            _ => 8 * 3600,
        }
    }
}

/// DS 盐类型。
#[derive(Debug, Clone, Copy)]
pub enum SaltType {
    K2,
    Lk2,
    X4,
    X6,
    Prod,
    Passport,
    OsK2,
    OsLk2,
    OsX4,
    OsX6,
    AppLogin,
}

impl SaltType {
    pub fn salt(&self) -> &'static str {
        match self {
            Self::K2 => "24cf11fb14a84f0683e7cadf7c788ba2",
            Self::Lk2 => "8fb73233f73e200aa1f818b5705d4442",
            Self::X4 => "xV8v4Qu54lUKrEYFZkJhB8cuOh9Asafs",
            Self::X6 | Self::Prod => "t0qEgfub6cvueAPgR5m9aQWWVciEer7v",
            Self::Passport => "JwYDpKvLj6MrMqqYU6jTKF17KNO2PXoS",
            Self::OsK2 => "599uqkwc0dlqu3h6epzjzfhgyyrd44ae",
            Self::OsLk2 => "rk4xg2hakoi26nljpr099fv9fck1ah10",
            Self::OsX4 => "h4c1d6ywfq5bsbnbhm1bzq7bxzzv6srt",
            Self::OsX6 => "okr4obncj8bw5a65hbnn5oo6ixjc3l9w",
            Self::AppLogin => "IZPgfb0dRPtBeLuFkdDznSZ6f4wWt6y2",
        }
    }
}

pub fn random_alnum(len: usize) -> String {
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

pub fn random_digits_6() -> String {
    let mut rng = rand::thread_rng();
    let v = rng.gen_range(100000..200000);
    if v == 100000 { "642367".to_owned() } else { v.to_string() }
}

pub fn ds_gen1(salt: SaltType, include_chars: bool) -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let r = if include_chars { random_alnum(6) } else { random_digits_6() };
    let content = format!("salt={}&t={}&r={}", salt.salt(), t, r);
    let check = hex::encode(Md5::digest(content.as_bytes()));
    format!("{t},{r},{check}")
}

pub fn ds_gen2(salt: SaltType, include_chars: bool, body: &str, query: &str) -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let r = if include_chars { random_alnum(6) } else { random_digits_6() };
    let sorted_query = sort_query(query);
    let content = format!("salt={}&t={}&r={}&b={}&q={}", salt.salt(), t, r, body, sorted_query);
    let check = hex::encode(Md5::digest(content.as_bytes()));
    format!("{t},{r},{check}")
}

fn sort_query(query: &str) -> String {
    let q = query.strip_prefix('?').unwrap_or(query);
    if q.is_empty() {
        return String::new();
    }
    let mut parts: Vec<&str> = q.split('&').filter(|s| !s.is_empty()).collect();
    parts.sort_unstable();
    parts.join("&")
}

/// 使用 RSA 公钥进行 PKCS#1 v1.5 加密并输出 Base64。
pub fn rsa_encrypt_base64(pem: &str, plaintext: &str) -> AppResult<String> {
    let pub_key = RsaPublicKey::from_public_key_pem(pem)
        .map_err(|e| AppError::internal(format!("RSA 公钥解析失败：{e}")))?;
    let mut rng = rand::thread_rng();
    let enc = pub_key
        .encrypt(&mut rng, Pkcs1v15Encrypt, plaintext.as_bytes())
        .map_err(|e| AppError::internal(format!("RSA 加密失败：{e}")))?;
    Ok(BASE64.encode(enc))
}

/// 解析与拼接 Cookie 字符串。
#[derive(Debug, Clone, Default)]
pub struct CookieMap(pub BTreeMap<String, String>);

impl CookieMap {
    pub fn parse(raw: &str) -> Self {
        let mut map = BTreeMap::new();
        for part in raw.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((k, v)) = part.split_once('=') {
                map.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
        Self(map)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.0.insert(key.into(), value.into());
    }

    pub fn to_header_string(&self) -> String {
        self.0
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub fn get_aid(&self) -> Option<&str> {
        self.get("stuid")
            .or_else(|| self.get("account_id"))
            .or_else(|| self.get("account_id_v2"))
            .or_else(|| self.get("ltuid"))
            .or_else(|| self.get("ltuid_v2"))
    }

    pub fn get_mid(&self) -> Option<&str> {
        self.get("mid")
            .or_else(|| self.get("account_mid_v2"))
            .or_else(|| self.get("ltmid_v2"))
    }
}

/// 通用米哈游/HoYoLAB JSON 响应包装。
#[derive(Debug, Clone, Deserialize)]
pub struct HoyolabResponse<T> {
    pub retcode: i64,
    #[serde(default)]
    pub message: String,
    pub data: Option<T>,
}

impl<T> HoyolabResponse<T> {
    pub fn into_result(self) -> AppResult<T> {
        if self.retcode != 0 {
            return Err(AppError::Api {
                code: self.retcode,
                message: self.message,
            });
        }
        self.data.ok_or_else(|| AppError::Api {
            code: -1,
            message: "接口返回数据为空".to_owned(),
        })
    }
}

/// 公共 UA 与默认设备 ID。
pub fn user_agent(is_oversea: bool) -> String {
    if is_oversea {
        format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) miHoYoBBSOversea/{OS_VERSION}")
    } else {
        format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) miHoYoBBS/{CN_VERSION}")
    }
}

pub fn mobile_user_agent(is_oversea: bool) -> String {
    if is_oversea {
        format!("Mozilla/5.0 (Linux; Android 15) Mobile miHoYoBBSOversea/{OS_VERSION}")
    } else {
        format!("Mozilla/5.0 (Linux; Android 15) Mobile miHoYoBBS/{CN_VERSION}")
    }
}

pub(crate) fn random_device_uuid() -> String {
    let mut bytes = rand::random::<[u8; 16]>();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

/// 生成 36 位设备 ID（本次运行内固定，与 C# DeviceId36 一致）。
pub fn default_device_id() -> &'static str {
    static DEVICE_ID_36: OnceLock<String> = OnceLock::new();
    DEVICE_ID_36.get_or_init(random_device_uuid)
}

/// 生成 53 位 HoYoPlay 设备 ID（进程生命周期内固定，对齐 C# HoyolabOptions.DeviceId53）。
pub fn device_id_53() -> &'static str {
    static DEVICE_ID_53: OnceLock<String> = OnceLock::new();
    DEVICE_ID_53.get_or_init(|| random_alnum(53))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_from_uid_works() {
        assert_eq!(Region::from_uid("100000001").unwrap(), Region::CnGf01);
        assert_eq!(Region::from_uid("500000001").unwrap(), Region::CnQd01);
        assert_eq!(Region::from_uid("600000001").unwrap(), Region::OsUsa);
        assert_eq!(Region::from_uid("700000001").unwrap(), Region::OsEuro);
        assert_eq!(Region::from_uid("800000001").unwrap(), Region::OsAsia);
        assert_eq!(Region::from_uid("900000001").unwrap(), Region::OsCht);
    }

    #[test]
    fn ds_formats_validly() {
        let d1 = ds_gen1(SaltType::Lk2, true);
        assert_eq!(d1.split(',').count(), 3);
        let d2 = ds_gen2(SaltType::X4, false, "{}", "b=2&a=1");
        assert_eq!(d2.split(',').count(), 3);
    }

    #[test]
    fn cookie_map_parses_tokens() {
        let c = CookieMap::parse("stuid=12345; stoken=v2_abc; mid=xyz_hy");
        assert_eq!(c.get_aid(), Some("12345"));
        assert_eq!(c.get_mid(), Some("xyz_hy"));
        assert_eq!(c.get("stoken"), Some("v2_abc"));
    }
}
