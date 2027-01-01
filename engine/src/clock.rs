// SPDX-License-Identifier: MPL-2.0
//! Bilgisayarın yerel saati, `2027-01-01T20:00:00` biçiminde.

#[cfg(not(target_family = "wasm"))]
pub fn local() -> Option<String> {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as libc::time_t;
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    // Her iki işlev de yalnızca verilen iki değişkeni okur ve yazar.
    #[cfg(windows)]
    let ok = unsafe { libc::localtime_s(&mut t, &seconds) } == 0;
    #[cfg(not(windows))]
    let ok = !unsafe { libc::localtime_r(&seconds, &mut t) }.is_null();
    ok.then(|| format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec))
}

#[cfg(target_family = "wasm")]
pub fn local() -> Option<String> { None }
