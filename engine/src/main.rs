// SPDX-License-Identifier: MPL-2.0
use std::{env, fs, process::exit};

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let [report, data, out] = a.as_slice() else { eprintln!("Kullanım: quavent <rapor.qrpt> <veri.json> <çıktı.pdf>"); exit(2) };
    let run = || -> Result<(), String> {
        let read = |p: &String| fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
        let result = quavent_engine::render(&read(report)?, &read(data)?)?;
        for w in &result.warnings { eprintln!("uyarı: {w}"); }
        fs::write(out, result.pdf).map_err(|e| format!("{out}: {e}"))
    };
    if let Err(e) = run() { eprintln!("hata: {e}"); exit(1) }
}
