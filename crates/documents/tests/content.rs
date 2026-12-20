use image::{DynamicImage, Frame, ImageFormat, Rgba, RgbaImage, codecs::gif::GifEncoder};
use lopdf::{Document, Object, Stream, dictionary};
use std::io::Cursor;
use ternlet_documents::{MAX_BYTES, decode_text, inspect, is_text, supported};

#[test]
fn utf_boms_and_line_endings_round_trip() {
    let source = "Å æ Ø\r\n版 😀\r\n";
    assert_eq!(
        decode_text(format!("\u{feff}{source}").as_bytes()).unwrap(),
        source
    );
    let units = || std::iter::once(0xfeff).chain(source.encode_utf16());
    let le = units().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
    let be = units().flat_map(u16::to_be_bytes).collect::<Vec<_>>();
    assert_eq!(decode_text(&le).unwrap(), source);
    assert_eq!(decode_text(&be).unwrap(), source);
    for bytes in [
        &b"\xff\xfe\0"[..],
        b"\xfe\xff\xd8\0",
        b"secret\0data",
        b"\x80",
    ] {
        assert!(decode_text(bytes).is_err());
    }
}

#[test]
fn passive_source_text_preserves_markup_and_data() {
    for name in [
        "table.CSV",
        "table.tsv",
        "x.json",
        "x.xml",
        "x.yml",
        "x.rs",
        "a.svg",
        "a.HTML",
        "Dockerfile",
        "a.md",
    ] {
        let payload = br#"<svg><script>window.fake = 1;</script><image href="https://invalid.invalid/"></svg>"#;
        assert!(is_text(name) && supported(name));
        let doc = inspect(name, payload).unwrap();
        assert_eq!(doc.sections[0].text.as_bytes(), payload);
    }
    assert!(supported("data.XLSX"));
    assert!(!is_text("data.xlsx"));
    assert!(!supported(r"C:\data.csv\unknown"));
    assert!(!supported("run.exe"));
    assert!(inspect("not-a-text-file.exe", b"data").is_err());
}

#[test]
fn headings_are_addressable_and_fenced_code_is_not_a_heading() {
    let body = "# Amounts\r\nA 327\r\n~~~\n# example\n~~~\n## Summary\nB 18";
    let parts = inspect("m.md", body.as_bytes()).unwrap().sections;
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].title, "Amounts");
    assert_eq!(parts[1].title, "Summary");
    assert_eq!(parts[0].text.clone() + &parts[1].text, body);
}

#[test]
fn diagnostics_omit_attachment_text_and_titles() {
    let doc = inspect("private-name.md", b"# private-heading\nprivate-body").unwrap();
    assert!(!format!("{doc:?}").contains("private"));
}

#[test]
fn malformed_and_oversize_inputs_return_bounded_errors_without_paths() {
    let big = vec![0u8; MAX_BYTES + 1];
    for ext in [
        "pdf", "docx", "png", "jpg", "webp", "bmp", "gif", "ico", "pptx", "xlsx",
    ] {
        let name = format!(r"C:\PRIVATE\sample.{ext}");
        let msg = inspect(&name, b"private attachment content").unwrap_err();
        assert!(!msg.to_ascii_lowercase().contains("private"));
        assert!(inspect(&name, &big).unwrap_err().contains("limit"));
    }
    assert!(inspect("test.md", &big).is_err());
}

fn sample_pdf(pages: &[&str]) -> Vec<u8> {
    let mut pdf = Document::with_version("1.5");
    let tree = pdf.new_object_id();
    let font = pdf.add_object(dictionary! {
        "Type"=>"Font", "Subtype"=>"Type1", "BaseFont"=>"Helvetica", "Encoding"=>"WinAnsiEncoding"
    });
    let resources = pdf.add_object(dictionary! {"Font"=>dictionary!{"F1"=>font}});
    let mut ids = vec![];
    for page in pages {
        let mut stream = Stream::new(dictionary! {}, page.as_bytes().to_vec());
        stream.compress().unwrap();
        let data = pdf.add_object(stream);
        let id = pdf.add_object(dictionary! {"Type"=>"Page","Parent"=>tree,"Contents"=>data});
        ids.push(Object::Reference(id));
    }
    pdf.objects.insert(
        tree,
        dictionary! {
            "Type"=>"Pages","Kids"=>ids,"Count"=>pages.len() as i64,"Resources"=>resources,
            "MediaBox"=>vec![0.into(),0.into(),500.into(),600.into()]
        }
        .into(),
    );
    let catalog = pdf.add_object(dictionary! {"Type"=>"Catalog","Pages"=>tree});
    pdf.trailer.set("Root", catalog);
    let mut data = vec![];
    pdf.save_to(&mut data).unwrap();
    data
}

