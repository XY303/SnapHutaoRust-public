//! Forward Windows touch contacts to GPUI's pan, inertia and tap recognizer.
//! Only actual touchscreen contacts are consumed. Mouse, pen and trackpad
//! messages continue down the normal window procedure chain.
use gpui::{App, PlatformInput, TouchEvent, TouchId, TouchPhase, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::Pointer::GetPointerType,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

struct Bridge {
    tx: async_channel::Sender<(u32, TouchPhase, POINT)>,
    contacts: std::cell::RefCell<std::collections::HashSet<u32>>,
}

pub fn install(window: &Window, cx: &mut App) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        log::warn!("无法获取触屏输入所需的窗口句柄");
        return;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return;
    };
    let (tx, rx) = async_channel::unbounded();
    let data = Box::into_raw(Box::new(Bridge {
        tx,
        contacts: Default::default(),
    }));
    // SAFETY: called by GPUI on the window thread. The subclass owns data
    // until WM_NCDESTROY, or registration fails and we reclaim it here.
    unsafe {
        if SetWindowSubclass(win.hwnd.get() as HWND, Some(pointer_proc), 1, data as usize) == 0 {
            drop(Box::from_raw(data));
            log::warn!("无法注册触屏输入：{}", std::io::Error::last_os_error());
            return;
        }
    }
    // Never borrow the GPUI application reentrantly from a Win32 callback.
    window
        .spawn(cx, async move |cx| {
            while let Ok((id, phase, pos)) = rx.recv().await {
                if cx
                    .update(|w, cx| {
                        let scale = w.scale_factor();
                        w.dispatch_event(
                            PlatformInput::Touch(TouchEvent {
                                id: TouchId(id.into()),
                                phase,
                                position: point(px(pos.x as f32 / scale), px(pos.y as f32 / scale)),
                                ..Default::default()
                            }),
                            cx,
                        );
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
}

unsafe extern "system" fn pointer_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: Win32 supplies the registration data on the owning thread.
    // No bridge reference is held across a call to DefSubclassProc.
    unsafe {
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(pointer_proc), subclass);
            drop(Box::from_raw(data as *mut Bridge));
        } else if matches!(
            msg,
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED
        ) {
            let id = (wp & 0xffff) as u32;
            let bridge = &*(data as *const Bridge);
            if msg == WM_POINTERDOWN {
                let mut kind = 0;
                if GetPointerType(id, &mut kind) != 0 && kind == PT_TOUCH {
                    bridge.contacts.borrow_mut().insert(id);
                }
            }
            let tracked = bridge.contacts.borrow().contains(&id);
            if tracked {
                let mut pos = POINT {
                    x: lp as i16 as i32,
                    y: (lp >> 16) as i16 as i32,
                };
                let cancelled = msg == WM_POINTERCAPTURECHANGED
                    || (wp >> 16) & 0x8000 != 0
                    || ScreenToClient(hwnd, &mut pos) == 0;
                let phase = if cancelled {
                    TouchPhase::Cancelled
                } else if msg == WM_POINTERDOWN {
                    TouchPhase::Started
                } else if msg == WM_POINTERUP {
                    TouchPhase::Ended
                } else {
                    TouchPhase::Moved
                };
                if matches!(phase, TouchPhase::Cancelled | TouchPhase::Ended) {
                    bridge.contacts.borrow_mut().remove(&id);
                }
                let _ = bridge.tx.try_send((id, phase, pos));
                return 0;
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}
