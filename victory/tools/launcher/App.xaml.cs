using System.Windows;
using Razda4aLauncher.Services;

namespace Razda4aLauncher;

public partial class App : Application
{
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        if (e.Args is ["--check-p01"])
        {
            // CI smoke test. No game, device probing, network or saved preferences needed.
            var root = AppContext.BaseDirectory;
            var wave = ConfigStore.ReadWaveInfo(root);
            var env = EnvCatalog.BuildLaunchEnv(root, root, new LauncherPrefs("p01", true, false),
                new CustomOverrides { Customized = true, FilePhysical = "0", ThinThreads = 1 });
            bool ok = ConfigStore.ValidateRuntimeFolder(root).Ok && wave.Channel == "Engine R P01"
                && wave.ShaMatchesSums == true && env["VICTORY_DIRECT_PREFETCH"] == "1"
                && env["VICTORY_DIRECT_BURST"] == "0" && env["VICTORY_FILE_PHYSICAL"] == "1"
                && env["VICTORY_FIDELITYFX_FRAMEGEN"] == "0" && env["VICTORY_THIN_THREADS"] == "5";
            Shutdown(ok ? 0 : 1);
            return;
        }
        new MainWindow().Show();
    }
}
