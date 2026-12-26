//! Pictures of Noura's window: drawing them, comparing them with the
//! approved ones, and approving new ones.

use std::{
    fs::{self, File},
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant},
};

use crate::noura::{Noura, Result, until};

/// How far a color channel may move before the pixel counts as changed, and
/// how many changed pixels a picture may have. Two runs on one computer draw
/// the same pixels, so this only forgives the smoothing of an edge.
const CHANNEL: u8 = 12;
const PIXELS: usize = 24;

/// Longer than a caret shows or hides.
const BLINK: Duration = Duration::from_secs(2);

#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and alpha for each pixel.
    pub bytes: Vec<u8>,
}

pub struct Pictures {
    /// The approved pictures for this system.
    approved: PathBuf,
    /// This run's pictures, and a sheet for each one that changed.
    drawn: PathBuf,
}

impl Pictures {
    pub fn new(approved: PathBuf, drawn: PathBuf) -> Self {
        Self { approved, drawn }
    }

    /// Draw the window once it holds still, and compare it with the approved
    /// picture `name`.
    pub fn check(&self, noura: &Noura, name: &str) -> Result {
        noura.rest_pointer()?;
        fs::create_dir_all(&self.drawn).map_err(|error| error.to_string())?;
        let approved = self.approved.join(format!("{name}.png"));
        let approved = approved
            .exists()
            .then(|| Picture::load(&approved))
            .transpose()?;
        let start = Instant::now();
        let (picture, changed) = loop {
            let picture = still(noura)?;
            let changed = approved.as_ref().map(|approved| approved.changed(&picture));
            // The caret blinks, so a picture that differs gets another look.
            let same = changed
                .as_ref()
                .is_none_or(|changed| changed.len() <= PIXELS);
            if same || start.elapsed() > BLINK {
                break (picture, changed);
            }
        };
        picture.save(&self.drawn.join(format!("{name}.png")))?;
        let (Some(approved), Some(changed)) = (approved, changed) else {
            return Err(format!("{name} has no approved picture."));
        };
        if changed.len() <= PIXELS {
            return Ok(());
        }
        let sheet = self.drawn.join(format!("{name}.changed.png"));
        approved.beside(&picture, &changed).save(&sheet)?;
        Err(format!(
            "{name} changed in {} pixels. Old, new and difference: {}",
            changed.len(),
            sheet.display()
        ))
    }

    /// Make the pictures of the last run the approved ones. With `names`,
    /// only those.
    pub fn approve(&self, names: &[String]) -> Result<usize> {
        let said = |error: std::io::Error| error.to_string();
        fs::create_dir_all(&self.approved).map_err(said)?;
        let mut count = 0;
        for file in fs::read_dir(&self.drawn).map_err(said)? {
            let path = file.map_err(said)?.path();
            let file = path.file_name().unwrap().to_string_lossy();
            let Some(name) = file.strip_suffix(".png") else {
                continue;
            };
            if name.ends_with(".changed") || !(names.is_empty() || names.iter().any(|n| n == name))
            {
                continue;
            }
            fs::copy(&path, self.approved.join(&*file)).map_err(said)?;
            count += 1;
        }
        Ok(count)
    }
}

/// Save the window as it is now.
pub fn save(noura: &Noura, path: &Path) -> Result {
    draw(noura)?.save(path)
}

/// The window once two pictures in a row are the same.
fn still(noura: &Noura) -> Result<Picture> {
    let mut last = draw(noura)?;
    until("the window to hold still", || {
        sleep(Duration::from_millis(120));
        let next = draw(noura).ok()?;
        let same = next == last;
        last = next;
        same.then(|| last.clone())
    })
}

/// macOS draws the window alone, even under other windows.
#[cfg(target_os = "macos")]
fn draw(noura: &Noura) -> Result<Picture> {
    let id = window_id(noura.pid()).ok_or("Noura has no window to draw.")?;
    let file = noura.home.folder().join("window.png");
    let status = std::process::Command::new("screencapture")
        .args(["-x", "-o", "-l", &id.to_string()])
        .arg(&file)
        .status();
    if !status.is_ok_and(|status| status.success()) {
        return Err("screencapture failed.".to_owned());
    }
    Picture::load(&file)
}

/// The window's part of the screen. CI's screen shows nothing else.
#[cfg(not(target_os = "macos"))]
fn draw(noura: &Noura) -> Result<Picture> {
    let shot = xa11y::screenshot_element(&noura.window()?).map_err(|error| error.to_string())?;
    Ok(Picture {
        width: shot.width as usize,
        height: shot.height as usize,
        bytes: shot.pixels,
    })
}

