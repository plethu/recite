using System;
using System.Collections.Generic;
using Recite.Unity.Native;

namespace Recite.Unity
{
    public sealed partial class ReciteDialogueService : IDisposable
    {
        private readonly NativeSession native = new NativeSession();
        private readonly ConditionCallbacks conditions = new ConditionCallbacks();
        private string localeVariant;
        private IReadOnlyList<ReciteInterpolationValue> interpolationValues = Array.Empty<ReciteInterpolationValue>();
        private NativePoCatalog poCatalog;
        private bool disposed;

        public bool HasActiveSession => native.IsActive;
        public ReciteAssetInfo ActiveAssetInfo => native.ActiveInfo;
        public void SetPoCatalog(IReadOnlyList<RecitePoDocument> documents)
        {
            ThrowIfDisposed();
            if (documents == null)
            {
                if (HasActiveSession)
                    ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionClearLocaleProvider(native.Session));
                poCatalog?.Dispose();
                poCatalog = null;
                return;
            }

            var candidate = new NativePoCatalog(documents);
            try
            {
                if (HasActiveSession)
                    ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSetCatalog(native.Session, candidate.Handle));
            }
            catch
            {
                candidate.Dispose();
                throw;
            }
            poCatalog?.Dispose();
            poCatalog = candidate;
        }

        public void SetLocaleVariant(string variant)
        {
            ThrowIfDisposed();
            var validated = ReciteStringValidation.Validate(variant, nameof(variant), allowNull: true, allowEmpty: true);
            var next = string.IsNullOrEmpty(validated) ? null : validated;
            if (HasActiveSession)
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSetLocaleVariant(
                    native.Session, ReciteNativeBridge.ToUtf8NullTerminated(next)));
            localeVariant = next;
        }

        public void SetInterpolationValues(IReadOnlyList<ReciteInterpolationValue> values)
        {
            ThrowIfDisposed();
            var copied = CopyInterpolationValues(values);
            if (HasActiveSession)
            {
                using (var nativeValues = new ReciteNativeBridge.InterpolationValueBuffer(copied))
                {
                    ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSetInterpolationValues(
                        native.Session,
                        nativeValues.Pointer,
                        nativeValues.Length));
                }
            }

            interpolationValues = copied;
        }

        public void RegisterCondition(string name, Func<IReadOnlyList<object>, bool> handler)
        {
            ThrowIfDisposed();
            conditions.RegisterCondition(name, handler);
        }
        public void RegisterConditionValue(string name, Func<IReadOnlyList<object>, ReciteConditionValue> handler)
        {
            ThrowIfDisposed();
            conditions.RegisterConditionValue(name, handler);
        }
        public void RegisterTypedCondition(string name, Func<IReadOnlyList<ReciteConditionArgument>, bool> handler)
        {
            ThrowIfDisposed();
            conditions.RegisterTypedCondition(name, handler);
        }
        public void RegisterTypedConditionValue(string name, Func<IReadOnlyList<ReciteConditionArgument>, ReciteConditionValue> handler)
        {
            ThrowIfDisposed();
            conditions.RegisterTypedConditionValue(name, handler);
        }


        /// <summary>
        /// Answers a condition with <paramref name="handler"/>. Name the condition by its generated
        /// type: <c>AddCondition((HasItemCondition has) => items.Contains(has.Item))</c>.
        /// </summary>
        public void AddCondition<TCondition, TAnswer>(Func<TCondition, TAnswer> handler)
            where TCondition : struct, IReciteCondition<TAnswer>
        {
            ThrowIfDisposed();
            conditions.Add(handler);
        }

        /// <summary>
        /// Changes when a conversation starts or ends. Effect IDs can repeat across conversations.
        /// </summary>
        internal int Conversation { get; private set; }

        /// <summary>The calls <paramref name="asset"/> makes that have no handler or don't fit it.</summary>
        internal IReadOnlyList<string> UnhandledCalls(ReciteDialogueAsset asset, EffectHandlers effects)
        {
            ThrowIfDisposed();
            if (asset == null) throw new ArgumentNullException(nameof(asset));
            ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.AssetLoad(
                asset.BytesForNative, new UIntPtr((ulong)asset.BytesForNative.Length), out var handle));
            ReciteNativeBridge.ReciteBuffer buffer;
            try { ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.AssetCalls(handle, out buffer)); }
            finally { ReciteNativeBridge.AssetFree(handle); }
            var calls = OutputDecoder.DecodeAssetCalls(ref buffer);
            var problems = new List<string>();
            void Add(string problem)
            {
                if (problem != null && !problems.Contains(problem)) problems.Add(problem);
            }
            foreach (var call in calls.Effects) Add(effects.Problem(call.Function, call.Arguments));
            foreach (var call in calls.Conditions) Add(conditions.Problem(call.Function, call.Arguments));
            return problems;
        }

        public ReciteOutputBatch Start(ReciteDialogueAsset asset, string startBlock = null, string locale = null, string variant = null) =>
            Start(asset, startBlock, locale, variant, null);

        internal ReciteOutputBatch Start(
            ReciteDialogueAsset asset, string startBlock, string locale, string variant, IReciteRunnerSink runner) =>
            RunBatch(() => StartSession(asset, startBlock, locale, variant), runner, beginsConversation: true);

        private ReciteOutputBatch StartSession(ReciteDialogueAsset asset, string startBlock, string locale, string variant)
        {
            ThrowIfDisposed();
            if (HasActiveSession)
            {
                throw new ReciteAdapterException(ReciteStatus.SessionAlreadyActive, "a Recite session is already active");
            }

            if (!string.IsNullOrEmpty(locale))
            {
                ReciteStringValidation.ValidateLocale(locale, nameof(locale));
            }
            var previousVariant = localeVariant;
            var requestedVariant = variant == null ? previousVariant :
                ReciteStringValidation.Validate(variant, nameof(variant), allowEmpty: true);
            SetStoredVariant(string.IsNullOrEmpty(requestedVariant) ? null : requestedVariant);
            try
            {
                native.Load(asset);
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionCreate(native.Asset, ReciteNativeBridge.ToUtf8NullTerminated(startBlock), ReciteNativeBridge.ToUtf8NullTerminated(locale), out var createdSession));
                native.Attach(createdSession);
                return ConfigureAndBegin();
            }
            catch
            {
                CloseSession();
                SetStoredVariant(previousVariant);
                throw;
            }
        }

        public ReciteOutputBatch SelectChoice(string choiceId) => SelectChoice(choiceId, null);

        internal ReciteOutputBatch SelectChoice(string choiceId, IReciteRunnerSink runner) =>
            RunBatch(() => Choose(choiceId), runner);

        private ReciteOutputBatch Choose(string choiceId)
        {
            ThrowIfDisposed();
            native.RequireActive();
            ReciteStringValidation.Validate(choiceId, nameof(choiceId));
            ReciteNativeBridge.ReciteBuffer batch;
            try
            {
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionChoose(native.Session, ReciteNativeBridge.ToUtf8NullTerminated(choiceId), out batch));
            }
            finally
            {
                conditions.ReleaseBorrowedResults();
            }
            return OutputDecoder.DecodeBatch(ref batch);
        }

        /// <summary>
        /// Checks the waiting prompt's conditions again, for after the game changes state the prompt
        /// may depend on, and returns the prompt with the availability they give now.
        /// </summary>
        public ReciteOutputBatch RecheckPrompt() => RecheckPrompt(null);

        internal ReciteOutputBatch RecheckPrompt(IReciteRunnerSink runner) => RunBatch(Recheck, runner);

        private ReciteOutputBatch Recheck()
        {
            ThrowIfDisposed();
            native.RequireActive();
            ReciteNativeBridge.ReciteBuffer batch;
            try
            {
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionRecheckPrompt(native.Session, out batch));
            }
            finally
            {
                conditions.ReleaseBorrowedResults();
            }
            return OutputDecoder.DecodeBatch(ref batch);
        }

        public ReciteOutputBatch AcknowledgeEffect(string effectRequestId, bool completed = true, string failureReason = null) =>
            AcknowledgeEffect(effectRequestId, completed, failureReason, null);

        internal ReciteOutputBatch AcknowledgeEffect(
            string effectRequestId, bool completed, string failureReason, IReciteRunnerSink runner) =>
            RunBatch(() => Acknowledge(effectRequestId, completed, failureReason), runner);

        private ReciteOutputBatch Acknowledge(string effectRequestId, bool completed, string failureReason)
        {
            ThrowIfDisposed();
            native.RequireActive();
            ReciteStringValidation.Validate(effectRequestId, nameof(effectRequestId));
            ReciteStringValidation.Validate(failureReason, nameof(failureReason), allowNull: true, allowEmpty: true);
            ReciteNativeBridge.ReciteBuffer batch;
            try
            {
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionAcknowledgeEffect(
                    native.Session,
                    ReciteNativeBridge.ToUtf8NullTerminated(effectRequestId),
                    completed ? (byte)1 : (byte)0,
                    ReciteNativeBridge.ToUtf8NullTerminated(failureReason),
                    out batch));
            }
            finally
            {
                conditions.ReleaseBorrowedResults();
            }
            var result = OutputDecoder.DecodeBatch(ref batch);
            pendingBlockingEffect = null;
            return result;
        }

        public ReciteSessionSnapshot Snapshot()
        {
            ThrowIfDisposed();
            native.RequireActive();
            ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSnapshot(native.Session, out var buffer));
            return new ReciteSessionSnapshot(ReciteNativeBridge.CopyAndFree(ref buffer));
        }

        /// <summary>
        /// Restores a save against the exact asset it was saved against. Any change
        /// to the compiled asset throws <see cref="ReciteStatus.SaveLoadIncompatibility"/>;
        /// use <see cref="Resume"/> to load saves after a patch.
        /// </summary>
        public ReciteOutputBatch Restore(ReciteDialogueAsset asset, ReciteSessionSnapshot snapshot, string variant = null) =>
            RunBatch(() => RestoreSession(asset, snapshot, variant), beginsConversation: true);

        private ReciteOutputBatch RestoreSession(ReciteDialogueAsset asset, ReciteSessionSnapshot snapshot, string variant)
        {
            ThrowIfDisposed();
            if (snapshot == null)
            {
                throw new ArgumentNullException(nameof(snapshot));
            }

            if (HasActiveSession)
            {
                throw new ReciteAdapterException(ReciteStatus.SessionAlreadyActive, "a Recite session is already active");
            }

            var previousVariant = localeVariant;
            var requestedVariant = variant == null ? previousVariant :
                ReciteStringValidation.Validate(variant, nameof(variant), allowEmpty: true);
            SetStoredVariant(string.IsNullOrEmpty(requestedVariant) ? null : requestedVariant);
            try
            {
                native.Load(asset);
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionPrepareRestore(
                    native.Asset, snapshot.Bytes, new UIntPtr((ulong)snapshot.Bytes.Length), out var restoredSession));
                native.Attach(restoredSession);
                return ConfigureAndBegin();
            }
            catch
            {
                CloseSession();
                SetStoredVariant(previousVariant);
                throw;
            }
        }

        /// <summary>
        /// Restores a save against <paramref name="asset"/>, which may be a patched
        /// revision of the asset it was saved against. A resumed save is active and
        /// its first batch re-presents a pending prompt or re-emits a pending
        /// blocking effect. A fallback leaves no active session and returns the
        /// saved block, deferred effects and pending effect.
        /// </summary>
        public ReciteRestoreResult Resume(
            ReciteDialogueAsset asset,
            ReciteSessionSnapshot snapshot,
            ReciteResumeLevel maxLevel = ReciteResumeLevel.Relocated,
            string variant = null) => Resume(asset, snapshot, maxLevel, variant, null);

        internal ReciteRestoreResult Resume(
            ReciteDialogueAsset asset, ReciteSessionSnapshot snapshot, ReciteResumeLevel maxLevel, string variant,
            IReciteRunnerSink runner)
        {
            var result = RunOperation(() => ResumeSession(asset, snapshot, maxLevel, variant), runner);
            if (result == null) return null;
            if (result.IsResumed)
                CommitBatch(result.Batch, runner, beginsConversation: true);
            else
                PublishNotice(result.Fallback, runner);
            return result;
        }

        private ReciteRestoreResult ResumeSession(
            ReciteDialogueAsset asset, ReciteSessionSnapshot snapshot, ReciteResumeLevel maxLevel, string variant)
        {
            ThrowIfDisposed();
            if (snapshot == null)
            {
                throw new ArgumentNullException(nameof(snapshot));
            }

            if (HasActiveSession)
            {
                throw new ReciteAdapterException(ReciteStatus.SessionAlreadyActive, "a Recite session is already active");
            }

            var previousVariant = localeVariant;
            var requestedVariant = variant == null ? previousVariant :
                ReciteStringValidation.Validate(variant, nameof(variant), allowEmpty: true);
            SetStoredVariant(string.IsNullOrEmpty(requestedVariant) ? null : requestedVariant);
            try
            {
                native.Load(asset);
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionPrepareResume(
                    native.Asset,
                    snapshot.Bytes,
                    new UIntPtr((ulong)snapshot.Bytes.Length),
                    (uint)maxLevel,
                    out var resumedSession,
                    out var reportBuffer));
                // Own the prepared session before decoding, so a report that
                // fails to decode still frees it.
                if (resumedSession != 0)
                {
                    native.Attach(resumedSession);
                }

                var payload = OutputDecoder.DecodeResumeReport(ref reportBuffer);
                if (payload.Fallback != null)
                {
                    CloseSession();
                    SetStoredVariant(previousVariant);
                    return ReciteRestoreResult.FellBack(payload.Fallback);
                }

                return ReciteRestoreResult.Resumed(payload.Report, ConfigureAndBegin());
            }
            catch
            {
                CloseSession();
                SetStoredVariant(previousVariant);
                throw;
            }
        }

        /// <summary>
        /// Continues the running session from the same line using a rebuilt revision of its asset.
        /// <see cref="GameObjects.ReciteDialogueRunner"/> does this for you in the Editor. When it
        /// throws, the session keeps playing the asset it had.
        /// </summary>
        /// <param name="shownLineIds">The lines on screen, to get back as they read now.</param>
        public ReciteReloadResult Reload(ReciteDialogueAsset asset, IReadOnlyList<string> shownLineIds)
        {
            ThrowIfDisposed();
            if (shownLineIds == null)
            {
                throw new ArgumentNullException(nameof(shownLineIds));
            }

            ReciteNativeBridge.ReciteBuffer report;
            ReciteNativeBridge.ReciteBuffer batch;
            try
            {
                native.Reload(asset, shownLineIds, out report, out batch);
            }
            finally
            {
                conditions.ReleaseBorrowedResults();
            }

            var hasBatch = batch.Data != IntPtr.Zero;
            var batchBytes = ReciteNativeBridge.CopyAndFree(ref batch);
            var fallbackReason = OutputDecoder.DecodeReloadFallbackReason(ref report);
            return new ReciteReloadResult(
                hasBatch ? OutputDecoder.DecodeBatchBytes(batchBytes) : null, fallbackReason);
        }

        internal ReciteReloadResult Reload(
            ReciteDialogueAsset asset, IReadOnlyList<string> shownLineIds, IReciteRunnerSink runner)
        {
            var result = RunOperation(() => Reload(asset, shownLineIds), runner, runnerOnly: true);
            if (result?.Batch != null)
            {
                pendingEvents.Enqueue((result.Batch, Conversation, runner, true));
                DrainEvents();
            }
            return result;
        }

        private ReciteOutputBatch ConfigureAndBegin()
        {
            SetNativeInterpolationValues();
            if (localeVariant != null)
            {
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSetLocaleVariant(
                    native.Session, ReciteNativeBridge.ToUtf8NullTerminated(localeVariant)));
            }
            conditions.Register(native.Session);
            if (poCatalog != null)
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSetCatalog(native.Session, poCatalog.Handle));
            ReciteNativeBridge.ReciteBuffer batch;
            try
            {
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionBegin(native.Session, out batch));
            }
            finally
            {
                conditions.ReleaseBorrowedResults();
            }
            return OutputDecoder.DecodeBatch(ref batch);
        }

        public void End()
        {
            var wasActive = HasActiveSession;
            CloseSession();
            pendingBlockingEffect = null;
            if (wasActive) Conversation++;
        }

        private void CloseSession()
        {
            native.End();
            conditions.ReleaseBorrowedResults();
        }

        public void Dispose()
        {
            native.CheckThread();
            if (disposed) return;
            if (HasActiveSession) End();
            native.Dispose();
            conditions.Dispose();
            poCatalog?.Dispose();
            disposed = true;
            pendingEvents.Clear();
        }

        private void SetNativeInterpolationValues()
        {
            using (var nativeValues = new ReciteNativeBridge.InterpolationValueBuffer(interpolationValues))
            {
                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionSetInterpolationValues(
                    native.Session,
                    nativeValues.Pointer,
                    nativeValues.Length));
            }
        }

        private static IReadOnlyList<ReciteInterpolationValue> CopyInterpolationValues(
            IReadOnlyList<ReciteInterpolationValue> values)
        {
            if (values == null)
            {
                throw new ArgumentNullException(nameof(values));
            }

            var copied = new List<ReciteInterpolationValue>(values.Count);
            var names = new HashSet<string>(StringComparer.Ordinal);
            foreach (var value in values)
            {
                if (value == null)
                {
                    throw new ArgumentException("interpolation values cannot contain null entries", nameof(values));
                }
                if (!names.Add(value.Name))
                {
                    throw new ArgumentException("interpolation value names must be unique", nameof(values));
                }
                copied.Add(value);
            }
            return copied;
        }

        internal static ReciteOutputBatch DecodeBatchBytes(byte[] bytes) => OutputDecoder.DecodeBatchBytes(bytes);

        internal ReciteNativeBridge.ReciteConditionResult EvaluateCondition(IntPtr queryPtr, IntPtr userdata) => conditions.EvaluateCondition(queryPtr, userdata);
        private void SetStoredVariant(string value) { localeVariant = value; }

        private void ThrowIfDisposed()
        {
            native.CheckThread();
            if (disposed) throw new ObjectDisposedException(nameof(ReciteDialogueService));
        }
    }

    public sealed class ReciteConditionValue
    {
        private ReciteConditionValue(bool boolValue, string enumVariant, bool isEnum)
        {
            BoolValue = boolValue;
            EnumVariant = enumVariant;
            IsEnum = isEnum;
        }

        public bool BoolValue { get; }

        public string EnumVariant { get; }

        public bool IsEnum { get; }

        public static ReciteConditionValue Bool(bool value)
        {
            return new ReciteConditionValue(value, null, false);
        }

        public static ReciteConditionValue Enum(string variant)
        {
            return new ReciteConditionValue(false, variant ?? string.Empty, true);
        }
    }
}
