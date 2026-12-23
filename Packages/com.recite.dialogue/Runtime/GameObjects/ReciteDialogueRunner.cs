using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Events;

namespace Recite.Unity.GameObjects
{
    public sealed partial class ReciteDialogueRunner : MonoBehaviour
    {
        private ReciteDialogueService service;
        private readonly EffectHandlers effects = new EffectHandlers();
        private readonly HashSet<string> checkedAssets = new HashSet<string>(StringComparer.Ordinal);
        private readonly Queue<(ReciteOutputBatch Batch, int Conversation)> pendingOutput = new Queue<(ReciteOutputBatch, int)>();
        private bool emitting;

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
        private ReciteResumeFallbackEvent resumeFallback = new ReciteResumeFallbackEvent();

        [SerializeField]
        private ReciteErrorEvent error = new ReciteErrorEvent();

        [SerializeField]
        private ReciteReloadedEvent reloaded = new ReciteReloadedEvent();

        [SerializeField]
        private ReciteEffectFailedEvent effectFailed = new ReciteEffectFailedEvent();

        public ReciteDialogueService Service => service ?? throw new InvalidOperationException("ReciteDialogueRunner is not awake yet");
        public ReciteOutputEvent Output => output;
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

        /// <summary>Leaves an effect for a listener on <see cref="Output"/> to handle by name.</summary>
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

        private void LogUnhandledCalls(ReciteDialogueAsset asset)
        {
            if (effects.IsEmpty || !checkedAssets.Add(compiledAsset.AssetId)) return;
            foreach (var problem in UnhandledCalls(asset))
                Debug.LogError(compiledAsset.AssetId + ": " + problem, this);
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
            if (compiledAsset == null)
            {
                EmitError(new ReciteAdapterException(ReciteStatus.AssetLoadOrDecode, "compiled Recite asset is not assigned"));
                return;
            }

            try
            {
                var asset = compiledAsset.ToDialogueAsset();
                LogUnhandledCalls(asset);
                var batch = Service.Start(asset, string.IsNullOrEmpty(startBlock) ? null : startBlock, string.IsNullOrEmpty(locale) ? null : locale, string.IsNullOrEmpty(localeVariant) ? null : localeVariant);
                ForgetLines();
                Emit(batch);
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
            }
        }

        public void SelectChoice(string choiceId)
        {
            try
            {
                Emit(Service.SelectChoice(choiceId));
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
            }
        }

        public void RecheckPrompt()
        {
            try
            {
                Emit(Service.RecheckPrompt());
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
            }
        }

        public void AcknowledgeEffect(string effectRequestId)
        {
            try
            {
                Emit(Service.AcknowledgeEffect(effectRequestId));
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
            }
        }

        public void FailEffect(string effectRequestId, string failureReason)
        {
            try
            {
                Emit(Service.AcknowledgeEffect(effectRequestId, false, failureReason));
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
            }
        }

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
            if (compiledAsset == null)
            {
                EmitError(new ReciteAdapterException(ReciteStatus.AssetLoadOrDecode, "compiled Recite asset is not assigned"));
                return;
            }

            try
            {
                var asset = compiledAsset.ToDialogueAsset();
                LogUnhandledCalls(asset);
                var result = Service.Resume(
                    asset,
                    snapshot,
                    maxResumeLevel,
                    string.IsNullOrEmpty(localeVariant) ? null : localeVariant);
                if (result.IsResumed)
                {
                    ForgetLines();
                    Emit(result.Batch);
                }
                else
                {
                    resumeFallback.Invoke(result.Fallback);
                }
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
            }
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
            try
            {
                checkedAssets.Remove(asset.AssetId);
                LogUnhandledCalls(asset.ToDialogueAsset());
                var result = service.Reload(asset.ToDialogueAsset(), shownLineIds);
                if (result.Batch != null)
                {
                    reloaded.Invoke(result.Batch);
                }
                else if (result.FallbackReason != null)
                {
                    Debug.LogWarning("Recite kept the running dialogue on its old version (" +
                        result.FallbackReason + "). Start it again to play the new one.", this);
                }
            }
            catch (ReciteAdapterException ex)
            {
                EmitError(ex);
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
            ForgetLines();
            pendingOutput.Clear();
            service?.End();
        }

        private void OnDestroy()
        {
            pendingOutput.Clear();
            service?.Dispose();
        }

        private void Emit(ReciteOutputBatch batch)
        {
            RememberLines(batch);
            pendingOutput.Enqueue((batch, Service.Conversation));
            if (emitting) return;
            emitting = true;
            try
            {
                while (pendingOutput.Count != 0)
                {
                    var (next, conversation) = pendingOutput.Dequeue();
                    foreach (var item in next.Events)
                    {
                        output.Invoke(item);
                        foreach (var effect in EffectHandlers.Requested(item)) Deliver(effect, conversation);
                    }
                }
            }
            finally
            {
                // A throwing UnityEvent listener aborts this delivery. Do not
                // replay stale output during a later operation.
                pendingOutput.Clear();
                emitting = false;
            }
        }

        private void Deliver(ReciteEffect effect, int conversation)
        {
            var problem = effects.Deliver(effect, (completed, reason) =>
            {
                if (Service.Conversation != conversation) return;
                if (completed) AcknowledgeEffect(effect.Id);
                else FailEffect(effect.Id, reason);
            });
            if (problem == null) return;
            Debug.LogError("The effect `" + effect.Function + "` was skipped: " + problem, this);
            effectFailed.Invoke(effect);
        }

        private void EmitError(ReciteAdapterException exception)
        {
            error.Invoke(exception);
        }

        [Serializable]
        public sealed class ReciteOutputEvent : UnityEvent<ReciteOutput>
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
