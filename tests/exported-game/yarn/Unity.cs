// Stands in for the parts of Unity and Yarn Spinner's Unity package that handlers are registered with.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Reflection;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using Yarn.Unity;

namespace UnityEngine
{
    public sealed class Coroutine
    {
    }
}

namespace Yarn.Unity
{
    public readonly struct YarnTask
    {
        public YarnTask(Task task) => Task = task;

        public Task Task { get; }
    }
}

public sealed class Runner : IActionRegistration
{
    private readonly Dictionary<string, Delegate> commands = new Dictionary<string, Delegate>();
    private readonly Dictionary<string, Delegate> functions = new Dictionary<string, Delegate>();

    public void AddCommandHandler(string commandName, Delegate handler) =>
        commands.Add(commandName, handler);

    public void AddFunction(string name, Delegate implementation) =>
        functions.Add(name, implementation);

    public void AddCommandHandler(string commandName, MethodInfo methodInfo) =>
        throw new NotSupportedException();

    public void RemoveCommandHandler(string commandName) => commands.Remove(commandName);

    public void RemoveFunction(string name) => functions.Remove(name);

    public Task Run(string command)
    {
        var words = Regex
            .Matches(command, @"""((?:\\.|[^""\\])*)""|\S+")
            .Select(word => word.Groups[1].Success ? Regex.Unescape(word.Groups[1].Value) : word.Value)
            .ToList();
        return Call(commands[words[0]], words.Skip(1)) is YarnTask waited
            ? waited.Task
            : Task.CompletedTask;
    }

    public IConvertible Ask(string name, IEnumerable<IConvertible> arguments) =>
        (IConvertible)Call(functions[name], arguments);

    private static object Call(Delegate handler, IEnumerable<IConvertible> arguments)
    {
        var parameters = handler.Method.GetParameters();
        var converted = arguments.Select(
            (argument, index) =>
                Convert.ChangeType(
                    argument,
                    parameters[index].ParameterType,
                    CultureInfo.InvariantCulture
                )
        );
        return handler.DynamicInvoke(converted.ToArray());
    }
}
