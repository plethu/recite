using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Threading;
using Recite.Unity;
using Recite.Unity.GameObjects;
using static ReciteUnityHeadless;

internal static class ReciteUnityRunnerEventCases
{
    internal static void Run()
    {
        var original = LoadAsset("RECITE_UNITY_REVISION_OLD");
        var edited = LoadAsset("RECITE_UNITY_REVISION_NEW");
        OrderAndOrigins(original);
        SkipAcknowledgedHandler(original);
        KeepOnlyCurrentAcknowledgement(original);
        NoticesSurviveReplacement(original, edited);
        StopStaleStages(original);
        EndingSurvivesReplacement(original);
        DisposeDuringEnding(original);
        AbortOnListenerError(original);
        KeepHandlerFailuresSeparate(original);
        ReloadAndLifecycle(original, edited);
    }

    private static void OrderAndOrigins(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        fixture.RegisterHandlers(ack => ack.Complete());
        runner.Line.AddListener(line =>
        {
            if (line.Id != "s96sqwp") return;
            runner.Service.RecheckPrompt();
            runner.SelectChoice("inspect_relay");
            Assert(fixture.Trace.Count == 2, "nested choice or recheck reentered delivery");
        });
        runner.StartDialogue();
        fixture.Expect(
            "output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "handler focus",
            "output prompt", "runner prompt", "service prompt",
            "service prompt",
            "output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "handler grant",
            "output line", "runner line", "service line",
            "output end", "runner ending", "service ending", "handler mark");

        runner.Service.End();
        runner.Service.Start(asset.ToDialogueAsset());
        fixture.Expect("service line", "service effect", "service prompt");
    }

    private static void SkipAcknowledgedHandler(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        fixture.RegisterHandlers(_ => throw new InvalidOperationException("already acknowledged"));
        runner.Effect.AddListener(effect =>
        {
            if (effect.Mode == "blocking") runner.Service.AcknowledgeEffect(effect.Id);
        });

        runner.StartDialogue();
        fixture.Trace.Clear();
        runner.SelectChoice("inspect_relay");
        fixture.Expect("output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "service line", "service ending");
    }

    private static void KeepOnlyCurrentAcknowledgement(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        ReciteAck held = null;
        string requestId = null;
        fixture.RegisterHandlers(ack => held = ack);
        runner.Effect.AddListener(effect =>
        {
            if (effect.Mode == "blocking") requestId = effect.Id;
        });
        runner.StartDialogue();
        runner.SelectChoice("inspect_relay");
        var previous = held;
        var previousId = requestId;
        var save = runner.Snapshot();

        runner.Service.AcknowledgeEffect(requestId);
        fixture.Trace.Clear();
        previous.Complete();
        fixture.Expect();

        runner.Service.End();
        runner.Restore(save);
        fixture.Expect("output effect", "runner effect", "service effect", "handler grant");
        Assert(previousId == requestId && !ReferenceEquals(previous, held),
            "restored pending request did not reuse the ID with a new acknowledgement");

        var stale = held;
        runner.Service.End();
        runner.Restore(save);
        fixture.Trace.Clear();
        stale.Complete();
        fixture.Expect();

        runner.AcknowledgeEffect("not-the-pending-request");
        fixture.Expect("runner error", "service error");
        held.Complete();
        held.Complete();
        fixture.Expect("output line", "runner line", "service line",
            "output end", "runner ending", "service ending", "handler mark");
    }

    private static void NoticesSurviveReplacement(ReciteCompiledAsset asset, ReciteCompiledAsset edited)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        var incompleteRevision = new ReciteCompiledAsset();
        typeof(ReciteCompiledAsset).GetField("assetId", BindingFlags.Instance | BindingFlags.NonPublic)
            .SetValue(incompleteRevision, asset.AssetId);
        var replacing = false;
        runner.Output.AddListener(_ =>
        {
            if (replacing) return;
            replacing = true;
            var save = runner.Snapshot();
            runner.SelectChoice("missing");
            ExpectAdapterError(() => runner.Service.SelectChoice("missing"));

            runner.CompiledAsset = null;
            runner.StartDialogue();
            Lifecycle(runner, "Reload", incompleteRevision);
            runner.Service.End();

            runner.CompiledAsset = edited;
            runner.MaxResumeLevel = ReciteResumeLevel.Exact;
            runner.Restore(save);

            fixture.StartAt("locked");
            runner.Service.End();
            fixture.StartAt("start");
            Assert(fixture.Trace.Count == 1, "nested error, fallback or replacement reentered Output");
        });
        runner.StartDialogue();

        fixture.Expect("output line",
            "runner error", "service error", "service error", "runner error", "runner error",
            "runner fallback", "service fallback",
            "output line", "runner line", "service line",
            "output effect", "runner effect", "service effect",
            "output prompt", "runner prompt", "service prompt");
    }

