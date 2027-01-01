// SPDX-License-Identifier: MPL-2.0
//! Mesajların dili. Motor ve dönüştürücü bu dosyayı paylaşır.
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Language { #[default] English, Turkish }

thread_local! { static CURRENT: Cell<Language> = const { Cell::new(Language::English) }; }

/// Bu iş parçacığındaki sonraki çağrıların mesaj dili. Verilmezse İngilizce.
pub fn set_language(language: Language) { CURRENT.with(|c| c.set(language)); }

pub(crate) fn turkish() -> bool { CURRENT.with(|c| c.get() == Language::Turkish) }

impl Language {
    /// Komut satırı için: RAPIDO_LANG, yoksa LC_ALL veya LANG.
    pub fn from_environment() -> Self {
        let value = ["RAPIDO_LANG", "LC_ALL", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
        if value.to_lowercase().starts_with("tr") { Language::Turkish } else { Language::English }
    }
}

/// `t!("Türkçe {x}", "English {x}", ...)`: seçili dildeki metin.
macro_rules! t {
    ($turkish:literal, $english:literal $($args:tt)*) => {
        if crate::lang::turkish() { format!($turkish $($args)*) } else { format!($english $($args)*) }
    };
}
pub(crate) use t;
