//! The count on Noura's taskbar button on Windows: an overlay icon,
//! through `ITaskbarList3`, on each of Noura's windows. The icon is a red
//! disc with the count in white, drawn here from a small digit font, as
//! Windows draws no text in an overlay.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, EnumThreadWindows, HICON, ICONINFO,
};
use windows::core::{BOOL, HSTRING};

/// The overlay's side, in pixels, as Windows draws overlays.
const SIDE: usize = 16;

/// Each digit, 3 pixels wide and 5 tall, a row per byte, the high bit
/// on the left.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// The overlay's pixels for `count`, as BGRA rows from the top: a red
/// disc with up to two white digits, each digit drawn at twice its size
/// when it's alone.
pub(crate) fn pixels(count: u32) -> Vec<u8> {
    let mut bgra = vec![0u8; SIDE * SIDE * 4];
    let center = (SIDE as f32 - 1.0) / 2.0;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let distance = ((x as f32 - center).powi(2) + (y as f32 - center).powi(2)).sqrt();
            if distance <= center + 0.5 {
                let at = (y * SIDE + x) * 4;
                bgra[at..at + 4].copy_from_slice(&[0x30, 0x3b, 0xe0, 0xff]);
            }
        }
    }
    let text = if count > 99 {
        "99".to_owned()
    } else {
        count.to_string()
    };
    let scale = if text.len() == 1 { 2 } else { 1 };
    let width = text.len() * 3 * scale + (text.len() - 1) * scale;
    let left = (SIDE - width) / 2;
    let top = (SIDE - 5 * scale) / 2;
    for (index, digit) in text.bytes().enumerate() {
        let glyph = DIGITS[usize::from(digit - b'0')];
        let start = left + index * 4 * scale;
        for (row, bits) in glyph.iter().enumerate() {
            for column in 0..3 {
                if bits & (0b100 >> column) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let x = start + column * scale + dx;
                        let y = top + row * scale + dy;
                        let at = (y * SIDE + x) * 4;
                        bgra[at..at + 4].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
                    }
                }
            }
        }
    }
    bgra
}

/// Show `count` on each of Noura's taskbar buttons, or clear it at zero.
pub(crate) fn show(count: u32) {
    // SAFETY: COM calls on the windows' thread, which owns the windows they
    // name. The icon lives until the taskbar took its own copy.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let list: ITaskbarList3 = match CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!(%error, "the taskbar's badge isn't available");
                return;
            }
        };
        if list.HrInit().is_err() {
            return;
        }
        let icon = if count == 0 { None } else { icon(count) };
        let description = HSTRING::from(crate::badge::label(count).unwrap_or_default());
        for window in windows() {
            let shown = list.SetOverlayIcon(window, icon.unwrap_or_default(), &description);
            if let Err(error) = shown {
                tracing::debug!(%error, "a taskbar button kept its badge");
            }
        }
        if let Some(icon) = icon {
            let _ = DestroyIcon(icon);
        }
    }
}

/// The overlay icon for `count`.
unsafe fn icon(count: u32) -> Option<HICON> {
    let pixels = pixels(count);
    let side = SIDE as i32;
    // SAFETY: the bitmaps hold `SIDE` rows of `SIDE` 32-bit pixels, as
    // `pixels` returns them, and live until the icon copied them.
    unsafe {
        let color = CreateBitmap(side, side, 1, 32, Some(pixels.as_ptr().cast()));
        let mask_bits = [0u8; SIDE * SIDE / 8];
        let mask = CreateBitmap(side, side, 1, 1, Some(mask_bits.as_ptr().cast()));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

/// Noura's windows on this thread, whose taskbar buttons show the badge.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn found(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector `windows` passes, alive for the
        // whole enumeration.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    // SAFETY: the callback only pushes to `list`, which outlives the call.
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(found),
            LPARAM(&mut list as *mut Vec<HWND> as isize),
        );
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_draws_the_count_in_white_on_red() {
        let one = pixels(1);
        let many = pixels(42);
        assert_eq!(one.len(), SIDE * SIDE * 4);
        let white = |pixels: &[u8]| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| **pixel == [0xff, 0xff, 0xff, 0xff])
                .count()
        };
        // A lone digit draws at twice the size of two.
        assert!(white(&one) > 0 && white(&many) > 0);
        assert_ne!(one, many);
        assert_eq!(pixels(500), pixels(99));
    }
}
