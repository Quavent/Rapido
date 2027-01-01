// SPDX-License-Identifier: MPL-2.0
use std::{env, fs, path::{Path, PathBuf}, process::exit};

fn main() {
    let language = frx2qrpt::Language::from_environment();
    frx2qrpt::set_language(language);
    let turkish = language == frx2qrpt::Language::Turkish;
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 { eprintln!("{}", if turkish { "Kullanım: frx2qrpt <dosya.frx | klasör> [çıktı klasörü]" } else { "Usage: frx2qrpt <file.frx | folder> [output folder]" }); exit(2) }
    let source = Path::new(&args[0]);
    let is_frx = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("frx"));
    let mut files: Vec<PathBuf> = if source.is_dir() { fs::read_dir(source).into_iter().flatten().flatten().map(|e| e.path()).filter(is_frx).collect() } else { vec![source.into()] };
    files.sort();
    if files.is_empty() { eprintln!("{}", if turkish { "Hiç .frx dosyası bulunamadı." } else { "No .frx files found." }); exit(2) }
    let mut code = 0;
    for file in files {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match convert(&file, args.get(1).map(Path::new), turkish) {
            Ok(manual) => if manual { code = 1 },
            Err(e) => { eprintln!("{name}: {}: {e}", if turkish { "çevrilemedi" } else { "not converted" }); code = 1 }
        }
    }
    exit(code)
}

fn convert(file: &Path, out: Option<&Path>, turkish: bool) -> Result<bool, String> {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let result = frx2qrpt::convert(&fs::read(file).map_err(|e| e.to_string())?, &stem)?;
    let dir = out.or(file.parent()).unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let target = dir.join(format!("{stem}.qrpt"));
    fs::write(&target, result.report).map_err(|e| e.to_string())?;
    let manual = result.issues.iter().filter(|i| i.manual).count();
    let (name, count) = (file.file_name().unwrap_or_default().to_string_lossy(), result.objects);
    if turkish { println!("{name}: {count} nesne çevrildi, {manual} konu elle düzeltilmeli -> {}", target.display()); }
    else { println!("{name}: {count} objects converted, {manual} need a manual fix -> {}", target.display()); }
    for i in &result.issues { println!("  [{}] {}", match (i.manual, turkish) { (true, true) => "ELLE", (false, true) => "bilgi", (true, _) => "manual", _ => "info" }, i.text); }
    Ok(manual > 0)
}
