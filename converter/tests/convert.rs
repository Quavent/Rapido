// SPDX-License-Identifier: MPL-2.0
use frx2qrpt::{convert, set_language, Language};
use serde_json::Value;

fn run(body: &str) -> (Value, Vec<String>) {
    let xml = format!(r#"<Report><Dictionary><TableDataSource Name="O"><Column Name="P" DataType="System.Decimal"/><Column Name="D" DataType="System.DateTime"/></TableDataSource><Total Name="T" Expression="[O.P]" Evaluator="D" PrintOn="S"/></Dictionary><ReportPage Name="P1">{body}</ReportPage></Report>"#);
    set_language(Language::Turkish);
    let c = convert(xml.as_bytes(), "x").unwrap_or_else(|e| panic!("{e}"));
    (serde_json::from_str(&c.report).unwrap(), c.issues.into_iter().filter(|i| i.manual).map(|i| i.text).collect())
}

#[test]
fn fields_totals_and_formats() {
    let (doc, issues) = run(r#"<DataBand Name="D" Width="718.2" Height="37.8" DataSource="O"><TextObject Name="A" Left="18.9" Text="{x} [O.P]" Format="Currency"/></DataBand><ReportSummaryBand Name="S"><TextObject Name="B" Text="[T]"/></ReportSummaryBand>"#);
    assert!(issues.is_empty(), "{issues:?}");
    let text = &doc["pages"][0]["bands"][0]["elements"][0];
    assert_eq!(text["text"], "{{x}} {O.P}");
    assert_eq!(text["format"], "'₺'#,##0.00");
    assert_eq!(text["box"][0], 5.0);
    assert_eq!(doc["pages"][0]["bands"][1]["elements"][0]["text"], "{sum(O.P)}");
}

#[test]
fn nothing_is_dropped_silently() {
    let (_, issues) = run(r#"<DataBand Name="D" DataSource="O" BeforePrintEvent="X"><TextObject Name="A" Text="[O.P * 2] [T] [Format(1)]" Angle="90" TextFill.Color="100, 1, 2, 3"/><RichObject Name="M"/></DataBand>"#);
    for expected in ["[O.P * 2]", "[Format(1)]", "toplam bu bantta", "Angle=90", "saydam renk", "RichObject", "BeforePrintEvent"] {
        assert!(issues.iter().any(|i| i.contains(expected)), "{expected}: {issues:?}");
    }
}

#[test]
fn bad_files() {
    for b in [&b"bozuk"[..], b"", b"<x/>", b"\x1f\x8b1", b"\xff\xfe"] { assert!(convert(b, "x").is_err()); }
}

#[test]
fn expressions_and_conditions() {
    let (doc, issues) = run(r#"<DataBand Name="D" DataSource="O" VisibleExpression="[O.P] != 0"><TextObject Name="A" Text="[[O.P] * 1.2m] {x}" Fill.Color="Yellow"><Highlight><Condition Expression="Value &lt; 0"/><Condition Expression="Value &gt; 9" ApplyTextFill="false" ApplyFill="true" Fill.Color="Lime" Visible="false"/></Highlight></TextObject></DataBand><ReportSummaryBand Name="S"><TextObject Name="B" Text="[[T] / 2] [Date]"/></ReportSummaryBand>"#);
    assert!(issues.is_empty(), "{issues:?}");
    let band = &doc["pages"][0]["bands"][0];
    assert_eq!(band["visible"], "O.P != 0");
    let a = &band["elements"][0];
    assert_eq!(a["text"], "{O.P * 1.2} {{x}}");
    assert_eq!(a["fill"], "#FFFF00");
    assert_eq!(a["conditions"], serde_json::json!([{"if": "(O.P * 1.2) < 0", "color": "#FF0000"}, {"if": "(O.P * 1.2) > 9", "fill": "#00FF00", "hide": true}]));
    assert_eq!(doc["pages"][0]["bands"][1]["elements"][0]["text"], "{sum(O.P) / 2} {now()}");
}

#[test]
fn english_messages() {
    set_language(Language::English);
    let c = convert(br#"<Report><ScriptText>x</ScriptText><Dictionary><MsSqlDataConnection Name="C"/></Dictionary><ReportPage Name="P"><DataBand Name="D" Width="5"><TextObject Name="A" Text="[X * 2]" Angle="90" Font="?" TextFill.Color="nope"/><RichObject Name="M"/></DataBand></ReportPage></Report>"#, "x").unwrap_or_else(|e| panic!("{e}"));
    assert!(c.issues.len() > 7);
    for i in &c.issues { assert!(i.text.is_ascii(), "{}", i.text); }
    assert_eq!(convert(b"x", "x").err().unwrap(), "not a valid .frx file");
}

#[test]
fn tables_and_matrices() {
    let cell = |attributes: &str| format!(r#"<TableCell Name="c" {attributes}/>"#);
    let body = format!(
        r#"<DataBand Name="D"><TableObject Name="T"><TableColumn Width="37.8"/><TableColumn/><TableRow Height="18.9">{}{}</TableRow></TableObject>
        <MatrixObject Name="M" DataSource="O"><MatrixColumns><Header Expression="Month([O.D])" Totals="false"/></MatrixColumns><MatrixRows><Header Expression="[O.P]" Sort="Descending"/></MatrixRows><MatrixCells><Cell Expression="[O.P] * 2" Function="Avg"/></MatrixCells>
        <TableRow>{}{}</TableRow><TableRow>{}{}</TableRow><TableRow>{}{}</TableRow></MatrixObject></DataBand>"#,
        cell(r#"Text="a [O.P]" ColSpan="2" Fill.Color="Yellow""#), cell(""),
        cell(r#"Text="Fiyat""#), cell(r#"Text="[D]" Fill.Color="Silver""#), cell(r#"Text="[P]""#), cell(r#"Text="[P]" Format="Number" HorzAlign="Right""#), cell(r#"Text="Hepsi""#), cell(r#"HorzAlign="Right" Font="Arial, 10pt, style=Bold""#),
    );
    let (doc, issues) = run(&body);
    let issues: Vec<_> = issues.iter().filter(|i| !i.starts_with("T: toplam")).collect(); // örnekteki toplamın bandı bu testte yok
    assert!(issues.is_empty(), "{issues:?}");
    let elements = &doc["pages"][0]["bands"][0]["elements"];
    assert_eq!(elements[0]["columns"], serde_json::json!([10.0, 17.5]));
    assert_eq!(elements[0]["rows"][0]["cells"], serde_json::json!([{"text": "a {O.P}", "colSpan": 2, "fill": "#FFFF00"}, {}]));
    let m = &elements[1];
    assert_eq!(m["source"], "O");
    assert_eq!(m["rows"], serde_json::json!([{"by": "O.P", "order": "descending", "title": "Fiyat", "total": "Hepsi"}]));
    assert_eq!(m["columns"], serde_json::json!([{"by": "month(O.D)"}]));
    assert_eq!(m["values"], serde_json::json!([{"text": "{avg(O.P * 2)}", "format": "#,##0.00"}]));
    assert_eq!(m["header"]["fill"], "#C0C0C0");
    assert_eq!(m["total"], serde_json::json!({"font": {"family": "Arial", "size": 10.0, "bold": true}}));
}
