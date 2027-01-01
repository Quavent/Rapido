// SPDX-License-Identifier: MPL-2.0
'use strict';
/** Arayüz metinleri kodda Türkçedir; diğer diller buradan gelir. Yeni dil: LANGUAGES içine bir sözlük ekle. */
const LANGUAGES = {
  tr: { name: 'Türkçe', words: {} },
  en: { name: 'English', words: {
    // üst çubuk ve pencereler
    'Yeni': 'New', 'Aç': 'Open', 'İçeri aktar': 'Import', 'Kaydet': 'Save', 'Geri al': 'Undo', 'Yinele': 'Redo', 'PDF önizle': 'Preview PDF',
    'Uzaklaştır': 'Zoom out', 'Yakınlaştır': 'Zoom in', 'Dil': 'Language', 'FastReport .frx dosyası': 'FastReport .frx file', 'Özellikler': 'Properties',
    'PDF önizleme': 'PDF preview', 'PDF indir': 'Download PDF', 'Kapat': 'Close', 'Tamam': 'OK', 'Vazgeç': 'Cancel', 'Ekle': 'Add', 'kaydedilmedi': 'not saved',
    'Rapor Tasarımcısı': 'Report Designer',
    // sol panel
    'Bant': 'Band', 'Veri alanları': 'Data fields', 'Alanı rapora sürükle.': 'Drag a field onto the report.', 'Veri yükle (Excel, CSV, JSON)': 'Load data (Excel, CSV, JSON)',
    'Kaynak ekle': 'Add source', 'Alan ekle': 'Add field', 'seç…': 'select…', 'alan seç…': 'select a field…', 'Sürükle veya çift tıkla': 'Drag or double-click',
    'Henüz alan yok. Veri yükle veya kaynak ekle.': 'No fields yet. Load data or add a source.', 'Veri kaynağı ekle': 'Add data source',
    'Önizleme: yüklenen veri': 'Preview: loaded data', 'Önizleme: otomatik örnek veri': 'Preview: automatic sample data',
    'Metin': 'Text', 'Resim': 'Image', 'Şekil': 'Shape', 'Barkod': 'Barcode', 'Karekod': 'QR Code', 'Tablo': 'Table', 'Matris': 'Matrix',
    'metin': 'text', 'tam sayı': 'integer', 'sayı': 'number', 'evet/hayır': 'yes/no', 'tarih': 'date', 'resim': 'image', 'veri': 'bytes',
    // bantlar
    'Rapor başlığı': 'Report title', 'Sayfa başlığı': 'Page header', 'Sütun başlığı': 'Column header', 'Grup başlığı': 'Group header', 'Veri': 'Data',
    'Grup altı': 'Group footer', 'Rapor özeti': 'Report summary', 'Sütun altı': 'Column footer', 'Sayfa altı': 'Page footer', '{0} bandı': '{0} band',
    'Yüksekliği değiştir': 'Change height', 'Bandı sil': 'Delete band', 'Yükseklik': 'Height', 'Büyüyebilir': 'Can grow', 'Küçülebilir': 'Can shrink',
    'Kaynak': 'Source', '(yok, bir kez bas)': '(none, print once)', 'Sütun': 'Columns',
    'Gruplar': 'Groups', 'Grup: {0}': 'Group: {0}', 'Grup ekle': 'Add group', 'Grubu kaldır': 'Remove group', 'Başlık ekle': 'Add header', 'Alt bant ekle': 'Add footer',
    'Sıra': 'Order', 'Artan': 'Ascending', 'Azalan': 'Descending', 'Veri sırası': 'Data order', 'Yeni sayfada': 'New page', 'Başlığı yinele': 'Repeat header',
    'Veriyle birlikte': 'Keep with data', 'Sıralama': 'Sorting', 'Kaldır': 'Remove',
    // nesne özellikleri
    'Ad': 'Name', 'Tür': 'Type', 'Alan': 'Field', 'İçerik': 'Content', 'Biçim': 'Format', 'Örnek: #,##0.00  ·  dd.MM.yyyy  ·  d MMMM yyyy dddd': 'Example: #,##0.00  ·  yyyy-MM-dd  ·  d MMMM yyyy dddd',
    'Yatay': 'Horizontal', 'Dikey': 'Vertical', 'Sola': 'Left', 'Ortaya': 'Center', 'Sağa': 'Right', 'İki yana': 'Justify', 'Üste': 'Top', 'Alta': 'Bottom',
    'Alta kaydır': 'Wrap', 'Renk': 'Color', 'Yazı': 'Font', 'Yazı tipi': 'Family', 'Punto': 'Size (pt)', 'K': 'B', 'İ': 'I', 'A̲': 'U̲',
    'Kalın': 'Bold', 'İtalik': 'Italic', 'Altı çizili': 'Underline', 'Üstü çizili': 'Strikethrough',
    'Kenarlık': 'Border', 'Üst': 'Top', 'Sağ': 'Right', 'Alt': 'Bottom', 'Sol': 'Left', 'Kalınlık': 'Width', 'Konum ve boyut (mm)': 'Position and size (mm)', 'En': 'Width', 'Boy': 'Height',
    'Öne al': 'Bring forward', 'Arkaya al': 'Send back', 'Çoğalt': 'Duplicate', 'Sil': 'Delete',
    '(dosyadan)': '(from file)', 'Resmi değiştir': 'Change image', 'Resim seç': 'Choose image', 'Sığdırma': 'Fit', 'Orantılı': 'Keep proportions', 'Kutuyu doldur': 'Fill box',
    'Doğal boyut': 'Natural size', 'Kırp': 'Crop', 'Ortala ve kırp': 'Center and crop', 'Dikdörtgen': 'Rectangle', 'Elips': 'Ellipse',
    'Kutuya sığdır': 'Fit to box', 'Çizgi (mm)': 'Bar (mm)', 'Yazıyı göster': 'Show text',
    'Adet: {0}': 'Count: {0}', 'Toplam: {0}': 'Sum: {0}', 'Sayfa numarası': 'Page number', 'Toplam sayfa': 'Total pages', 'Satır numarası': 'Row number',
    '{0} nesne seçili': '{0} objects selected', 'İlk seçilene göre:': 'Relative to the first selected:', 'Hizala': 'Align', 'Orta': 'Center', 'Boyut': 'Size',
    'Aynı genişlik': 'Same width', 'Aynı yükseklik': 'Same height',
    'Zemin': 'Background', 'Görünme koşulu': 'Visible when', 'Koşul': 'Condition', 'Boşsa hep görünür. Örnek: {0}': 'Always visible if empty. Example: {0}',
    'Koşullu biçim': 'Conditional format', 'Yazı rengi': 'Text color', 'Gizle': 'Hide', 'Koşul ekle': 'Add condition', 'İlk doğru koşul uygulanır.': 'The first true condition applies.', "Hesap: {if(S.Not >= 50, 'Geçti', 'Kaldı')}": "Calculate: {if(S.Score >= 50, 'Pass', 'Fail')}",
    // tablo ve matris
    'Satır ekle': 'Add row', 'Sütun ekle': 'Add column', 'Satırı sil': 'Delete row', 'Sütunu sil': 'Delete column', 'Tabloda en az bir satır ve sütun kalmalı.': 'A table needs at least one row and one column.',
    'Ayarlarını değiştirmek için bir hücreye tıkla.': 'Click a cell to change its settings.', 'Hücre: {0}. satır, {1}. sütun': 'Cell: row {0}, column {1}', 'Sütun genişliği': 'Column width', 'Satır yüksekliği': 'Row height',
    'Satır büyüyebilir': 'Row can grow', 'Sütun birleştir': 'Columns to merge', 'Satır birleştir': 'Rows to merge',
    'Satır alanları': 'Row fields', 'Sütun alanları': 'Column fields', 'Değerler': 'Values', 'Değer ekle': 'Add value', 'İfade': 'Expression', 'Başlık': 'Title', 'Toplam adı': 'Total label', 'İşlem': 'Function',
    'Toplam': 'Total', 'Ortalama': 'Average', 'En az': 'Minimum', 'En çok': 'Maximum', 'Adet': 'Count', 'Başlık hücreleri': 'Header cells', 'Değer hücreleri': 'Value cells', 'Toplam hücreleri': 'Total cells',
    'Toplam adı boşsa o toplam basılmaz. Aya göre gruplamak için ifadeye month(...) yaz.': 'Leave the total label empty to hide that total. To group by month, write month(...) in the expression.',
    'Satır ve sütunlar PDF basılırken veriden oluşur; sütun genişlikleri içeriğe göre ayarlanır.': 'Rows and columns come from your data when the PDF is created; column widths fit the content.',
    'Matris için önce veri yükle veya kaynak ekle.': 'Load data or add a source before adding a matrix.', 'Matrisi kaynağı olmayan bir veri bandına, grup bandına, rapor başlığına veya özetine koy.': 'Put the matrix in a data band without a source, a group band, or the report title or summary.',
    // rapor özellikleri
    'Rapor': 'Report', 'Sayfa': 'Page', 'Kâğıt (mm)': 'Paper (mm)', 'A4 dikey': 'A4 portrait', 'A4 yatay': 'A4 landscape', 'A5 dikey': 'A5 portrait', 'A5 yatay': 'A5 landscape',
    'Kenar boşluğu (mm)': 'Margins (mm)', 'Sayılar ve tarihler': 'Numbers and dates', 'Ay ve gün adları': 'Month and day names', 'Ayraçlar': 'Separators', 'Yazı tipleri': 'Fonts', 'TTF yükle': 'Load TTF',
    'Arial, Times New Roman ve Courier New hazır gelir. Başkasını kullanacaksan dosyasını yükle; sayfa kapanana kadar geçerlidir.': 'Arial, Times New Roman and Courier New are built in. To use another font, load its file; it stays until you close the page.',
    'Alan sil': 'Delete field', 'kullanılmayan…': 'unused…',
    'Nesneye veya banda tıklayınca ayarları burada çıkar. Shift ile birden çok nesne seçilir, Alt ile ızgara kapanır.': 'Click an object or band to see its settings here. Hold Shift to select several objects, Alt to turn off the grid.',
    // yeni rapordaki adlar
    'Yeni rapor': 'New report', 'Sayfa1': 'Page1', 'SayfaBasligi': 'PageHeader', 'SayfaAlti': 'PageFooter', 'GrupBasligi': 'GroupHeader', 'GrupAlti': 'GroupFooter', 'Sekil': 'Shape', 'Nesne': 'Object',
    // iletiler
    'Geri yükle': 'Restore', 'Kaydedilmemiş çalışman duruyor: {0} ({1})': 'You have unsaved work: {0} ({1})', 'Taslak geri yüklendi. Kaydetmeyi unutma.': 'Draft restored. Remember to save it.',
    'Excel dosyası açılamadı; bozuk veya şifreli olabilir.': 'Could not open the Excel file; it may be damaged or encrypted.', 'Dosya çok büyük.': 'The file is too large.', 'Bu dosya bir .xlsx dosyası değil.': 'This is not an .xlsx file.',
    'En fazla 200.000 satır yüklenebilir.': 'You can load up to 200,000 rows.', 'Dosyada başlık satırı ve en az bir veri satırı olmalı.': 'The file needs a header row and at least one data row.',
    "Eski .xls veya şifreli dosya açılamıyor. Excel'de .xlsx olarak kaydedip yeniden dene.": 'Old .xls and encrypted files are not supported. Save it as .xlsx in Excel and try again.',
    'Yeni rapor.': 'New report.', '{0} açıldı.': '{0} opened.', '{0} kaydedildi.': '{0} saved.', '{0} yüklendi.': '{0} loaded.', '{0} dönüştürülüyor…': 'Converting {0}…',
    '{0} içeri aktarıldı': '{0} imported', '{0} içeri aktarıldı. Kaydetmeyi unutma.': '{0} imported. Remember to save it.', '{0} içeri aktarıldı. {1} konu elle düzeltilmeli.': '{0} imported. {1} items need a manual fix.',
    '{0} içeri aktarılamadı: {1}': 'Could not import {0}: {1}', 'Çevrilemeyen, elle düzeltmen gerekenler': 'Not converted, fix these by hand', 'Bilgi': 'Information',
    'PDF hazırlanıyor…': 'Creating PDF…', 'PDF hazır.': 'PDF ready.', 'PDF hazır, {0} uyarı var.': 'PDF ready, {0} warnings.', 'PDF basılamadı: {0}': 'Could not create the PDF: {0}',
    'yüklenen veriyle': 'with loaded data', 'otomatik örnek veriyle': 'with automatic sample data',
    'Veri yüklendi.': 'Data loaded.', 'Veri yüklendi, rapora eklenen kaynak: {0}': 'Data loaded, sources added to the report: {0}',
    'Veri şu biçimde olmalı: {"Kaynak": [{"Alan": "değer"}]}': 'Data must look like this: {"Source": [{"Field": "value"}]}',
    'Başlamak için bir rapor aç, .frx içeri aktar ya da veri yükleyip alanları sürükle.': 'To start, open a report, import a .frx file, or load data and drag its fields.',
    'Kaydedilmemiş değişiklikler silinecek. Devam edilsin mi?': 'Unsaved changes will be lost. Continue?', 'Bu dosya desteklenen bir .qrpt raporu değil.': 'This file is not a supported .qrpt report.',
    '{0}: geçerli bir sayı gir.': '{0}: enter a valid number.', 'Önce bir bant ekle.': 'Add a band first.', 'Nesneyi bir bandın üstüne bırak.': 'Drop the object on a band.',
    'Alan adı boş, kullanılmış veya geçersiz (boşluk, nokta ve parantez olamaz).': 'The field name is empty, taken or invalid (no spaces, dots or brackets).',
    'Kaynak adı boş, kullanılmış veya geçersiz.': 'The source name is empty, taken or invalid.', 'Bu ad boş veya kullanılıyor.': 'This name is empty or already in use.',
    'Kaynağı değiştirmek için önce sıralama ve grupları kaldır.': 'Remove sorting and groups before changing the source.', 'PNG, JPEG, GIF veya BMP seç.': 'Choose a PNG, JPEG, GIF or BMP file.',
    'Rapido raporu': 'Rapido report', '{0} indirilemedi ({1}).': 'Could not download {0} ({1}).', 'Motorda beklenmeyen hata oluştu.': 'The engine hit an unexpected error.',
  } },
};

