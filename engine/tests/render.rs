// SPDX-License-Identifier: MPL-2.0
use quavent_engine::render;
use serde_json::{json, Value};

fn report(bands: Value) -> String {
    json!({"qrpt": "0.1", "name": "t", "pages": [{"name": "p", "size": [210, 297], "margins": [10, 10, 10, 10], "bands": bands}],
        "data": {"S": {"fields": {"Ad": {"type": "string", "source": "FirstName"}, "No": {"type": "integer"}, "T": {"type": "datetime"}, "R": {"type": "image"}}}}}).to_string()
}
fn text(t: &str) -> Value { json!({"type": "text", "name": "T1", "box": [0, 0, 100, 10], "text": t}) }
fn data_band(e: Value) -> Value { json!([{"type": "data", "name": "D", "height": 10, "source": "S", "elements": [e]}]) }
fn pages(pdf: &[u8]) -> usize {
    let s = String::from_utf8_lossy(pdf);
    s.split("/Count ").nth(1).unwrap().chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap()
}
fn fail(r: &str, d: &str) -> String { render(r, d).err().expect("hata bekleniyordu") }

#[test]
fn page_breaks() {
    // 277 mm'ye 10 mm'lik 27 satır sığar.
    for (n, expected) in [(0, 1), (1, 1), (27, 1), (28, 2), (55, 3)] {
        let rows: Vec<Value> = (0..n).map(|i| json!({"FirstName": "Çağrı", "No": i})).collect();
        let out = render(&report(data_band(text("{S.Ad} {page.number}/{page.total}"))), &json!({"S": rows}).to_string()).unwrap();
        assert_eq!(pages(&out.pdf), expected, "{n} satır");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    }
}

#[test]
fn columns_share_a_row() {
    let bands = json!([{"type": "data", "name": "D", "height": 10, "columns": 2, "source": "S", "elements": [text("{S.No}")]}]);
    let rows: Vec<Value> = (0..55).map(|i| json!({"No": i})).collect();
    assert_eq!(pages(&render(&report(bands), &json!({"S": rows}).to_string()).unwrap().pdf), 2);
}

#[test]
fn growing_band_takes_more_pages() {
    let mut t = text("{S.Ad}");
    let rows = json!({"S": vec![json!({"FirstName": "uzun metin ".repeat(60)}); 20]}).to_string();
    let fixed = render(&report(data_band(t.clone())), &rows).unwrap();
    assert_eq!(pages(&fixed.pdf), 1);
    assert!(fixed.warnings[0].contains("sığmadı"));
    t["canGrow"] = json!(true);
    let mut bands = data_band(t);
    bands[0]["canGrow"] = json!(true);
    let grown = render(&report(bands), &rows).unwrap();
    assert!(pages(&grown.pdf) > 1);
    assert!(grown.warnings.is_empty());
}

