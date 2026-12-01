using System.IO;
using System.Text;
using System.Text.RegularExpressions;

namespace Razda4aLauncher.Services;

public sealed record SettingsXmlSyncResult(int FoundFiles, int UpdatedFiles, int RestoredFiles, string Message);

/// <summary>
/// Manages optional RT-Off / Performance tuning of the title's saved settings.xml files
/// under &lt;root&gt;\data\&lt;title_id&gt;\storage\settings\settings.xml.
/// Always creates a one-time settings.xml.bak backup before the first edit.
/// </summary>
public static class SettingsXmlService
{
    public static readonly (string Key, string Title, string Blurb)[] Profiles =
    {
        ("default", "Game Default (do not modify settings.xml)", "Leaves the title's settings.xml untouched."),
        ("rt_off_perf", "RT-Off / Performance (CPU & GPU boost)", "Disables rtDynamicShadows, rtLODLightShadows, waterReflectionSSR, shadowParticleShadows, asyncComputeEnabled, transferQueuesEnabled, motionBlur, and unlocks 30 FPS half-VSync in settings.xml (backs up to settings.xml.bak first).")
    };

    private static readonly (string Tag, string Value)[] RtOffPerformanceTags =
    {
        ("rtDynamicShadows", "false"),
        ("rtLODLightShadows", "false"),
        ("waterReflectionSSR", "false"),
        ("shadowParticleShadows", "false"),
        ("shadowAlphaTintedShadows", "false"),
        ("shadowLongShadows", "false"),
        ("asyncComputeEnabled", "false"),
        ("transferQueuesEnabled", "false"),
        ("motionBlur", "false"),
        ("treeTessellationEnabled", "false"),
        ("volumetricsRaymarchResolutionUnclamped", "false"),
        ("directionalScreenSpaceShadowQuality", "0.000000"),
        ("worldHeightShadowQuality", "0.000000"),
        ("ssroSampleCount", "1"),
        ("waterReflectionResX", "512"),
        ("waterReflectionResY", "256"),
        ("vSync", "0"),
        ("frameRateLimit", "0"),
        ("desiredFPS", "60")
    };

    public static List<string> FindSettingsXmlFiles(string rootDir)
    {
        var results = new List<string>();
        var dataDir = Path.Combine(rootDir, "data");
        if (!Directory.Exists(dataDir)) return results;

        try
        {
            foreach (var subDir in Directory.EnumerateDirectories(dataDir))
            {
                var candidate = Path.Combine(subDir, "storage", "settings", "settings.xml");
                if (File.Exists(candidate))
                    results.Add(candidate);
            }
        }
        catch { }

        return results;
    }

    public static bool HasAnyBackup(string rootDir)
    {
        return FindSettingsXmlFiles(rootDir).Any(p => File.Exists(p + ".bak"));
    }

    public static SettingsXmlSyncResult Sync(string rootDir, string profileKey)
    {
        var files = FindSettingsXmlFiles(rootDir);
        if (files.Count == 0)
        {
            return new SettingsXmlSyncResult(
                0, 0, 0,
                "No settings.xml found under data\\*\\storage\\settings\\ yet (created after first game launch)."
            );
        }

        if (!string.Equals(profileKey, "rt_off_perf", StringComparison.OrdinalIgnoreCase))
        {
            return new SettingsXmlSyncResult(
                files.Count, 0, 0,
                $"Found {files.Count} settings.xml file(s); left untouched (Game Default)."
            );
        }

        int updated = 0;
        var utf8NoBom = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false);
        foreach (var xmlPath in files)
        {
            try
            {
                string original = File.ReadAllText(xmlPath, Encoding.UTF8);
                string text = original;
                bool changed = false;

                foreach (var (tag, val) in RtOffPerformanceTags)
                {
                    if (ReplaceXmlValue(ref text, tag, val))
                        changed = true;
                }

                if (!changed) continue;

                var bakPath = xmlPath + ".bak";
                if (!File.Exists(bakPath))
                    File.Copy(xmlPath, bakPath, overwrite: false);

                var tmpPath = xmlPath + ".xen-tmp";
                File.WriteAllText(tmpPath, text, utf8NoBom);
                File.Move(tmpPath, xmlPath, overwrite: true);
                updated++;
            }
            catch { }
        }

        string msg = updated > 0
            ? $"Applied RT-Off / Performance profile to {updated} of {files.Count} settings.xml file(s) (backup saved as settings.xml.bak)."
            : $"RT-Off / Performance profile already up to date ({files.Count} settings.xml file(s)).";
        return new SettingsXmlSyncResult(files.Count, updated, 0, msg);
    }

    public static SettingsXmlSyncResult RestoreBackups(string rootDir)
    {
        var files = FindSettingsXmlFiles(rootDir);
        int restored = 0;
        foreach (var xmlPath in files)
        {
            var bakPath = xmlPath + ".bak";
            if (!File.Exists(bakPath)) continue;
            try
            {
                File.Copy(bakPath, xmlPath, overwrite: true);
                restored++;
            }
            catch { }
        }

        string msg = restored > 0
            ? $"Restored {restored} settings.xml file(s) from settings.xml.bak."
            : "No settings.xml.bak backups found to restore.";
        return new SettingsXmlSyncResult(files.Count, 0, restored, msg);
    }

    public static bool ReplaceXmlValue(ref string xml, string tag, string newValue)
    {
        var rx = new Regex($@"(<{Regex.Escape(tag)}\s+value="")([^""]*)("")", RegexOptions.CultureInvariant);
        bool changed = false;
        xml = rx.Replace(xml, m =>
        {
            if (string.Equals(m.Groups[2].Value, newValue, StringComparison.Ordinal))
                return m.Value;
            changed = true;
            return m.Groups[1].Value + newValue + m.Groups[3].Value;
        }, 1);
        return changed;
    }
}
