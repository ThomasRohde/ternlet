use crate::{
    Document, Image, LARGE, MAX_BYTES, MAX_EXTRACTED, Section, Sections, extension, office,
};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use std::io::Cursor;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Pdf,
    Docx,
    Xlsx,
    Pptx,
    Jpeg,
    Png,
    Webp,
    Gif,
    Bmp,
    Ico,
}

impl Format {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match extension(name).as_str() {
            "pdf" => Self::Pdf,
            "docx" => Self::Docx,
            "xlsx" => Self::Xlsx,
            "pptx" => Self::Pptx,
            "jpg" | "jpeg" | "jfif" => Self::Jpeg,
            "png" => Self::Png,
            "webp" => Self::Webp,
            "gif" => Self::Gif,
            "bmp" => Self::Bmp,
            "ico" => Self::Ico,
            _ => return None,
        })
    }

    pub(crate) fn image_format(self) -> Option<ImageFormat> {
        match self {
            Self::Jpeg => Some(ImageFormat::Jpeg),
            Self::Png => Some(ImageFormat::Png),
            Self::Webp => Some(ImageFormat::WebP),
            Self::Gif => Some(ImageFormat::Gif),
            Self::Bmp => Some(ImageFormat::Bmp),
            Self::Ico => Some(ImageFormat::Ico),
            _ => None,
        }
    }

    pub(crate) fn extract(self, bytes: &[u8]) -> Result<Document, String> {
        if let Some(format) = self.image_format() {
            return still_image(format, bytes);
        }
        let sections = if self == Format::Pdf {
            pdf(bytes)?
        } else {
            office::extract(self, bytes)?
        };
        Ok(Document {
            sections,
            image: None,
        })
    }
}

fn still_image(format: ImageFormat, bytes: &[u8]) -> Result<Document, String> {
    if image::guess_format(bytes).ok() != Some(format) {
        return Err("Image contents do not match the file type. Save as PNG, JPEG or WebP.".into());
    }
    const INVALID: &str = "Cannot decode this image. Try exporting a smaller PNG or JPEG.";
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| INVALID)?;
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || u64::from(w) * u64::from(h) > 24_000_000
        || decoder.total_bytes() > 128 * 1024 * 1024
    {
        return Err("Image is too large to decode (24 megapixel limit). Resize and retry.".into());
    }
    // Always decode a single still. New bytes cannot carry extra animation
    // frames, embedded source files, EXIF location data or a trailing payload.
    let orientation = decoder.orientation().map_err(|_| INVALID)?;
    let mut pixels = DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    pixels.apply_orientation(orientation);
    let mut encoded = vec![];
    let mime = if format == ImageFormat::Jpeg {
        pixels
            .write_with_encoder(JpegEncoder::new_with_quality(&mut encoded, 92))
            .map_err(|_| INVALID)?;
        "image/jpeg"
    } else {
        pixels
            .write_with_encoder(PngEncoder::new_with_quality(
                &mut encoded,
                CompressionType::Fast,
                FilterType::Sub,
            ))
            .map_err(|_| INVALID)?;
        "image/png"
    };
    if encoded.len() > MAX_BYTES {
        return Err("The converted image exceeds 16 MiB. Resize or export as JPEG.".into());
    }
    Ok(Document {
        sections: vec![Section {
            title: "Image metadata".into(),
            text: format!(
                "{} · {} × {} pixels · {} bytes · single frame",
                format.to_mime_type(),
                pixels.width(),
                pixels.height(),
                bytes.len()
            ),
        }],
        image: Some(Image {
            mime: mime.into(),
            bytes: encoded,
        }),
    })
}

fn pdf(bytes: &[u8]) -> Result<Vec<Section>, String> {
    use lopdf::{Document, Error, LoadOptions};
    const ENCRYPTED: &str = "Encrypted PDF. Attach an unprotected copy.";
    const MAX_PAGES: usize = 512;
    if !bytes.starts_with(b"%PDF-") {
        return Err("This is not a PDF file.".into());
    }
    let options = LoadOptions::with_max_decompressed_size(MAX_EXTRACTED);
    let doc = Document::load_mem_with_options(bytes, options).map_err(|error| match error {
        Error::InvalidPassword | Error::Decryption(_) => ENCRYPTED,
        Error::Decompress(_) => "PDF stream is damaged or exceeds the decompression limit.",
        _ => "Cannot read this PDF. Check that the file is complete.",
    })?;
    // A direct /Encrypt dictionary is also legal. is_encrypted checks an
    // indirect reference only and a password-protected document can otherwise
    // appear to contain zero pages.
    if doc.trailer.has(b"Encrypt") || doc.was_encrypted() {
        return Err(ENCRYPTED.into());
    }
    let count = doc.page_iter().take(MAX_PAGES + 1).count();
    if count > MAX_PAGES {
        return Err("PDF exceeds 512 pages. Attach a smaller page range.".into());
    }
    if count == 0 {
        return Err("This PDF has no readable pages.".into());
    }
    let mut result = Sections::default();
    let mut any_text = false;
    for page in 1..=count as u32 {
        let text = doc
            .extract_text_with_limit(&[page], MAX_EXTRACTED)
            .map_err(|e| {
                if matches!(e, Error::Decompress(_)) {
                    LARGE.to_owned()
                } else {
                    format!("Cannot extract PDF page {page}. Try a text export or a page image.")
                }
            })?;
        let title = if text.trim().is_empty() {
            format!("Page {page} (no extractable text)")
        } else {
            any_text = true;
            format!("Page {page}")
        };
        result.push(title, text)?;
    }
    if !any_text {
        return Err(
            "No extractable text in PDF. For scans, attach page images or use an OCR text export."
                .into(),
        );
    }
    Ok(result.items)
}
