using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Events;

namespace Recite.Unity.GameObjects
{
    public sealed partial class ReciteDialogueRunner : MonoBehaviour, IReciteRunnerSink
    {
        private ReciteDialogueService service;
        private readonly EffectHandlers effects = new EffectHandlers();
        private readonly HashSet<string> checkedAssets = new HashSet<string>(StringComparer.Ordinal);

        [SerializeField]
        private ReciteCompiledAsset compiledAsset;

        [SerializeField]
        private string startBlock;

        [SerializeField]
        private string locale;

        [SerializeField]
        private string localeVariant;

        [SerializeField]
        [Tooltip("How far a save may move when the compiled asset changed since it was saved.")]
        private ReciteResumeLevel maxResumeLevel = ReciteResumeLevel.Relocated;

        [SerializeField]
        private ReciteOutputEvent output = new ReciteOutputEvent();

        [SerializeField]
        private ReciteLineEvent line = new ReciteLineEvent();

        [SerializeField]
        private RecitePromptEvent prompt = new RecitePromptEvent();

        [SerializeField]
        private ReciteEffectEvent effect = new ReciteEffectEvent();

        [SerializeField]
        private ReciteEndingEvent ending = new ReciteEndingEvent();

        [SerializeField]
        private ReciteResumeFallbackEvent resumeFallback = new ReciteResumeFallbackEvent();

        [SerializeField]
        private ReciteErrorEvent error = new ReciteErrorEvent();

        [SerializeField]
        private ReciteReloadedEvent reloaded = new ReciteReloadedEvent();

        [SerializeField]
        private ReciteEffectFailedEvent effectFailed = new ReciteEffectFailedEvent();

        public ReciteDialogueService Service => service ?? throw new InvalidOperationException("ReciteDialogueRunner is not awake yet");
        public ReciteOutputEvent Output => output;
        public ReciteLineEvent Line => line;
        public RecitePromptEvent Prompt => prompt;
        public ReciteEffectEvent Effect => effect;
        public ReciteEndingEvent Ending => ending;
        public ReciteErrorEvent Error => error;

        /// <summary>
        /// Raised when <see cref="Restore"/> cannot resume a save in the assigned
        /// asset. No session is active; the fallback carries the saved block and effects.
        /// </summary>
        public ReciteResumeFallbackEvent ResumeFallback => resumeFallback;

        /// <summary>
        /// Raised in the Editor when the running dialogue is rebuilt, with the lines and prompt on
        /// screen as they read now. Replace the text of the same IDs.
        /// </summary>
        public ReciteReloadedEvent Reloaded => reloaded;

        /// <summary>
        /// Raised when an effect had no handler, or its handler threw. A blocking effect has been
        /// failed, so the conversation continues.
        /// </summary>
        public ReciteEffectFailedEvent EffectFailed => effectFailed;

        /// <summary>
        /// Carries out an effect with <paramref name="handler"/>. Name the effect by its generated
        /// type: <c>AddEffect((GiveItemEffect give, ReciteAck ack) => { … })</c>. A blocking effect
        /// holds the conversation until the handler completes <c>ack</c>.
        /// </summary>
        public void AddEffect<TEffect>(Action<TEffect, ReciteAck> handler) where TEffect : struct, IReciteEffect
        {
            effects.Add(handler);
        }

        /// <summary>
        /// Leaves an effect for an event listener to handle by name. Deferred effects are
        /// available on the <see cref="Ending"/> payload.
        /// </summary>
        public void LeaveEffect(string name)
        {
            effects.Leave(name);
        }

        /// <inheritdoc cref="ReciteDialogueService.AddCondition{TCondition, TAnswer}"/>
        public void AddCondition<TCondition, TAnswer>(Func<TCondition, TAnswer> handler)
            where TCondition : struct, IReciteCondition<TAnswer>
        {
            Service.AddCondition(handler);
        }

        /// <summary>
        /// The effects and conditions <paramref name="asset"/> uses that have no handler, or that pass
        /// arguments the handler's type doesn't take. A test can check that this is empty.
        /// </summary>
        public IReadOnlyList<string> UnhandledCalls(ReciteDialogueAsset asset)
        {
            return Service.UnhandledCalls(asset, effects);
        }

        private void LogUnhandledCalls(ReciteCompiledAsset compiled, ReciteDialogueAsset asset)
        {
            if (effects.IsEmpty || !checkedAssets.Add(compiled.AssetId)) return;
            foreach (var problem in UnhandledCalls(asset))
                Debug.LogError(compiled.AssetId + ": " + problem, this);
        }

        public ReciteResumeLevel MaxResumeLevel { get => maxResumeLevel; set => maxResumeLevel = value; }

        private void Awake()
        {
            // NativeSession captures the creating thread; Unity field initializers
            // can run on a loading thread during scene deserialization.
            if (service == null) service = new ReciteDialogueService();
        }
        public ReciteCompiledAsset CompiledAsset { get => compiledAsset; set => compiledAsset = value; }

        public void StartDialogue()
        {
            if (!TryPrepareAsset(compiledAsset, out var asset)) return;
            Service.Start(asset, EmptyToNull(startBlock), EmptyToNull(locale), EmptyToNull(localeVariant), this);
        }

        public void SelectChoice(string choiceId) => Service.SelectChoice(choiceId, this);

        public void RecheckPrompt() => Service.RecheckPrompt(this);

        public void AcknowledgeEffect(string effectRequestId) =>
            Service.AcknowledgeEffect(effectRequestId, true, null, this);

        public void FailEffect(string effectRequestId, string failureReason) =>
            Service.AcknowledgeEffect(effectRequestId, false, failureReason, this);

