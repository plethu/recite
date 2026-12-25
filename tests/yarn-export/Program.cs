// Compiles an exported project with Yarn Spinner's own compiler, then reads every line and
// translation as a game would. Given a second path, it also plays the project and writes a
// transcript there.
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using CsvHelper;
using CsvHelper.Configuration;
using Yarn.Compiler;
using Yarn.Markup;

int[] counts = [0, 1, 2, 3, 5, 11, 21, 22, 100, 1_000_000];
var failures = new List<string>();

var project = Project.LoadFromFile(args[0]);
var compiled = Compiler.Compile(CompilationJob.CreateFromProject(project));
failures.AddRange(compiled.Diagnostics.Select(diagnostic => diagnostic.ToString()));
var lines = compiled.StringTable!;
foreach (var (id, line) in lines)
{
    Read(id, line.text!, project.BaseLanguage);
}

var tables = new List<(string, IReadOnlyDictionary<string, string>)>
{
    (project.BaseLanguage, lines.ToDictionary(line => line.Key, line => line.Value.text!)),
};
foreach (var (language, localisation) in project.Localisation)
{
    using var reader = new CsvReader(
        File.OpenText(Path.Combine(Path.GetDirectoryName(args[0])!, localisation.Strings!)),
        new Configuration(System.Globalization.CultureInfo.InvariantCulture)
    );
    reader.Read();
    reader.ReadHeader();
    var translated = new Dictionary<string, string>();
    while (reader.Read())
    {
        var id = reader.GetField("id");
        translated.Add(id, reader.GetField("text"));
        if (!lines.TryGetValue(id, out var line))
        {
            failures.Add($"{language} {id} isn't in the project");
            continue;
        }
        Expect($"{language} {id} language", reader.GetField("language"), language);
        Expect($"{language} {id} lock", reader.GetField("lock"), Lock(line.text!));
        Expect($"{language} {id} node", reader.GetField("node"), line.nodeName);
        Expect($"{language} {id} line", reader.GetField("lineNumber"), $"{line.lineNumber}");
        Read($"{language} {id}", reader.GetField("text"), language);
    }
    failures.AddRange(lines.Keys.Except(translated.Keys).Select(id => $"{language} lacks {id}"));
    tables.Add((language, translated));
}

if (failures.Count == 0 && args.Length > 1)
{
    using var transcript = File.CreateText(args[1]);
    await new Player(compiled, tables, transcript).Play();
}

foreach (var failure in failures)
{
    Console.Error.WriteLine(failure);
}
Console.WriteLine($"{lines.Count} lines in {project.Localisation.Count + 1} languages");
return failures.Count == 0 ? 0 : 1;

void Expect(string what, string actual, string expected)
{
    if (actual != expected)
    {
        failures.Add($"{what}: expected {expected}, got {actual}");
    }
}

void Read(string what, string text, string language)
{
    var parser = new LineParser();
    parser.RegisterMarkerProcessor("plural", new BuiltInMarkupReplacer());
    foreach (var count in counts)
    {
        var shown = Regex.Replace(text, @"\{\d+\}", $"{count}");
        var (_, problems) = parser.ParseStringAndIncludeMarkupDiagnostics(shown, language);
        failures.AddRange(problems.Select(problem => $"{what} for {count}: {problem.Message}"));
    }
}

// What Yarn Spinner's editor tools compare to find translations that are out of date.
static string Lock(string text) =>
    Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(text)))[..8].ToLowerInvariant();
