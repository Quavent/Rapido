# Rapido

**Tamamen tarayıcıda çalışan açık kaynak rapor tasarımcısı ve PDF rapor motoru. FastReport .NET `.frx` dosyalarını içeri aktarır.**

**[Tarayıcıda dene](https://rapido.quavent.com/app/designer/?example)** · [Site](https://rapido.quavent.com/tr/) · [English README](README.md)

![Gruplu ve toplamlı ödeme raporunu gösteren Rapido rapor tasarımcısı](docs/tasarimci.png)

Raporunu sürükle bırakla tasarla, JSON veriye bağla, metni seçilebilen vektörel PDF al. Motor Rust ile yazıldı ve tarayıcıda WebAssembly olarak çalışır; raporun ve verilerin bilgisayarından çıkmaz.

> **Erken sürüm (0.1).** Dosya biçimi ve arayüzler değişebilir.

## Özellikler

- **Görsel rapor tasarımcısı** (Türkçe ve İngilizce): sürükle bırak, hizalama, geri alma, PDF önizleme
- **Bantlı raporlar:** rapor başlığı, sayfa başlığı ve altı, sütun başlığı, veri, özet, çok sütunlu etiket
- **Gruplama ve toplam:** iç içe gruplar; grup, sayfa veya rapor için toplam, ortalama, en az, en çok, adet
- **Hesaplama:** `{Satir.Fiyat * Satir.Adet}`, `{if(Ogrenci.Not >= 50, 'Geçti', 'Kaldı')}`, `{sum(Satir.Fiyat * Satir.Adet)}`
- **Koşullu biçim:** koşula göre renk, zemin, yazı tipi ve görünürlük
- **Excel, CSV ve JSON** verisi yükleme
- **Tablo ve matris:** birleşik hücreler; ara toplamlı ve sayfalara akan özet tablolar
- **Barkod:** karekod, Code 128, EAN-13, EAN-8, Code 39, ITF
- **Sayı ve tarih biçimleri:** `1.234,50`, para birimi, yüzde, `7 Haziran 2026 Pazar`
- **FastReport .NET içeri aktarma:** `.frx` dosyasını `.qrpt` yapar, çeviremediği her şeyi listeler
- **Açık dosya biçimi:** `.qrpt` düz JSON'dur; içinde kod veya veritabanı bağlantısı bulunmaz
- **Koddan kullanım:** Rust, komut satırı, C arayüzü, C# (.NET), Node.js ve Python

Henüz yok: grafik, Excel/Word çıktısı ve Java paketi.

## Tasarımcıyı dene

[rapido.quavent.com/app/designer](https://rapido.quavent.com/app/designer/) adresinde kullan veya [`rapido.html`](https://github.com/Quavent/Rapido/releases/latest/download/rapido.html) dosyasını indirip internetsiz çalıştır. Kendin derlemek için [Rust](https://rustup.rs) ve [Node.js](https://nodejs.org) gerekir.

```sh
git clone https://github.com/Quavent/Rapido.git
cd Rapido
rustup target add wasm32-unknown-unknown
node designer/build.mjs
```

`dist/rapido.html` dosyasını çift tıklayıp aç; tek dosyadır ve internetsiz çalışır. Siteye koymak için `dist/web/` klasörünü herhangi bir statik sunucuya kopyala.

Denemek için `examples/odeme-listesi.qrpt` raporunu aç, `examples/odemeler.json` verisini yükle.

## C# ile PDF üret

```sh
dotnet add package Quavent.Rapido
```

```csharp
using Quavent.Rapido;

var rapor = Report.Load("OgrenciListesi.qrpt");
rapor.SetData("Student", ogrenciler);
rapor.SavePdf("liste.pdf");
```

Windows, Linux ve macOS'ta .NET 8 ve sonrasıyla çalışır. Ayrıntılar: [paket belgesi](bindings/dotnet/Quavent.Rapido/README.md).

## Node.js veya tarayıcıda PDF üret

```sh
npm install @quavent/rapido
```

```js
import { Report } from '@quavent/rapido';

const rapor = await Report.load('OgrenciListesi.qrpt');
rapor.setData('Student', ogrenciler);
await rapor.savePdf('liste.pdf');
```

Ayrıntılar: [paket belgesi](bindings/node/README.md). [Python paketi](bindings/python/README.md) hazır, yakında yayınlanacak.

## Katkı

Hata bildirimi ve PR'lar açık: [CONTRIBUTING.md](CONTRIBUTING.md) ve [katkı koşulları](CONTRIBUTOR_TERMS.md). Dosya biçiminin belgesi: [spec/FORMAT.md](spec/FORMAT.md).

## Lisans

Rapido, [Mozilla Public License 2.0](LICENSE) ile ücretsizdir; kapalı kaynaklı ve ticari ürünlerde de kullanılabilir.

- Kendi uygulamanın kodunu açman gerekmez.
- Değiştirdiğin Rapido dosyalarını dağıtırsan, o dosyaların kaynağını aynı lisansla erişilebilir yapman gerekir.

Bu bir özettir, geçerli olan lisans metnidir. İleride ayrıca ticari lisans sunulabilir; MPL 2.0 ile yayınlanmış sürümler o lisansla erişilebilir kalır.

Birlikte gelen Arimo, Tinos ve Cousine yazı tipleri SIL OFL 1.1 lisanslıdır.

FastReport, sahibinin ticari markasıdır. Bu proje bağımsızdır; Fast Reports ile bağlantısı yoktur.
