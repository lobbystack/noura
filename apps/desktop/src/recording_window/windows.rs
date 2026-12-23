//! The recording window on Windows: a layered window above the others,
//! which its own thread makes, draws and closes.

use std::sync::Once;

use app_ui::recording_canvas::Bitmap;
use app_ui::recording_pill::{Edge, WINDOW};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetMonitorInfoW,
    HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
    SelectObject,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{
    NotificationKind_ActionCompleted, NotificationProcessing_MostRecent, UiaHostProviderFromHwnd,
    UiaRaiseNotificationEvent,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    HTTRANSPARENT, HWND_TOPMOST, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WM_NCHITTEST, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{BSTR, PCWSTR, w};

use super::{Area, Window, place, to_bgra};

const CLASS: PCWSTR = w!("NouraRecordingIndicator");

pub fn available() -> bool {
    true
}

pub struct SystemWindow {
    window: HWND,
    edge: Edge,
    monitor: HMONITOR,
    scale: f32,
    at: POINT,
    canvas: Option<Canvas>,
    shown: bool,
}

/// The bitmap Windows blends onto the screen.
struct Canvas {
    context: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u8,
    size: [usize; 2],
}

impl Canvas {
    fn new(width: usize, height: usize) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Rows from the top down.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        // SAFETY: `info` describes a 32-bit bitmap, and `pixels` receives
        // the memory the bitmap owns until it is deleted.
        unsafe {
            let context = CreateCompatibleDC(None);
            let Ok(bitmap) =
                CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut pixels, None, 0)
            else {
                let _ = DeleteDC(context);
                return None;
            };
            let before = SelectObject(context, bitmap.into());
            Some(Self {
                context,
                bitmap,
                before,
                pixels: pixels.cast(),
                size: [width, height],
            })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: these are the handles `new` made, let go of once.
        unsafe {
            SelectObject(self.context, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.context);
        }
    }
}

unsafe extern "system" fn handle(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    // SAFETY: Windows calls this with a message for a window of the class.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Window for SystemWindow {
    fn open(edge: Edge) -> Option<Self> {
        // SAFETY: plain window calls. The class and the window's procedure
        // live as long as the process, and this thread owns the window.
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let module = GetModuleHandleW(None).ok()?;
            static CLASS_MADE: Once = Once::new();
            CLASS_MADE.call_once(|| {
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(handle),
                    hInstance: module.into(),
                    lpszClassName: CLASS,
                    ..Default::default()
                });
            });
            let window = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                CLASS,
                w!("Noura"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(module.into()),
                None,
            )
            .ok()?;
            let mut opened = Self {
                window,
                edge,
                monitor: MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY),
                scale: 1.0,
                at: POINT::default(),
                canvas: None,
                shown: false,
            };
            opened.follow().then_some(opened)
        }
    }

    fn scale(&self) -> f32 {
        self.scale
    }

    fn put(&mut self, bitmap: &Bitmap) {
        self.answer();
        let size = [bitmap.width, bitmap.height];
        if self
            .canvas
            .as_ref()
            .is_none_or(|canvas| canvas.size != size)
        {
            self.canvas = Canvas::new(size[0], size[1]);
        }
        let Some(canvas) = &self.canvas else {
            return;
        };
        // SAFETY: the bitmap holds `size` 4-byte pixels, as many as
        // `bitmap` has, and the pointers live through the call.
        unsafe {
            let pixels = std::slice::from_raw_parts_mut(canvas.pixels, bitmap.rgba.len());
            to_bgra(&bitmap.rgba, pixels);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let area = SIZE {
                cx: size[0] as i32,
                cy: size[1] as i32,
            };
            let drew = UpdateLayeredWindow(
                self.window,
                None,
                Some(&self.at),
                Some(&area),
                Some(canvas.context),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if drew.is_ok() && !self.shown {
                self.shown = true;
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
    }

    fn check(&mut self) -> bool {
        self.answer();
        if !self.follow() {
            // The monitor went away: show on the one you work on now.
            // SAFETY: plain window calls.
            self.monitor =
                unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
            if !self.follow() {
                return false;
            }
        }
        // A full-screen app may have come in front since.
        // SAFETY: plain window calls on this thread's window.
        unsafe {
            let _ = SetWindowPos(
                self.window,
                Some(HWND_TOPMOST),
                self.at.x,
                self.at.y,
                0,
                0,
                SWP_NOACTIVATE
                    | SWP_NOSIZE
                    | if self.shown {
                        Default::default()
                    } else {
                        SWP_NOMOVE
                    },
            );
        }
        true
    }

    fn announce(&mut self, words: &str) {
        // SAFETY: the window is this thread's, and the strings live
        // through the call.
        let told = unsafe {
            UiaHostProviderFromHwnd(self.window).and_then(|provider| {
                UiaRaiseNotificationEvent(
                    &provider,
                    NotificationKind_ActionCompleted,
                    NotificationProcessing_MostRecent,
                    &BSTR::from(words),
                    &BSTR::from("noura-recording"),
                )
            })
        };
        if let Err(error) = told {
            tracing::debug!(%error, "a screen reader wasn't told");
        }
    }
}

impl SystemWindow {
    /// Take the monitor's size and scale as they are now. Returns `false`
    /// when it's gone.
    fn follow(&mut self) -> bool {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut dpi, mut same) = (96, 96);
        // SAFETY: `info` names its size, and the numbers are written to.
        unsafe {
            if !GetMonitorInfoW(self.monitor, &mut info).as_bool() {
                return false;
            }
            let _ = GetDpiForMonitor(self.monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        }
        self.scale = dpi as f32 / 96.0;
        // The work area leaves out the taskbar.
        let work = info.rcWork;
        let (x, y) = place(
            Area {
                x: f64::from(work.left),
                y: f64::from(work.top),
                width: f64::from(work.right - work.left),
                height: f64::from(work.bottom - work.top),
            },
            self.edge,
            f64::from(self.scale),
        );
        self.at = POINT {
            x: x as i32,
            y: y as i32,
        };
        debug_assert!(WINDOW.x > 0.0);
        true
    }

    /// Answer what Windows asks of the window, so it never counts as hung.
    fn answer(&self) {
        let mut message = MSG::default();
        // SAFETY: `message` is written to, and holds this thread's messages.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
    }
}

impl Drop for SystemWindow {
    fn drop(&mut self) {
        // SAFETY: this thread made the window.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
        self.answer();
    }
}
