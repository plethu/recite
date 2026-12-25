using System.Globalization;
using System.Text.RegularExpressions;
using Ink;
using Ink.Runtime;

sealed class Player
{
    readonly Story story;
    readonly string language;
    readonly TextWriter transcript;
    bool answer;
    bool silent;

    public Player(
        Story story,
        string source,
        string language,
        TextWriter transcript,
        List<string> failures
    )
    {
        (this.story, this.language, this.transcript) = (story, language, transcript);
        story.onError += (message, _) => failures.Add($"{language}: {message}");
        foreach (Match function in Regex.Matches(source, @"^EXTERNAL (\w+)\(", RegexOptions.Multiline))
        {
            var name = function.Groups[1].Value;
            var isText = Regex.IsMatch(source, $"function {name}\\(.*\\) ===\n~ return \"");
            story.BindExternalFunctionGeneral(
                name,
                arguments =>
                {
                    Write($"  function {name}({string.Join(" | ", arguments.Select(Raw))})");
                    return isText ? (answer ? "low" : "high") : answer;
                },
                // Ink runs ahead to find the end of a line, and would call it twice.
                lookaheadSafe: false
            );
        }
    }

    /// Plays until the player chooses, picks the first choice, and shows what comes straight after.
    public void Play(string knot, bool answer)
    {
        this.answer = answer;
        Set(number: answer ? 1 : 3);
        var tags = Shown(story.TagsForContentAtPath(knot));
        Write($"{language} {knot}{tags}, when functions say {(answer ? "yes" : "no")}");
        story.ChoosePathString(knot);
        ShowLines();
        foreach (var choice in story.currentChoices)
        {
            Write($"  choice \"{choice.text}\"{Shown(choice.tags)}");
        }
        if (story.currentChoices.Count > 0)
        {
            story.ChooseChoiceIndex(0);
            Write("  picks the first");
            if (story.canContinue)
            {
                ShowLine();
            }
        }
    }

    /// Shows the line with this ID for each count.
    public void Count(string id, string knot, int[] counts)
    {
        if (!story.mainContentContainer.namedContent.ContainsKey(knot))
        {
            return;
        }
        foreach (var count in counts)
        {
            silent = true;
            Set(count);
            story.ChoosePathString(knot);
            while (story.canContinue && !story.currentTags.Contains($"id:{id}"))
            {
                story.Continue();
            }
            silent = false;
            if (story.currentTags.Contains($"id:{id}"))
            {
                Write($"{language} {count}: {story.currentText.TrimEnd()}");
            }
        }
    }

    void Set(int number)
    {
        story.ResetState();
        foreach (var name in story.variablesState.ToList())
        {
            story.variablesState[name] = story.variablesState[name] switch
            {
                bool => answer,
                int => number,
                float => number + 0.5f,
                _ => "Ada",
            };
        }
    }

    void ShowLines()
    {
        var seen = new HashSet<string>();
        while (story.canContinue)
        {
            var id = ShowLine();
            if (!seen.Add(id))
            {
                Write("  goes round again");
                return;
            }
        }
    }

    string ShowLine()
    {
        story.Continue();
        var tags = Shown(story.currentTags);
        Write($"  line \"{story.currentText.TrimEnd('\n')}\"{tags}");
        return tags;
    }

    void Write(string line)
    {
        if (!silent)
        {
            transcript.WriteLine(line);
        }
    }

    static string Shown(List<string>? tags) =>
        string.Concat((tags ?? []).Select(tag => $" [{tag}]"));

    static string Raw(object argument) =>
        Convert.ToString(argument, CultureInfo.InvariantCulture) ?? "";
}
