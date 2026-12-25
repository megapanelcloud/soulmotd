//! A file of the icons folder as the server list wants it: a 64x64 PNG in a data URL.

use std::io::Cursor;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Transformations};

/// The edge of an icon in pixels.
const EDGE: u32 = 64;
/// The largest file looked at.
pub const MAX_FILE: u64 = 1024 * 1024;

/// The pixels of a file as red, green, blue and alpha.
fn pixels(file: &[u8]) -> Result<Vec<u8>, String> {
    let broken = |e: png::DecodingError| format!("not a readable PNG ({e})");
    let mut decoder = Decoder::new(Cursor::new(file));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(broken)?;
    let (width, height) = (reader.info().width, reader.info().height);
    // Checked before the pixels are unpacked: a small file may claim a huge picture.
    if (width, height) != (EDGE, EDGE) {
        return Err(format!("must be 64x64 pixels, it is {width}x{height}"));
    }
    let size = reader.output_buffer_size().ok_or("too large")?;
    let mut data = vec![0; size];
    let frame = reader.next_frame(&mut data).map_err(broken)?;
    data.truncate(frame.buffer_size());
    let rgba: Vec<u8> = match frame.color_type {
        ColorType::Rgba => data,
        ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        ColorType::Grayscale => data.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        ColorType::Indexed => return Err("not a readable PNG (palette)".to_owned()),
    };
    Ok(rgba)
}

/// The data URL of an icon file. The picture is written anew, so the URL is short enough for
/// a ping and carries nothing but the pixels.
pub fn data_url(file: &[u8]) -> Result<String, String> {
    let rgba = pixels(file)?;
    let unwritable = |e: png::EncodingError| format!("cannot be written anew ({e})");
    let mut png = Vec::new();
    let mut encoder = Encoder::new(&mut png, EDGE, EDGE);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::High);
    let mut writer = encoder.write_header().map_err(unwritable)?;
    writer.write_image_data(&rgba).map_err(unwritable)?;
    writer.finish().map_err(unwritable)?;
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn picture(width: u32, height: u32, color: ColorType, depth: BitDepth) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        let bytes = color.samples() * usize::from(depth as u8) / 8;
        let noise: Vec<u8> = (0..width as usize * height as usize * bytes)
            .map(|i| u8::try_from((i * 7919 + i / 3) % 251).unwrap())
            .collect();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&noise).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn every_kind_of_png_becomes_a_short_url() {
        for color in [
            ColorType::Rgba,
            ColorType::Rgb,
            ColorType::Grayscale,
            ColorType::GrayscaleAlpha,
        ] {
            for depth in [BitDepth::Eight, BitDepth::Sixteen] {
                let url = data_url(&picture(64, 64, color, depth)).unwrap();
                assert!(url.starts_with("data:image/png;base64,iVBOR"), "{color:?}");
                assert!(url.len() < 23_000, "{color:?} {depth:?}: {}", url.len());
            }
        }
    }

    #[test]
    fn wrong_files_are_named() {
        let small = picture(32, 64, ColorType::Rgba, BitDepth::Eight);
        assert_eq!(
            data_url(&small).unwrap_err(),
            "must be 64x64 pixels, it is 32x64"
        );
        assert!(data_url(b"GIF89a").unwrap_err().contains("not a readable"));
        let whole = picture(64, 64, ColorType::Rgba, BitDepth::Eight);
        assert!(data_url(&whole[..whole.len() / 2]).is_err());
    }
}
