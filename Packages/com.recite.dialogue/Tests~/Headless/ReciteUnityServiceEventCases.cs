using System;
using System.Collections.Generic;
using System.IO;
using Recite.Unity;
using static ReciteUnityHeadless;

internal static class ReciteUnityServiceEventCases
{
    internal static void Run()
    {
        var oldAsset = Load("RECITE_UNITY_REVISION_OLD");
        var editedAsset = Load("RECITE_UNITY_REVISION_NEW");
        DeliverGameplayBatches(oldAsset);
        RestoreAndResume(oldAsset, editedAsset);
        ReportOperationFailures(oldAsset, editedAsset);
        KeepNoticesAcrossReplacement(oldAsset, editedAsset);
        KeepBegunEndingAcrossReplacement(oldAsset);
        StopAtDisposal(oldAsset);
        RecoverAfterListenerThrows(oldAsset);
    }

    private static ReciteDialogueAsset Load(string variable) =>
        new ReciteDialogueAsset(File.ReadAllBytes(Environment.GetEnvironmentVariable(variable)));

    private static ReciteDialogueService CreateService()
    {
        var service = new ReciteDialogueService();
        service.RegisterCondition("has_key", _ => false);
        return service;
    }

    private static Queue<object> Observe(ReciteDialogueService service)
    {
        var delivered = new Queue<object>();
        service.Line += delivered.Enqueue;
        service.Prompt += delivered.Enqueue;
        service.Effect += delivered.Enqueue;
        service.Ending += delivered.Enqueue;
        service.Error += delivered.Enqueue;
        service.ResumeFallback += delivered.Enqueue;
        return delivered;
    }

    private static void TakeBatch(Queue<object> delivered, ReciteOutputBatch batch)
    {
        foreach (var output in batch.Events)
        {
            object payload = output;
            if (output is ReciteLineOutput line) payload = line.Line;
            if (output is ReciteEffectOutput effect) payload = effect.Effect;
            Assert(delivered.Count != 0 && ReferenceEquals(delivered.Dequeue(), payload),
                "service event order or payload diverged from the returned " + output.Kind);
        }
    }

    private static void DeliverGameplayBatches(ReciteDialogueAsset asset)
    {
        using var service = CreateService();
        var delivered = Observe(service);
        var generation = service.Conversation;
        ReciteOutputBatch chosen = null;
        ReciteOutputBatch acknowledged = null;
        service.Line += ChooseOnOpening;
        service.Effect += effect =>
        {
            if (effect.Mode != "blocking") return;
            var count = delivered.Count;
            acknowledged = service.AcknowledgeEffect(effect.Id);
            Assert(delivered.Count == count, "acknowledgement reentered delivery");
        };

        void ChooseOnOpening(ReciteLine _)
        {
            service.Line -= ChooseOnOpening;
            Assert(service.Conversation == generation + 1, "start listener ran before commit");
            service.Snapshot();
            chosen = service.SelectChoice("inspect_relay");
            Assert(delivered.Count == 1, "choice reentered opening delivery");
        }

        var opening = service.Start(asset);
        Assert(((RecitePromptOutput)opening.Events[2]).Line != null, "fixture lacks nested prompt line");
        TakeBatch(delivered, opening);
        TakeBatch(delivered, chosen);
        TakeBatch(delivered, acknowledged);
        var ending = (ReciteEndOutput)acknowledged.Events[acknowledged.Events.Count - 1];
        Assert(ending.DeferredEffects.Count == 1 && delivered.Count == 0, "ending or prompt emitted extra events");
        Assert(service.Conversation == generation + 1, "traversal moved the generation");
    }

    private static void RestoreAndResume(ReciteDialogueAsset asset, ReciteDialogueAsset edited)
    {
        using var service = CreateService();
        var delivered = Observe(service);
        TakeBatch(delivered, service.Start(asset));
        TakeBatch(delivered, service.RecheckPrompt());
        var promptSave = service.Snapshot();
        var chosen = service.SelectChoice("inspect_relay");
        TakeBatch(delivered, chosen);
        var pending = ((ReciteEffectOutput)chosen.Events[chosen.Events.Count - 1]).Effect;
        var effectSave = service.Snapshot();
        service.End();

        var generation = service.Conversation;
        TakeBatch(delivered, service.Restore(asset, promptSave));
        Assert(service.Conversation == generation + 1, "restore did not commit a new generation");
        service.End();

        generation = service.Conversation;
        service.ResumeFallback += _ =>
            Assert(!service.HasActiveSession && service.ActiveAssetInfo == null && service.Conversation == generation,
                "fallback listener ran before cleanup");
        var refused = service.Resume(edited, promptSave, ReciteResumeLevel.Exact);
        Assert(!refused.IsResumed && ReferenceEquals(delivered.Dequeue(), refused.Fallback) &&
            !service.HasActiveSession && service.Conversation == generation, "fallback did not preserve inactive state");

        var resumedPrompt = service.Resume(edited, promptSave);
        Assert(resumedPrompt.Batch.Events[0] is RecitePromptOutput && service.Conversation == generation + 1,
            "resuming a prompt did not commit and present the prompt");
        TakeBatch(delivered, resumedPrompt.Batch);
        service.End();

        var resumedEffect = service.Resume(asset, effectSave);
        var effect = ((ReciteEffectOutput)resumedEffect.Batch.Events[0]).Effect;
        Assert(effect.Id == pending.Id, "resumed blocking effect changed its request ID");
        TakeBatch(delivered, resumedEffect.Batch);
        Assert(delivered.Count == 0, "restore or resume emitted extra events");
    }

