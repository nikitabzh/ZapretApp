using System;
using System.ComponentModel;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Threading;

namespace ZapretApp;

public partial class MainWindow
{
    private readonly DispatcherTimer gitTimer = new() { Interval = TimeSpan.FromMinutes(30) };
    private GitUpdate? gitUpdate;
    private DateTime? lastFetch;
    private bool gitBusy;

    private void InitializeUpdates(bool live)
    {
        if (!live) return;
        Guard(() => AutoFetch.IsChecked = GitUpdater.LoadAuto());
        Loaded += async (_, _) =>
        {
            gitTimer.Start();
            await CheckUpdatesAsync(fetch: AutoFetch.IsChecked == true);
        };
        gitTimer.Tick += async (_, _) =>
        {
            if (AutoFetch.IsChecked == true) await CheckUpdatesAsync(fetch: true);
        };
        Closed += (_, _) => gitTimer.Stop();
    }

    private async void AutoFetchClicked(object sender, RoutedEventArgs e)
    {
        var enabled = AutoFetch.IsChecked == true;
        try { GitUpdater.SaveAuto(enabled); }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            AutoFetch.IsChecked = !enabled;
            ShowError(ex);
            return;
        }
        if (enabled) await CheckUpdatesAsync(fetch: true);
    }

    private async void FetchClicked(object sender, RoutedEventArgs e) => await CheckUpdatesAsync(fetch: true);

    private async void ResetUpdates()
    {
        gitUpdate = null;
        lastFetch = null;
        GitDetails.Text = "";
        UpdateGitButtons();
        await CheckUpdatesAsync(fetch: AutoFetch.IsChecked == true);
    }

    private async Task CheckUpdatesAsync(bool fetch)
    {
        if (gitBusy) return;
        gitUpdate = null;
        GitDetails.Text = "";
        UpdateGitButtons();
        if (!connected || !GitUpdater.HasCheckout(root))
        {
            GitStatus.Text = connected ? "Для обновления выбери Git-копию Zapret." : "Сначала выбери папку Zapret.";
            return;
        }
        try
        {
            gitBusy = true;
            GitStatus.Text = fetch ? "Проверяю GitHub и скачиваю новые коммиты…" : "Проверяю скачанные обновления…";
            UpdateButtons();
            gitUpdate = await GitUpdater.CheckAsync(root, fetch);
            if (fetch) lastFetch = DateTime.Now;
            ShowUpdate();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception)
        {
            GitStatus.Text = "Не удалось проверить обновления.";
            GitDetails.Text = ex.Message;
        }
        finally { gitBusy = false; UpdateButtons(); }
    }

    private async void ApplyClicked(object sender, RoutedEventArgs e)
    {
        RefreshState();
        if (!ApplyButton.IsEnabled || gitUpdate?.Commit is not string commit) return;
        try
        {
            busy = gitBusy = true;
            gitUpdate = null;
            GitDetails.Text = "";
            GitStatus.Text = "Применяю скачанные коммиты…";
            UpdateButtons();
            await GitUpdater.ApplyAsync(root, commit);
            Notice.Text = state?.Service is { IsLocal: true }
                ? "Файлы Zapret обновлены. Чтобы обновить параметры автозапуска, переустанови стратегию через меню службы."
                : "Файлы Zapret обновлены. Список стратегий перечитан.";
            gitBusy = false;
            await CheckUpdatesAsync(fetch: false);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception)
        {
            GitStatus.Text = "Не удалось применить обновление.";
            GitDetails.Text = ex.Message;
        }
        finally { busy = gitBusy = false; RefreshAll(); }
    }

    private void ShowUpdate()
    {
        if (gitUpdate is not GitUpdate update) return;
        GitStatus.Text = update.Behind > 0 ? $"Скачано новых коммитов · {update.Behind}" :
            update.Ahead > 0 ? "Новых коммитов GitHub нет. Есть локальные коммиты." :
            "Локальная папка соответствует скачанной версии GitHub.";
        var time = lastFetch is DateTime fetched ? $" · проверено {fetched:g}" : "";
        GitDetails.Text = $"GitHub main · {update.Commit?[..7]}{time}";
    }

    private void UpdateGitButtons()
    {
        var checkout = connected && GitUpdater.HasCheckout(root);
        var canApplyWhileIdle = state is { ManualProcesses.Length: 0, OtherProcesses: 0 } &&
            state.Service is null or { IsLocal: false } or { Status: 1 };
        AutoFetch.IsEnabled = !gitBusy;
        FetchButton.IsEnabled = checkout && !gitBusy;
        ApplyButton.IsEnabled = checkout && !busy && !gitBusy && canApplyWhileIdle && gitUpdate?.CanApply == true;
        GitApplyHint.Text = gitUpdate?.BlockReason ??
            (gitUpdate?.Behind > 0 && !canApplyWhileIdle ? "Останови Zapret перед применением скачанного обновления." : "");
    }
}