/// The number of the tallest window `pid` has.
#[cfg(target_os = "macos")]
fn window_id(pid: u32) -> Option<i64> {
    use core_foundation::{
        array::{CFArray, CFArrayRef},
        base::{CFType, TCFType as _},
        dictionary::CFDictionary,
        number::CFNumber,
        string::CFString,
    };
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, window: u32) -> CFArrayRef;
    }
    // On screen only, for every window.
    let list = unsafe { CGWindowListCopyWindowInfo(1, 0) };
    if list.is_null() {
        return None;
    }
    let list: CFArray<CFDictionary<CFString, CFType>> =
        unsafe { CFArray::wrap_under_create_rule(list) };
    let number = |value: &CFType| value.downcast::<CFNumber>()?.to_f64();
    list.iter()
        .filter_map(|window| {
            let field = |name: &'static str| window.find(CFString::from_static_string(name));
            (number(&*field("kCGWindowOwnerPID")?)? == f64::from(pid)).then_some(())?;
            let bounds = field("kCGWindowBounds")?.downcast::<CFDictionary>()?;
            let bounds: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_get_rule(bounds.as_concrete_TypeRef()) };
            let height = number(&*bounds.find(CFString::from_static_string("Height"))?)?;
            Some((height as i64, number(&*field("kCGWindowNumber")?)? as i64))
        })
        .max()
        .map(|(_, id)| id)
}

impl Picture {
    pub fn load(path: &Path) -> Result<Self> {
        let said = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let file = File::open(path).map_err(|error| said(&error))?;
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|error| said(&error))?;
        let mut bytes = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or("The picture is too large.")?
        ];
        let info = reader
            .next_frame(&mut bytes)
            .map_err(|error| said(&error))?;
        bytes.truncate(info.buffer_size());
        if info.color_type == png::ColorType::Rgb {
            let pixels = bytes.as_chunks::<3>().0.iter();
            bytes = pixels.flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect();
        }
        Ok(Self {
            width: info.width as usize,
            height: info.height as usize,
            bytes,
        })
    }

    pub fn save(&self, path: &Path) -> Result {
        let said = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let file = File::create(path).map_err(|error| said(&error))?;
        let mut encoder =
            png::Encoder::new(BufWriter::new(file), self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&self.bytes))
            .map_err(|error| said(&error))
    }

    fn pixel(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = (y * self.width + x) * 4;
        self.bytes[at..at + 4].try_into().ok()
    }

    /// Where `other` differs from this picture. A place only one of them has
    /// counts too.
    fn changed(&self, other: &Self) -> Vec<(usize, usize)> {
        let mut changed = Vec::new();
        for y in 0..self.height.max(other.height) {
            for x in 0..self.width.max(other.width) {
                let same = match (self.pixel(x, y), other.pixel(x, y)) {
                    (Some(old), Some(new)) => old
                        .iter()
                        .zip(new)
                        .all(|(old, new)| old.abs_diff(new) <= CHANNEL),
                    _ => false,
                };
                if !same {
                    changed.push((x, y));
                }
            }
        }
        changed
    }

    /// The old picture, the new one, and the new one faded with every change
    /// in red.
    fn beside(&self, new: &Self, changed: &[(usize, usize)]) -> Self {
        const GAP: usize = 24;
        let (width, height) = (self.width.max(new.width), self.height.max(new.height));
        let mut sheet = Self {
            width: width * 3 + GAP * 2,
            height,
            bytes: Vec::new(),
        };
        sheet.bytes = [128, 128, 128, 255].repeat(sheet.width * height);
        let mut put = |x: usize, y: usize, pixel: [u8; 4]| {
            let at = (y * (width * 3 + GAP * 2) + x) * 4;
            sheet.bytes[at..at + 4].copy_from_slice(&pixel);
        };
        for y in 0..height {
            for x in 0..width {
                if let Some(pixel) = self.pixel(x, y) {
                    put(x, y, pixel);
                }
                if let Some(pixel) = new.pixel(x, y) {
                    put(x + width + GAP, y, pixel);
                    let gray = pixel[..3].iter().map(|c| u32::from(*c)).sum::<u32>() / 3;
                    let gray = (96 + gray / 4) as u8;
                    put(x + (width + GAP) * 2, y, [gray, gray, gray, 255]);
                }
            }
        }
        for (x, y) in changed {
            put(x + (width + GAP) * 2, *y, [255, 40, 40, 255]);
        }
        sheet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(width: usize, height: usize) -> Picture {
        Picture {
            width,
            height,
            bytes: [20, 20, 20, 255].repeat(width * height),
        }
    }

    #[test]
    fn a_change_is_found_where_it_is() {
        let old = plain(8, 4);
        let mut new = old.clone();
        new.bytes[(2 * 8 + 5) * 4] = 200;
        assert_eq!(old.changed(&new), [(5, 2)]);
        let sheet = old.beside(&new, &old.changed(&new));
        assert_eq!(sheet.pixel((8 + 24) * 2 + 5, 2), Some([255, 40, 40, 255]));
    }

    #[test]
    fn smoothing_is_forgiven_and_another_size_is_not() {
        let old = plain(8, 4);
        let mut new = old.clone();
        new.bytes[0] += CHANNEL;
        assert!(old.changed(&new).is_empty());
        assert_eq!(old.changed(&plain(9, 4)).len(), 4);
    }
}
