# Quavent Report (.qrpt) – taslak 0.1

UTF-8 JSON. Kesin kurallar: [qrpt.schema.json](qrpt.schema.json).

- **Birim:** uzunluklar milimetre, yazı boyutu punto. `box` = `[sol, üst, genişlik, yükseklik]`, bandın sol üstüne göre. `margins` ve `padding` = `[üst, sağ, alt, sol]`.
- **`defaults.text.inset`:** metnin solunda ve sağında, yazı boyutunun katı olarak ek boşluk. Verilmezse 0. Dönüştürülen raporlarda FastReport ile aynı görünüm için 0,1667.
- **Alan adı:** metinde `{Student.Name}`. `source`, uygulamanın verdiği verideki adı gösterir (`Name` ← `FirstName`). Gerçek süslü parantez `{{` ve `}}` ile yazılır.
- **Değişkenler:** `{page.number}`, `{page.total}`; veri bandında `{row.number}` (en içteki grupta sıra) ve `{row.index}` (baştan sıra).
- **`format`:** nesnedeki alanlara uygulanan desen, örn. `dd.MM.yyyy`, `HH:mm`, `#,##0.00`, `#,##0.00 'TL'`, `%0.0`. Sayı deseni `pozitif;negatif;sıfır` bölümlerini destekler. Desende ayraç hep `.` ve `,` ile yazılır; basılan ayraçlar rapordaki veya nesnedeki `numbers` ile belirlenir. Yarımlar sıfırdan uzağa yuvarlanır.
- **Toplamlar:** `{sum(Odeme.Ucret)}`, `avg`, `min`, `max`, `{count(Odeme)}`. Kapsam bulunduğu banda göredir: grup başlığı/altında o grup, rapor başlığı/özetinde tüm satırlar, sayfa/sütun alt bilgisinde o sayfada basılanlar. Boş değerler atlanır.
- **Gruplar:** veri bandının `groups` listesi, dıştan içe. Satırlar önce grup alanlarına (`order`), sonra `sort`'a göre sıralanır.
- **Barkod:** `kind`: `qr`, `code128`, `ean13`, `ean8`, `code39`, `itf`. `module` en ince çizginin genişliğidir; verilmezse barkod kutuya sığdırılır. Geçersiz veri hata verir.
- **Veri bandı:** `source` içindeki her satır için bir kez basılır. `columns: 2`, kayıtları yan yana iki sütuna yerleştirir.
- **Sayfa bantlarındaki alanlar:** bant basılırken etkin olan satırdan okunur; ilk sayfada bu ilk satırdır.
- **Resim:** `field` veriden, `asset` dosyanın içinden gelir. `fit: auto`, resmi doğal boyutunda basar ve `maxWidth`/`maxHeight` ile sınırlar.
- **Güvenlik:** dosyada çalıştırılabilir kod ve veritabanı bağlantısı bulunmaz. Veriyi uygulama verir.
- **Tarih adları:** `MMMM` ay, `MMM` kısa ay, `dddd` gün, `ddd` kısa gün; dilini raporun `language` alanı (`en` veya `tr`) belirler. Örnek: `d MMMM yyyy dddd` → `7 Haziran 2026 Pazar`. Tırnak içi olduğu gibi basılır: `d MMMM 'saat' HH:mm`.

## Tablo ve matris

- **`table`:** `columns` sütun genişlikleri, `rows` satırlar. Her satırda sütun sayısı kadar hücre bulunur; `colSpan`/`rowSpan` ile birleşen hücrenin altında kalanlar basılmaz. Hücre, metin nesnesinin görünüm ayarlarını alır. `canGrow` satırı metne göre büyütür.
- **`matrix`:** satır ve sütunları `source`'taki veriden oluşan özet tablo. `rows` ve `columns` gruplanan alanlar (dıştan içe), `values` her kesişimde basılan metinlerdir.
  - `by` alan veya ifade olabilir: `month(Odeme.Tarih)`. `text` başlıkta değerin yerine basılır: `{text(Odeme.Tarih, 'MMMM')}`.
  - `total` o düzeyin toplamının başlığıdır; verilmezse toplam basılmaz.
  - Değerlerdeki `sum`, `avg`, `min`, `max`, `count` yalnızca o hücrenin satırlarını kapsar. Verisi olmayan hücre boş kalır.
  - Genişlik verilmezse sütun içeriğe göre ayarlanır. Sayfaya sığmayan satırlar, başlık yinelenerek sonraki sayfaya; sığmayan sütunlar alta geçer.
  - Kaynağı olmayan veri bandında, grup bantlarında, rapor başlığında ve özetinde kullanılabilir.

## İfadeler

`{...}` içinde, `visible` ve `conditions[].if` alanlarında kullanılır. Örnek: `{Satir.Fiyat * Satir.Adet}`, `{if(Ogrenci.Not >= 50, 'Geçti', 'Kaldı')}`.

- **Değerler:** `12.5`, `'metin'` (tırnak iki kez yazılır: `'Ali''nin'`), `true`, `false`, `null`. Adında özel karakter olan alan: `[Kaynak.Ad-Soyad]`.
- **İşleçler:** `+ - * / %`, metin birleştirme `&` (bir taraf metinse `+` da birleştirir), `= != < <= > >=`, `and`, `or`, `not`.
- **Metin:** `upper`, `lower`, `trim`, `len`, `mid(metin, ilk, uzunluk)` (ilk harf 1), `contains`, `starts`, `replace`.
- **Sayı:** `round(sayı, basamak)`, `abs`, `floor`, `ceil`, `number(metin)`.
- **Tarih:** `now()`, `today()`, `year`, `month`, `day`. Tarih + sayı gün ekler; iki tarihin farkı gündür.
- **Diğer:** `if(koşul, doğruysa, yanlışsa)`, `coalesce(a, b, ...)` ilk dolu değer, `empty(x)`, `text(x, 'desen')`.
- **Toplamda hesap:** `{sum(Satir.Fiyat * Satir.Adet)}`, koşullu: `{sum(if(Satir.Iade, 0, Satir.Tutar))}`.
- **Boş değer:** hesap sonucu boş olur, karşılaştırma yanlış olur. Sıfıra bölme boş sonuç ve uyarı verir.

- **`visible`:** sonucu yanlışsa nesne basılmaz; bant ise yer de kaplamaz.
- **`conditions`:** metinde ilk doğru koşulun `color`, `fill`, `font` veya `hide` ayarı uygulanır.
