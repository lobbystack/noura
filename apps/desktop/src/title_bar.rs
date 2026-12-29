//! What the title bar row Noura draws does to its window, beyond what
//! `app-ui` asks of egui: a double-click does what the system's setting
//! says, and on macOS only Noura decides what a drag there moves.
//!
//! On macOS a Noura window's content runs under a transparent title bar,
//! so the row, tabs included, sits in the band at the window's top where
//! AppKit moves the window. AppKit moves it on a drag that starts there
//! unless the view under the pointer says it handles the mouse down
//! itself, and winit's view doesn't say so. A tab you dragged to reorder
//! moved the window instead, and the tab bar never saw the drag. So
//! winit's view says it handles every mouse down, and an empty part of
//! the row asks for a move with `ViewportCommand::StartDrag`, as on
//! Windows and Linux.

#[cfg(any(target_os = "windows", test))]
use eframe::egui::Color32;
use eframe::egui::{Context, ViewportId};
use winit::raw_window_handle::HasWindowHandle;

/// Keep AppKit from moving Noura's windows on its own. `window` is one of
/// them: every window's view shares the class this changes, so one call
/// does it, and later calls return at once.
#[cfg(target_os = "macos")]
pub fn claim_mouse_downs(window: &impl HasWindowHandle) {
    mac::claim_mouse_downs(window);
}

#[cfg(not(target_os = "macos"))]
pub fn claim_mouse_downs(_window: &impl HasWindowHandle) {}

/// Match each window's native AppKit appearance to Noura's active theme
/// preference on macOS. In System mode, clears the override so AppKit and
/// winit continue following system appearance changes.
#[cfg(target_os = "macos")]
pub fn sync_appearance(ctx: &Context) {
    let preference = ctx.options(|options| options.theme_preference);
    mac::sync_appearance(preference);
}

#[cfg(not(target_os = "macos"))]
pub fn sync_appearance(_ctx: &Context) {}

