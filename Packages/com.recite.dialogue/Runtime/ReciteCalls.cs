using System;
using System.Collections.Generic;

namespace Recite.Unity
{
    /// <summary>An effect type written by <c>recite schema bindings</c>.</summary>
    public interface IReciteEffect
    {
        string Name { get; }

        int ArgumentCount { get; }

        void Read(ReciteArguments arguments);
    }

    /// <summary>A condition type written by <c>recite schema bindings</c>.</summary>
    public interface IReciteCondition<TAnswer>
    {
        string Name { get; }

        int ArgumentCount { get; }

        void Read(ReciteArguments arguments);

        ReciteConditionValue Answer(TAnswer answer);
    }

    /// <summary>
    /// A call's arguments don't fit its generated type. The dialogue was compiled against another
    /// version of the schema.
    /// </summary>
    public sealed class ReciteArgumentException : Exception
    {
        public ReciteArgumentException(int index, string expected)
            : base("argument " + (index + 1) + " isn't a value of type `" + expected + "`")
        {
        }

        internal ReciteArgumentException(int expectedCount, int foundCount)
            : base("expected " + expectedCount + " arguments, found " + foundCount)
        {
        }
    }

    /// <summary>What dialogue passed to an effect or condition, read by its generated type.</summary>
    public readonly struct ReciteArguments
    {
        private readonly IReadOnlyList<ReciteConditionArgument> values;

        internal ReciteArguments(IReadOnlyList<ReciteConditionArgument> values, int expectedCount)
        {
            if (values.Count != expectedCount)
                throw new ReciteArgumentException(expectedCount, values.Count);
            this.values = values;
        }

        public string String(int index)
        {
            var value = values[index];
            switch (value.Kind)
            {
                case ReciteConditionArgumentKind.String: return value.StringValue;
                case ReciteConditionArgumentKind.Identifier: return value.IdentifierValue;
                default: throw new ReciteArgumentException(index, "string");
            }
        }

        public long Int(int index) =>
            Expect(index, ReciteConditionArgumentKind.Integer, "int").IntegerValue;

        public double Float(int index) =>
            Expect(index, ReciteConditionArgumentKind.Float, "float").FloatValue;

        public bool Bool(int index) =>
            Expect(index, ReciteConditionArgumentKind.Boolean, "bool").BooleanValue;

        private ReciteConditionArgument Expect(int index, ReciteConditionArgumentKind kind, string expected)
        {
            var value = values[index];
            return value.Kind == kind ? value : throw new ReciteArgumentException(index, expected);
        }

        internal static TEffect ReadEffect<TEffect>(IReadOnlyList<ReciteConditionArgument> values)
            where TEffect : struct, IReciteEffect
        {
            var effect = default(TEffect);
            effect.Read(new ReciteArguments(values, effect.ArgumentCount));
            return effect;
        }

        internal static TCondition ReadCondition<TCondition, TAnswer>(IReadOnlyList<ReciteConditionArgument> values)
            where TCondition : struct, IReciteCondition<TAnswer>
        {
            var condition = default(TCondition);
            condition.Read(new ReciteArguments(values, condition.ArgumentCount));
            return condition;
        }
    }
}
