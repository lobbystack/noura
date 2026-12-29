//! The recording window on macOS: a panel that never activates Noura, on
//! every space and above full-screen apps. AppKit's part runs on the main
//! thread; the drawing thread only hands the panel's layer its pictures.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use app_ui::recording_canvas::Bitmap;
use app_ui::recording_pill::{Edge, WINDOW};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{
    NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
    NSAccessibilityPostNotificationWithUserInfo, NSApplication, NSBackingStoreType, NSColor,
    NSPanel, NSScreen, NSStatusWindowLevel, NSWindowCollectionBehavior, NSWindowStyleMask,
    NSWorkspace,
};
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSDictionary, NSPoint, NSRect, NSSize, NSString, ns_string};
use objc2_quartz_core::{CALayer, CATransaction};

use super::{Area, Window, place};

pub fn available() -> bool {
    true
}

/// The panel and what the two threads share of it.
struct Shared {
    panel: Retained<NSPanel>,
    layer: Retained<CALayer>,
    edge: Edge,
    /// The panel's screen, by its display ID.
    display: AtomicU32,
    /// The screen's pixels per point, as an `f32`'s bits.
    scale: AtomicU32,
    /// A check waits for the main thread.
    checking: AtomicBool,
}

// SAFETY: only the main thread touches `panel`, in `open`, `follow` and
// the closure `Drop` sends there. Core Animation takes a layer's contents
// from any thread inside a transaction.
unsafe impl Send for Shared {}
// SAFETY: as above.
unsafe impl Sync for Shared {}

/// Keeps the panel until the main thread lets go of it.
struct OnMain(Arc<Shared>);

impl OnMain {
    fn close(self) {
        self.0.panel.orderOut(None);
    }
}

/// Empty once dropped: AppKit wants the last hold on a panel to end on the
/// main thread, so `Drop` hands this one over.
pub struct SystemWindow(Option<Arc<Shared>>);

impl Window for SystemWindow {
    fn open(edge: Edge) -> Option<Self> {
        let (sender, opened) = std::sync::mpsc::sync_channel(1);
        DispatchQueue::main().exec_async(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            if let Some(shared) = open(mtm, edge) {
                let shared = Arc::new(shared);
                if sender.send(shared.clone()).is_err() {
                    shared.panel.orderOut(None);
                }
            }
        });
        // The main thread answers within a frame, unless Noura is ending.
        let shared = opened.recv_timeout(Duration::from_secs(3)).ok()?;
        Some(Self(Some(shared)))
    }

    fn scale(&self) -> f32 {
        self.0.as_ref().map_or(1.0, |shared| {
            f32::from_bits(shared.scale.load(Ordering::Relaxed))
        })
    }

    fn put(&mut self, bitmap: &Bitmap) {
        let (Some(shared), Some(image)) = (&self.0, image(bitmap)) else {
            return;
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        shared.layer.setContentsScale(f64::from(self.scale()));
        // SAFETY: a layer's contents may be a CGImage, which this is.
        unsafe {
            let image: &AnyObject = &*CFRetained::as_ptr(&image).as_ptr().cast();
            shared.layer.setContents(Some(image));
        }
        CATransaction::commit();
        CATransaction::flush();
    }

    fn check(&mut self) -> bool {
        let Some(shared) = self.0.clone() else {
            return false;
        };
        if !shared.checking.swap(true, Ordering::SeqCst) {
            DispatchQueue::main().exec_async(move || {
                if let Some(mtm) = MainThreadMarker::new() {
                    follow(&shared, mtm);
                }
                shared.checking.store(false, Ordering::SeqCst);
            });
        }
        true
    }

    fn announce(&mut self, words: &str) {
        let words = words.to_owned();
        DispatchQueue::main().exec_async(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                announce(&words, mtm);
            }
        });
    }
}

impl Drop for SystemWindow {
    fn drop(&mut self) {
        if let Some(window) = self.0.take().map(OnMain) {
            DispatchQueue::main().exec_async(move || window.close());
        }
    }
}

