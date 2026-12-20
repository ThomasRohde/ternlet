use std::io::{Cursor, Write};
use ternlet_documents::inspect;
use zip::{ZipWriter, write::SimpleFileOptions};

fn parts(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    for (name, xml) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn docx_headings_runs_tabs_and_tables_preserve_reading_order() {
    let bytes = parts(&[(
        "word/document.xml",
        r#"<w:document xmlns:w="urn:test"><w:body>
        <w:p><w:r><w:t>Opening</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Costs &amp; tax</w:t></w:r></w:p>
        <w:p><w:r><w:t>Net </w:t></w:r><w:r><w:t>total</w:t><w:tab/><w:t>&#x20ac;52</w:t></w:r></w:p>
        <w:del><w:r><w:t>deleted</w:t></w:r></w:del>
        <w:p><w:instrText>untrusted field</w:instrText></w:p>
        <w:tbl><w:tr><w:tc><w:p><w:t>Rent</w:t></w:p></w:tc><w:tc><w:p><w:t>31</w:t></w:p></w:tc></w:tr></w:tbl>
    </w:body></w:document>"#,
    )]);
    let sections = inspect("document.docx", &bytes).unwrap().sections;
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0].text, "Opening\n");
    assert_eq!(sections[1].title, "Costs & tax");
    assert!(sections[1].text.contains("Net total\t€52"));
    assert!(sections[1].text.contains("Rent\t31"));
    assert!(!sections[1].text.contains("deleted"));
    assert!(!sections[1].text.contains("field"));
}

#[test]
fn slides_follow_presentation_order_and_ignore_external_data() {
    let data = parts(&[
        (
            "ppt/presentation.xml",
            r#"<p:presentation><p:sldIdLst>
        <p:sldId id="256" r:id="rB"/><p:sldId id="257" r:id="rA"/></p:sldIdLst>
        <p:extLst><p:ext><p14:section><p14:sldIdLst><p14:sldId id="256"/>
        </p14:sldIdLst></p14:section></p:ext></p:extLst></p:presentation>"#,
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            r#"<Relationships>
         <Relationship Id="rA" Type="example/slide" Target="slides/slide1.xml"/>
         <Relationship Id="rB" Type="example/slide" Target="slides/slide9.xml"/>
         <Relationship Id="rC" Type="example/hyperlink" Target="https://example.invalid" TargetMode="External"/>
        </Relationships>"#,
        ),
        (
            "ppt/slides/slide1.xml",
            r#"<p:sld><a:p><a:r><a:t><![CDATA[End <3]]></a:t></a:r></a:p></p:sld>"#,
        ),
        (
            "ppt/slides/slide9.xml",
            r#"<p:sld><a:p><a:r><a:t>First</a:t></a:r></a:p></p:sld>"#,
        ),
        (
            "ppt/notesSlides/notesSlide1.xml",
            r#"<a:t>private notes</a:t>"#,
        ),
    ]);
    let s = inspect("deck.PPTX", &data).unwrap().sections;
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].title, "Slide 1");
    assert_eq!(s[0].text, "First\n");
    assert_eq!(s[1].text, "End <3\n");
}

fn workbook(sheet: &str, shared: &str) -> Vec<u8> {
    parts(&[
        (
            "xl/workbook.xml",
            r#"<workbook><sheets>
            <sheet name="Breakdown" sheetId="2" r:id="two" state="hidden"/>
            <sheet name="Totals &amp; rows" sheetId="1" r:id="one"/>
        </sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships>
            <Relationship Id="one" Type="example/worksheet" Target="worksheets/sheet1.xml"/>
            <Relationship Id="two" Type="example/worksheet" Target="/xl/worksheets/sheet2.xml"/>
        </Relationships>"#,
        ),
        ("xl/sharedStrings.xml", shared),
        ("xl/worksheets/sheet1.xml", sheet),
        (
            "xl/worksheets/sheet2.xml",
            r#"<worksheet><sheetData><row><c t="inlineStr"><is><t>Detail</t></is></c></row></sheetData></worksheet>"#,
        ),
    ])
}

