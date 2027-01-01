// SPDX-License-Identifier: MPL-2.0
using Quavent.Rapido;

// Kullanım: Ornek <OgrenciListesi.qrpt> <çıktı.pdf>
Console.OutputEncoding = System.Text.Encoding.UTF8;
Student[] ogrenciler =
[
    new("Çağla", "Öztürk", "00000000001", null),
    new("İpek", "Işık", "00000000002", null),
];

var rapor = Report.Load(args[0]);
rapor.SetData("Student", ogrenciler);
rapor.SavePdf(args[1]);
foreach (var uyari in rapor.Warnings) Console.WriteLine($"uyarı: {uyari}");
Console.WriteLine("PDF hazır.");

try { Report.Load(args[0]).ToPdf(); }
catch (RapidoException e) { Console.WriteLine($"Veri verilmezse: {e.Message}"); }

record Student(string FirstName, string Surname, string IdentityNumber, byte[]? PhotoByte);