    private static void ReportOperationFailures(ReciteDialogueAsset asset, ReciteDialogueAsset edited)
    {
        using var service = new ReciteDialogueService();
        var delivered = Observe(service);
        var generation = service.Conversation;
        service.End();
        Assert(service.Conversation == generation, "inactive end moved the generation");

        var po = System.Text.Encoding.UTF8.GetBytes(
            "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n\n" +
            "msgctxt \"s96sqwp&formal\"\nmsgid \"The relay wakes.\"\nmsgstr \"Le relais vous parle.\"\n");
        service.SetPoCatalog(new[] { new RecitePoDocument("fr", po) });
        service.SetLocaleVariant("formal");

        // A failed condition occurs after the native session has been attached.
        void CheckRollback(ReciteAdapterException _)
        {
            Assert(!service.HasActiveSession && service.ActiveAssetInfo == null && service.Conversation == generation,
                "start error listener ran before rollback");
        }

        service.Error += CheckRollback;
        var failed = ExpectAdapterError(() => service.Start(asset, locale: "fr", variant: ""));
        service.Error -= CheckRollback;
        Assert(failed.Status == ReciteStatus.MissingConditionHandler && ReferenceEquals(delivered.Dequeue(), failed) &&
            failed.StackTrace.Contains("ConfigureAndBegin"), "start failure lost its event or original stack");
        Assert(!service.HasActiveSession && service.ActiveAssetInfo == null && service.Conversation == generation,
            "failed startup retained a native session, metadata or generation");

        CheckFailure(() => service.SelectChoice("unknown"));
        CheckFailure(() => service.RecheckPrompt());
        CheckFailure(() => service.AcknowledgeEffect("unknown"));
        var invalid = new ReciteSessionSnapshot(new byte[] { 0 });
        CheckFailure(() => service.Restore(asset, invalid, variant: ""));
        CheckFailure(() => service.Resume(asset, invalid, variant: ""));

        ExpectAdapterError(() => service.Snapshot());
        ExpectAdapterError(() => service.Reload(edited, Array.Empty<string>()));
        ExpectAdapterError(() => service.SetPoCatalog(new[] { new RecitePoDocument("fr", new byte[] { 0xff }) }));
        try
        {
            service.Restore(asset, null);
            throw new InvalidOperationException("null snapshot was accepted");
        }
        catch (ArgumentNullException) { }
        Assert(delivered.Count == 0, "non-gameplay operation or argument failure emitted an event");

        service.RegisterCondition("has_key", _ => false);
        service.SetInterpolationValues(Array.Empty<ReciteInterpolationValue>());
        var opening = service.Start(asset, locale: "fr");
        Assert(((ReciteLineOutput)opening.Events[0]).Line.Text == "Le relais vous parle.",
            "failed operations did not restore the stored locale variant");
        TakeBatch(delivered, opening);
        generation = service.Conversation;
        var snapshot = service.Snapshot();
        CheckFailure(() => service.Start(asset));
        CheckFailure(() => service.Restore(asset, snapshot));
        CheckFailure(() => service.Resume(asset, snapshot));
        Assert(service.HasActiveSession, "failed replacement ended the original session");
        service.Reload(edited, new[] { "s96sqwp" });
        Assert(delivered.Count == 0 && service.Conversation == generation, "reload emitted events or moved the generation");
        service.End();
        Assert(delivered.Count == 0 && service.Conversation == generation + 1, "active end did not just rotate the generation");

        void CheckFailure(Action operation)
        {
            var error = ExpectAdapterError(operation);
            Assert(delivered.Count == 1 && ReferenceEquals(delivered.Dequeue(), error) &&
                service.Conversation == generation, "failed operation changed the generation or lost its error");
        }
    }

