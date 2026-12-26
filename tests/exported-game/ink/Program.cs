// Plays the harbour project in Ink with the code that was exported with it.
using System.IO;
using System.Linq;
using DialogueHandlers;
using Ink;

public static class Program
{
    public static void Main(string[] args)
    {
        using var log = File.CreateText(args[1]);
        var options = new Compiler.Options
        {
            sourceFilename = args[0],
            fileHandler = new Files(Path.GetDirectoryName(args[0])),
        };
        var story = new Compiler(File.ReadAllText(args[0]), options).Compile();
        var inventory = new Inventory();
        Checks.Refusal(log, () => new DialogueBindings(new[] { inventory }).Bind(story));

        var handlers = new IDialogueHandler[] { inventory, new Sea(), new Watch(log), new Harbour(log) };
        Checks.Refusal(
            log,
            () => new DialogueBindings(new IDialogueHandler[] { new Sea() }.Concat(handlers)).Bind(story)
        );
        new DialogueBindings(handlers).Bind(story);
        new DialogueValues { CratesLeft = 3, PlayerName = "Ada", BerthOpen = true }.ApplyTo(story);

        foreach (var knot in new[] { "quay", "Variables" })
        {
            story.ChoosePathString(knot);
            while (story.canContinue)
            {
                log.WriteLine(story.Continue().TrimEnd());
            }
            foreach (var choice in story.currentChoices)
            {
                log.WriteLine($"> {choice.text}");
            }
        }
        log.WriteLine(inventory);
    }
}

public sealed class Harbour : IEffectHandler<StopEffect>
{
    private readonly TextWriter log;

    public Harbour(TextWriter log) => this.log = log;

    public void Handle(StopEffect effect) => log.WriteLine($"  stopped: {effect.Note}");
}

public sealed class Files : IFileHandler
{
    private readonly string folder;

    public Files(string folder) => this.folder = folder;

    public string ResolveInkFilename(string name) => Path.Combine(folder, name);

    public string LoadInkFileContents(string path) => File.ReadAllText(path);
}