    private static void StopStaleStages(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        fixture.RegisterHandlers(_ => throw new InvalidOperationException("stale effect handler"));
        runner.Effect.AddListener(effect =>
        {
            if (effect.Mode != "blocking") return;
            runner.Service.End();
            fixture.StartAt("locked");
        });

        runner.StartDialogue();
        fixture.Trace.Clear();
        runner.SelectChoice("inspect_relay");
        fixture.Expect("output line", "runner line", "service line",
            "output effect", "runner effect",
            "output line", "runner line", "service line", "output end", "runner ending", "service ending");
    }

    private static void EndingSurvivesReplacement(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        fixture.RegisterHandlers(ack => ack.Complete());
        runner.Service.RegisterCondition("has_key", _ =>
        {
            fixture.Trace.Add("condition");
            return false;
        });
        runner.Output.AddListener(output =>
        {
            if (!(output is ReciteEndOutput)) return;
            runner.Service.End();
            runner.StartDialogue();
        });

        runner.StartDialogue();
        fixture.Trace.Clear();
        runner.SelectChoice("inspect_relay");
        fixture.Expect("output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "handler grant",
            "output line", "runner line", "service line",
            "output end", "condition", "runner ending", "service ending", "handler mark",
            "output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "handler focus",
            "output prompt", "runner prompt", "service prompt");
    }

    private static void DisposeDuringEnding(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        fixture.RegisterHandlers(ack => ack.Complete());
        runner.Ending.AddListener(_ =>
        {
            runner.Service.End();
            runner.StartDialogue();
            Lifecycle(runner, "OnDestroy");
        });

        runner.StartDialogue();
        fixture.Trace.Clear();
        runner.SelectChoice("inspect_relay");
        fixture.Expect("output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "handler grant",
            "output line", "runner line", "service line",
            "output end", "runner ending");
        Assert(!runner.Service.HasActiveSession, "destroy retained a session");
    }

    private static void AbortOnListenerError(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        var sentinel = new ReciteAdapterException(ReciteStatus.Validation, "listener failure");
        runner.Line.AddListener(_ =>
        {
            runner.RecheckPrompt();
            throw sentinel;
        });
        Assert(ReferenceEquals(ExpectAdapterError(runner.StartDialogue), sentinel) && runner.Service.HasActiveSession,
            "runner listener error was caught as a traversal error or rolled back startup");
        fixture.Expect("output line", "runner line");

        runner.RecheckPrompt();
        fixture.Expect("output prompt", "runner prompt", "service prompt");
        runner.Error.AddListener(_ => throw sentinel);
        Assert(ReferenceEquals(ExpectAdapterError(() => runner.SelectChoice("missing")), sentinel),
            "error listener exception was replaced");
        fixture.Expect("runner error");
    }

    private static void KeepHandlerFailuresSeparate(ReciteCompiledAsset asset)
    {
        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        var sentinel = new ReciteAdapterException(ReciteStatus.Validation, "ending listener failure");
        fixture.RegisterHandlers(_ => throw new InvalidOperationException("handler failed"));
        runner.Ending.AddListener(_ => throw sentinel);

        runner.StartDialogue();
        fixture.Trace.Clear();
        Assert(ReferenceEquals(ExpectAdapterError(() => runner.SelectChoice("inspect_relay")), sentinel),
            "ending listener exception entered the effect failure path");
        fixture.Expect("output line", "runner line", "service line",
            "output effect", "runner effect", "service effect", "handler grant", "effect failed",
            "output line", "runner line", "service line", "output end", "runner ending");
        Assert(UnityEngine.Debug.Errors[^1].Contains("handler failed"), "handler failure did not reach the Unity log");
    }

    private static void ReloadAndLifecycle(ReciteCompiledAsset asset, ReciteCompiledAsset edited)
    {
        var sleeping = new ReciteDialogueRunner();
        var errors = 0;
        sleeping.Error.AddListener(_ => errors++);
        sleeping.StartDialogue();
        Assert(errors == 1, "missing asset before Awake did not report directly");

        using var fixture = new RunnerFixture(asset);
        var runner = fixture.Runner;
        var sentinel = new ReciteAdapterException(ReciteStatus.Validation, "reload listener failure");
        runner.Reloaded.AddListener(batch =>
        {
            Assert(batch.Events[0] is ReciteLineOutput line && line.Line.Text == "The relay stirs.",
                "reload did not use the line committed before the opening listener");
            fixture.Trace.Add("reloaded");
            throw sentinel;
        });
        runner.Line.AddListener(_ =>
        {
            runner.StartDialogue();
            Lifecycle(runner, "Reload", edited);
        });
        Assert(ReferenceEquals(ExpectAdapterError(runner.StartDialogue), sentinel) && runner.Service.HasActiveSession,
            "reload listener error was reported as an adapter error");
        fixture.Expect("output line", "runner line", "service line",
            "output effect", "runner effect", "service effect",
            "output prompt", "runner prompt", "service prompt", "runner error", "service error", "reloaded");

        Exception offThread = null;
        var thread = new Thread(() =>
        {
            try { runner.RecheckPrompt(); }
            catch (Exception error) { offThread = error; }
        });
        thread.Start();
        thread.Join();
        Assert(offThread is InvalidOperationException, "runner traversal ignored owner thread");
        Lifecycle(runner, "OnDisable");
        Assert(!runner.Service.HasActiveSession, "disable did not close the session");
        ReciteCompiledAsset.NotifyReimported(edited);
        fixture.Expect();
    }

