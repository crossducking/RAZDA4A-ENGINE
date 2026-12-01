using System.Diagnostics;
using System.IO;
using System.Net.Http;
using System.Text.Json;

namespace Razda4aLauncher.Services;

public static class ProcessRunner
{
    public const string RepoUrl = "https://github.com/crossducking/RAZDA4A-ENGINE";

    public static bool IsRuntimeRunning() =>
        Process.GetProcessesByName("RAZDA4A_XEN").Length > 0 ||
        Process.GetProcessesByName("victory").Length > 0;

    public static Process StartRuntime(
        string rootDir,
        string gameExe,
        Dictionary<string, string> envBlock,
        bool showConsole)
    {
        Directory.CreateDirectory(Path.Combine(rootDir, "cache"));
        Directory.CreateDirectory(Path.Combine(rootDir, "data"));
        Directory.CreateDirectory(Path.Combine(rootDir, "logs"));

        var psi = new ProcessStartInfo
        {
            FileName = Path.Combine(rootDir, "RAZDA4A_XEN.exe"),
            Arguments = $"run --console series-s \"{gameExe}\" --execute",
            WorkingDirectory = rootDir,
            UseShellExecute = false,
            CreateNoWindow = !showConsole
        };

        // Clear any inherited VICTORY_* environment variables before applying catalog.
        var toRemove = psi.Environment.Keys
            .Where(k => k.StartsWith("VICTORY_", StringComparison.OrdinalIgnoreCase))
            .ToList();
        foreach (var k in toRemove) psi.Environment.Remove(k);
        foreach (var kv in envBlock) psi.Environment[kv.Key] = kv.Value;

        var proc = Process.Start(psi) ?? throw new InvalidOperationException("Failed to start RAZDA4A_XEN.exe.");
        return proc;
    }

    public static async Task<int> RunWarmShadersAsync(
        string rootDir,
        string gameDir,
        Dictionary<string, string>? launchEnv,
        Action<string> onLine,
        CancellationToken ct)
    {
        if (IsRuntimeRunning())
            throw new InvalidOperationException("Close the game first. Warm shaders cannot run at the same time.");

        Directory.CreateDirectory(Path.Combine(rootDir, "cache"));
        Directory.CreateDirectory(Path.Combine(rootDir, "data"));

        var psi = new ProcessStartInfo
        {
            FileName = Path.Combine(rootDir, "RAZDA4A_XEN.exe"),
            Arguments = "warm --used --jobs 4",
            WorkingDirectory = rootDir,
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            CreateNoWindow = true
        };
        var toRemove = psi.Environment.Keys
            .Where(k => k.StartsWith("VICTORY_", StringComparison.OrdinalIgnoreCase))
            .ToList();
        foreach (var k in toRemove) psi.Environment.Remove(k);

        if (launchEnv != null)
        {
            foreach (var kv in launchEnv)
                psi.Environment[kv.Key] = kv.Value;
        }
        psi.Environment["VICTORY_GAME_DIR"] = gameDir;
        psi.Environment["VICTORY_CACHE_DIR"] = Path.Combine(rootDir, "cache");
        psi.Environment["VICTORY_DATA_DIR"] = Path.Combine(rootDir, "data");
        psi.Environment["VICTORY_SCALAR_SPLITS"] = "0";
        psi.Environment["VICTORY_SKIP_PIPELINES"] = "240cb516c1af0bc3";
        psi.Environment["VICTORY_LIBRARY"] = "1";

        using var proc = Process.Start(psi) ?? throw new InvalidOperationException("Failed to start warm shaders.");
        proc.OutputDataReceived += (_, e) => { if (e.Data != null) onLine(e.Data); };
        proc.ErrorDataReceived += (_, e) => { if (e.Data != null) onLine(e.Data); };
        proc.BeginOutputReadLine();
        proc.BeginErrorReadLine();

        using var reg = ct.Register(() =>
        {
            try { if (!proc.HasExited) proc.Kill(entireProcessTree: true); } catch { }
        });

        await proc.WaitForExitAsync(ct);
        return proc.ExitCode;
    }

    public static string BackupSaves(string rootDir)
    {
        var src = Path.Combine(rootDir, "data");
        if (!Directory.Exists(src))
            throw new DirectoryNotFoundException("Play at least once first (data folder does not exist yet).");

        var stamp = DateTime.Now.ToString("yyyyMMdd-HHmmss");
        var latest = Path.Combine(rootDir, "saves-backup", "latest");
        var snapshot = Path.Combine(rootDir, "saves-backup", $"snapshot-{stamp}");

        CopyDirectory(src, latest, overwriteMirror: true);
        CopyDirectory(src, snapshot, overwriteMirror: false);
        return snapshot;
    }

    public static void RestoreSaves(string rootDir)
    {
        var latest = Path.Combine(rootDir, "saves-backup", "latest");
        if (!Directory.Exists(latest))
            throw new DirectoryNotFoundException("No backup found in saves-backup\\latest.");
        CopyDirectory(latest, Path.Combine(rootDir, "data"), overwriteMirror: true);
    }