let language = (() => {
  let saved = null;
  try { saved = localStorage.getItem('rapido.language'); } catch { /* depolama kapalı olabilir */ }
  return saved in LANGUAGES ? saved : navigator.language?.toLowerCase().startsWith('tr') ? 'tr' : 'en';
})();

/** Metni seçili dile çevirir; {0}, {1} yerlerine değerleri koyar. Sözlükte yoksa olduğu gibi döner. */
function say(text, ...values) {
  const words = LANGUAGES[language].words;
  return (Object.hasOwn(words, text) ? words[text] : text).replace(/\{(\d)\}/g, (m, i) => i in values ? values[i] : m);
}

/** index.html içindeki sabit metinler. */
const translatePage = (() => {
  const items = [];
  for (const e of document.querySelectorAll('button, h2, p, strong, label, a, aside, iframe')) {
    const node = [...e.childNodes].find(n => n.nodeType === Node.TEXT_NODE && n.data.trim());
    if (node) items.push([s => { node.data = s; }, node.data]);
    for (const a of ['title', 'aria-label']) if (e.hasAttribute(a)) items.push([s => e.setAttribute(a, s), e.getAttribute(a)]);
  }
  return () => {
    document.documentElement.lang = language;
    for (const [put, text] of items) put(say(text.trim()) + (/\s$/.test(text) ? ' ' : ''));
  };
})();
