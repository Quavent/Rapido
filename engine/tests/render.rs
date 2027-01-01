// SPDX-License-Identifier: MPL-2.0
use quavent_engine::{set_language, Language, Output};
use serde_json::{json, Value};

fn render(r: &str, d: &str) -> Result<Output, String> { set_language(Language::Turkish); quavent_engine::render(r, d) }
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

/// Veri bandında hesaplanan ifade beklenen metni vermezse nesne adıyla hata döner.
fn check(expression: &str, expected: &str, row: Value) {
    let escaped = expected.replace('\'', "''");
    let r = report(data_band(json!({"type": "text", "name": "T1", "box": [0, 0, 100, 10], "text": format!("{{if(text({expression}) = '{escaped}', '', number('YANLIŞ'))}}")})));
    if let Err(e) = quavent_engine::render_at(&r, &json!({"S": [row]}).to_string(), Some("2026-06-07T09:30:00")) { panic!("{expression} = {expected}: {e}"); }
}

#[test]
fn expressions() {
    let row = json!({"FirstName": "ipek ışık", "No": 7, "T": "2026-06-01T00:00:00"});
    for (e, expected) in [
        ("S.No * 1.20", "8.4"), ("1 + 2 * 3", "7"), ("(1 + 2) * 3", "9"), ("10 % 4", "2"), ("7 / 2", "3.5"), ("0.1 + 0.2", "0.3"), ("-S.No", "-7"),
        ("upper(S.Ad)", "İPEK IŞIK"), ("lower('IŞIK İPEK')", "ışık ipek"), ("S.Ad + ' - ' + S.No", "ipek ışık - 7"), ("mid(S.Ad, 1, 4)", "ipek"), ("len(S.Ad)", "9"),
        ("if(S.No >= 5 and not S.No = 6, 'Geçti', 'Kaldı')", "Geçti"), ("round(2.345, 2)", "2.35"), ("round(-2.5)", "-3"),
        ("text(now(), 'dd.MM.yyyy')", "07.06.2026"), ("today() - S.T", "6"), ("text(S.T + 30, 'dd.MM.yyyy')", "01.07.2026"), ("month(S.T)", "6"),
        ("text(1234.5, '#,##0.00')", "1,234.50"), ("coalesce(null, S.No)", "7"), ("empty('  ')", "true"), ("contains(S.Ad, 'ışık')", "true"), ("null = null", "true"), ("row.number + 1", "2"),
        ("if(S.No = 0, 0, 10 / S.No) > 1", "true"), ("replace('a}b', '}', '-')", "a-b"),
    ] { check(e, expected, row.clone()); }
    check("S.Ad + '!'", "!", json!({"FirstName": null}));
    check("coalesce(S.No * 2, 'boş')", "boş", json!({"No": null}));
}

#[test]
fn expression_errors_and_warnings() {
    let run = |t: &str| render(&report(data_band(text(t))), r#"{"S":[{"FirstName":"A","No":1}]}"#);
    let error = |t: &str| run(t).err().unwrap_or_else(|| panic!("hata bekleniyordu: {t}"));
    assert!(error("{S.Ad * 2}").contains("sayı bekleniyordu"));
    assert!(error("{S.No > S.Ad}").contains("karşılaştırılamaz"));
    assert!(error("{olmayan(1)}").contains("bilinmeyen işlev"));
    assert!(error("{S.Yok + 1}").contains("tanımlı değil"));
    assert!(run("{S.No / 0}").unwrap().warnings[0].contains("sıfıra bölme"));
}

#[test]
fn totals_of_expressions() {
    let rows = json!([{"FirstName": "A", "No": 2}, {"FirstName": "A", "No": 5}]);
    let ok = |t: &str| grouped(json!({}), t, rows.clone()).map(|_| ());
    ok("{if(sum(S.No * S.No) = 29 and count(if(S.No > 3, 1, null)) = 1 and max(S.No) - min(S.No) = 3 and avg(S.No) = 3.5, '', number('x'))}").unwrap();
    assert!(ok("{sum(sum(S.No))}").unwrap_err().contains("toplam içinde"));
}

#[test]
fn visibility_and_conditions() {
    let rows: Vec<Value> = (0..54).map(|i| json!({"No": i})).collect();
    let data = json!({"S": rows}).to_string();
    let mut bands = data_band(text("{S.No}"));
    assert_eq!(pages(&render(&report(bands.clone()), &data).unwrap().pdf), 2);
    bands[0]["visible"] = json!("S.No % 2 = 0"); // yarısı gizlenince tek sayfa
    assert_eq!(pages(&render(&report(bands), &data).unwrap().pdf), 1);

    let mut t = text("{S.No}");
    t["fill"] = json!("#EEEEEE");
    t["conditions"] = json!([{"if": "S.No < 3", "color": "#FF0000", "fill": "#FFFF00"}, {"if": "S.No > 50", "hide": true}]);
    assert!(render(&report(data_band(t.clone())), &data).is_ok());
    t["conditions"] = json!([{"if": "S.No"}]);
    assert!(fail(&report(data_band(t)), &data).contains("T1: koşul S.No"));
}

/// İngilizce mesajlarda Türkçe harf veya sözcük kalmamalı.
#[test]
fn english_messages() {
    let run = |t: &str, d: &str| { set_language(Language::English); quavent_engine::render(&report(data_band(text(t))), d) };
    let one = r#"{"S":[{"FirstName":"A","No":1,"T":"x"}]}"#;
    let mut all = vec![run("{S.No / 0}", one).unwrap().warnings.remove(0), run(&"long ".repeat(200), one).unwrap().warnings.remove(0)];
    for t in ["{S.Ad * 2}", "{S.No > S.Ad}", "{foo(1)}", "{S.X}", "{S.T}", "{sum(S.No)}", "{S.No", "{1 +}", "{'a}", "{if(1)}", "{year(1)}", "{S.No ? 1}"] { all.push(run(t, one).err().unwrap_or_else(|| panic!("{t}"))); }
    all.push(run("{S.Ad}", "{}").err().unwrap());
    all.push(run("{S.Ad}", r#"{"S":[{}]}"#).err().unwrap());
    assert_eq!(all[2], "T1: {S.Ad * 2}: a number was expected, got text");
    for m in &all { assert!(m.is_ascii(), "{m}"); }
}
