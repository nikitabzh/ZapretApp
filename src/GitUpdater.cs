using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace ZapretApp;

internal sealed record GitUpdate(string? Commit, int Ahead, int Behind, string? BlockReason)
{
    internal bool CanApply => Commit is not null && Ahead == 0 && Behind > 0 && BlockReason is null;
}

internal static class GitUpdater
{
    private const string Project = "https://github.com/Flowseal/zapret-discord-youtube";
    private const string Remote = "refs/remotes/origin/main";
    private static readonly string AutoFile = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ZapretDesktop", "github-fetch.txt");

    internal static bool LoadAuto() => !File.Exists(AutoFile) || File.ReadAllText(AutoFile).Trim() != "off";

    internal static void SaveAuto(bool enabled)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(AutoFile)!);
        var temporary = AutoFile + "." + Environment.ProcessId + ".tmp";
        File.WriteAllText(temporary, enabled ? "on" : "off");
        File.Move(temporary, AutoFile, overwrite: true);
    }

    internal static bool HasCheckout(string root) => Directory.Exists(Path.Combine(root, ".git")) ||
        File.Exists(Path.Combine(root, ".git"));

    internal static async Task<GitUpdate> CheckAsync(string root, bool fetch)
    {
        await VerifyCheckoutAsync(root);
        if (fetch)
            await GitAsync(root, "fetch", "--no-tags", "--no-recurse-submodules", "origin",
                "+refs/heads/main:" + Remote);
        return await ReadUpdateAsync(root);
    }

    internal static async Task ApplyAsync(string root, string expected)
    {
        await VerifyCheckoutAsync(root);
        var current = await ReadUpdateAsync(root);
        if (current.Commit != expected || !current.CanApply)
            throw new IOException(current.BlockReason ?? "Состояние репозитория изменилось. Проверь обновления ещё раз.");

        var running = Zapret.ReadState(root);
        if (running.ManualProcesses.Length > 0 || running.OtherProcesses > 0 ||
            running.Service is { IsLocal: true, Status: not 1 })
            throw new IOException("Останови Zapret перед применением обновления.");

        await GitAsync(root, "merge", "--ff-only", "--no-overwrite-ignore", expected);
    }

    private static async Task VerifyCheckoutAsync(string root)
    {
        if (!HasCheckout(root))
            throw new IOException("Автозагрузка доступна для Git-копии Zapret.");

        var top = await GitAsync(root, "rev-parse", "--show-toplevel");
        if (!string.Equals(Path.TrimEndingDirectorySeparator(Path.GetFullPath(top)),
            Path.TrimEndingDirectorySeparator(Path.GetFullPath(root)), StringComparison.OrdinalIgnoreCase))
            throw new IOException("Выбранная папка должна быть корнем Git-репозитория Zapret.");

        var url = await GitAsync(root, "remote", "get-url", "origin");
        if (!string.Equals(url, Project, StringComparison.OrdinalIgnoreCase) &&
            !string.Equals(url, Project + ".git", StringComparison.OrdinalIgnoreCase))
            throw new IOException("У origin должен быть HTTPS-адрес официального репозитория Flowseal.");
    }

    private static async Task<GitUpdate> ReadUpdateAsync(string root)
    {
        var commit = await GitAsync(root, "rev-parse", "--verify", Remote + "^{commit}");
        var counts = (await GitAsync(root, "rev-list", "--left-right", "--count", "HEAD..." + commit))
            .Split('	');
        if (counts.Length != 2 ||
            !int.TryParse(counts[0], CultureInfo.InvariantCulture, out var ahead) ||
            !int.TryParse(counts[1], CultureInfo.InvariantCulture, out var behind))
            throw new IOException("Git не вернул сведения о новых коммитах.");
        var branch = await GitAsync(root, "rev-parse", "--abbrev-ref", "HEAD");
        var changes = await GitAsync(root, "status", "--porcelain", "--untracked-files=no");
        var blocked = branch != "main" ? "Для применения требуется локальная ветка main." :
            changes.Length != 0 ? "В репозитории есть изменения отслеживаемых файлов. Сохрани их перед обновлением." :
            ahead > 0 ? "В локальной ветке есть свои коммиты. Для обновления потребуется объединить ветки вручную." :
            null;
        return new(commit, ahead, behind, blocked);
    }

    private static async Task<string> GitAsync(string root, params string[] arguments)
    {
        var start = new ProcessStartInfo("git.exe")
        {
            WorkingDirectory = root,
            CreateNoWindow = true,
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8
        };
        start.Environment["GIT_TERMINAL_PROMPT"] = "0";
        start.Environment["GCM_INTERACTIVE"] = "Never";
        foreach (var argument in arguments) start.ArgumentList.Add(argument);

        Process process;
        try { process = Process.Start(start) ?? throw new IOException("Windows не запустила Git."); }
        catch (Win32Exception ex) when (ex.NativeErrorCode == 2)
        {
            throw new IOException("Git не найден в PATH. Для обновлений требуется Git for Windows.", ex);
        }

        using (process)
        using (var timeout = new CancellationTokenSource(TimeSpan.FromMinutes(2)))
        {
            var output = process.StandardOutput.ReadToEndAsync();
            var errors = process.StandardError.ReadToEndAsync();
            try
            {
                var cancellation = arguments[0] == "merge" ? CancellationToken.None : timeout.Token;
                await process.WaitForExitAsync(cancellation).ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
                try { process.Kill(entireProcessTree: true); }
                catch (InvalidOperationException) { }
                throw new IOException("Git не завершил операцию за две минуты. Повтори попытку.");
            }
            var diagnostic = (await errors.ConfigureAwait(false)).Trim();
            if (process.ExitCode != 0)
                throw new IOException(diagnostic.Length == 0 ? $"Git завершился с кодом {process.ExitCode}." : diagnostic);
            return (await output.ConfigureAwait(false)).Trim();
        }
    }
}
