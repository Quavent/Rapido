// SPDX-License-Identifier: MPL-2.0
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using Quavent.Rapido;

static void Check(bool ok, string what) { if (!ok) throw new Exception($"Başarısız: {what}"); }
static string Fails(Action a) { try { a(); } catch (RapidoException e) { return e.Message; } throw new Exception("hata bekleniyordu"); }

var examples = args[0];
var rows = JsonDocument.Parse(File.ReadAllText(Path.Combine(examples, "payments.json"))).RootElement.GetProperty("Payment").EnumerateArray().ToArray();
var path = Path.Combine(examples, "payments.qrpt");
var report = Report.Load(path).SetData("Payment", rows);
var pdf = Encoding.Latin1.GetString(report.ToPdf());
Check(pdf.StartsWith("%PDF-") && pdf.Contains("/Count 2"), "PDF");
Check(report.Warnings.Count == 0, string.Join("; ", report.Warnings));
Parallel.For(0, 8, _ => Check(Report.Load(path).SetData("Payment", rows).ToPdf().Length > 10000, "paralel"));
foreach (var (language, expected) in new[] { (MessageLanguage.English, "no data was given for 'Payment'"), (MessageLanguage.Turkish, "'Payment' için veri verilmedi") })
    Check(Fails(() => { var empty = Report.Load(path); empty.Language = language; empty.ToPdf(); }) == expected, expected);
Fails(() => Report.AddFont([1, 2, 3]));

const string check = "{if(text(S.T, 'dd.MM.yyyy HH:mm') = '07.06.2026 09:30' and S.B = 12.50 and year(now()) > 2000, 'ok', number('wrong'))}";
var own = JsonSerializer.Serialize(new
{
    qrpt = "0.1", name = "x", data = new { S = new { fields = new { T = new { type = "datetime" }, B = new { type = "number" }, I = new { type = "image" } } } },
    pages = new[] { new { name = "p", size = new[] { 100, 100 }, margins = new[] { 5, 5, 5, 5 }, bands = new[] { new { type = "data", name = "d", height = 20, source = "S", elements = new object[] {
        new { type = "text", name = "t", box = new[] { 0, 0, 90, 8 }, text = check }, new { type = "image", name = "i", box = new[] { 0, 10, 5, 5 }, fit = "contain", field = "S.I" } } } } } },
});
var png = Convert.FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==");
Report.Parse(own).SetData("S", [new { T = new DateTime(2026, 6, 7, 9, 30, 0, DateTimeKind.Local), B = 12.50m, I = png }]).ToPdf();
Console.WriteLine($"NuGet package works {RuntimeInformation.FrameworkDescription} {RuntimeInformation.RuntimeIdentifier}");
