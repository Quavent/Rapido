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
