// SPDX-License-Identifier: MPL-2.0
using System.Globalization;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Quavent.Rapido;

/// <summary>The report could not be created; the message says why.</summary>
public sealed class RapidoException(string message) : Exception(message);

/// <summary>Language of error messages and warnings.</summary>
public enum MessageLanguage
{
    /// <summary>English</summary>
    English = 0,
    /// <summary>Türkçe</summary>
    Turkish = 1,
}

/// <summary>A .qrpt report. Give it data, get a PDF.</summary>
/// <example><code>
/// var report = Report.Load("students.qrpt");
/// report.SetData("Student", students);
/// report.SavePdf("students.pdf");
/// </code></example>
public sealed partial class Report
{
    static readonly Lazy<bool> Fonts = new(LoadBundledFonts);
    readonly byte[] report;
    readonly Dictionary<string, JsonElement> data = [];

    Report(byte[] report) => this.report = report;

    /// <summary>Opens a .qrpt file.</summary>
    public static Report Load(string path) => new(File.ReadAllBytes(path));

    /// <summary>Reads the JSON text of a .qrpt report.</summary>
    public static Report Parse(string json) => new(Encoding.UTF8.GetBytes(json));

    /// <summary>Notes from the last PDF, such as text that did not fit or a missing font.</summary>
    public IReadOnlyList<string> Warnings { get; private set; } = [];

    /// <summary>Language of error messages and warnings. Turkish if the current UI culture is Turkish, otherwise English.</summary>
    public MessageLanguage Language { get; set; } = CurrentLanguage;

    static MessageLanguage CurrentLanguage => CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "tr" ? MessageLanguage.Turkish : MessageLanguage.English;

    /// <summary>Sets the rows of a data source.</summary>
    /// <param name="name">The data source name in the report, for example "Student".</param>
    /// <param name="rows">Any list of objects; property names match the field names in the report.</param>
    public Report SetData<T>(string name, IEnumerable<T> rows)
    {
        data[name] = JsonSerializer.SerializeToElement(rows);
        return this;
    }

    /// <summary>Creates the PDF and writes it to a file.</summary>
    public void SavePdf(string path) => File.WriteAllBytes(path, ToPdf());

    /// <summary>Creates the PDF.</summary>
    /// <exception cref="RapidoException">The report or its data is not valid.</exception>
    public byte[] ToPdf()
    {
        _ = Fonts.Value;
        var json = JsonSerializer.SerializeToUtf8Bytes(data);
        var code = quavent_render_pdf(report, (nuint)report.Length, json, (nuint)json.Length, (int)Language, out var pdf, out var message);
        if (code == 2) throw new RapidoException("The report is empty.");
        try
        {
            var text = Encoding.UTF8.GetString(message.Bytes);
            if (code != 0) throw new RapidoException(text);
            Warnings = text.Split('\n', StringSplitOptions.RemoveEmptyEntries);
            return pdf.Bytes.ToArray();
        }
        finally { quavent_free(pdf); quavent_free(message); }
    }

    /// <summary>Makes a TrueType font available to all reports. Fonts installed on the computer are found automatically.</summary>
    public static void AddFont(byte[] ttf)
    {
        ArgumentNullException.ThrowIfNull(ttf);
        var code = quavent_add_font(ttf, (nuint)ttf.Length, (int)CurrentLanguage, out var message);
        if (code == 2) throw new RapidoException("The font is empty.");
        try { if (code != 0) throw new RapidoException(Encoding.UTF8.GetString(message.Bytes)); }
        finally { quavent_free(message); }
    }

    /// <summary>Arimo, Tinos and Cousine stand in for Arial, Times New Roman and Courier New where those are not installed.</summary>
    static bool LoadBundledFonts()
    {
        var assembly = Assembly.GetExecutingAssembly();
        foreach (var name in assembly.GetManifestResourceNames().Where(n => n.EndsWith(".ttf", StringComparison.Ordinal)))
        {
            using var stream = assembly.GetManifestResourceStream(name)!;
            var bytes = new byte[stream.Length];
            stream.ReadExactly(bytes);
            AddFont(bytes);
        }
        return true;
    }

    [StructLayout(LayoutKind.Sequential)]
    unsafe struct Buffer
    {
        byte* data;
        nuint length;
        public readonly ReadOnlySpan<byte> Bytes => new(data, checked((int)length));
    }

    [LibraryImport("quavent_engine")]
    private static partial int quavent_render_pdf(byte[] report, nuint reportLength, byte[] data, nuint dataLength, int language, out Buffer pdf, out Buffer message);

    [LibraryImport("quavent_engine")]
    private static partial int quavent_add_font(byte[] font, nuint fontLength, int language, out Buffer message);

    [LibraryImport("quavent_engine")]
    private static partial void quavent_free(Buffer buffer);
}
