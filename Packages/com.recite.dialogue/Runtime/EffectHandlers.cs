using System;
using System.Collections.Generic;

namespace Recite.Unity
{
    // Hands each effect to the handler for its generated type.
    internal sealed class EffectHandlers
    {
        private sealed class Handler
        {
            internal Action<IReadOnlyList<ReciteConditionArgument>> Check;
            internal Action<IReadOnlyList<ReciteConditionArgument>, ReciteAck> Run;
        }

        private readonly Dictionary<string, Handler> handlers = new Dictionary<string, Handler>(StringComparer.Ordinal);
        private readonly HashSet<string> left = new HashSet<string>(StringComparer.Ordinal);

        internal bool IsEmpty => handlers.Count == 0;

        internal void Add<TEffect>(Action<TEffect, ReciteAck> handler) where TEffect : struct, IReciteEffect
        {
            if (handler == null) throw new ArgumentNullException(nameof(handler));
            handlers[default(TEffect).Name] = new Handler
            {
                Check = arguments => ReciteArguments.ReadEffect<TEffect>(arguments),
                Run = (arguments, ack) => handler(ReciteArguments.ReadEffect<TEffect>(arguments), ack)
            };
        }

        internal void Leave(string name)
        {
            left.Add(ReciteStringValidation.Validate(name, nameof(name)));
        }

        /// <summary>The effects an output asks the game for.</summary>
        internal static IReadOnlyList<ReciteEffect> Requested(ReciteOutput output)
        {
            switch (output)
            {
                case ReciteEffectOutput requested: return new[] { requested.Effect };
                case ReciteEndOutput end: return end.DeferredEffects;
                default: return Array.Empty<ReciteEffect>();
            }
        }

        /// <summary>
        /// Runs the effect's handler. When it can't, fails the effect so the conversation continues,
        /// and returns why.
        /// </summary>
        internal Exception Deliver(ReciteEffect effect, Action<bool, string> acknowledge)
        {
            if (IsEmpty || left.Contains(effect.Function)) return null;
            var ack = new ReciteAck(effect.Mode == "blocking" ? acknowledge : null);
            try
            {
                if (!handlers.TryGetValue(effect.Function, out var handler))
                    throw new InvalidOperationException("it has no handler");
                handler.Run(ToArguments(effect.Args), ack);
                return null;
            }
            catch (Exception problem)
            {
                ack.Fail(problem.Message);
                return problem;
            }
        }

        /// <summary>Why the call can't be handled, or null when it can.</summary>
        internal string Problem(string name, IReadOnlyList<ReciteConditionArgument> arguments)
        {
            if (left.Contains(name)) return null;
            if (!handlers.TryGetValue(name, out var handler)) return "effect `" + name + "` has no handler";
            try
            {
                handler.Check(arguments);
                return null;
            }
            catch (ReciteArgumentException error)
            {
                return "effect `" + name + "`: " + error.Message;
            }
        }

        private static IReadOnlyList<ReciteConditionArgument> ToArguments(IReadOnlyList<ReciteTaggedValue> values)
        {
            var arguments = new List<ReciteConditionArgument>(values.Count);
            foreach (var value in values) arguments.Add(ToArgument(value));
            return arguments;
        }

        private static ReciteConditionArgument ToArgument(ReciteTaggedValue value)
        {
            switch (value.Value)
            {
                case string text when value.Kind == "identifier": return ReciteConditionArgument.Identifier(text);
                case string text: return ReciteConditionArgument.String(text);
                case long number: return ReciteConditionArgument.Integer(number);
                case double number: return ReciteConditionArgument.Float(number);
                case bool truth: return ReciteConditionArgument.Boolean(truth);
                default: throw new FormatException("unknown effect argument kind `" + value.Kind + "`");
            }
        }
    }
}
