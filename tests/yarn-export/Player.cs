// Plays every node as a game would, and writes down what the player sees and the game is asked.
using Yarn;
using Yarn.Compiler;
using Yarn.Markup;

/// <param name="tables">Each language's text by line, the base language first.</param>
sealed class Player(
    CompilationResult compiled,
    IReadOnlyList<(string Language, IReadOnlyDictionary<string, string> Text)> tables,
    TextWriter transcript
) : IDialogueResponder
{
    Dialogue dialogue = null!;
    string node = "";
    bool answer;
    bool finished;

    public async Task Play()
    {
        foreach (var name in compiled.Program!.Nodes.Keys.Order(StringComparer.Ordinal))
        {
            foreach (var next in new[] { true, false })
            {
                (node, answer, finished) = (name, next, false);
                transcript.WriteLine($"{name}, when functions say {Shown(answer)}");
                await PlayNode();
            }
        }
    }

    async Task PlayNode()
    {
        var variables = new MemoryVariableStore { Program = compiled.Program };
        foreach (var declaration in compiled.Declarations.Where(found => found.IsVariable))
        {
            if (declaration.Type == Types.Boolean)
            {
                variables.SetValue(declaration.Name, answer);
            }
            else if (declaration.Type == Types.Number)
            {
                variables.SetValue(declaration.Name, answer ? 1 : 3);
            }
            else
            {
                variables.SetValue(declaration.Name, "Ada");
            }
        }
        dialogue = new Dialogue(variables)
        {
            LogDebugMessage = _ => { },
            LogErrorMessage = message => transcript.WriteLine($"  error {message}"),
            Program = compiled.Program,
            Responder = this,
        };
        await dialogue.SetNode(node);
        await dialogue.StartDialogue(node);
    }

    static string Shown(bool value) => value ? "yes" : "no";

    void Show(string kind, Line line)
    {
        foreach (var (language, text) in tables)
        {
            var parser = new LineParser();
            parser.RegisterMarkerProcessor("plural", new BuiltInMarkupReplacer());
            var source = LineParser.ExpandSubstitutions(text[line.ID], line.Substitutions);
            var shown = parser.ParseString(source, language);
            var tags = shown.Attributes.Select(tag =>
                $" [{tag.Name} {tag.Position}+{tag.Length}"
                + string.Concat(
                    tag.Properties.Where(property => property.Key != "trimwhitespace")
                        .Select(property => $" {property.Key}={property.Value}")
                )
                + "]"
            );
            transcript.WriteLine($"  {kind} {language} \"{shown.Text}\"{string.Concat(tags)}");
        }
    }

    public ValueTask HandleLine(Line line, CancellationToken token)
    {
        Show("line", line);
        return default;
    }

    public ValueTask<int> HandleOptions(OptionSet options, CancellationToken token)
    {
        foreach (var option in options.Options)
        {
            Show(option.IsAvailable ? "option" : "unavailable", option.Line);
        }
        var available = options.Options.Where(option => option.IsAvailable).ToList();
        return new(available.Count > 0 ? available[0].ID : Dialogue.NoOptionSelected);
    }

    public ValueTask HandleCommand(Command command, CancellationToken token)
    {
        transcript.WriteLine($"  command {command.Text}");
        return default;
    }

    public ValueTask<IConvertible> InvokeFunction(
        string name,
        IConvertible[] arguments,
        CancellationToken token
    )
    {
        transcript.WriteLine($"  function {name}({string.Join(" | ", arguments.Select(Raw))})");
        var returns = compiled.Declarations.First(found => found.Name == name).Type;
        var isText = returns is FunctionType { ReturnType: var type } && type == Types.String;
        return new(isText ? (IConvertible)"low" : answer);
    }

    static string Raw(IConvertible argument) =>
        argument.ToString(System.Globalization.CultureInfo.InvariantCulture);

    public async ValueTask HandleNodeStart(string name, CancellationToken token)
    {
        if (finished)
        {
            transcript.WriteLine($"  jump {name}");
            await dialogue.Stop();
        }
    }

    public ValueTask HandleNodeComplete(string name, CancellationToken token)
    {
        finished = true;
        return default;
    }

    public ValueTask HandleDialogueComplete() => default;

    public ValueTask PrepareForLines(List<string> lines, CancellationToken token) => default;

    // Yarn's own operators have names like `Bool.And`.
    public bool CanCallFunction(string name) => !name.Contains('.');
}
