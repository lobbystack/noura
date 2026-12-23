//! An image file made ready for a provider: the file's own bytes when a
//! provider takes them, or a smaller copy in memory when the file is too
//! big, as a phone's photo is. The file never changes.
//!
//! The file is untrusted. Its header is read first, and an image with more
//! than [`MAX_PIXELS`] pixels is refused before any pixel is decoded. One
//! image decodes at a time, on the caller's thread, which holds none of
//! the AI service's locks.

use std::{
    io::Cursor,
    panic::AssertUnwindSafe,
    sync::{Mutex, PoisonError},
};

use base64::Engine as _;
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder,
    imageops::FilterType, metadata::Orientation,
};
use local_core::WorkspaceEngine;

/// An image as a request carries it: its media type and its bytes in
/// base64.
pub(super) type Picture = (String, String);

/// The largest image file Noura opens for a model.
pub(super) const MAX_FILE_BYTES: u64 = 50_000_000;

/// The most bytes of an image a request carries: its base64 then stays
/// within the 5 MB a provider such as Anthropic takes per image.
const MAX_SENT_BYTES: usize = 3_750_000;

/// The longest side of an image a request carries, in pixels. Providers
/// scale a larger one down themselves, and Anthropic refuses one in a
/// request with many images.
const MAX_SIDE: u32 = 2_000;

/// The most pixels Noura decodes: a 108-megapixel phone photo fits.
const MAX_PIXELS: u64 = 120_000_000;

/// The most memory a decoder may take for its pixels.
const MAX_DECODED_BYTES: u64 = 4 * MAX_PIXELS;

/// The sides tried in turn until the smaller copy fits
/// [`MAX_SENT_BYTES`].
const SIDES: [u32; 4] = [MAX_SIDE, 1_400, 1_000, 700];

/// The quality of a photo's smaller copy.
const JPEG_QUALITY: u8 = 85;

/// Why an image can't go to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// No file is at the path, or Noura can't read it.
    Missing,
    /// The file or its picture is larger than Noura opens.
    TooLarge,
    /// The file holds no PNG, JPEG, GIF or WebP that decodes.
    Unreadable,
}

/// The image at `path`, ready for a request. `engine` keeps the path
/// inside the workspace and off symlinks; whether the reader may see the
/// file is the caller's to check.
pub(super) fn load(engine: &WorkspaceEngine, path: &str) -> Result<Picture, Refused> {
    let bytes = engine
        .read_file_bytes(path, MAX_FILE_BYTES)
        .map_err(|error| {
            if error.code == "file_too_large" {
                Refused::TooLarge
            } else {
                Refused::Missing
            }
        })?;
    let (format, bytes) = fit(bytes)?;
    Ok((
        format.to_mime_type().to_owned(),
        base64::engine::general_purpose::STANDARD.encode(bytes),
    ))
}

/// `bytes` as a provider takes them: unchanged when they're small enough
/// and upright, or a smaller upright copy.
fn fit(bytes: Vec<u8>) -> Result<(ImageFormat, Vec<u8>), Refused> {
    /// Large pictures take hundreds of megabytes to decode, so runs take
    /// turns.
    static DECODING: Mutex<()> = Mutex::new(());
    let _turn = DECODING.lock().unwrap_or_else(PoisonError::into_inner);
    std::panic::catch_unwind(AssertUnwindSafe(|| fitted(bytes))).unwrap_or(Err(Refused::Unreadable))
}

fn fitted(bytes: Vec<u8>) -> Result<(ImageFormat, Vec<u8>), Refused> {
    let unreadable = |_| Refused::Unreadable;
    let mut reader = ImageReader::new(Cursor::new(bytes.as_slice()))
        .with_guessed_format()
        .map_err(|_| Refused::Unreadable)?;
    // What the bytes hold counts, not the file's extension: a provider
    // refuses a request whose media type is wrong.
    let format = reader
        .format()
        .filter(|format| {
            matches!(
                format,
                ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::WebP
            )
        })
        .ok_or(Refused::Unreadable)?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(unreadable)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS
        || decoder.total_bytes() > 2 * MAX_DECODED_BYTES
    {
        return Err(Refused::TooLarge);
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    // Even an image that goes as it is decodes once: a provider refuses
    // the whole request, and each later one in the chat, over a broken
    // image.
    let picture = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    if bytes.len() <= MAX_SENT_BYTES
        && width.max(height) <= MAX_SIDE
        && orientation == Orientation::NoTransforms
    {
        return Ok((format, bytes));
    }
    drop(bytes);
    smaller(picture, orientation, format != ImageFormat::Jpeg)
}

/// `picture` turned upright and scaled down until it fits. Drawings and
/// screenshots, which `drawn` says it may be, stay PNG while that fits,
/// and so does anything see-through. A photo becomes a JPEG.
fn smaller(
    picture: DynamicImage,
    orientation: Orientation,
    drawn: bool,
) -> Result<(ImageFormat, Vec<u8>), Refused> {
    let mut picture = scaled(picture, SIDES[0]);
    picture.apply_orientation(orientation);
    let clear = picture.color().has_alpha() && picture.to_rgba8().pixels().any(|at| at[3] < 255);
    for side in SIDES {
        let copy = scaled(picture.clone(), side);
        if drawn || clear {
            let copy = if clear {
                DynamicImage::from(copy.to_rgba8())
            } else {
                DynamicImage::from(copy.to_rgb8())
            };
            let mut png = Cursor::new(Vec::new());
            copy.write_to(&mut png, ImageFormat::Png)
                .map_err(|_| Refused::Unreadable)?;
            let png = png.into_inner();
            if png.len() <= MAX_SENT_BYTES {
                return Ok((ImageFormat::Png, png));
            }
        }
        if !clear {
            let mut jpeg = Vec::new();
            copy.to_rgb8()
                .write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY))
                .map_err(|_| Refused::Unreadable)?;
            if jpeg.len() <= MAX_SENT_BYTES {
                return Ok((ImageFormat::Jpeg, jpeg));
            }
        }
    }
    Err(Refused::TooLarge)
}

