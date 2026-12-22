//! 启动器视频缓存，仅把完整且已识别的视频发布到 WebView 资源目录。
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::backend::core::{AppError, AppResult, CoreContext};

pub(crate) const VIDEO_CACHE: &str = "launcher-videos";
const MAX_BYTES: u64 = 128 * 1024 * 1024;
static CACHE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn official(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(|host| host.ends_with(".mihoyo.com"))
}

fn linked(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    m.file_type().is_symlink()
}

fn cache_dir(root: &Path) -> AppResult<PathBuf> {
    let dir = root.join(VIDEO_CACHE);
    match fs::symlink_metadata(&dir) {
        Ok(m) if linked(&m) || !m.is_dir() => Err(AppError::internal("视频缓存目录无效")),
        Ok(_) => Ok(dir),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(dir),
        Err(e) => Err(e.into()),
    }
}

fn format(header: &[u8]) -> Option<&'static str> {
    match header {
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some("mp4"),
        [0x1a, 0x45, 0xdf, 0xa3, ..] => Some("webm"),
        _ => None,
    }
}

fn cached(path: &Path, extension: &str) -> AppResult<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if linked(&m) || !m.is_file() => Err(AppError::internal("视频缓存路径无效")),
        Ok(m) if (12..=MAX_BYTES).contains(&m.len()) => {
            let mut bytes = [0u8; 12];
            File::open(path)?.read_exact(&mut bytes)?;
            Ok(format(&bytes) == Some(extension))
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub(super) async fn get(ctx: &CoreContext, raw: &str) -> AppResult<PathBuf> {
    let mut url = url::Url::parse(raw.trim())
        .map_err(|_| AppError::invalid_argument("无效的动态背景链接"))?;
    if !official(&url) {
        return Err(AppError::invalid_argument(
            "动态背景需要使用米哈游官方 HTTPS 链接",
        ));
    }
    url.set_fragment(None);
    let _guard = CACHE_LOCK.lock().await;
    let dir = cache_dir(&ctx.paths().cache_dir)?;
    let key = hex::encode(<md5::Md5 as md5::Digest>::digest(url.as_str()));
    let path = |ext| dir.join(format!("{key}.{ext}"));
    for ext in ["mp4", "webm"] {
        let file = path(ext);
        if cached(&file, ext)? {
            return Ok(file);
        }
    }

    let mut response =
        crate::backend::core::http::HttpClient::builder(&ctx.config().get().network)?
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 || !official(attempt.url()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()?
            .get(url)
            .send()
            .await?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(AppError::internal(format!(
            "动态背景下载失败（HTTP {}）",
            response.status()
        )));
    }
    let expected = response.content_length();
    if expected.is_some_and(|n| !(12..=MAX_BYTES).contains(&n)) {
        return Err(AppError::internal("动态背景大小超出限制"));
    }

    fs::create_dir_all(&dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
    let mut count = 0;
    let mut header = Vec::with_capacity(12);
    while let Some(bytes) = response.chunk().await? {
        count += bytes.len() as u64;
        if count > MAX_BYTES {
            return Err(AppError::internal("动态背景大小超出限制"));
        }
        if header.len() < 12 {
            header.extend_from_slice(&bytes[..bytes.len().min(12 - header.len())]);
            if header.len() == 12 && format(&header).is_none() {
                return Err(AppError::internal("不支持的动态背景视频格式"));
            }
        }
        temp.write_all(&bytes)?;
    }
    if count < 12 || expected.is_some_and(|size| count != size) {
        return Err(AppError::internal("动态背景视频下载不完整"));
    }
    let ext = format(&header).ok_or_else(|| AppError::internal("不支持的动态背景视频格式"))?;
    let target = path(ext);
    temp.as_file().sync_all()?;
    temp.persist(&target).map_err(|e| e.error)?;
    Ok(target)
}

pub(crate) async fn clear(root: &Path) -> AppResult<()> {
    let _guard = CACHE_LOCK.lock().await;
    let dir = cache_dir(root)?;
    let list = match fs::read_dir(dir) {
        Ok(list) => list,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for entry in list {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hosts_formats_and_completed_cache() {
        for address in [
            "https://fastcdn.mihoyo.com/a",
            "https://ys.mihoyo.com/main/_nuxt/videos/bg.3e78e80.mp4",
        ] {
            assert!(official(&url::Url::parse(address).unwrap()));
        }
        for address in [
            "https://fastcdn.hoyoverse.com/a",
            "http://fastcdn.mihoyo.com/a",
            "https://fastcdn.mihoyo.com.example.org/a",
            "https://name@fastcdn.mihoyo.com/a",
        ] {
            assert!(!official(&url::Url::parse(address).unwrap()));
        }
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("test.mp4");
        fs::write(&path, b"partial").unwrap();
        assert!(!cached(&path, "mp4").unwrap());
        fs::write(&path, b"\0\0\0\x18ftypmp42").unwrap();
        assert!(cached(&path, "mp4").unwrap());
        assert!(!cached(&path, "webm").unwrap());
        assert_eq!(format(b"\x1a\x45\xdf\xa3"), Some("webm"));
    }

    #[tokio::test]
    async fn clear_only_touches_background_cache() {
        let root = tempfile::tempdir().unwrap();
        let dir = cache_dir(root.path()).unwrap();
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("cached.mp4"), b"video").unwrap();
        fs::write(root.path().join("other"), b"keep").unwrap();
        clear(root.path()).await.unwrap();
        assert!(!dir.join("cached.mp4").exists());
        assert!(root.path().join("other").is_file());
    }
}
