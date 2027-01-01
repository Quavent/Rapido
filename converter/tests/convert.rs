// SPDX-License-Identifier: MPL-2.0
use frx2qrpt::{convert, set_language, Language};
use serde_json::Value;

fn run(body: &str) -> (Value, Vec<String>) {
    let xml = format!(r#"<Report><Dictionary><TableDataSource Name="O"><Column Name="P" DataType="System.Decimal"/></TableDataSource><Total Name="T" Expression="[O.P]" Evaluator="D" PrintOn="S"/></Dictionary><ReportPage Name="P1">{body}</ReportPage></Report>"#);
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
    let (_, issues) = run(r#"<DataBand Name="D" DataSource="O" BeforePrintEvent="X"><TextObject Name="A" Text="[O.P * 2] [T] [Format(1)]" Angle="90" TextFill.Color="100, 1, 2, 3"/><MatrixObject Name="M"/></DataBand>"#);
    for expected in ["[O.P * 2]", "[Format(1)]", "toplam bu bantta", "Angle=90", "saydam renk", "MatrixObject", "BeforePrintEvent"] {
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
    let c = convert(br#"<Report><ScriptText>x</ScriptText><Dictionary><MsSqlDataConnection Name="C"/></Dictionary><ReportPage Name="P"><DataBand Name="D" Width="5"><TextObject Name="A" Text="[X * 2]" Angle="90" Font="?" TextFill.Color="nope"/><MatrixObject Name="M"/></DataBand></ReportPage></Report>"#, "x").unwrap_or_else(|e| panic!("{e}"));
    assert!(c.issues.len() > 7);
    for i in &c.issues { assert!(i.text.is_ascii(), "{}", i.text); }
    assert_eq!(convert(b"x", "x").err().unwrap(), "not a valid .frx file");
}
