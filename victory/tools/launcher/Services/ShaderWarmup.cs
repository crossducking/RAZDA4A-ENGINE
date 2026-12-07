using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text.RegularExpressions;

namespace Razda4aLauncher.Services;

public static partial class ProcessRunner
{
    public static async Task RunWarmShadersAsync(
        string rootDir,
        IReadOnlyDictionary<string, string> profile,
        bool pipelinesOnly,
        Action<string> onLine,
        CancellationToken ct)
    {
        var cache = profile["VICTORY_CACHE_DIR"];
        var book = Path.Combine(cache, "pipelines");
        Directory.CreateDirectory(cache);
        Directory.CreateDirectory(profile["VICTORY_DATA_DIR"]);
        int cores = Environment.ProcessorCount;

        if (!pipelinesOnly)
        {
            onLine($"Scanning game files and caching shaders on up to {cores} CPU threads. Cached translations are reused.");
            await RunStageAsync("shaders", cores, profile["VICTORY_GAME_DIR"]);
        }

        ct.ThrowIfCancellationRequested();
        if (!HasRecords("known-pipelines.bin") || !HasRecords("known-shaders.bin"))
        {
            onLine("No complete pipeline history yet. Play once, exit normally, then run Recorded pipelines only.");
            return;
        }

        int jobs = HardwareDetector.PipelineJobs(cores);
        onLine($"Warming all recorded pipelines with up to {jobs} processes. Previously drawn pipelines go first.");
        if (jobs < cores) onLine("Reduced concurrency for available memory. Each process opens a graphics device.");
        await RunStageAsync("warm", jobs, null);
        onLine("Finished recorded work. New pipeline states can still compile in the game.");

        bool HasRecords(string name) => new FileInfo(Path.Combine(book, name)) is { Exists: true, Length: > 0 };

        async Task RunStageAsync(string command, int count, string? folder)
        {
            ct.ThrowIfCancellationRequested();
            if (IsRuntimeRunning())
                throw new InvalidOperationException("Close the game and any other warm-up first.");

            var psi = new ProcessStartInfo
            {
                FileName = Path.Combine(rootDir, "RAZDA4A_XEN.exe"),
                WorkingDirectory = rootDir,
                UseShellExecute = false,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                CreateNoWindow = true
            };
            psi.ArgumentList.Add(command);
            psi.ArgumentList.Add("--jobs");
            psi.ArgumentList.Add(count.ToString(CultureInfo.InvariantCulture));
            if (folder != null) psi.ArgumentList.Add(folder);

            // Preserve all translation settings, including PORT_CBV. Keep game logs intact.
            ApplyProfile(psi, profile);
            psi.Environment.Remove("VICTORY_LOG_FILE");
            psi.Environment.Remove("VICTORY_FRAME_TIMES_FILE");
            psi.Environment.Remove("VICTORY_ROUTE_GATE_FILE");
            psi.Environment["VICTORY_LOG"] = "warn";

            using var proc = Process.Start(psi) ?? throw new InvalidOperationException($"Cannot start {command}.");
            using var reg = ct.Register(() =>
            {
                try { proc.Kill(entireProcessTree: true); }
                catch (InvalidOperationException) { } // The process has already exited.
                catch (System.ComponentModel.Win32Exception) { } // Still wait for a normal exit.
                catch (AggregateException) { } // A child can exit while the tree is enumerated.
            });

            // Drain both pipes before enabling Launch. The runtime can report partial
            // coverage with exit code 0, so retain the counts independently of the log.
            string? summary = null;
            string? scan = null;
            async Task DrainAsync(StreamReader reader)
            {
                while (await reader.ReadLineAsync() is { } line)
                {
                    if (line.StartsWith("file scan ", StringComparison.Ordinal)) scan = line;
                    if (Regex.IsMatch(line, @"^\d+ (shaders in the cache, \d+ do not translate|made in \d+ s \()"))
                        summary = line;
                    onLine(line);
                }
            }
            await Task.WhenAll(DrainAsync(proc.StandardOutput), DrainAsync(proc.StandardError), proc.WaitForExitAsync());
            ct.ThrowIfCancellationRequested();
            if (proc.ExitCode != 0)
                throw new InvalidOperationException($"{command} exited with code {proc.ExitCode}. See the output above.");
            if (summary == null)
                onLine($"[WARN] No {command} totals reported. Cache coverage is unknown.");
            else if (command == "shaders")
            {
                if (summary.StartsWith("0 ", StringComparison.Ordinal) || !summary.Contains(", 0 do not translate"))
                    onLine("[WARN] Some game shaders could not be cached, or no shaders were found.");
                if (scan == null || !scan.StartsWith("file scan complete:", StringComparison.Ordinal))
                    onLine("[WARN] The file scan had gaps. See the scan counts above.");
            }
            else if (!summary.Contains("(0 have no host pipeline, 0 ended their process)"))
                onLine("[WARN] Some recorded pipelines were refused or their worker exited. See the counts above.");
        }
    }
}
