//! Silent, looping launcher videos. All COM objects stay on the worker that created them.
//! A single-slot channel limits decoded frames retained while the UI thread is busy.
use super::*;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU8, Ordering},
};
use windows::Win32::{
    Media::MediaFoundation::*,
    System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
};
use windows::core::HSTRING;

const SHARP: u8 = 1;
const BLURRED: u8 = 2;
const LIGHT: u8 = 4;

#[derive(Default, Clone)]
pub(super) struct Frames {
    pub sharp: Option<Arc<RenderImage>>,
    pub blurred: Option<Arc<RenderImage>>,
}

#[derive(Default)]
pub struct Player {
    running: Option<Arc<AtomicBool>>,
    mode: Arc<AtomicU8>,
    latest: Frames,
    presented: Frames,
    pub(super) visible: bool,
}
impl Player {
    #[cfg(feature = "visual-tests")]
    pub(super) fn latest_frame(&self) -> Option<Arc<RenderImage>> {
        self.latest
            .sharp
            .clone()
            .or_else(|| self.latest.blurred.clone())
    }

    pub fn stop(&mut self) {
        if let Some(run) = self.running.take() {
            run.store(false, Ordering::Release)
        }
        self.latest = Frames::default();
    }

    // Produce both layers only while cross-fading. Never queue old frames
    // when the window is hidden or the render thread falls behind.
    pub fn for_display(&mut self, w: &mut Window, ambient: f32, light: bool) -> &Frames {
        self.visible = w.is_visible();
        let mut mode = if light { LIGHT } else { 0 };
        if ambient < 1. {
            mode |= SHARP
        }
        if ambient > 0. {
            mode |= BLURRED
        }
        self.mode.store(mode, Ordering::Relaxed);
        for (old, new) in [
            (&self.presented.sharp, &self.latest.sharp),
            (&self.presented.blurred, &self.latest.blurred),
        ] {
            if let Some(image) = old
                && new.as_ref().is_none_or(|v| !Arc::ptr_eq(v, image))
            {
                let _ = w.drop_image(image.clone());
            }
        }
        self.presented = self.latest.clone();
        &self.presented
    }
    pub fn play(&mut self, path: PathBuf, cx: &mut Context<Shell>) {
        self.stop();
        let flag = Arc::new(AtomicBool::new(true));
        self.running = Some(flag.clone());
        let keep = flag.clone();
        let mode = self.mode.clone();
        let (tx, rx) = async_channel::bounded(1);
        if let Err(err) = std::thread::Builder::new()
            .name("launcher-video".to_owned())
            .spawn(move || {
                if let Err(e) = decode_loop(&path, &keep, &mode, &tx) {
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
                        s.video.latest = img;
                        if s.video.visible {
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
    mode: u8,
) -> anyhow::Result<Frames> {
    let row = width as usize * 4;
    let pitch = stride.unsigned_abs() as usize;
    anyhow::ensure!(pitch >= row, "无效的视频行宽");
    let mut sharp = (mode & SHARP != 0).then(|| image::RgbaImage::new(width, height));
    // A 128px preview gives a roughly 22px blur at the default window size.
    // Sample directly from the media buffer instead of uploading a full-size
    // texture or running the filter on the UI thread.
    let edge = width.max(height);
    let mut small = (mode & BLURRED != 0)
        .then(|| image::RgbaImage::new((width * 128 / edge).max(1), (height * 128 / edge).max(1)));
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
        let offset = |y: usize| {
            if stride < 0 {
                (height as usize - 1 - y) * pitch
            } else {
                y * pitch
            }
        };
        if let Some(image) = &mut sharp {
            for (y, dst) in image.chunks_exact_mut(row).enumerate() {
                let start = offset(y);
                dst.copy_from_slice(&data[start..start + row]);
            }
        }
        if let Some(image) = &mut small {
            let (tw, th) = image.dimensions();
            for (x, y, pixel) in image.enumerate_pixels_mut() {
                let sx = (2 * x + 1) * width / (2 * tw);
                let sy = (2 * y + 1) * height / (2 * th);
                let i = offset(sy as usize) + sx as usize * 4;
                *pixel = image::Rgba([data[i], data[i + 1], data[i + 2], 255]);
            }
        }
        buffer.Unlock()?;
    }
    let light = mode & LIGHT != 0;
    Ok(Frames {
        sharp: sharp.map(|mut image| {
            for pixel in image.as_chunks_mut::<4>().0 {
                pixel[3] = 255
            }
            bgra_frame(image)
        }),
        blurred: small.map(|image| ambient_frame(&image, light)),
    })
}
fn bgra_frame(image: image::RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![image::Frame::new(image)]))
}
fn ambient_frame(image: &image::RgbaImage, light: bool) -> Arc<RenderImage> {
    let mut blurred = image::imageops::fast_blur(image, if light { 2.65 } else { 2.45 });
    let saturation = if light { 1.14 } else { 1.18 };
    for pixel in blurred.as_chunks_mut::<4>().0 {
        let luma = 0.0722 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.2126 * pixel[2] as f32;
        for channel in &mut pixel[..3] {
            *channel = (luma + (*channel as f32 - luma) * saturation).round() as u8;
        }
    }
    bgra_frame(blurred)
}
fn decode_loop(
    path: &Path,
    run: &AtomicBool,
    mode: &AtomicU8,
    tx: &async_channel::Sender<Frames>,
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
            let layers = mode.load(Ordering::Relaxed);
            let frame = read_pixels(
                &sample,
                width,
                height,
                stride,
                if layers == 0 { SHARP } else { layers },
            )?;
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
        let decode = std::thread::spawn(move || {
            decode_loop(&path, &worker, &AtomicU8::new(SHARP | BLURRED), &tx)
        });
        let mut count = 0;
        for _ in 0..5 {
            if let Ok(frames) = rx.recv_blocking() {
                assert!(frames.sharp.is_some() && frames.blurred.is_some());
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