        public ReciteSessionSnapshot Snapshot()
        {
            return Service.Snapshot();
        }

        /// <summary>
        /// Restores a save against the assigned asset, which may be a patched revision
        /// of the one it was saved against, within <see cref="MaxResumeLevel"/>.
        /// </summary>
        public void Restore(ReciteSessionSnapshot snapshot)
        {
            if (!TryPrepareAsset(compiledAsset, out var asset)) return;
            Service.Resume(asset, snapshot, maxResumeLevel, EmptyToNull(localeVariant), this);
        }

        private static string EmptyToNull(string value) => string.IsNullOrEmpty(value) ? null : value;

        private bool TryPrepareAsset(ReciteCompiledAsset compiled, out ReciteDialogueAsset asset)
        {
            ReciteAdapterException failure;
            try
            {
                if (compiled == null)
                    throw new ReciteAdapterException(ReciteStatus.AssetLoadOrDecode, "compiled Recite asset is not assigned");
                asset = compiled.ToDialogueAsset();
                LogUnhandledCalls(compiled, asset);
                return true;
            }
            catch (ReciteAdapterException exception)
            {
                failure = exception;
            }

            asset = null;
            if (service == null) error.Invoke(failure);
            else service.ReportRunnerError(failure, this);
            return false;
        }

#if UNITY_EDITOR
        private readonly List<string> shownLineIds = new List<string>();

        private void OnEnable()
        {
            ReciteCompiledAsset.Reimported += Reload;
        }

        private void Reload(ReciteCompiledAsset asset)
        {
            if (service == null || service.ActiveAssetInfo?.AssetId != asset.AssetId) return;
            checkedAssets.Remove(asset.AssetId);
            if (!TryPrepareAsset(asset, out var dialogue)) return;
            var result = service.Reload(dialogue, shownLineIds, this);
            if (result?.FallbackReason != null)
            {
                Debug.LogWarning("Recite kept the running dialogue on its old version (" +
                    result.FallbackReason + "). Start it again to play the new one.", this);
            }
        }

        partial void ForgetLines()
        {
            shownLineIds.Clear();
        }

        partial void RememberLines(ReciteOutputBatch batch)
        {
            var cleared = false;
            foreach (var item in batch.Events)
            {
                if (!(item is ReciteLineOutput line)) continue;
                if (!cleared) shownLineIds.Clear();
                cleared = true;
                shownLineIds.Add(line.Line.Id);
            }
        }
#endif

        // Only the Editor implements these, so players compile the calls away.
        partial void ForgetLines();

        partial void RememberLines(ReciteOutputBatch batch);

        // Unity calls OnDisable on scene exit and before script/domain reload.
        private void OnDisable()
        {
#if UNITY_EDITOR
            ReciteCompiledAsset.Reimported -= Reload;
#endif
            service?.End();
        }

        private void OnDestroy()
        {
            service?.Dispose();
        }

        void IReciteRunnerSink.BatchCommitted(ReciteOutputBatch batch, bool beginsConversation)
        {
            if (beginsConversation) ForgetLines();
            RememberLines(batch);
        }

        void IReciteRunnerSink.OnOutput(ReciteOutput item) => output.Invoke(item);

        void IReciteRunnerSink.OnTypedOutput(ReciteOutput item)
        {
            switch (item)
            {
                case ReciteLineOutput shown:
                    line.Invoke(shown.Line);
                    break;
                case RecitePromptOutput choices:
                    prompt.Invoke(choices);
                    break;
                case ReciteEffectOutput requested:
                    effect.Invoke(requested.Effect);
                    break;
                case ReciteEndOutput ended:
                    ending.Invoke(ended);
                    break;
            }
        }

        void IReciteRunnerSink.OnError(ReciteAdapterException exception) => error.Invoke(exception);

        void IReciteRunnerSink.OnResumeFallback(ReciteResumeFallback fallback) => resumeFallback.Invoke(fallback);

        void IReciteRunnerSink.OnReloaded(ReciteOutputBatch batch) => reloaded.Invoke(batch);

        void IReciteRunnerSink.DeliverEffect(ReciteEffect effect, int? conversation)
        {
            var problem = effects.Deliver(effect, (completed, reason) =>
                Service.AcknowledgeDelivery(effect, conversation, completed, reason, this));
            if (problem == null || !Service.CanDeliver(conversation)) return;
            Debug.LogError("The effect `" + effect.Function + "` was skipped: " + problem, this);
            effectFailed.Invoke(effect);
        }

        [Serializable]
        public sealed class ReciteOutputEvent : UnityEvent<ReciteOutput>
        {
        }

        [Serializable]
        public sealed class ReciteLineEvent : UnityEvent<ReciteLine>
        {
        }

        [Serializable]
        public sealed class RecitePromptEvent : UnityEvent<RecitePromptOutput>
        {
        }

        [Serializable]
        public sealed class ReciteEffectEvent : UnityEvent<ReciteEffect>
        {
        }

        [Serializable]
        public sealed class ReciteEndingEvent : UnityEvent<ReciteEndOutput>
        {
        }

        [Serializable]
        public sealed class ReciteReloadedEvent : UnityEvent<ReciteOutputBatch>
        {
        }

        [Serializable]
        public sealed class ReciteEffectFailedEvent : UnityEvent<ReciteEffect>
        {
        }

        [Serializable]
        public sealed class ReciteErrorEvent : UnityEvent<ReciteAdapterException>
        {
        }

        [Serializable]
        public sealed class ReciteResumeFallbackEvent : UnityEvent<ReciteResumeFallback>
        {
        }
    }
}