/// Show the native window menu for a secondary window when requested.
/// On macOS winit has no native title-bar window menu; on Linux deferred
/// viewports do not expose a winit window handle to eframe.
#[cfg(target_os = "windows")]
pub fn show_secondary_window_menu() {
    use windows_sys::Win32::{
        Foundation::POINT,
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            GetCursorPos, GetForegroundWindow, GetSystemMenu, GetWindowThreadProcessId,
            PostMessageW, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN, TrackPopupMenu,
            WM_SYSCOMMAND,
        },
    };

    // SAFETY: `GetForegroundWindow` and `GetCurrentThreadId` take no pointers
    // and only query window ownership for the current thread.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null()
            || GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) != GetCurrentThreadId()
        {
            return;
        }
        let mut cursor = POINT { x: 0, y: 0 };
        if GetCursorPos(&raw mut cursor) == 0 {
            return;
        }
        let menu = GetSystemMenu(hwnd, 0);
        if menu.is_null() {
            return;
        }
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN,
            cursor.x,
            cursor.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        if command != 0 {
            PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn show_secondary_window_menu() {}

/// Composite a translucent `top` color over an opaque `base` color for APIs
/// like Win32 `COLORREF` that expect RGB channels without alpha.
#[cfg(any(target_os = "windows", test))]
fn composite_rgb(base: Color32, top: Color32) -> Color32 {
    let [br, bg, bb, _] = base.to_srgba_unmultiplied();
    let [tr, tg, tb, ta] = top.to_srgba_unmultiplied();
    let alpha = f32::from(ta) / 255.0;
    let channel =
        |b: u8, t: u8| (f32::from(b) * (1.0 - alpha) + f32::from(t) * alpha).round() as u8;
    Color32::from_rgb(channel(br, tr), channel(bg, tg), channel(bb, tb))
}

/// Tint the title bar Windows draws above Noura's title bar row with the
/// row's own color, its border color, immersive dark mode, and its text color,
/// in the appearance `theme`, so the two read as one band. Windows 10 ignores
/// the newer colors and keeps its own.
#[cfg(target_os = "windows")]
pub fn tint_caption(hwnd: isize, theme: eframe::egui::Theme) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };

    let palette = match theme {
        eframe::egui::Theme::Dark => app_ui::theme::Palette::dark(),
        eframe::egui::Theme::Light => app_ui::theme::Palette::light(),
    };
    // A COLORREF holds red in its low byte.
    let colorref = |color: Color32| {
        u32::from(color.r()) | (u32::from(color.g()) << 8) | (u32::from(color.b()) << 16)
    };
    let dark = u32::from(theme == eframe::egui::Theme::Dark);
    let border = composite_rgb(palette.sidebar, palette.sidebar_border);
    for (attribute, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, dark),
        (DWMWA_CAPTION_COLOR, colorref(palette.sidebar)),
        (DWMWA_TEXT_COLOR, colorref(palette.foreground)),
        (DWMWA_BORDER_COLOR, colorref(border)),
    ] {
        // SAFETY: the handle is one of this thread's live windows, and
        // the attribute reads the four bytes of `value` during the call.
        let result = unsafe {
            DwmSetWindowAttribute(
                hwnd as _,
                attribute as _,
                (&raw const value).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        if result < 0 {
            tracing::debug!(
                result,
                attribute,
                "Windows kept its own title bar attribute"
            );
        }
    }
}

/// Do what the system's setting says a double-click on a title bar does,
/// when one on the title bar row of the window `viewport` asked for it.
/// Call it in that window's frame, after its UI.
pub fn double_click(ctx: &Context, viewport: ViewportId) {
    if !app_ui::take_title_bar_double_click(ctx, viewport) {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::double_click(ctx, viewport);
    // Windows and Linux maximize the window, or restore it.
    #[cfg(not(target_os = "macos"))]
    {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Maximized(!maximized));
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        ffi::CString,
        sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
        time::Duration,
    };

    use dispatch2::DispatchQueue;
    use eframe::egui::{Context, ThemePreference, ViewportId};
    use objc2::{
        ClassType, MainThreadMarker,
        encode::Encode,
        ffi, msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject, Bool, Imp, NSObjectProtocol, Sel},
        sel,
    };
    use objc2_app_kit::{NSApplication, NSView, NSWindow};
    use objc2_foundation::{NSUserDefaults, ns_string};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// Whether winit's view class has the answer, or refused it.
    static DONE: AtomicBool = AtomicBool::new(false);

    /// Last theme preference pushed to `NSWindow.appearance`, and how many
    /// windows AppKit reported then, so steady-state frames skip AppKit calls.
    static LAST_PREFERENCE: AtomicU8 = AtomicU8::new(0);
    static LAST_WINDOW_COUNT: AtomicUsize = AtomicUsize::new(0);

    pub fn sync_appearance(preference: ThemePreference) {
        let Some(main_thread) = MainThreadMarker::new() else {
            return;
        };
        let encoded = match preference {
            ThemePreference::System => 1,
            ThemePreference::Light => 2,
            ThemePreference::Dark => 3,
        };
        let windows = NSApplication::sharedApplication(main_thread).windows();
        let count = windows.len();
        if LAST_PREFERENCE.load(Ordering::Relaxed) == encoded
            && LAST_WINDOW_COUNT.load(Ordering::Relaxed) == count
        {
            return;
        }
        let appearance: Option<Retained<AnyObject>> = match preference {
            ThemePreference::System => None,
            ThemePreference::Light | ThemePreference::Dark => {
                let name = match preference {
                    ThemePreference::Dark => ns_string!("NSAppearanceNameDarkAqua"),
                    ThemePreference::Light => ns_string!("NSAppearanceNameAqua"),
                    ThemePreference::System => unreachable!(),
                };
                let Some(cls) = AnyClass::get(c"NSAppearance") else {
                    return;
                };
                // SAFETY: `+[NSAppearance appearanceNamed:]` takes an `NSString *`
                // and returns an autoreleased `NSAppearance *` or nil.
                unsafe { msg_send![cls, appearanceNamed: name] }
            }
        };
        let appearance_ptr: *const AnyObject = appearance
            .as_deref()
            .map_or(std::ptr::null(), std::ptr::from_ref);
        for window in windows {
            if !crate::window_buttons::is_noura_window(&window) {
                continue;
            }
            // SAFETY: `-[NSWindow setAppearance:]` accepts a nullable `NSAppearance *`.
            unsafe {
                let _: () = msg_send![&*window, setAppearance: appearance_ptr];
            }
        }
        LAST_PREFERENCE.store(encoded, Ordering::Relaxed);
        LAST_WINDOW_COUNT.store(count, Ordering::Relaxed);
    }

    /// `-[NSView mouseDownCanMoveWindow]` for winit's view: no, Noura
    /// handles every mouse down.
    extern "C-unwind" fn mouse_down_cannot_move_window(_view: &AnyObject, _cmd: Sel) -> Bool {
        Bool::NO
    }

    pub fn claim_mouse_downs(window: &impl HasWindowHandle) {
        if DONE.load(Ordering::Relaxed) {
            return;
        }
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return;
        };
        // SAFETY: the handle borrows the window, so its view, winit's,
        // lives through this call.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        DONE.store(true, Ordering::Relaxed);
        let added = winit_view_class(view).is_some_and(add_answer);
        if !added {
            tracing::warn!(
                class = %AnyObject::class(view).name().to_string_lossy(),
                "a drag on a tab may move the window: the window's view already \
                 answers whether a mouse down moves it"
            );
        }
    }

    /// winit's view class: the class of `view`, or the class it descends
    /// from, that subclasses `NSView` directly. AccessKit gives each view
    /// a subclass of its own, which inherits what winit's class answers.
    fn winit_view_class(view: &NSView) -> Option<&'static AnyClass> {
        let ns_view = NSView::class();
        let mut class = AnyObject::class(view);
        loop {
            let superclass = class.superclass()?;
            if superclass == ns_view {
                return Some(class);
            }
            class = superclass;
        }
    }

    /// Add the answer to `class`. Fails when the class has its own answer,
    /// which this leaves alone.
    fn add_answer(class: &AnyClass) -> bool {
        let types = format!(
            "{}{}{}",
            Bool::ENCODING,
            <&AnyObject>::ENCODING,
            Sel::ENCODING
        );
        let Ok(types) = CString::new(types) else {
            return false;
        };
        let answer: extern "C-unwind" fn(&AnyObject, Sel) -> Bool = mouse_down_cannot_move_window;
        // SAFETY: an Objective-C method's implementation takes the receiver
        // and the selector, then the arguments, here none, and the type
        // string says it returns a BOOL, as `-mouseDownCanMoveWindow`
        // does. `Imp` is the runtime's untyped function pointer, which the
        // runtime calls with that signature.
        let imp = unsafe {
            std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel) -> Bool, Imp>(answer)
        };
        // SAFETY: `class` is a registered class, which may gain methods.
        // `class_addMethod` adds to the class only, never replacing a
        // method the class defines, and copies the type string.
        let added = unsafe {
            ffi::class_addMethod(
                std::ptr::from_ref(class).cast_mut(),
                sel!(mouseDownCanMoveWindow),
                imp,
                types.as_ptr(),
            )
        };
        added.as_bool()
    }

    /// What a double-click on a title bar does, as System Settings, Desktop
    /// & Dock, sets it.
    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        Zoom,
        Fill,
        Minimize,
        Nothing,
    }

    /// The action `AppleActionOnDoubleClick` names: System Settings writes
    /// Zoom as `Maximize`. Older systems set only the flag
    /// `AppleMiniaturizeOnDoubleClick`. Neither set means Zoom, and a value
    /// this doesn't know does nothing.
    fn action(setting: Option<&str>, minimize: bool) -> Action {
        match setting {
            Some("Maximize") => Action::Zoom,
            Some("Fill") => Action::Fill,
            Some("Minimize") => Action::Minimize,
            Some(_) => Action::Nothing,
            None if minimize => Action::Minimize,
            None => Action::Zoom,
        }
    }

    /// Follow-up repaint delay after macOS animated zoom/fill completes so
    /// the final settled window frame always gets a crisp redraw.
    const ZOOM_SETTLE_REPAINT: Duration = Duration::from_millis(250);

    fn request_zoom_repaints(ctx: &Context, viewport: ViewportId) {
        ctx.request_repaint_of(viewport);
        // Schedule a delayed follow-up off the current frame rather than
        // calling `request_repaint_after_for` in the same turn (which egui
        // coalesces into the immediate `0ns` repaint above), and without
        // `DispatchQueue::after` so the binary does not import
        // `_dispatch_after_f`.
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("noura-zoom-repaint".into())
            .spawn(move || {
                std::thread::sleep(ZOOM_SETTLE_REPAINT);
                ctx.request_repaint_of(viewport);
            });
    }

    pub fn double_click(ctx: &Context, viewport: ViewportId) {
        let ctx = ctx.clone();
        // AppKit's zoom, fill and minimize calls resize the window
        // synchronously and fire `frameDidChange:` + `drawRect:`. Invoking
        // them synchronously inside `eframe::App::ui` (while winit's
        // `RedrawRequested` holds `event_handler.in_use()`) makes winit drop
        // the redraw and defer `Resized` behind the in-progress frame,
        // leaving `CAMetalLayer` stretching the old swapchain until a later
        // event triggers a repaint. Deferring to the next turn of the main
        // queue runs outside winit's event handler lock.
        DispatchQueue::main().exec_async(move || {
            let Some(main_thread) = MainThreadMarker::new() else {
                return;
            };
            // The double-click's first click made its window the key window.
            let Some(window) = NSApplication::sharedApplication(main_thread).keyWindow() else {
                return;
            };
            if !crate::window_buttons::is_noura_window(&window) {
                return;
            }
            let defaults = NSUserDefaults::standardUserDefaults();
            let setting = defaults
                .stringForKey(ns_string!("AppleActionOnDoubleClick"))
                .map(|setting| setting.to_string());
            let minimize = defaults.boolForKey(ns_string!("AppleMiniaturizeOnDoubleClick"));
            match action(setting.as_deref(), minimize) {
                Action::Zoom => {
                    window.performZoom(None);
                    request_zoom_repaints(&ctx, viewport);
                }
                Action::Fill => {
                    fill(&window);
                    request_zoom_repaints(&ctx, viewport);
                }
                Action::Minimize => window.performMiniaturize(None),
                Action::Nothing => {}
            }
        });
    }

    /// Fill the screen between the menu bar and the Dock, as AppKit's own
    /// title bar does on macOS 15 and later. AppKit has no public call for
    /// it: `_zoomFill:` is the one its title bar and Chromium make. Without
    /// it, zoom.
    fn fill(window: &NSWindow) {
        let fill = sel!(_zoomFill:);
        if window.respondsToSelector(fill) {
            // SAFETY: the window answers `_zoomFill:`, which takes a
            // sender, here none, and returns nothing.
            unsafe {
                let _: () = msg_send![window, _zoomFill: std::ptr::null::<AnyObject>()];
            }
        } else {
            window.performZoom(None);
        }
    }

    #[cfg(test)]
    mod tests {
        use std::{
            sync::{Arc, Mutex},
            time::Duration,
        };

        use eframe::egui::{Context, ViewportId};

        use super::{Action, action, request_zoom_repaints};

        #[test]
        fn a_double_click_does_what_system_settings_says() {
            assert_eq!(action(Some("Maximize"), false), Action::Zoom);
            assert_eq!(action(Some("Fill"), false), Action::Fill);
            assert_eq!(action(Some("Minimize"), false), Action::Minimize);
            assert_eq!(action(Some("None"), false), Action::Nothing);
            // The newer setting wins over the older flag.
            assert_eq!(action(Some("Maximize"), true), Action::Zoom);
            // Only the older flag set: minimize; neither: zoom.
            assert_eq!(action(None, true), Action::Minimize);
            assert_eq!(action(None, false), Action::Zoom);
            // A value macOS adds later does nothing.
            assert_eq!(action(Some("Tile"), false), Action::Nothing);
        }

        #[test]
        fn zoom_repaints_target_the_double_clicked_viewport() {
            let ctx = Context::default();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let recorded = requests.clone();
            ctx.set_request_repaint_callback(move |info| {
                recorded
                    .lock()
                    .unwrap()
                    .push((info.viewport_id, info.delay));
            });
            let viewport = ViewportId::from_hash_of("secondary-window");
            request_zoom_repaints(&ctx, viewport);
            let seen = requests.lock().unwrap();
            assert!(
                seen.iter()
                    .any(|(id, delay)| *id == viewport && *delay == Duration::ZERO),
                "expected immediate repaint for target viewport: {seen:?}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::composite_rgb;
    use eframe::egui::Color32;

    #[test]
    fn composite_rgb_blends_translucent_border_over_sidebar() {
        let base = Color32::from_rgb(0x10, 0x10, 0x13);
        let border = Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 18);
        let out = composite_rgb(base, border);
        assert_eq!(out.a(), 255);
        assert!(out.r() > base.r() && out.r() < 0x30);
        assert!(out.g() > base.g() && out.g() < 0x30);
        assert!(out.b() > base.b() && out.b() < 0x35);
    }
}