#[test]
fn xlsx_preserves_sparse_coordinates_shared_strings_inline_text_and_cached_values() {
    let data = workbook(
        r#"<worksheet><dimension ref="A1:XFD1048576"/><sheetData>
         <row r="2"><c r="B2" t="s"><v>0</v></c><c r="AC2"><v>3000</v></c><c><f>AC2+1</f><v>3001</v></c></row>
         <row r="1048576"><c r="XFD1048576" t="b"><v>1</v></c></row>
    </sheetData></worksheet>"#,
        r#"<sst><si><r><t>North</t></r><r><t> &amp; East</t></r><rPh><t>skip</t></rPh></si></sst>"#,
    );
    let s = inspect("regional.xlsx", &data).unwrap().sections;
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].title, "Breakdown (hidden)");
    assert_eq!(s[0].text, "Row 1\tA1: Detail\n");
    assert_eq!(s[1].title, "Totals & rows");
    assert_eq!(
        s[1].text,
        "Row 2\tB2: North & East\tAC2: 3000\tAD2: =AC2+1 [cached: 3001]\nRow 1048576\tXFD1048576: TRUE\n"
    );
}

#[test]
fn rejects_broken_encrypted_and_unsafe_packages_without_executing_them() {
    assert!(
        inspect("private.xlsx", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1")
            .unwrap_err()
            .contains("Protected")
    );
    for xml in [
        "<w:document><w:p>",
        "<wrong/>",
        "<document><t>&unknown;</t></document>",
        r#"<!DOCTYPE x [<!ENTITY leak SYSTEM "file:///C:/Documents/test.txt">]><document><t>&leak;</t></document>"#,
    ] {
        assert!(inspect("broken.docx", &parts(&[("word/document.xml", xml)])).is_err());
    }
    let xml = "<document><p><t>Hello</t></p></document>";
    let bad = parts(&[("word/document.xml", xml), ("../bad", "ignored")]);
    assert!(inspect("n.docx", &bad).is_err());
    let nested = format!(
        "<document>{}text{}</document>",
        "<tag>".repeat(160),
        "</tag>".repeat(160)
    );
    assert!(
        inspect("n.docx", &parts(&[("word/document.xml", &nested)]))
            .unwrap_err()
            .contains("large")
    );
}

#[test]
fn rejects_external_or_missing_worksheet_targets() {
    for path in [
        "https://example.invalid/file.xml",
        "../else.xml",
        "/xl/worksheets/missing.xml",
    ] {
        let rels = format!(
            r#"<Relationships><Relationship Id="x" Type="example/worksheet" Target="{path}"/></Relationships>"#
        );
        let bytes = parts(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="Bad" r:id="x"/></sheets></workbook>"#,
            ),
            ("xl/_rels/workbook.xml.rels", &rels),
        ]);
        assert!(inspect("unsafe.xlsx", &bytes).is_err());
    }
}

#[test]
fn rejects_oversized_compressed_xml_part() {
    let inflated = "x".repeat(24 * 1024 * 1024 + 1);
    let bytes = parts(&[("word/document.xml", &inflated)]);
    assert!(bytes.len() < 200_000);
    assert!(inspect("huge.docx", &bytes).unwrap_err().contains("large"));
}

#[test]
fn bounds_shared_string_expansion_after_inflation() {
    let strings = format!("<sst><si><t>{}</t></si></sst>", "x".repeat(32_768));
    let sheet = format!(
        "<worksheet><sheetData><row>{}</row></sheetData></worksheet>",
        r#"<c t="s"><v>0</v></c>"#.repeat(300)
    );
    let bytes = workbook(&sheet, &strings);
    assert!(bytes.len() < 20000);
    assert!(
        inspect("repeated.xlsx", &bytes)
            .unwrap_err()
            .contains("large")
    );
}
