//! Profile photos and covers. Uploads are decoded and re-encoded in Rust, which resizes them,
//! strips camera metadata such as GPS location, and rejects anything that isn't really an image.

use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};

/// The longest side an upload may have, in pixels, and the most memory decoding it may take.
const MAX_SIDE: u32 = 8_192;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;
use laravel::http::UploadedFile;
use laravel::storage;

pub enum Kind {
    Avatar,
    Cover,
}

impl Kind {
    fn size(&self) -> (u32, u32) {
        match self {
            Kind::Avatar => (512, 512),
            Kind::Cover => (1500, 500),
        }
    }

    /// The form field the picture comes from.
    pub fn field(&self) -> &'static str {
        match self {
            Kind::Avatar => "avatar",
            Kind::Cover => "cover",
        }
    }

    fn folder(&self) -> &'static str {
        match self {
            Kind::Avatar => "avatars",
            Kind::Cover => "covers",
        }
    }
}

/// Crops and resizes the upload to fill the slot, stores it as a JPEG on the public disk, and
/// returns its path on that disk, or None when the upload isn't a picture Koma can read.
pub async fn store(user_id: i64, kind: Kind, upload: &UploadedFile) -> laravel::Result<Option<String>> {
    let bytes = upload.bytes().await?;
    let (width, height) = kind.size();

    let jpeg = laravel::task::spawn_blocking(move || -> Option<Vec<u8>> {
        let image = decode(&bytes).ok()?;
        let filled = image.resize_to_fill(width, height, FilterType::Lanczos3);

        encode_jpeg(DynamicImage::ImageRgb8(filled.to_rgb8())).ok()
    })
    .await?;
    let Some(jpeg) = jpeg else {
        return Ok(None);
    };

    let path = format!(
        "{}/{}-{}.jpg",
        kind.folder(),
        user_id,
        laravel::str::random(8).to_lowercase()
    );
    storage::disk("public")?.put(&path, jpeg).await?;

    Ok(Some(path))
}

/// Decodes an upload with limits. A small file can declare a 30,000 by 30,000 picture, and
/// decoding it unchecked would allocate gigabytes; this refuses anything bigger than a large
/// phone photo instead.
///
/// Phone cameras save a portrait photo sideways, with a tag saying which way is up. Re-encoding
/// drops the tag, so the pixels are turned here instead.
pub fn decode(bytes: &[u8]) -> laravel::Result<DynamicImage> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);

    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    limits.reserve(decoder.total_bytes())?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);

    Ok(image)
}

pub async fn delete(path: &str) -> laravel::Result<()> {
    storage::disk("public")?.delete(path).await?;

    Ok(())
}

fn encode_jpeg(image: DynamicImage) -> laravel::Result<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Jpeg)?;

    Ok(out.into_inner())
}
