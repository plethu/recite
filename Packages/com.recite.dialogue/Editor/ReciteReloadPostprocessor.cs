using System;
using UnityEditor;
using UnityEngine;

namespace Recite.Unity.Editor
{
    // Tells running dialogue in Play mode that its compiled asset was rebuilt.
    internal sealed class ReciteReloadPostprocessor : AssetPostprocessor
    {
        private static void OnPostprocessAllAssets(string[] imported, string[] deleted, string[] moved,
            string[] movedFrom)
        {
            if (!Application.isPlaying) return;
            foreach (var path in imported)
            {
                if (!path.EndsWith(".recitec", StringComparison.OrdinalIgnoreCase)) continue;
                var asset = AssetDatabase.LoadAssetAtPath<ReciteCompiledAsset>(path);
                if (asset != null) ReciteCompiledAsset.NotifyReimported(asset);
            }
        }
    }
}