/// `picture` with its longest side at most `side` pixels.
fn scaled(picture: DynamicImage, side: u32) -> DynamicImage {
    let longest = picture.width().max(picture.height());
    if longest <= side {
        return picture;
    }
    // Averaging gets a large photo near its size with little memory, and
    // the sharper filter does the rest.
    let near = if longest > 2 * side {
        picture.thumbnail(2 * side, 2 * side)
    } else {
        picture
    };
    near.resize(side, side, FilterType::CatmullRom)
}

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    use super::*;

    fn encoded(picture: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        picture.into().write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    /// `jpeg` with an EXIF block that says how to turn it.
    fn turned(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut exif =
            b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0]);
        [&jpeg[..2], &exif, &jpeg[2..]].concat()
    }

    fn open(bytes: &[u8]) -> DynamicImage {
        image::load_from_memory(bytes).unwrap()
    }

    #[test]
    fn a_small_image_goes_as_it_is_with_the_type_its_bytes_hold() {
        let png = encoded(RgbImage::new(20, 10), ImageFormat::Png);
        assert_eq!(fit(png.clone()), Ok((ImageFormat::Png, png)));
        let gif = encoded(RgbaImage::new(20, 10), ImageFormat::Gif);
        assert_eq!(fit(gif.clone()), Ok((ImageFormat::Gif, gif)));
    }

    #[test]
    fn a_large_photo_arrives_smaller_and_upright() {
        // Red on the left, blue on the right, to be turned a quarter
        // clockwise: red comes out on top.
        let photo = RgbImage::from_fn(3_000, 1_500, |x, _| {
            Rgb(if x < 1_500 { [220, 0, 0] } else { [0, 0, 220] })
        });
        let photo = turned(&encoded(photo, ImageFormat::Jpeg), 6);
        let (format, sent) = fit(photo).unwrap();
        assert_eq!(format, ImageFormat::Jpeg);
        let sent = open(&sent).to_rgb8();
        assert_eq!(sent.dimensions(), (1_000, 2_000));
        assert!(sent.get_pixel(500, 100)[0] > 150, "red is on top");
        assert!(sent.get_pixel(500, 1_900)[2] > 150, "blue is at the bottom");
    }

    #[test]
    fn a_small_photo_that_lies_on_its_side_is_turned() {
        let photo = turned(&encoded(RgbImage::new(40, 20), ImageFormat::Jpeg), 6);
        let (_, sent) = fit(photo).unwrap();
        assert_eq!((open(&sent).width(), open(&sent).height()), (20, 40));
    }

    #[test]
    fn a_heavy_image_shrinks_until_it_fits_and_see_through_stays_png() {
        // Noise, which no codec makes small.
        let mut seed = 7_u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let solid = RgbImage::from_fn(1_600, 1_600, |_, _| Rgb([noise(), noise(), noise()]));
        let (format, sent) = fit(encoded(solid, ImageFormat::Png)).unwrap();
        assert_eq!(format, ImageFormat::Jpeg);
        assert!(sent.len() <= MAX_SENT_BYTES);

        let clear = RgbaImage::from_fn(1_600, 1_600, |_, _| Rgba([noise(), noise(), noise(), 128]));
        let (format, sent) = fit(encoded(clear, ImageFormat::Png)).unwrap();
        assert_eq!(format, ImageFormat::Png);
        assert!(sent.len() <= MAX_SENT_BYTES);
        assert!(open(&sent).color().has_alpha());
    }

    #[test]
    fn a_wide_gif_becomes_its_first_frame() {
        let gif = encoded(RgbaImage::new(2_400, 4), ImageFormat::Gif);
        let (format, sent) = fit(gif).unwrap();
        assert_eq!(format, ImageFormat::Png);
        assert_eq!(open(&sent).width(), 2_000);
    }

    #[test]
    fn a_decompression_bomb_and_a_broken_image_are_refused() {
        // A PNG of a few bytes whose header claims 60,000 by 60,000
        // pixels.
        let mut bomb = encoded(RgbImage::new(1, 1), ImageFormat::Png);
        bomb[16..20].copy_from_slice(&60_000_u32.to_be_bytes());
        bomb[20..24].copy_from_slice(&60_000_u32.to_be_bytes());
        let mut crc = !0_u32;
        for byte in &bomb[12..29] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            }
        }
        bomb[29..33].copy_from_slice(&(!crc).to_be_bytes());
        assert_eq!(fit(bomb), Err(Refused::TooLarge));

        let png = encoded(RgbImage::new(200, 200), ImageFormat::Png);
        assert_eq!(fit(png[..60].to_vec()), Err(Refused::Unreadable));
        assert_eq!(fit(b"not an image".to_vec()), Err(Refused::Unreadable));
    }
}