    private static void CopyDirectory(string src, string dst, bool overwriteMirror)
    {
        if (overwriteMirror && Directory.Exists(dst))
            Directory.Delete(dst, recursive: true);
        Directory.CreateDirectory(dst);

        foreach (var file in Directory.GetFiles(src, "*", SearchOption.AllDirectories))
        {
            var rel = Path.GetRelativePath(src, file);
            var target = Path.Combine(dst, rel);
            Directory.CreateDirectory(Path.GetDirectoryName(target)!);
            File.Copy(file, target, overwrite: true);
        }
    }

    public static void RunPagefileHelperElevated(string rootDir)
    {
        var script = Path.Combine(rootDir, "pagefile_16gb_ram.ps1");
        if (!File.Exists(script))
            throw new FileNotFoundException("pagefile_16gb_ram.ps1 was not found in the runtime folder.");

        var psi = new ProcessStartInfo
        {
            FileName = "powershell.exe",
            Arguments = $"-NoProfile -ExecutionPolicy Bypass -File \"{script}\"",
            WorkingDirectory = rootDir,
            UseShellExecute = true,
            Verb = "runas"
        };
        Process.Start(psi);
    }

    public static void OpenInExplorer(string path, bool selectFile = false)
    {
        if (selectFile)
            Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{path}\"") { UseShellExecute = true });
        else
            Process.Start(new ProcessStartInfo("explorer.exe", $"\"{path}\"") { UseShellExecute = true });
    }

    public static void OpenUrl(string url) =>
        Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });

    public static async Task<string> CheckForNewWaveAsync(WaveInfo localWave)
    {
        try
        {
            using var http = new HttpClient { Timeout = TimeSpan.FromSeconds(8) };
            http.DefaultRequestHeaders.UserAgent.ParseAdd("RAZDA4A-XEN-Launcher/1.0");
            using var resp = await http.GetAsync("https://api.github.com/repos/crossducking/RAZDA4A-ENGINE/commits/main");
            if (!resp.IsSuccessStatusCode)
                return $"Could not check GitHub (HTTP {(int)resp.StatusCode}). Open {RepoUrl} in a browser.";
            using var doc = JsonDocument.Parse(await resp.Content.ReadAsStringAsync());
            var remoteSha = doc.RootElement.GetProperty("sha").GetString() ?? "";
            var shortRemote = remoteSha.Length >= 7 ? remoteSha[..7] : remoteSha;
            var msg = doc.RootElement.GetProperty("commit").GetProperty("message").GetString()?.Split('\n')[0] ?? "";
            var localLabel = localWave.WaveNumber.HasValue ? $"Wave {localWave.WaveNumber} ({localWave.Commit})" : localWave.Commit;
            return $"Local: {localLabel} | Remote main: {shortRemote} ({msg}). No auto-download — open GitHub to update.";
        }
        catch
        {
            return $"Could not check. Open {RepoUrl} in a browser.";
        }
    }

    public static string TranslateExitError(int exitCode, string rootDir)
    {
        var logPath = Path.Combine(rootDir, "logs", "last_run.log");
        string tail = "";
        if (File.Exists(logPath))
        {
            try
            {
                using var fs = new FileStream(logPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
                using var sr = new StreamReader(fs);
                tail = sr.ReadToEnd();
                if (tail.Length > 8000) tail = tail[^8000..];
            }
            catch { }
        }

        if (tail.Contains("xmem.dll", StringComparison.OrdinalIgnoreCase) ||
            tail.Contains("d3d12_xs.dll", StringComparison.OrdinalIgnoreCase))
            return "The game executable must be started through RAZDA4A XEN Launcher — never directly. xmem.dll and d3d12_xs.dll are provided by RAZDA4A_XEN.exe, not missing game files.";
        if (tail.Contains("amd_fidelityfx_upscaler_dx12.dll", StringComparison.OrdinalIgnoreCase))
            return "Incomplete RAZDA4A XEN extract: the fidelityfx folder is missing or incomplete. Re-extract the release zip.";
        if (tail.Contains("0x8007000E", StringComparison.OrdinalIgnoreCase) || tail.Contains("out of memory", StringComparison.OrdinalIgnoreCase))
            return "Out of memory / commit (0x8007000E). Close browsers, try Low-Commit NVMe, run the 16 GB Pagefile helper in Tools, or use Safe Mode on 8 GB VRAM.";
        if (tail.Contains("AVX2", StringComparison.OrdinalIgnoreCase))
            return "This CPU does not support AVX2, which Xbox Series binaries require.";
        if (tail.Contains("D3D12Core", StringComparison.OrdinalIgnoreCase))
            return "D3D12 Agility SDK (D3D12\\D3D12Core.dll) is missing or failed to load. Re-extract the official zip.";
        if (string.IsNullOrWhiteSpace(tail))
            return $"Runtime exited with code {exitCode} before writing a log. Try launching once more (also check Windows Smart App Control), then use Report a bug.";

        return $"Runtime exited with code {exitCode}. Open logs or click Report a bug to export a sanitized diagnostics package.";
    }
}
