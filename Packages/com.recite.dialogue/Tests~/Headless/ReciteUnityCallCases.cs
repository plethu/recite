using System;
using System.Collections.Generic;
using System.IO;
using Recite.Unity;
using static ReciteUnityHeadless;

namespace Recite.Tests;

// Plays dialogue through the types in Calls/GeneratedCalls.cs, which the check script regenerates.
internal static class ReciteUnityCallCases
{
    internal static void Run()
    {
        PlayThroughGeneratedTypes();
        AcknowledgeOnlyItsOwnConversation();
        FailWhatHasNoHandler();
        FailWhatThrows();
        ListEveryUnhandledCall();
        RefuseOtherArguments();
    }

    // Does what ReciteDialogueRunner does with a batch, without a Unity player.
    private sealed class Player : IDisposable
    {
        internal readonly ReciteDialogueService Service = new ReciteDialogueService();
        internal readonly EffectHandlers Effects = new EffectHandlers();
        internal readonly List<string> Heard = new List<string>();
        internal readonly List<string> Problems = new List<string>();
        internal ReciteAck Held;

        internal static readonly ReciteDialogueAsset Asset = new ReciteDialogueAsset(
            File.ReadAllBytes(Environment.GetEnvironmentVariable("RECITE_UNITY_CALLS_ASSET")));

        internal Player HandleEverything()
        {
            Effects.Add((RingEffect ring, ReciteAck ack) => Heard.Add("ring " + ring.Loud + " " + ring.Pitch.ToString(System.Globalization.CultureInfo.InvariantCulture)));
            Effects.Add((GiveItemEffect give, ReciteAck ack) =>
            {
                Heard.Add("give " + give.Item + " " + give.Count);
                Held = ack;
            });
            return AnswerConditions();
        }

        internal Player AnswerConditions()
        {
            Service.AddCondition((FeelsCondition feels) => feels.Mood == Mood.Angry);
            Service.AddCondition((MoodOfCondition of) => of.Who == Speakers.FerryMan ? Mood.Calm : Mood.Angry);
            return this;
        }

        internal void Start() => Present(Service.Start(Asset));

        internal void Present(ReciteOutputBatch batch)
        {
            var conversation = Service.Conversation;
            foreach (var item in batch.Events)
            {
                if (item is ReciteLineOutput line) Heard.Add(line.Line.Text);
                foreach (var effect in EffectHandlers.Requested(item))
                {
                    var problem = Effects.Deliver(effect, (completed, reason) =>
                    {
                        if (Service.Conversation == conversation)
                            Present(Service.AcknowledgeEffect(effect.Id, completed, reason));
                    });
                    if (problem != null) Problems.Add(effect.Function + ": " + problem.Message);
                }
            }
        }

        public void Dispose() => Service.Dispose();
    }

    private static void AssertSequence(IReadOnlyList<string> actual, params string[] expected)
    {
        var shown = string.Join(" | ", actual);
        Assert(shown == string.Join(" | ", expected), "unexpected calls: " + shown);
    }

    private static void PlayThroughGeneratedTypes()
    {
        using (var player = new Player().HandleEverything())
        {
            player.Start();
            AssertSequence(player.Heard, "ring True 1.5", "give lamp 2");
            player.Held.Complete();
            player.Held.Complete();
            AssertSequence(player.Heard, "ring True 1.5", "give lamp 2", "Angry.", "Calm.", "ring False 0.5");
            AssertSequence(player.Problems);
        }
    }

    private static void AcknowledgeOnlyItsOwnConversation()
    {
        using (var player = new Player().HandleEverything())
        {
            player.Start();
            var late = player.Held;
            player.Service.End();
            player.Heard.Clear();
            player.Start();
            late.Complete();
            AssertSequence(player.Heard, "ring True 1.5", "give lamp 2");
            player.Held.Fail("the player walked off");
            Assert(player.Heard.Contains("Calm."), "a failed effect did not let its conversation continue");
        }
    }

    private static void FailWhatHasNoHandler()
    {
        using (var player = new Player().AnswerConditions())
        {
            player.Effects.Add((GiveItemEffect give, ReciteAck ack) => ack.Complete());
            player.Effects.Leave("left_alone");
            player.Start();
            AssertSequence(player.Problems, "ring: it has no handler", "ring: it has no handler");
            Assert(player.Heard.Contains("Calm."), "a missing handler stopped the conversation");
        }
    }

    private static void FailWhatThrows()
    {
        using (var player = new Player().AnswerConditions())
        {
            player.Effects.Leave("ring");
            player.Effects.Add<GiveItemEffect>((give, ack) => throw new InvalidOperationException("no room"));
            player.Start();
            AssertSequence(player.Problems, "give_item: no room");
            Assert(player.Heard.Contains("Calm."), "a throwing handler stopped the conversation");
        }
    }

    private static void ListEveryUnhandledCall()
    {
        using (var player = new Player())
        {
            player.Effects.Add((RingEffect ring, ReciteAck ack) => { });
            player.Service.AddCondition((FeelsCondition feels) => true);
            AssertSequence(player.Service.UnhandledCalls(Player.Asset, player.Effects),
                "effect `give_item` has no handler", "condition `mood_of` has no handler");
        }
        using (var player = new Player().HandleEverything())
            AssertSequence(player.Service.UnhandledCalls(Player.Asset, player.Effects));
    }

    private static void RefuseOtherArguments()
    {
        var effects = new EffectHandlers();
        effects.Add((GiveItemEffect give, ReciteAck ack) => { });
        var lamp = ReciteConditionArgument.Identifier("lamp");
        AssertSequence(new[]
        {
            effects.Problem("give_item", new[] { lamp }),
            effects.Problem("give_item", new[] { lamp, lamp })
        }, "effect `give_item`: expected 2 arguments, found 1",
            "effect `give_item`: argument 2 isn't a value of type `int`");
    }
}
