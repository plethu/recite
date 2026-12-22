namespace Recite.Unity
{
    /// <summary>What <see cref="ReciteDialogueService.Reload"/> did to the running session.</summary>
    public sealed class ReciteReloadResult
    {
        internal ReciteReloadResult(ReciteOutputBatch batch, string fallbackReason)
        {
            Batch = batch;
            FallbackReason = fallbackReason;
        }

        /// <summary>
        /// The lines and prompt on screen as they read now. Null when the session kept the asset it
        /// was playing.
        /// </summary>
        public ReciteOutputBatch Batch { get; }

        /// <summary>
        /// Why the session couldn't move, as in <see cref="ReciteResumeFallback.Reason"/>. Null when
        /// it moved or already played this asset.
        /// </summary>
        public string FallbackReason { get; }
    }
}
