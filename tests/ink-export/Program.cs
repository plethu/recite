// Compiles an exported project with Ink's own compiler, in every language, and plays each knot as
// a game would. Given a second path, it writes down what the player sees and the game is asked.
//
// With --stories, plays the stories in one folder and writes their transcripts to another.
using System.Text.RegularExpressions;
using Ink;

int[] counts = [0, 1, 2, 5, 12, 22, 100];
var failures = new List<string>();
if (args is ["--stories", var folderOfStories, var output])
{
    Transcript.WriteAll(folderOfStories, output, failures);
    failures.ForEach(Console.Error.WriteLine);
    return failures.Count == 0 ? 0 : 1;
}
using var transcript = args.Length > 1 ? File.CreateText(args[1]) : TextWriter.Null;

var main = Path.GetFullPath(args[0]);
var root = Path.GetDirectoryName(main)!;
var stories = Directory
    .GetFiles(root, Path.GetFileName(main), SearchOption.AllDirectories)
    .Where(path => Path.GetRelativePath(root, path) is var place
        && (path == main || place.StartsWith("locales")))
    .Order(StringComparer.Ordinal)
    .ToList();
foreach (var path in stories)
{
    var language = path == main ? "source" : Path.GetFileName(Path.GetDirectoryName(path)!);
    var folder = Path.GetDirectoryName(path)!;
    var source = File.ReadAllText(path);
    var options = new Compiler.Options
    {
        sourceFilename = path,
        fileHandler = new Files(folder),
        errorHandler = (message, _) => failures.Add($"{language}: {message}"),
    };
    var story = new Compiler(source, options).Compile();
    if (failures.Count > 0)
    {
        break;
    }
    var player = new Player(story, source, language, transcript, failures);
    var files = Regex
        .Matches(source, "^INCLUDE (.+)$", RegexOptions.Multiline)
        .Select(match => File.ReadAllText(Path.Combine(folder, match.Groups[1].Value)));
    foreach (var knot in files.SelectMany(Knots))
    {
        player.Play(knot, answer: true);
        player.Play(knot, answer: false);
    }
    player.Count("crates", "quay", counts);
}
foreach (var failure in failures)
{
    Console.Error.WriteLine(failure);
}
Console.WriteLine($"languages: {stories.Count}");
return failures.Count == 0 ? 0 : 1;

static IEnumerable<string> Knots(string text) =>
    Regex
        .Matches(text, @"^=== (\S+) ===$", RegexOptions.Multiline)
        .Select(match => match.Groups[1].Value);

sealed class Files(string folder) : IFileHandler
{
    public string ResolveInkFilename(string name) => Path.Combine(folder, name);

    public string LoadInkFileContents(string path) => File.ReadAllText(path);
}
