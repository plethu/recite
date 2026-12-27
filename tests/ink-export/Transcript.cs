using System.Text.RegularExpressions;
using Ink;
using Story = Ink.Runtime.Story;

/// Plays each story in a folder with the picks in its transcript, and writes the transcript that
/// Ink gives.
static class Transcript
{
    public static void WriteAll(string stories, string output, List<string> failures)
    {
        foreach (var path in Directory.GetFiles(stories, "*.ink").Order(StringComparer.Ordinal))
        {
            var known = Path.ChangeExtension(path, ".txt");
            var picks = File.ReadLines(known)
                .Where(line => line.StartsWith("> "))
                .Select(line => int.Parse(line[2..]));
            var name = Path.GetFileName(known);
            var options = new Compiler.Options
            {
                errorHandler = (message, type) =>
                {
                    if (type == ErrorType.Error)
                    {
                        failures.Add($"{name}: {message}");
                    }
                },
            };
            var story = new Compiler(File.ReadAllText(path), options).Compile();
            if (story != null)
            {
                story.allowExternalFunctionFallbacks = true;
                story.onError += (message, type) => failures.Add($"{name}: {message}");
                File.WriteAllLines(Path.Combine(output, name), Lines(story, new(picks)));
            }
        }
    }

    static IEnumerable<string> Lines(Story story, Queue<int> picks)
    {
        while (true)
        {
            var text = Regex.Replace(story.ContinueMaximally(), @"[ \t\n]+", " ").Trim();
            if (text != "")
            {
                yield return text;
            }
            foreach (var choice in story.currentChoices)
            {
                yield return $"? {choice.text}";
            }
            if (story.currentChoices.Count == 0)
            {
                yield return "END";
                yield break;
            }
            if (!picks.TryDequeue(out var pick))
            {
                yield break;
            }
            yield return $"> {pick}";
            story.ChooseChoiceIndex(pick - 1);
        }
    }
}
