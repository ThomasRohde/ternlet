//! Smoke-test the application's worker handshake using this test executable
//! as the parent and child. No GUI, profile storage or filesystem inputs.
#![cfg_attr(windows, windows_subsystem = "windows")]

use image::{DynamicImage, ImageFormat};
use std::io::Cursor;
use ternlet_documents::{inspect, run_worker};

fn main() {
    if run_worker() {
        return;
    }
    let mut image = Cursor::new(vec![]);
    DynamicImage::new_rgb8(3840, 2160)
        .write_to(&mut image, ImageFormat::Bmp)
        .unwrap();
    assert!(image.get_ref().len() > ternlet_documents::MAX_BYTES);
    assert!(inspect("pasted.bmp", image.get_ref()).is_err());
    let result = ternlet_documents::inspect_clipboard_bitmap(image.get_ref()).unwrap();
    let still = result.image.unwrap();
    assert_eq!(still.mime, "image/png");
    assert_eq!(image::load_from_memory(&still.bytes).unwrap().width(), 3840);
    assert!(result.sections[0].text.contains("3840 × 2160"));
    // A worker-side error returns actionable text without echoing input.
    assert!(
        inspect("test.pdf", b"bad data")
            .unwrap_err()
            .contains("PDF")
    );
    assert!(inspect("truncated.png", &still.bytes[..15]).is_err());
    assert!(inspect("retry.png", &still.bytes).is_ok());
}
