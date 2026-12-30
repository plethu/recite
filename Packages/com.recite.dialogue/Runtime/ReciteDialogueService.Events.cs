using System;
using System.Collections.Generic;
using System.Runtime.ExceptionServices;

namespace Recite.Unity
{
    internal interface IReciteRunnerSink
    {
        void BatchCommitted(ReciteOutputBatch batch, bool beginsConversation);
        void OnOutput(ReciteOutput output);
        void OnTypedOutput(ReciteOutput output);
        void OnError(ReciteAdapterException error);
        void OnResumeFallback(ReciteResumeFallback fallback);
        void OnReloaded(ReciteOutputBatch batch);
        void DeliverEffect(ReciteEffect effect, int? conversation);
    }

    public sealed partial class ReciteDialogueService
    {
        private readonly Queue<(object Payload, int? Conversation, IReciteRunnerSink Runner, bool RunnerOnly)> pendingEvents =
            new Queue<(object, int?, IReciteRunnerSink, bool)>();
        private bool drainingEvents;

        // A request ID can repeat even within one conversation.
        private ReciteEffect pendingBlockingEffect;

        public event Action<ReciteLine> Line;
        public event Action<RecitePromptOutput> Prompt;
        public event Action<ReciteEffect> Effect;
        public event Action<ReciteEndOutput> Ending;
        public event Action<ReciteAdapterException> Error;
        public event Action<ReciteResumeFallback> ResumeFallback;

        private T RunOperation<T>(Func<T> operation, IReciteRunnerSink runner, bool runnerOnly = false) where T : class
        {
            ReciteAdapterException failure;
            try
            {
                return operation();
            }
            catch (ReciteAdapterException error)
            {
                failure = error;
            }

            var rethrow = runner == null ? ExceptionDispatchInfo.Capture(failure) : null;
            PublishNotice(failure, runner, runnerOnly);
            rethrow?.Throw();
            return null;
        }

        private ReciteOutputBatch RunBatch(
            Func<ReciteOutputBatch> operation, IReciteRunnerSink runner = null, bool beginsConversation = false)
        {
            var batch = RunOperation(operation, runner);
            if (batch != null) CommitBatch(batch, runner, beginsConversation);
            return batch;
        }

        private void CommitBatch(ReciteOutputBatch batch, IReciteRunnerSink runner, bool beginsConversation)
        {
            if (disposed) return;
            if (beginsConversation) Conversation++;
            foreach (var output in batch.Events)
            {
                if (output is ReciteEffectOutput request && request.Effect.Mode == "blocking")
                    pendingBlockingEffect = request.Effect;
                pendingEvents.Enqueue((output, Conversation, runner, false));
            }

            runner?.BatchCommitted(batch, beginsConversation);
            DrainEvents();
        }

        internal void ReportRunnerError(ReciteAdapterException error, IReciteRunnerSink runner) =>
            PublishNotice(error, runner, runnerOnly: true);

        private void PublishNotice(object notice, IReciteRunnerSink runner, bool runnerOnly = false)
        {
            native.CheckThread();
            if (disposed) return;
            pendingEvents.Enqueue((notice, null, runner, runnerOnly));
            DrainEvents();
        }

        private void DrainEvents()
        {
            if (drainingEvents) return;
            drainingEvents = true;
            try
            {
                while (!disposed && pendingEvents.Count != 0)
                {
                    var (payload, conversation, runner, runnerOnly) = pendingEvents.Dequeue();
                    if (!CanDeliver(conversation)) continue;

                    switch (payload)
                    {
                        case ReciteOutput output:
                            DeliverOutput(output, conversation, runner);
                            break;
                        case ReciteAdapterException error:
                            runner?.OnError(error);
                            if (!runnerOnly) Notify(Error, error, null);
                            break;
                        case ReciteResumeFallback fallback:
                            runner?.OnResumeFallback(fallback);
                            Notify(ResumeFallback, fallback, null);
                            break;
                        case ReciteOutputBatch reloaded:
                            runner.OnReloaded(reloaded);
                            break;
                    }
                }
            }
            finally
            {
                pendingEvents.Clear();
                drainingEvents = false;
            }
        }

        private void DeliverOutput(ReciteOutput output, int? conversation, IReciteRunnerSink runner)
        {
            // An ending that has begun owns its notifications and deferred effects.
            if (output is ReciteEndOutput) conversation = null;
            runner?.OnOutput(output);
            if (!CanDeliver(conversation)) return;
            runner?.OnTypedOutput(output);

            switch (output)
            {
                case ReciteLineOutput line:
                    Notify(Line, line.Line, conversation);
                    break;
                case RecitePromptOutput prompt:
                    Notify(Prompt, prompt, conversation);
                    break;
                case ReciteEffectOutput effect:
                    Notify(Effect, effect.Effect, conversation);
                    break;
                case ReciteEndOutput ending:
                    Notify(Ending, ending, conversation);
                    break;
            }

            if (runner == null) return;
            foreach (var effect in EffectHandlers.Requested(output))
            {
                if (!CanDeliver(conversation)) break;
                if (effect.Mode == "blocking" && !ReferenceEquals(effect, pendingBlockingEffect)) continue;
                runner.DeliverEffect(effect, conversation);
            }
        }

        private void Notify<T>(Action<T> listeners, T payload, int? conversation)
        {
            if (listeners == null) return;
            foreach (Action<T> listener in listeners.GetInvocationList())
            {
                if (!CanDeliver(conversation)) break;
                listener(payload);
            }
        }

        internal bool CanDeliver(int? conversation) =>
            !disposed && (!conversation.HasValue || conversation.Value == Conversation);

        internal void AcknowledgeDelivery(
            ReciteEffect effect, int? conversation, bool completed, string reason, IReciteRunnerSink runner)
        {
            native.CheckThread();
            if (CanDeliver(conversation) && ReferenceEquals(effect, pendingBlockingEffect))
                AcknowledgeEffect(effect.Id, completed, reason, runner);
        }
    }
}
