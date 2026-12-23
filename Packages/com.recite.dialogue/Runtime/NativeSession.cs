using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
using Recite.Unity.Native;

namespace Recite.Unity
{
    internal sealed class NativeSession : IDisposable
    {
        private readonly int ownerThread = Thread.CurrentThread.ManagedThreadId;
        private ulong assetHandle;
        private ulong sessionHandle;
        private bool disposed;
        private ReciteAssetInfo loadedInfo;
        private ReciteAssetInfo activeInfo;

        internal ulong Asset { get { CheckThread(); return assetHandle; } }
        internal ulong Session { get { CheckThread(); return sessionHandle; } }
        internal bool IsActive { get { CheckThread(); return sessionHandle != 0; } }
        internal ReciteAssetInfo ActiveInfo { get { CheckThread(); return activeInfo; } }

        internal void Load(ReciteDialogueAsset asset)
        {
            CheckThread();
            if (asset == null) throw new ArgumentNullException(nameof(asset));
            End();
            ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.AssetLoad(
                asset.BytesForNative, new UIntPtr((ulong)asset.BytesForNative.Length), out assetHandle));
            try { loadedInfo = ReciteAssetInfo.FromHandle(assetHandle); }
            catch { End(); throw; }
        }

        /// <summary>
        /// Changes whenever a conversation starts or ends. Effect IDs repeat when dialogue is played
        /// again, so an acknowledgement also needs this to find the right one.
        /// </summary>
        internal int Conversation { get; private set; }

        internal void Attach(ulong handle)
        {
            CheckThread();
            Conversation++;
            sessionHandle = handle;
            activeInfo = handle == 0 ? null : loadedInfo;
        }

        /// <summary>
        /// Continues the session using <paramref name="asset"/>. The batch is empty when it kept its own.
        /// </summary>
        internal void Reload(ReciteDialogueAsset asset, IReadOnlyList<string> shownLineIds,
            out ReciteNativeBridge.ReciteBuffer report, out ReciteNativeBridge.ReciteBuffer batch)
        {
            RequireActive();
            if (asset == null) throw new ArgumentNullException(nameof(asset));
            ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.AssetLoad(
                asset.BytesForNative, new UIntPtr((ulong)asset.BytesForNative.Length), out var candidate));
            var pins = new GCHandle[shownLineIds.Count];
            try
            {
                var info = ReciteAssetInfo.FromHandle(candidate);
                var pointers = new IntPtr[pins.Length];
                for (var index = 0; index < pins.Length; index++)
                {
                    var id = ReciteStringValidation.Validate(shownLineIds[index], nameof(shownLineIds));
                    pins[index] = GCHandle.Alloc(ReciteNativeBridge.ToUtf8NullTerminated(id), GCHandleType.Pinned);
                    pointers[index] = pins[index].AddrOfPinnedObject();
                }

                ReciteNativeBridge.ThrowIfError(ReciteNativeBridge.SessionReload(
                    sessionHandle, candidate, pointers, new UIntPtr((ulong)pointers.Length), out report, out batch));
                if (batch.Data != IntPtr.Zero)
                {
                    (assetHandle, candidate) = (candidate, assetHandle);
                    loadedInfo = info;
                    activeInfo = info;
                }
            }
            finally
            {
                foreach (var pin in pins)
                {
                    if (pin.IsAllocated) pin.Free();
                }
                ReciteNativeBridge.AssetFree(candidate);
            }
        }

        internal void RequireActive()
        {
            if (!IsActive) throw new ReciteAdapterException(ReciteStatus.NoActiveSession, "no Recite session is active");
        }

        internal void CheckThread()
        {
            if (Thread.CurrentThread.ManagedThreadId != ownerThread)
                throw new InvalidOperationException("Recite sessions must be used and disposed on their owner thread");
        }

        internal void End()
        {
            CheckThread();
            if (sessionHandle != 0) ReciteNativeBridge.SessionFree(sessionHandle);
            sessionHandle = 0;
            Conversation++;
            activeInfo = null;
            loadedInfo = null;
            if (assetHandle != 0) ReciteNativeBridge.AssetFree(assetHandle);
            assetHandle = 0;
        }

        public void Dispose()
        {
            CheckThread();
            if (disposed) return;
            End();
            disposed = true;
        }
    }
}
