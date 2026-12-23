//! Silent, looping launcher videos. All COM objects stay on the worker that created them.
//! A single-slot channel limits decoded frames retained while the UI thread is busy.
use super::*;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use windows::Win32::{
    Media::MediaFoundation::*,
    System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
};
use windows::core::HSTRING;

#[derive(Default)]
pub struct Player {
    running: Option<Arc<AtomicBool>>,
    latest: Option<Arc<RenderImage>>,
    presented: Option<Arc<RenderImage>>,
    pub(super) visible: bool,
}
impl Player {
    #[cfg(feature = "visual-tests")]
    pub(super) fn latest_frame(&self) -> Option<Arc<RenderImage>> {
        self.latest.clone()
    }

    pub fn stop(&mut self) {
        if let Some(run) = self.running.take() {
            run.store(false, Ordering::Release)
        }
        self.latest = None;
    }
    // Rendering can stop for hours while minimized. Only keep the newest
    // decoded frame and the last image actually submitted to the GPU.
    pub fn for_display(&mut self, w: &mut Window, show: bool) -> Option<&Arc<RenderImage>> {
        self.visible = w.is_visible();
        let next = self.latest.as_ref().filter(|_| show);
        if let Some(old) = self.presented.take() {
            if next.is_none_or(|new| !Arc::ptr_eq(new, &old)) {
                let _ = w.drop_image(old);
            }
        }
        self.presented = next.cloned();
        self.presented.as_ref()
    }
    pub fn play(&mut self, path: PathBuf, cx: &mut Context<Shell>) {
        self.stop();
        let flag = Arc::new(AtomicBool::new(true));
        self.running = Some(flag.clone());
        let keep = flag.clone();
        let (tx, rx) = async_channel::bounded(1);
        if let Err(err) = std::thread::Builder::new()
            .name("launcher-video".to_owned())
            .spawn(move || {
                if let Err(e) = decode_loop(&path, &keep, &tx) {
                    log::warn!("动态背景不可用，保留静态背景：{e:#}");
                }
            })
        {
            log::warn!("视频线程初始化失败：{err}");
            self.stop();
            return;
        }
        cx.spawn(async move |weak, cx| {
            while let Ok(img) = rx.recv().await {
                if !flag.load(Ordering::Acquire) {
                    return;
                }
                if weak
                    .update(cx, |s, cx| {
                        s.video.latest = Some(img);
                        if s.video.visible && (s.page == Page::Home || !s.ambient.done()) {
                            cx.notify()
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            if flag.load(Ordering::Acquire) {
                let _ = weak.update(cx, |s, cx| {
                    s.video.stop();
                    cx.notify()
                });
            }
        })
        .detach();
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop()
    }
}

struct Foundation;
impl Foundation {
    fn start() -> windows::core::Result<Self> {
        // SAFETY: this worker owns its apartment until the matching Drop.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(e);
            }
        }
        Ok(Self)
    }
}
impl Drop for Foundation {
    fn drop(&mut self) {
        // SAFETY: the source reader and all samples were scoped inside decode_loop.
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}
const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

fn open_reader(path: &Path) -> anyhow::Result<(IMFSourceReader, u32, u32, i32)> {
    let source = HSTRING::from(path.as_os_str());
    // SAFETY: caller initialized Media Foundation; all pointers refer to local COM objects,
    // constants and out-parameters valid for each synchronous call.
    unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2)?;
        let attrs = attrs.context("无法创建视频属性")?;
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        let reader = MFCreateSourceReaderFromURL(&source, &attrs)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(STREAM, true)?;
        let request = MFCreateMediaType()?;
        request.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        request.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        let native = reader.GetCurrentMediaType(STREAM)?;
        let size = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (width, height) = ((size >> 32) as u32, size as u32);
        anyhow::ensure!(
            width > 0 && height > 0 && width <= 8192 && height <= 8192,
            "无效的视频尺寸"
        );
        if width > 1280 {
            let h = (1280 * height / width) & !1;
            request.SetUINT64(&MF_MT_FRAME_SIZE, (1280u64 << 32) | h as u64)?;
        }
        reader.SetCurrentMediaType(STREAM, None, &request)?;
        let current = reader.GetCurrentMediaType(STREAM)?;
        let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (width, height) = ((size >> 32) as u32, size as u32);
        anyhow::ensure!(
            width > 0 && height > 0 && width <= 4096 && height <= 4096,
            "无效的解码尺寸"
        );
        let stride = current
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .unwrap_or(width * 4) as i32;
        Ok((reader, width, height, stride))
    }
}
use anyhow::Context as _;
fn read_pixels(
    sample: &IMFSample,
    width: u32,
    height: u32,
    stride: i32,
) -> anyhow::Result<Arc<RenderImage>> {
    let row = width as usize * 4;
    let pitch = stride.unsigned_abs() as usize;
    anyhow::ensure!(pitch >= row, "无效的视频行宽");
    let mut image = image::RgbaImage::new(width, height);
    // SAFETY: the contiguous buffer remains locked while copying. Check its actual
    // length before creating the slice. No references to the COM memory escape.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0;
        buffer.Lock(&mut ptr, None, Some(&mut len))?;
        if ptr.is_null() || (len as usize) < pitch * height as usize {
            let _ = buffer.Unlock();
            anyhow::bail!("视频缓冲区不足")
        }
        let data = std::slice::from_raw_parts(ptr, len as usize);
        for (y, dst) in image.chunks_exact_mut(row).enumerate() {
            let start = if stride < 0 {
                height as usize - 1 - y
            } else {
                y
            } * pitch;
            dst.copy_from_slice(&data[start..start + row]);
        }
        buffer.Unlock()?;
    }
    // MFVideoFormat_RGB32 and the GPUI atlas both use BGRA byte order.
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel[3] = 255
    }
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(image)])))
}
fn decode_loop(
    path: &Path,
    run: &AtomicBool,
    tx: &async_channel::Sender<Arc<RenderImage>>,
) -> anyhow::Result<()> {
    let _foundation = Foundation::start()?;
    while run.load(Ordering::Acquire) && !tx.is_closed() {
        let (reader, width, height, stride) = open_reader(path)?;
        let mut first = None;
        let mut last = None;
        while run.load(Ordering::Acquire) && !tx.is_closed() {
            let mut flags = 0;
            let mut time = 0;
            let mut sample = None;
            // SAFETY: synchronous reader; the variables passed here live until ReadSample returns.
            unsafe {
                reader.ReadSample(
                    STREAM,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut time),
                    Some(&mut sample),
                )?
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            anyhow::ensure!(
                flags
                    & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0)
                        as u32
                    == 0,
                "动态背景流发生变化"
            );
            let Some(sample) = sample else { continue };
            let (t0, start) = *first.get_or_insert((time, Instant::now()));
            if last.is_some_and(|previous| time - previous < 320000) {
                continue;
            }
            let due = Duration::from_micros(time.saturating_sub(t0).max(0) as u64 / 10);
            let wait = due.saturating_sub(start.elapsed());
            anyhow::ensure!(wait < Duration::from_secs(2), "视频时间戳跳变");
            if !wait.is_zero() {
                std::thread::sleep(wait)
            }
            if tx.is_full() {
                continue;
            }
            let frame = read_pixels(&sample, width, height, stride)?;
            if tx.try_send(frame).is_ok() {
                last = Some(time)
            }
        }
        anyhow::ensure!(
            first.is_some() || !run.load(Ordering::Acquire),
            "未解码到视频帧"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    #[ignore = "requires a local video fixture"]
    fn decode_fixture() {
        let path = PathBuf::from(std::env::var_os("HUTAO_TEST_VIDEO").unwrap());
        let (tx, rx) = async_channel::bounded(1);
        let run = Arc::new(AtomicBool::new(true));
        let worker = run.clone();
        let decode = std::thread::spawn(move || decode_loop(&path, &worker, &tx));
        let mut count = 0;
        for _ in 0..5 {
            if rx.recv_blocking().is_ok() {
                count += 1
            } else {
                break;
            }
        }
        run.store(false, Ordering::Release);
        decode.join().unwrap().unwrap();
        assert_eq!(count, 5);
    }
}
