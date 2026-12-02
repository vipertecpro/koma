//! Profile photos and covers. Uploads are decoded and re-encoded in Rust, which resizes them,
//! strips camera metadata such as GPS location, and rejects anything that isn't really an image.

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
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

    fn folder(&self) -> &'static str {
        match self {
            Kind::Avatar => "avatars",
            Kind::Cover => "covers",
        }
    }
}

/// Crops and resizes the upload to fill the slot, stores it as a JPEG on the public disk, and
/// returns its path on that disk.
pub async fn store(user_id: i64, kind: Kind, upload: &UploadedFile) -> laravel::Result<String> {
    let bytes = upload.bytes().await?;
    let (width, height) = kind.size();

    let jpeg = laravel::task::spawn_blocking(move || -> laravel::Result<Vec<u8>> {
        let image = image::load_from_memory(&bytes)?;
        let filled = image.resize_to_fill(width, height, FilterType::Lanczos3);

        encode_jpeg(DynamicImage::ImageRgb8(filled.to_rgb8()))
    })
    .await??;

    let path = format!(
        "{}/{}-{}.jpg",
        kind.folder(),
        user_id,
        laravel::str::random(8).to_lowercase()
    );
    storage::disk("public")?.put(&path, jpeg).await?;

    Ok(path)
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