    private static ReciteAdapterException ExpectAdapterError(Action invoke)
    {
        try { invoke(); }
        catch (ReciteAdapterException error) { return error; }
        throw new InvalidOperationException("expected an adapter exception");
    }

    private static void Lifecycle(ReciteDialogueRunner runner, string method, params object[] arguments)
    {
        try
        {
            typeof(ReciteDialogueRunner).GetMethod(method, BindingFlags.Instance | BindingFlags.NonPublic)
                .Invoke(runner, arguments);
        }
        catch (TargetInvocationException error)
        {
            ExceptionDispatchInfo.Capture(error.InnerException).Throw();
        }
    }

    private static ReciteCompiledAsset LoadAsset(string variable)
    {
        var bytes = File.ReadAllBytes(Environment.GetEnvironmentVariable(variable));
        var compiled = new ReciteCompiledAsset();
        compiled.Initialize(bytes, ReciteAssetInfo.Inspect(new ReciteDialogueAsset(bytes)));
        return compiled;
    }

    private sealed class RunnerFixture : IDisposable
    {
        internal readonly ReciteDialogueRunner Runner = new ReciteDialogueRunner();
        internal readonly List<string> Trace = new List<string>();
        private readonly int initialErrors = UnityEngine.Debug.Errors.Count;
        private readonly int initialWarnings = UnityEngine.Debug.Warnings.Count;

        internal RunnerFixture(ReciteCompiledAsset asset)
        {
            Runner.CompiledAsset = asset;
            Lifecycle(Runner, "Awake");
            Lifecycle(Runner, "OnEnable");
            Runner.Service.RegisterCondition("has_key", _ => false);
            Runner.Output.AddListener(output => Trace.Add("output " + output.Kind));
            Runner.Line.AddListener(_ => Trace.Add("runner line"));
            Runner.Prompt.AddListener(prompt =>
            {
                Assert(prompt.Line != null, "fixture opening prompt lost its embedded line");
                Trace.Add("runner prompt");
            });
            Runner.Effect.AddListener(_ => Trace.Add("runner effect"));
            Runner.Ending.AddListener(_ => Trace.Add("runner ending"));
            Runner.Error.AddListener(_ => Trace.Add("runner error"));
            Runner.ResumeFallback.AddListener(_ => Trace.Add("runner fallback"));
            Runner.EffectFailed.AddListener(_ => Trace.Add("effect failed"));
            Runner.Service.Line += _ => Trace.Add("service line");
            Runner.Service.Prompt += _ => Trace.Add("service prompt");
            Runner.Service.Effect += _ => Trace.Add("service effect");
            Runner.Service.Ending += _ => Trace.Add("service ending");
            Runner.Service.Error += _ => Trace.Add("service error");
            Runner.Service.ResumeFallback += _ => Trace.Add("service fallback");
        }

        internal void RegisterHandlers(Action<ReciteAck> grant)
        {
            Runner.AddEffect((FocusCamera _, ReciteAck ack) => Trace.Add("handler focus"));
            Runner.AddEffect((GrantItem _, ReciteAck ack) =>
            {
                Trace.Add("handler grant");
                grant(ack);
            });
            Runner.AddEffect((MarkSeen _, ReciteAck ack) => Trace.Add("handler mark"));
        }

        internal void StartAt(string block)
        {
            typeof(ReciteDialogueRunner).GetField("startBlock", BindingFlags.Instance | BindingFlags.NonPublic)
                .SetValue(Runner, block);
            Runner.StartDialogue();
        }

        internal void Expect(params string[] expected)
        {
            var actual = string.Join(" | ", Trace);
            Assert(actual == string.Join(" | ", expected), "unexpected runner trace: " + actual);
            Trace.Clear();
        }

        public void Dispose()
        {
            Lifecycle(Runner, "OnDisable");
            Lifecycle(Runner, "OnDestroy");
            var errors = UnityEngine.Debug.Errors;
            errors.RemoveRange(initialErrors, errors.Count - initialErrors);
            var warnings = UnityEngine.Debug.Warnings;
            warnings.RemoveRange(initialWarnings, warnings.Count - initialWarnings);
        }
    }

    private struct FocusCamera : IReciteEffect
    {
        public string Name => "focus_camera";
        public int ArgumentCount => 1;
        public void Read(ReciteArguments arguments) => arguments.String(0);
    }

    private struct GrantItem : IReciteEffect
    {
        public string Name => "grant_item";
        public int ArgumentCount => 1;
        public void Read(ReciteArguments arguments) => arguments.String(0);
    }

    private struct MarkSeen : IReciteEffect
    {
        public string Name => "mark_seen";
        public int ArgumentCount => 1;
        public void Read(ReciteArguments arguments) => arguments.String(0);
    }
}