fn open(mtm: MainThreadMarker, edge: Edge) -> Option<Shared> {
    let screen = working_screen(mtm)?;
    let frame = frame_on(&screen, edge, primary_height(mtm)?);
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        frame,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: `Retained` owns the panel, so AppKit must not release it too.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setHidesOnDeactivate(false);
    // Hiding Noura leaves it up: you may dictate with Noura hidden.
    panel.setCanHide(false);
    panel.setBecomesKeyOnlyIfNeeded(true);
    panel.setIgnoresMouseEvents(true);
    panel.setExcludedFromWindowsMenu(true);
    panel.setOpaque(false);
    panel.setHasShadow(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setLevel(NSStatusWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    let view = panel.contentView()?;
    view.setWantsLayer(true);
    let layer = view.layer()?;
    let scale = screen.backingScaleFactor();
    layer.setContentsScale(scale);
    panel.orderFrontRegardless();
    Some(Shared {
        panel,
        layer,
        edge,
        display: AtomicU32::new(display(&screen)),
        scale: AtomicU32::new((scale as f32).to_bits()),
        checking: AtomicBool::new(false),
    })
}

/// Keep the panel in place while its screen changes size, its menu bar or
/// Dock moves, or it goes away: then the panel moves to the screen you
/// work on.
fn follow(shared: &Shared, mtm: MainThreadMarker) {
    let known = shared.display.load(Ordering::Relaxed);
    let screen = NSScreen::screens(mtm)
        .iter()
        .find(|screen| display(screen) == known)
        .or_else(|| working_screen(mtm));
    let (Some(screen), Some(height)) = (screen, primary_height(mtm)) else {
        return;
    };
    let frame = frame_on(&screen, shared.edge, height);
    if shared.panel.frame() != frame {
        shared.panel.setFrame_display(frame, false);
        shared.panel.orderFrontRegardless();
    }
    shared.display.store(display(&screen), Ordering::Relaxed);
    let scale = screen.backingScaleFactor() as f32;
    shared.scale.store(scale.to_bits(), Ordering::Relaxed);
}

/// AppKit measures up from the bottom of the first screen, so turning a
/// position around takes its height.
fn primary_height(mtm: MainThreadMarker) -> Option<f64> {
    NSScreen::screens(mtm)
        .firstObject()
        .map(|screen| screen.frame().size.height)
}

fn frame_on(screen: &NSScreen, edge: Edge, primary_height: f64) -> NSRect {
    let free = free_area(
        screen.frame(),
        screen.visibleFrame(),
        screen.safeAreaInsets().top,
        primary_height,
    );
    let (x, y) = place(free, edge, 1.0);
    let size = NSSize::new(f64::from(WINDOW.x), f64::from(WINDOW.y));
    NSRect::new(NSPoint::new(x, primary_height - y - size.height), size)
}

/// The part of a screen without its menu bar, its notch and the Dock,
/// with y running down from the top of the first screen. A full-screen
/// app hides the menu bar, and the notch stays.
fn free_area(frame: NSRect, visible: NSRect, notch: f64, primary_height: f64) -> Area {
    let top =
        (visible.origin.y + visible.size.height).min(frame.origin.y + frame.size.height - notch);
    Area {
        // The middle of the screen, whichever side the Dock is on.
        x: frame.origin.x,
        y: primary_height - top,
        width: frame.size.width,
        height: top - visible.origin.y,
    }
}

fn display(screen: &NSScreen) -> u32 {
    screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))
        // SAFETY: AppKit documents this value as an NSNumber.
        .map_or(0, |number| unsafe { msg_send![&*number, unsignedIntValue] })
}

