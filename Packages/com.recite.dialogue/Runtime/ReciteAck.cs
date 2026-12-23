using System;

namespace Recite.Unity
{
    /// <summary>
    /// Lets a conversation continue after a blocking effect. Keep it until an animation ends, if you
    /// need to. It works once, and does nothing if its conversation has ended since or if the effect
    /// wasn't blocking.
    /// </summary>
    public sealed class ReciteAck
    {
        private Action<bool, string> acknowledge;

        internal ReciteAck(Action<bool, string> acknowledge)
        {
            this.acknowledge = acknowledge;
        }

        public void Complete() => Send(true, null);

        /// <summary>
        /// The conversation continues as it does after <see cref="Complete"/>. To take another path,
        /// have the dialogue ask a condition.
        /// </summary>
        public void Fail(string reason) => Send(false, reason);

        private void Send(bool completed, string reason)
        {
            var send = acknowledge;
            acknowledge = null;
            send?.Invoke(completed, reason);
        }
    }
}
