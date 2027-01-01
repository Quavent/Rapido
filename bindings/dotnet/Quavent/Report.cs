// SPDX-License-Identifier: MPL-2.0
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Quavent;

public sealed class QuaventException(string message) : Exception(message);

/// <summary>Bir .qrpt raporu. Veriyi ver, PDF al.</summary>
public sealed partial class Report
{
    readonly byte[] report;
    readonly Dictionary<string, JsonElement> data = [];

    Report(byte[] report) => this.report = report;

    public static Report Load(string path) => new(File.ReadAllBytes(path));

    /// <summary>Son üretimdeki uyarılar: kesilen metin, bulunamayan yazı tipi gibi.</summary>
    public IReadOnlyList<string> Warnings { get; private set; } = [];

    /// <param name="name">Rapordaki veri kaynağının adı, örn. "Student".</param>
    /// <param name="rows">Nesne listesi; özellik adları rapordaki alanlarla eşleşir.</param>
    public Report SetData<T>(string name, IEnumerable<T> rows)
    {
        data[name] = JsonSerializer.SerializeToElement(rows);
        return this;
    }

    public void SavePdf(string path) => File.WriteAllBytes(path, ToPdf());

    public byte[] ToPdf()
    {
        var json = JsonSerializer.SerializeToUtf8Bytes(data);
        var code = quavent_render_pdf(report, (nuint)report.Length, json, (nuint)json.Length, out var pdf, out var message);
        if (code == 2) throw new QuaventException("geçersiz çağrı");
        try
        {
            var text = Encoding.UTF8.GetString(message.Bytes);
            if (code != 0) throw new QuaventException(text);
            Warnings = text.Split('\n', StringSplitOptions.RemoveEmptyEntries);
            return pdf.Bytes.ToArray();
        }
        finally { quavent_free(pdf); quavent_free(message); }
    }

    [StructLayout(LayoutKind.Sequential)]
    unsafe struct Buffer
    {
        byte* data;
        nuint length;
        public readonly ReadOnlySpan<byte> Bytes => new(data, checked((int)length));
    }

    [LibraryImport("quavent_engine")]
    private static partial int quavent_render_pdf(byte[] report, nuint reportLength, byte[] data, nuint dataLength, out Buffer pdf, out Buffer message);

    [LibraryImport("quavent_engine")]
    private static partial void quavent_free(Buffer buffer);
}