/// The screen with the front app's front window, or else the one with the
/// key window.
fn working_screen(mtm: MainThreadMarker) -> Option<Retained<NSScreen>> {
    let screens = NSScreen::screens(mtm);
    let height = primary_height(mtm)?;
    front_window()
        .and_then(|window| {
            let (x, y) = (
                window.x + window.width / 2.0,
                height - window.y - window.height / 2.0,
            );
            screens.iter().find(|screen| {
                let frame = screen.frame();
                (frame.origin.x..frame.origin.x + frame.size.width).contains(&x)
                    && (frame.origin.y..frame.origin.y + frame.size.height).contains(&y)
            })
        })
        .or_else(|| NSScreen::mainScreen(mtm))
        .or_else(|| screens.firstObject())
}

/// Where the front app's front window is, from the window server's list,
/// whose positions take no permission to read.
fn front_window() -> Option<Area> {
    let front = NSWorkspace::sharedWorkspace()
        .frontmostApplication()?
        .processIdentifier();
    let list = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )?;
    // SAFETY: the list is a CFArray of CFDictionaries with CFString keys,
    // which are toll-free bridged to these.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> =
        unsafe { &*CFRetained::as_ptr(&list).as_ptr().cast() };
    let number = |window: &NSDictionary<NSString, AnyObject>, key: &str| -> Option<f64> {
        let value = window.objectForKey(&NSString::from_str(key))?;
        // SAFETY: every key read below holds a CFNumber.
        Some(unsafe { msg_send![&*value, doubleValue] })
    };
    let window = list.iter().find(|window| {
        number(window, "kCGWindowOwnerPID") == Some(f64::from(front))
            && number(window, "kCGWindowLayer") == Some(0.0)
    })?;
    let bounds = window.objectForKey(ns_string!("kCGWindowBounds"))?;
    // SAFETY: the bounds are a CFDictionary of numbers.
    let bounds: &NSDictionary<NSString, AnyObject> = unsafe { &*Retained::as_ptr(&bounds).cast() };
    Some(Area {
        x: number(bounds, "X")?,
        y: number(bounds, "Y")?,
        width: number(bounds, "Width")?,
        height: number(bounds, "Height")?,
    })
}

fn image(bitmap: &Bitmap) -> Option<CFRetained<CGImage>> {
    let data = CFData::from_bytes(&bitmap.rgba);
    let provider = CGDataProvider::with_cf_data(Some(&data));
    // SAFETY: the name is a constant CoreGraphics exports.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }));
    // SAFETY: the provider holds `height` rows of `width` 4-byte pixels,
    // and no decode array is passed.
    unsafe {
        CGImage::new(
            bitmap.width,
            bitmap.height,
            8,
            32,
            bitmap.width * 4,
            space.as_deref(),
            CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0),
            provider.as_deref(),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}

fn announce(words: &str, mtm: MainThreadMarker) {
    let words = NSString::from_str(words);
    let words: &AnyObject = &words;
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: the keys and the notification are AppKit's constants, and an
    // announcement takes a string under this key.
    unsafe {
        let info = NSDictionary::from_slices(&[NSAccessibilityAnnouncementKey], &[words]);
        NSAccessibilityPostNotificationWithUserInfo(
            &app,
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&info),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn the_free_area_leaves_out_the_menu_bar_the_notch_and_the_dock() {
        // A desktop on a laptop with a notch, its Dock at the bottom.
        let laptop = rect(0.0, 0.0, 1512.0, 982.0);
        let free = free_area(laptop, rect(0.0, 70.0, 1512.0, 874.0), 38.0, 982.0);
        assert_eq!((free.y, free.height), (38.0, 874.0));
        // A full-screen app there: no menu bar, and the notch stays.
        let free = free_area(laptop, laptop, 38.0, 982.0);
        assert_eq!((free.y, free.height), (38.0, 944.0));
        // A screen without a notch above the first, full screen.
        let above = rect(200.0, 982.0, 1920.0, 1080.0);
        let free = free_area(above, above, 0.0, 982.0);
        assert_eq!((free.x, free.y, free.height), (200.0, -1080.0, 1080.0));
        // A Dock on the left keeps the pill in the screen's middle.
        let free = free_area(laptop, rect(90.0, 0.0, 1422.0, 944.0), 38.0, 982.0);
        assert_eq!((free.x, free.width), (0.0, 1512.0));
    }
}
