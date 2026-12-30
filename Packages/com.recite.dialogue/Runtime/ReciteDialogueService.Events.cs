using System;
using System.Collections.Generic;
using System.Runtime.ExceptionServices;

namespace Recite.Unity
{
    public sealed partial class ReciteDialogueService
    {
        private readonly Queue<(object Payload, int? Conversation)> pendingEvents =
            new Queue<(object, int?)>();
        private bool drainingEvents;

        public event Action<ReciteLine> Line;
        public event Action<RecitePromptOutput> Prompt;
        public event Action<ReciteEffect> Effect;
        public event Action<ReciteEndOutput> Ending;
        public event Action<ReciteAdapterException> Error;
        public event Action<ReciteResumeFallback> ResumeFallback;

        private T RunOperation<T>(Func<T> operation)
        {
            ExceptionDispatchInfo failure;
            try
            {
                return operation();
            }
            catch (ReciteAdapterException error)
            {
                failure = ExceptionDispatchInfo.Capture(error);
            }

            PublishNotice(failure.SourceException);
            failure.Throw();
            return default;
        }

        private ReciteOutputBatch RunBatch(Func<ReciteOutputBatch> operation, bool beginsConversation = false)
        {
            var batch = RunOperation(operation);
            if (beginsConversation) Conversation++;
            PublishBatch(batch);
            return batch;
        }

        private void PublishBatch(ReciteOutputBatch batch)
        {
            if (disposed) return;
            foreach (var output in batch.Events)
                pendingEvents.Enqueue((output, Conversation));
            DrainEvents();
        }

        private void PublishNotice(object notice)
        {
            if (disposed) return;
            pendingEvents.Enqueue((notice, null));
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
                    var (payload, conversation) = pendingEvents.Dequeue();
                    if (conversation.HasValue && conversation.Value != Conversation) continue;

                    switch (payload)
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
                            // Once begun, an ending survives a session replacement.
                            Notify(Ending, ending, null);
                            break;
                        case ReciteAdapterException error:
                            Notify(Error, error, null);
                            break;
                        case ReciteResumeFallback fallback:
                            Notify(ResumeFallback, fallback, null);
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

        private void Notify<T>(Action<T> listeners, T payload, int? conversation)
        {
            if (listeners == null) return;
            foreach (Action<T> listener in listeners.GetInvocationList())
            {
                if (disposed || (conversation.HasValue && conversation.Value != Conversation)) break;
                listener(payload);
            }
        }
    }
}