    private static void KeepNoticesAcrossReplacement(ReciteDialogueAsset asset, ReciteDialogueAsset edited)
    {
        using var service = CreateService();
        var delivered = Observe(service);
        ReciteAdapterException failed = null;
        ReciteResumeFallback fallback = null;
        ReciteOutputBatch replacement = null;

        void Replace(ReciteLine _)
        {
            service.Line -= Replace;
            var snapshot = service.Snapshot();
            failed = ExpectAdapterError(() => service.SelectChoice("unknown"));
            service.End();
            var generation = service.Conversation;
            fallback = service.Resume(edited, snapshot, ReciteResumeLevel.Exact).Fallback;
            Assert(service.Conversation == generation, "nested fallback rotated the generation");

            // Queue a terminal batch without letting its ending begin.
            service.Start(asset, startBlock: "locked");
            service.End();
            replacement = service.Start(asset, startBlock: "relay");
            Assert(delivered.Count == 1, "nested operations reentered notification delivery");
        }

        service.Line += Replace;
        var opening = service.Start(asset);
        Assert(ReferenceEquals(delivered.Dequeue(), ((ReciteLineOutput)opening.Events[0]).Line) &&
            ReferenceEquals(delivered.Dequeue(), failed) && fallback != null &&
            ReferenceEquals(delivered.Dequeue(), fallback), "session replacement lost or reordered queued notices");
        TakeBatch(delivered, replacement);
        Assert(delivered.Count == 0, "replacement delivered stale gameplay or an ending that never began");
    }

    private static void KeepBegunEndingAcrossReplacement(ReciteDialogueAsset asset)
    {
        using var service = CreateService();
        var delivered = Observe(service);
        ReciteOutputBatch replacement = null;
        service.Ending += _ =>
        {
            service.End();
            replacement = service.Start(asset, startBlock: "relay");
        };
        service.Ending += delivered.Enqueue;

        var terminal = service.Start(asset, startBlock: "locked");
        TakeBatch(delivered, terminal);
        Assert(ReferenceEquals(delivered.Dequeue(), terminal.Events[terminal.Events.Count - 1]),
            "session replacement interrupted an ending that had begun");
        TakeBatch(delivered, replacement);
        Assert(delivered.Count == 0, "ending and replacement batches overlapped");
    }

    private static void StopAtDisposal(ReciteDialogueAsset asset)
    {
        using var service = CreateService();
        var delivered = Observe(service);
        service.Ending += _ =>
        {
            service.End();
            service.Start(asset, startBlock: "relay");
            service.Dispose();
        };
        service.Ending += _ => throw new InvalidOperationException("ending listener ran after disposal");
        TakeBatch(delivered, service.Start(asset, startBlock: "locked"));
        Assert(delivered.Count == 0 && !service.HasActiveSession, "disposal carried on draining gameplay");

        using var duringLine = CreateService();
        var observed = Observe(duringLine);
        duringLine.Line += _ => duringLine.Dispose();
        duringLine.Line += _ => throw new InvalidOperationException("line listener ran after disposal");
        duringLine.Start(asset);
        Assert(observed.Count == 1 && observed.Dequeue() is ReciteLine && !duringLine.HasActiveSession,
            "disposal did not abort the opening batch");
    }

    private static void RecoverAfterListenerThrows(ReciteDialogueAsset asset)
    {
        using var service = CreateService();
        var delivered = Observe(service);
        var listenerError = new ReciteAdapterException(ReciteStatus.Validation, "listener failed");
        void ThrowAfterQueueing(ReciteLine _)
        {
            service.RecheckPrompt();
            throw listenerError;
        }

        service.Line += ThrowAfterQueueing;
        var generation = service.Conversation;
        var thrown = ExpectAdapterError(() => service.Start(asset));
        Assert(ReferenceEquals(thrown, listenerError) && service.HasActiveSession &&
            service.Conversation == generation + 1 && delivered.Count == 1 && delivered.Dequeue() is ReciteLine,
            "throwing listener was treated as operation failure");
        service.Line -= ThrowAfterQueueing;
        TakeBatch(delivered, service.RecheckPrompt());
        Assert(delivered.Count == 0, "aborted delivery leaked queued gameplay into the next batch");

        service.Error += _ => throw listenerError;
        thrown = ExpectAdapterError(() => service.SelectChoice("unknown"));
        Assert(ReferenceEquals(thrown, listenerError) && delivered.Count == 1 &&
            !ReferenceEquals(delivered.Dequeue(), listenerError),
            "an error listener's exception was wrapped or reported as a second operation error");
    }

    private static ReciteAdapterException ExpectAdapterError(Action operation)
    {
        try { operation(); }
        catch (ReciteAdapterException error) { return error; }
        throw new InvalidOperationException("operation succeeded despite expected adapter failure");
    }
}
