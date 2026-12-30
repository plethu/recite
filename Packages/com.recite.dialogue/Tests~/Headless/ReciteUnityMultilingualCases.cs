using System;
using System.Collections.Generic;
using System.IO;
using Recite.Unity;
using static ReciteUnityHeadless;

namespace Recite.Tests.Multilingual;

internal static class ReciteUnityMultilingualCases
{
    internal static void Run()
    {
        const string conditionName = "鍵がある";
        const string inputName = "نام\u200cکاربر";
        var asset = new ReciteDialogueAsset(File.ReadAllBytes(
            Environment.GetEnvironmentVariable("RECITE_UNITY_MULTILINGUAL_ASSET")));
        using var service = new ReciteDialogueService();
        service.SetInterpolationValues(new[] { ReciteInterpolationValue.String(inputName, "لیلا") });

        IReadOnlyList<ReciteConditionArgument> arguments = null;
        service.RegisterTypedCondition(conditionName, args =>
        {
            arguments = args;
            return true;
        });
        OpeningChoice(service.Start(asset));
        Assert(arguments != null && arguments.Count == 1 &&
            arguments[0].Kind == ReciteConditionArgumentKind.Identifier && arguments[0].IdentifierValue == "金",
            "multilingual condition did not receive the original identifier argument");
        service.End();

        IReciteCondition<bool> binding = default(HasKeyCondition);
        Assert(binding.Name == conditionName, "generated HasKeyCondition changed the wire name");
        var matchedKey = false;
        service.AddCondition((HasKeyCondition condition) => matchedKey = condition.種類 == 鍵.金);
        var choice = OpeningChoice(service.Start(asset));
        Assert(matchedKey, "generated HasKeyCondition did not receive the expected enum value");

        var events = service.SelectChoice(choice.Id).Events;
        Assert(events is [ReciteEffectOutput, ReciteLineOutput, ReciteEndOutput],
            "multilingual selection should produce an effect, a line and end in order");
        var effect = ((ReciteEffectOutput)events[0]).Effect;
        Assert(effect.Mode == "immediate" && effect.Function == "افتح", "multilingual effect mode or name changed");
        Assert(effect.Args.Count == 2 && effect.Args[0].Kind == "identifier" && effect.Args[0].Value is string color &&
            color == "синий" && effect.Args[1].Kind == "integer" && effect.Args[1].Value is 2L,
            "multilingual effect argument types or values changed");

        var line = ((ReciteLineOutput)events[1]).Line;
        Assert(line.Id == "door_open" && line.Speaker == "दीपा", "multilingual line ID or speaker changed");
        Assert(line.SourceText == "[強調]Bonjour, {" + inputName + "}![/強調]" &&
            line.Text == "[強調]Bonjour, لیلا![/強調]", "multilingual source or interpolated text changed");
        Assert(line.Metadata.Count == 1 && line.Metadata[0].Key == "tonalité" &&
            line.Metadata[0].Value.Kind == "string" && line.Metadata[0].Value.Value is "calme",
            "multilingual line metadata changed");
        Assert(((ReciteEndOutput)events[2]).DeferredEffects.Count == 0, "multilingual scene ended with deferred effects");
    }

    private static ReciteChoice OpeningChoice(ReciteOutputBatch batch)
    {
        Assert(batch.Events is [RecitePromptOutput], "multilingual opening should produce a single prompt");
        var prompt = (RecitePromptOutput)batch.Events[0];
        Assert(prompt.Line == null && prompt.Choices.Count == 1, "multilingual prompt should contain a single choice");
        var choice = prompt.Choices[0];
        Assert(choice.Id == "open_door" && choice.Text == "Open the door." && choice.Availability.IsAvailable,
            "multilingual opening choice changed or is unavailable");
        return choice;
    }
}