#[test]
fn oversized_band_does_not_loop() {
    let bands = json!([{"type": "data", "name": "D", "height": 400, "source": "S", "elements": []}]);
    let out = render(&report(bands), r#"{"S":[{},{}]}"#).unwrap();
    assert!(out.warnings[0].contains("sığmıyor"));
}

#[test]
fn clear_errors() {
    let r = |t: &str| report(data_band(text(t)));
    assert!(fail(&r("{S.Ad}"), "{}").contains("veri verilmedi"));
    assert!(fail(&r("{S.Ad}"), r#"{"S":[{"Ad":"x"}]}"#).contains("'FirstName' alanı yok"));
    assert!(fail(&r("{S.Yok}"), r#"{"S":[{}]}"#).contains("tanımlı değil"));
    assert!(fail(&r("{S.T}"), r#"{"S":[{"T":"dün"}]}"#).contains("tarih okunamadı"));
    assert!(fail(&r("{S.Ad"), r#"{"S":[{}]}"#).contains("kapanmayan"));
    assert!(fail("{", "{}").contains("rapor dosyası okunamadı"));
    assert!(fail(&r("x").replace("\"name\":\"T1\"", "\"name\":\"T1\",\"angle\":90"), r#"{"S":[{}]}"#).contains("angle"));
    let image = json!({"type": "image", "name": "P", "box": [0, 0, 10, 10], "fit": "contain", "field": "S.R"});
    assert!(fail(&report(data_band(image.clone())), r#"{"S":[{"R":"AAAA"}]}"#).contains("resim açılamadı"));
    assert!(render(&report(data_band(image)), r#"{"S":[{"R":null}]}"#).is_ok());
}

#[test]
fn inset_narrows_text() {
    // Boşluksuz tek satıra sığan metin, 13 em'lik boşlukla sığmaz.
    let plain = report(data_band(text("kısa bir metin satırı")));
    let inset = plain.replacen("\"qrpt\"", "\"defaults\":{\"text\":{\"inset\":13}},\"qrpt\"", 1);
    assert!(render(&plain, r#"{"S":[{}]}"#).unwrap().warnings.is_empty());
    assert!(!render(&inset, r#"{"S":[{}]}"#).unwrap().warnings.is_empty());
}

/// Şubesi değişen her grupta bant basılır; sayfa sayısı basılan bant sayısını ölçer (bant = 1 sayfa).
fn grouped(extra: Value, header: &str, rows: Value) -> Result<quavent_engine::Output, String> {
    let band = |kind: &str, t: &str| json!({"type": kind, "name": kind, "height": 270, "elements": [text(t)]});
    let mut group = json!({"by": "S.Ad", "header": band("groupHeader", header), "footer": band("groupFooter", "{sum(S.No)} {count(S)}")});
    for (k, v) in extra.as_object().unwrap() { group[k] = v.clone(); }
    let mut data = band("data", "{row.number} {row.index}");
    data["source"] = json!("S");
    data["groups"] = json!([group]);
    render(&report(json!([data])), &json!({"S": rows}).to_string())
}

#[test]
fn groups_collect_unsorted_rows() {
    let rows = json!([{"FirstName": "B", "No": 1}, {"FirstName": "A", "No": 2}, {"FirstName": "B", "No": 3}]);
    // 2 başlık + 3 satır + 2 alt bant
    assert_eq!(pages(&grouped(json!({}), "{S.Ad}", rows.clone()).unwrap().pdf), 7);
    // Sıralanmazsa B, A, B üç ayrı gruptur.
    assert_eq!(pages(&grouped(json!({"order": "none"}), "{S.Ad}", rows).unwrap().pdf), 9);
    assert_eq!(pages(&grouped(json!({}), "{S.Ad}", json!([])).unwrap().pdf), 1);
}

#[test]
fn total_scope_is_checked() {
    let e = fail(&report(data_band(text("{sum(S.No)}"))), r#"{"S":[{"No":1}]}"#);
    assert!(e.contains("toplam yalnızca"), "{e}");
    let e = grouped(json!({}), "{sum(S.Ad)}", json!([{"FirstName": "B", "No": 1}])).err().unwrap();
    assert!(e.contains("sayı olmalı"), "{e}");
}

#[test]
fn barcode_errors() {
    let r = |kind: &str| report(data_band(json!({"type": "barcode", "name": "B", "box": [0, 0, 40, 10], "kind": kind, "text": "{S.Ad}"})));
    let d = |v: &str| json!({"S": [{"FirstName": v}]}).to_string();
    assert!(render(&r("ean13"), &d("8690000000012")).is_ok());
    assert!(render(&r("ean13"), &d("869000000001")).is_ok());
    assert!(render(&r("ean13"), &d("")).is_ok());
    assert!(fail(&r("ean13"), &d("8690000000013")).contains("kontrol"));
    assert!(fail(&r("ean8"), &d("12")).contains("8 rakam"));
    assert!(fail(&r("code128"), &d("Çağla")).contains("ASCII"));
    assert!(fail(&r("itf"), &d("123")).contains("çift"));
}
