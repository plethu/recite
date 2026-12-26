// A game's own handlers for the harbour project, written as its programmers would.
using System;
using System.Collections.Generic;
using System.IO;
using DialogueHandlers;

/// <summary>One class can handle several calls, and the rest of the game can use it.</summary>
public sealed class Inventory : IEffectHandler<GiveEffect>, IConditionHandler<HasItemCondition, bool>
{
    private readonly Dictionary<string, long> items = new Dictionary<string, long>();

    public void Handle(GiveEffect effect)
    {
        items.TryGetValue(effect.Item, out var count);
        items[effect.Item] = count + effect.Count;
    }

    public bool Answer(HasItemCondition condition) => items.ContainsKey(condition.Item);

    public override string ToString() => string.Join(", ", items);
}

public sealed class Sea
    : IConditionHandler<TideCondition, Tide>,
        IConditionHandler<DeeperCondition, bool>
{
    public Tide Answer(TideCondition condition) => Tide.Low;

    public bool Answer(DeeperCondition condition) => condition.Than > 10;
}

public sealed class Watch
    : IConditionHandler<WantedCondition, bool>,
        IConditionHandler<VisitedCondition, bool>
{
    private readonly TextWriter log;

    public Watch(TextWriter log) => this.log = log;

    public bool Answer(WantedCondition condition) => true;

    public bool Answer(VisitedCondition condition)
    {
        log.WriteLine($"  asked about {condition.Place}");
        return false;
    }
}

public static class Checks
{
    /// <summary>Writes down what Bind says when a game has forgotten a handler or has two.</summary>
    public static void Refusal(TextWriter log, Action bind)
    {
        try
        {
            bind();
            log.WriteLine("bound");
        }
        catch (InvalidOperationException problem)
        {
            log.WriteLine(problem.Message);
        }
    }
}
