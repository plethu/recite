// Plays the harbour project in Yarn Spinner with the code that was exported with it.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using DialogueHandlers;
using Yarn;
using Yarn.Compiler;
using Yarn.Markup;
using Yarn.Unity;

public static class Program
{
    public static async Task Main(string[] args)
    {
        using var log = File.CreateText(args[1]);
        var compiled = Compiler.Compile(
            CompilationJob.CreateFromProject(Project.LoadFromFile(args[0]))
        );
        var inventory = new Inventory();
        var runner = new Runner();
        Checks.Refusal(log, () => new DialogueBindings(new[] { inventory }).Bind(runner));

        var handlers = new IDialogueHandler[] { inventory, new Sea(), new Watch(log), new Harbour(log) };
        Checks.Refusal(
            log,
            () => new DialogueBindings(new IDialogueHandler[] { new Sea() }.Concat(handlers)).Bind(runner)
        );
        new DialogueBindings(handlers).Bind(runner);
        var storage = new MemoryVariableStore { Program = compiled.Program };
        new DialogueValues { CratesLeft = 3, PlayerName = "Ada", BerthOpen = true }.ApplyTo(storage);

        foreach (var node in new[] { "quay", "Variables" })
        {
            var dialogue = new Dialogue(storage)
            {
                LogDebugMessage = _ => { },
                LogErrorMessage = log.WriteLine,
                Program = compiled.Program,
                Responder = new Screen(compiled, runner, log),
            };
            await dialogue.SetNode(node);
            await dialogue.StartDialogue(node);
        }
        log.WriteLine(inventory);
    }
}

public sealed class Harbour : IBlockingEffectHandler<StopEffect>
{
    private readonly TextWriter log;

    public Harbour(TextWriter log) => this.log = log;

    public YarnTask Handle(StopEffect effect) => new YarnTask(Stop(effect));

    private async Task Stop(StopEffect effect)
    {
        log.WriteLine($"  stopping: {effect.Note}");
        await Task.Delay(1);
        log.WriteLine("  stopped");
    }
}

public sealed class Screen : IDialogueResponder
{
    private readonly CompilationResult compiled;
    private readonly Runner runner;
    private readonly TextWriter log;

    public Screen(CompilationResult compiled, Runner runner, TextWriter log)
    {
        this.compiled = compiled;
        this.runner = runner;
        this.log = log;
    }

    private void Show(string prefix, Line line)
    {
        var parser = new LineParser();
        parser.RegisterMarkerProcessor("plural", new BuiltInMarkupReplacer());
        var text = LineParser.ExpandSubstitutions(
            compiled.StringTable[line.ID].text,
            line.Substitutions
        );
        log.WriteLine($"{prefix}{parser.ParseString(text, "en").Text}");
    }

    public ValueTask HandleLine(Line line, CancellationToken token)
    {
        Show("", line);
        return default;
    }

    public ValueTask<int> HandleOptions(OptionSet options, CancellationToken token)
    {
        foreach (var option in options.Options.Where(option => option.IsAvailable))
        {
            Show("> ", option.Line);
        }
        return new ValueTask<int>(Dialogue.NoOptionSelected);
    }

    public ValueTask HandleCommand(Command command, CancellationToken token) =>
        new ValueTask(runner.Run(command.Text));

    public ValueTask<IConvertible> InvokeFunction(
        string name,
        IConvertible[] arguments,
        CancellationToken token
    ) => new ValueTask<IConvertible>(runner.Ask(name, arguments));

    public ValueTask HandleNodeStart(string name, CancellationToken token) => default;

    public ValueTask HandleNodeComplete(string name, CancellationToken token) => default;

    public ValueTask HandleDialogueComplete() => default;

    public ValueTask PrepareForLines(List<string> lines, CancellationToken token) => default;

    public bool CanCallFunction(string name) => !name.Contains('.');
}
