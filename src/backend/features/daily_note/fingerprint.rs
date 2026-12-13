use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::backend::core::hoyolab::{HoyolabResponse, default_device_id, random_device_uuid};
use crate::backend::core::{AppError, AppResult, CoreContext};
use crate::backend::features::account::model::UserCredentials;

#[derive(Deserialize, Serialize)]
struct CachedFingerprint {
    fingerprint: String,
    updated_at: i64,
}

#[derive(Deserialize)]
struct FingerprintResponse {
    code: i32,
    #[serde(default)]
    device_fp: String,
}

pub(super) async fn ensure_fingerprint(
    ctx: &CoreContext,
    creds: &mut UserCredentials,
) -> AppResult<()> {
    if creds.is_oversea {
        return Ok(());
    }
    let key = format!("daily_note.fingerprint.{}", creds.aid);
    let now = Utc::now();
    if let Some(cached) = ctx
        .database()
        .get(&key)?
        .and_then(|raw| serde_json::from_str::<CachedFingerprint>(&raw).ok())
        .filter(|cached| !cached.fingerprint.is_empty())
    {
        creds.device_fp = Some(cached.fingerprint);
        if now.timestamp().saturating_sub(cached.updated_at) < Duration::days(7).num_seconds() {
            return Ok(());
        }
    }

    let seed = hex::encode(rand::random::<[u8; 7]>());
    let fingerprint = creds
        .device_fp
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or(&seed[..13]);
    let request = json!({
        "device_id": hex::encode(rand::random::<[u8; 8]>()),
        "seed_id": random_device_uuid(),
        "seed_time": now.timestamp_millis().to_string(),
        "platform": "2",
        "app_name": "bbs_cn",
        "bbs_device_id": default_device_id(),
        "device_fp": fingerprint,
        "ext_fields": device_fields()?.to_string()
    });
    let response = ctx
        .http()
        .client()
        .post("https://public-data-api.mihoyo.com/device-fp/api/getFp")
        .json(&request)
        .send()
        .await?
        .error_for_status()?
        .json::<HoyolabResponse<FingerprintResponse>>()
        .await?
        .into_result()?;
    if response.code != 200 || response.device_fp.is_empty() {
        return Err(AppError::internal(format!(
            "米游社设备指纹注册未成功（{}）",
            response.code
        )));
    }

    let cached = CachedFingerprint {
        fingerprint: response.device_fp,
        updated_at: now.timestamp(),
    };
    let serialized = serde_json::to_string(&cached)?;
    ctx.database().with_connection(|db| {
        let transaction = db.unchecked_transaction()?;
        let saved = transaction.execute(
            "UPDATE users SET device_fp = ?1 WHERE aid = ?2",
            (&cached.fingerprint, &creds.aid),
        )?;
        if saved != 0 {
            transaction.execute(
                "INSERT INTO local_state (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                (&key, &serialized),
            )?;
        }
        transaction.commit()?;
        Ok(())
    })?;
    creds.device_fp = Some(cached.fingerprint);
    Ok(())
}

fn device_fields() -> AppResult<serde_json::Value> {
    let device = hex::encode_upper(rand::random::<[u8; 6]>());
    let product = hex::encode_upper(rand::random::<[u8; 3]>());
    // 与 C# UserFingerprintService 使用相同的米游社设备字段。
    let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        r#"
{
        "proxyStatus": 0,
        "isRoot": 0,
        "romCapacity": "512",
        "romRemain": "512",
        "hostname": "dg02-pool03-kvm87",
        "screenSize": "1440x2905",
        "isTablet": 0,
        "aaid": "",
        "brand": "XiaoMi",
        "hardware": "qcom",
        "deviceType": "OP5913L1",
        "devId": "REL",
        "serialNumber": "unknown",
        "sdCapacity": 512215,
        "buildTime": "1693626947000",
        "buildUser": "android-build",
        "simState": 5,
        "ramRemain": "239814",
        "appUpdateTimeDiff": 1702604034482,
        "vaid": "",
        "buildType": "user",
        "sdkVersion": "34",
        "ui_mode": "UI_MODE_TYPE_NORMAL",
        "isMockLocation": 0,
        "cpuType": "arm64-v8a",
        "isAirMode": 0,
        "ringMode": 2,
        "chargeStatus": 1,
        "manufacturer": "XiaoMi",
        "emulatorStatus": 0,
        "appMemory": "512",
        "osVersion": "14",
        "vendor": "unknown",
        "accelerometer": "1.4883357x7.1712894x6.2847486",
        "sdRemain": 239600,
        "buildTags": "release-keys",
        "packageName": "com.mihoyo.hyperion",
        "networkType": "WiFi",
        "oaid": "",
        "debugStatus": 1,
        "ramCapacity": "469679",
        "magnetometer": "20.081251x-27.487501x2.1937501",
        "appInstallTimeDiff": 1688455751496,
        "packageVersion": "2.20.1",
        "gyroscope": "0.030226856x0.014647375x0.010652636",
        "batteryStatus": 100,
        "hasKeyboard": 0,
        "board": "taro"
    }
    "#,
    )?;
    fields.extend([
        ("deviceName".into(), json!(device)),
        ("model".into(), json!(device)),
        ("productName".into(), json!(product)),
        ("deviceInfo".into(), json!(format!("XiaoMi/{product}/OP5913L1:13/SKQ1.221119.001/T.118e6c7-5aa23-73911:user/release-keys"))),
        ("display".into(), json!(format!("{product}_13.1.0.181(CN01)"))),
    ]);
    Ok(serde_json::Value::Object(fields))
}
