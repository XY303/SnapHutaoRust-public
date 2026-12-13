//! 本地磁盘 + 内存图像缓存：首次下载后落盘，后续直接读取本地缓存，不做远端校验，仅在用户清理缓存时清除。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use base64::Engine;
use md5::{Digest, Md5};
use reqwest::header::CONTENT_TYPE;
use tokio::sync::Mutex;

use super::http::HttpClient;
use super::{AppError, AppResult};

const KNOWN_EXTS: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("webp", "image/webp"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("avif", "image/avif"),
    ("svg", "image/svg+xml"),
];

const MAX_MEMORY_ENTRIES: usize = 256;

pub struct ImageCache {
    images_dir: PathBuf,
    http: Arc<HttpClient>,
    mem_cache: RwLock<HashMap<String, String>>,
    fetch_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl ImageCache {
    pub fn new(cache_dir: &Path, http: Arc<HttpClient>) -> AppResult<Self> {
        let images_dir = cache_dir.join("images");
        fs::create_dir_all(&images_dir)?;
        Ok(Self {
            images_dir,
            http,
            mem_cache: RwLock::new(HashMap::new()),
            fetch_locks: Mutex::new(HashMap::new()),
        })
    }

    pub fn images_dir(&self) -> &Path {
        &self.images_dir
    }

    /// 获取图像的 Data URL；优先命中内存与磁盘缓存，未命中时下载并落盘。
    pub async fn get_data_url(&self, raw_url: &str) -> AppResult<String> {
        let url = raw_url.trim();
        let parsed =
            url::Url::parse(url).map_err(|_| AppError::invalid_argument("无效的图像 URL"))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(AppError::invalid_argument("仅支持 http/https 图像缓存"));
        }

        if let Ok(guard) = self.mem_cache.read() {
            if let Some(hit) = guard.get(url) {
                return Ok(hit.clone());
            }
        }

        let key = url_hash(url);
        if let Some(data_url) = self.read_disk_cache(&key)? {
            self.insert_mem_cache(url, &data_url);
            return Ok(data_url);
        }

        let lock = {
            let mut locks = self.fetch_locks.lock().await;
            locks
                .entry(key.clone())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        let _guard = lock.lock().await;

        // 二次检查，避免并发重复下载
        if let Some(data_url) = self.read_disk_cache(&key)? {
            self.insert_mem_cache(url, &data_url);
            return Ok(data_url);
        }

        let resp = self.http.client().get(url).send().await?;
        if !resp.status().is_success() {
            return Err(AppError::HttpStatus(resp.status()));
        }

        let header_mime = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.split(';').next().unwrap_or("").trim().to_ascii_lowercase())
            .filter(|s| s.starts_with("image/"));

        let bytes = resp.bytes().await?;
        let (ext, mime) = resolve_ext_and_mime(header_mime.as_deref(), parsed.path());

        fs::create_dir_all(&self.images_dir)?;
        let file_path = self.images_dir.join(format!("{key}.{ext}"));
        let tmp_path = self.images_dir.join(format!("{key}.{ext}.tmp"));
        fs::write(&tmp_path, &bytes)?;
        let _ = fs::rename(&tmp_path, &file_path);

        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let data_url = format!("data:{mime};base64,{encoded}");
        self.insert_mem_cache(url, &data_url);
        Ok(data_url)
    }

    /// 统计磁盘图像缓存总字节数。
    pub fn total_size_bytes(&self) -> u64 {
        dir_size_bytes(&self.images_dir)
    }

    /// 清空内存与磁盘图像缓存。
    pub fn clear(&self) -> AppResult<()> {
        if let Ok(mut guard) = self.mem_cache.write() {
            guard.clear();
        }
        if self.images_dir.exists() {
            fs::remove_dir_all(&self.images_dir)?;
        }
        fs::create_dir_all(&self.images_dir)?;
        Ok(())
    }

    fn read_disk_cache(&self, key: &str) -> AppResult<Option<String>> {
        for &(ext, mime) in KNOWN_EXTS {
            let path = self.images_dir.join(format!("{key}.{ext}"));
            if path.is_file() {
                if let Ok(bytes) = fs::read(&path) {
                    if !bytes.is_empty() {
                        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
                        return Ok(Some(format!("data:{mime};base64,{encoded}")));
                    }
                }
            }
        }
        Ok(None)
    }

    fn insert_mem_cache(&self, url: &str, data_url: &str) {
        if let Ok(mut guard) = self.mem_cache.write() {
            if guard.len() >= MAX_MEMORY_ENTRIES {
                guard.clear();
            }
            guard.insert(url.to_owned(), data_url.to_owned());
        }
    }
}

fn url_hash(url: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(url.as_bytes());
    hex::encode(hasher.finalize())
}

fn resolve_ext_and_mime(header_mime: Option<&str>, url_path: &str) -> (&'static str, &'static str) {
    if let Some(mime) = header_mime {
        for &(ext, known_mime) in KNOWN_EXTS {
            if mime == known_mime {
                return (ext, known_mime);
            }
        }
    }
    let lower = url_path.to_ascii_lowercase();
    for &(ext, known_mime) in KNOWN_EXTS {
        if lower.ends_with(&format!(".{ext}")) {
            return (ext, known_mime);
        }
    }
    ("png", "image/png")
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}
