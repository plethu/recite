using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using DialogueHandlers;
using Recite.Unity;
using Recite.Unity.GameObjects;
using UnityEngine;
using static ReciteUnityHeadless;

// Plays an import with the class it wrote, which the check script generates.
internal static class ReciteUnityImportCases
{
    internal static void Run()
    {
        var bytes = File.ReadAllBytes(Environment.GetEnvironmentVariable("RECITE_UNITY_IMPORT_ASSET"));
        var asset = new ReciteCompiledAsset();
        asset.Initialize(bytes, ReciteAssetInfo.InspectBytes(bytes));
        var runner = new ReciteDialogueRunner { CompiledAsset = asset };
        Send(runner, "Awake");

        var heard = new List<string>();
        var picks = new Queue<string>(new[] { "Buy a loaf", "Leave" });
        runner.Error.AddListener(error => throw error);
        runner.Output.AddListener(output =>
        {
            if (output is ReciteLineOutput line) heard.Add(line.Line.Text);
            if (!(output is RecitePromptOutput prompt)) return;
            var pick = picks.Dequeue();
            runner.SelectChoice(prompt.Choices.Single(choice => choice.Text == pick).Id);
        });
        var state = new DialogueState();
        var handlers = new IDialogueHandler[]
        {
            state, new GiveItemHandler(), new HasItemHandler(), new TideHandler(),
        };
        foreach (var handler in handlers) handler.Attach(runner);
        runner.StartDialogue();

        var expected = new[]
        {
            "Hello, Ada. That's 0.5 each.",
            "Mind the water.",
            "You have 2 coins left.",
            "Another?",
            "Back again, Ada? You have 2 coins.",
            "Mind the water.",
        };
        Assert(heard.SequenceEqual(expected), "an import should play its dialogue, got " + string.Join(" | ", heard));
        Assert(state.Gold == 2 && state.Met, "an import should remember its variables");
        Assert(Debug.Errors.Count == 0, "an import should handle every call: " + string.Join(" | ", Debug.Errors));
        Assert(Debug.Warnings.Count > 0, "an import should warn about what the game still has to do");
        Send(runner, "OnDestroy");
    }

    private static void Send(ReciteDialogueRunner runner, string message) =>
        typeof(ReciteDialogueRunner).GetMethod(message, BindingFlags.Instance | BindingFlags.NonPublic).Invoke(runner, null);
}
