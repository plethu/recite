using System.Diagnostics;
using System.IO;
using System.Text.RegularExpressions;
using UnityEditor;
using Debug = UnityEngine.Debug;

namespace Recite.Unity.Editor
{
    // Rewrites the C# types for a project's effects and conditions after its schema is exported.
    internal static class ReciteBindingsUpdate
    {
        private const string ManifestFile = "recite.project.toml";

        internal static bool Run(ReciteSchemaRegistration registration, string schemaPath)
        {
            var project = FindProject(Path.GetDirectoryName(schemaPath));
            if (project == null || !AsksForBindings(File.ReadAllText(Path.Combine(project, ManifestFile))))
                return true;
            var start = new ProcessStartInfo
            {
                FileName = string.IsNullOrWhiteSpace(registration.reciteExecutable)
                    ? "recite" : registration.reciteExecutable,
                Arguments = "schema bindings " + ReciteSchemaExporter.QuoteArgument(project),
                WorkingDirectory = project,
                UseShellExecute = false,
                RedirectStandardError = true,
                CreateNoWindow = true
            };
            using (var process = Process.Start(start))
            {
                var errors = process.StandardError.ReadToEnd();
                process.WaitForExit();
                if (process.ExitCode != 0)
                {
                    Debug.LogError("Recite could not write the dialogue bindings: " + errors.Trim(), registration);
                    return false;
                }
            }
            AssetDatabase.Refresh();
            return true;
        }

        internal static string FindProject(string folder)
        {
            for (; !string.IsNullOrEmpty(folder); folder = Path.GetDirectoryName(folder))
                if (File.Exists(Path.Combine(folder, ManifestFile))) return folder;
            return null;
        }

        internal static bool AsksForBindings(string manifest) =>
            Regex.IsMatch(manifest, @"^\s*\[\s*bindings\s*\.\s*unity\s*\]", RegexOptions.Multiline);
    }
}