#[test]
fn pdf_returns_ordered_pages_and_reports_missing_text_layers() {
    let no_text = "0 0 100 100 re S";
    let pdf = sample_pdf(&[
        "BT /F1 14 Tf (Sales: 274) Tj ET",
        no_text,
        "BT /F1 14 Tf (Costs: 230) Tj ET",
    ]);
    let doc = inspect("report.pdf", &pdf).unwrap();
    assert_eq!(doc.sections.len(), 3);
    assert!(doc.sections[0].text.contains("Sales: 274"));
    assert!(doc.sections[1].title.contains("no extractable text"));
    assert_eq!(doc.sections[2].title, "Page 3");
    assert!(doc.sections[2].text.contains("Costs: 230"));
    assert!(
        inspect("scan.pdf", &sample_pdf(&[no_text]))
            .unwrap_err()
            .contains("OCR")
    );
}

#[test]
fn pdf_encryption_marker_does_not_become_a_misleading_empty_document() {
    // A direct dictionary can leave the page tree absent until a password
    // is supplied. The reader must report protection, even in that case.
    let mut pdf = Document::load_mem(&sample_pdf(&["0 0 100 100 re S"])).unwrap();
    pdf.trailer.set("Encrypt", dictionary! {});
    let mut bytes = vec![];
    pdf.save_to(&mut bytes).unwrap();
    assert!(
        inspect("protected.pdf", &bytes)
            .unwrap_err()
            .contains("Encrypted")
    );
}

#[test]
fn oversized_pdf_stream_is_rejected_without_using_expanded_content() {
    let pdf = sample_pdf(&[&" ".repeat(9 * 1024 * 1024)]);
    assert!(pdf.len() < 200_000);
    assert!(inspect("bomb.pdf", &pdf).unwrap_err().contains("large"));
}

#[test]
fn images_are_decoded_reencoded_and_identified() {
    let pixels = DynamicImage::ImageRgba8(RgbaImage::from_pixel(19, 16, Rgba([200, 56, 123, 255])));
    for (name, kind) in [
        ("shot.png", ImageFormat::Png),
        ("clipped.bmp", ImageFormat::Bmp),
        ("photo.jpeg", ImageFormat::Jpeg),
        ("cover.webp", ImageFormat::WebP),
        ("icon.ico", ImageFormat::Ico),
    ] {
        let mut data = Cursor::new(vec![]);
        pixels.write_to(&mut data, kind).unwrap();
        let mut raw = data.into_inner();
        raw.extend_from_slice(b"trailing metadata");
        let doc = inspect(name, &raw).unwrap();
        let image = doc.image.unwrap();
        assert!(doc.sections[0].text.contains("19 × 16"));
        assert_eq!(
            image.mime,
            if kind == ImageFormat::Jpeg {
                "image/jpeg"
            } else {
                "image/png"
            }
        );
        assert!(!image.bytes.ends_with(b"trailing metadata"));
        assert_eq!(image::load_from_memory(&image.bytes).unwrap().width(), 19);
        assert!(inspect("spoof.gif", &raw).is_err());
    }
}

#[test]
fn animation_is_reduced_to_a_single_still_before_preview() {
    let mut gif = vec![];
    {
        let mut encoder = GifEncoder::new(&mut gif);
        for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
            let frame = Frame::new(RgbaImage::from_pixel(20, 14, Rgba(color)));
            encoder.encode_frame(frame).unwrap();
        }
    }
    let image = inspect("two.gif", &gif).unwrap().image.unwrap();
    assert_eq!(image.mime, "image/png");
    let pixels = image::load_from_memory(&image.bytes).unwrap().to_rgba8();
    assert_eq!(pixels[(9, 5)].0, [255, 0, 0, 255]);
    assert!(!image.bytes.windows(4).any(|s| s == b"acTL"));
}
