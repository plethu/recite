using System;
using System.Collections.Generic;

// The part of Unity that ReciteDialogueRunner and an import's code use.
namespace UnityEngine
{
    public class MonoBehaviour { }

    [AttributeUsage(AttributeTargets.Field)]
    public sealed class SerializeFieldAttribute : Attribute { }

    public static class Debug
    {
        public static readonly List<string> Warnings = new List<string>();
        public static readonly List<string> Errors = new List<string>();

        public static void LogWarning(object message) => Warnings.Add(message.ToString());
        public static void LogWarning(object message, object context) => LogWarning(message);
        public static void LogError(object message, object context) => Errors.Add(message.ToString());
        public static void LogException(Exception error) => Errors.Add(error.ToString());
    }
}

namespace UnityEngine.Events
{
    public class UnityEvent<T>
    {
        private event Action<T> Listeners;

        public void AddListener(Action<T> listener) => Listeners += listener;
        public void Invoke(T value) => Listeners?.Invoke(value);
    }
}
