using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Interop;
using System.Windows.Threading;

namespace ZapretApp;

public partial class MainWindow : Window
{
    private readonly DispatcherTimer refreshTimer = new() { Interval = TimeSpan.FromSeconds(2) };
    private string root = "";
    private string[] strategyNames = [];
    private Report[] reports = [];
    private string? selection, reportStrategy, manualStrategy;
    private Snapshot? state;
    private bool connected, settingItems, busy;
    private int page;
    private ThemeSetting theme;
    private ResourceDictionary? palette;

    public MainWindow(string? previewRoot, int initialPage = 0, string? previewTheme = null)
    {
        InitializeComponent();
        ApplyTheme(UiTheme.Load(previewTheme));
        SourceInitialized += (_, _) => UpdateTitleBar();
        SetPage(initialPage);
        try
        {
            root = previewRoot ?? Zapret.LoadRoot();
            if (!Zapret.ValidRoot(root) && Zapret.ValidRoot(Zapret.DefaultRoot))
                root = Zapret.DefaultRoot;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            root = Zapret.DefaultRoot;
            Notice.Text = "Не удалось прочитать сохранённый путь. Проверяю папку рядом с ZapretApp.";
        }
        RefreshAll();
        InitializeUpdates(previewRoot is null);
        Loaded += (_, _) => ScrollToSelection();
        Activated += (_, _) => RefreshAll();
        refreshTimer.Tick += (_, _) =>
        {
            RefreshState();
            if (page == 1 && connected) Guard(RefreshReports);
        };
        refreshTimer.Start();
        Closed += (_, _) => refreshTimer.Stop();
    }

    private void ThemeClicked(object sender, RoutedEventArgs e)
    {
        if (sender is not RadioButton { Tag: string name } || !Enum.TryParse<ThemeSetting>(name, out var selected) ||
            selected == theme) return;
        ApplyTheme(selected);
        Guard(() => UiTheme.Save(selected));
    }

    private void ApplyTheme(ThemeSetting selected)
    {
        var replacement = new ResourceDictionary { Source = new Uri($"pack://application:,,,/Zapret.App;component/Theme{selected}.xaml") };
        if (palette is not null) Resources.MergedDictionaries.Remove(palette);
        Resources.MergedDictionaries.Add(replacement);
        palette = replacement;
        theme = selected;
        DarkTheme.IsChecked = theme == ThemeSetting.Dark;
        LightTheme.IsChecked = theme == ThemeSetting.Light;
        UpdateTitleBar();
    }

    private void UpdateTitleBar()
    {
        var window = new WindowInteropHelper(this).Handle;
        if (window == IntPtr.Zero || !OperatingSystem.IsWindowsVersionAtLeast(10, 0, 19041)) return;
        var dark = theme == ThemeSetting.Dark ? 1 : 0;
        DwmSetWindowAttribute(window, 20, ref dark, sizeof(int));
    }

    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr window, int attribute, ref int value, int size);

    private void Navigate(object sender, RoutedEventArgs e)
    {
        SetPage(int.Parse((string)((Button)sender).Tag));
        RefreshAll();
    }

    private void SetPage(int index)
    {
        page = index;
        Overview.Visibility = index == 0 ? Visibility.Visible : Visibility.Collapsed;
        Tests.Visibility = index == 1 ? Visibility.Visible : Visibility.Collapsed;
        Settings.Visibility = index == 2 ? Visibility.Visible : Visibility.Collapsed;
        Updates.Visibility = index == 3 ? Visibility.Visible : Visibility.Collapsed;
        PageTitle.Text = index switch { 0 => "Управление", 1 => "Проверка", 3 => "Обновления", _ => "Настройки" };

        var buttons = new[] { OverviewNav, TestsNav, SettingsNav, UpdatesNav };
        for (var i = 0; i < buttons.Length; i++)
        {
            if (i == index) buttons[i].SetResourceReference(Button.BackgroundProperty, "NavActive");
            else buttons[i].Background = Brushes.Transparent;
            buttons[i].FontWeight = i == index ? FontWeights.SemiBold : FontWeights.Normal;
        }
    }

    private void RefreshClicked(object sender, RoutedEventArgs e)
    {
        Notice.Text = "";
        RefreshAll();
    }

    private void RefreshAll()
    {
        RefreshState();
        Guard(() =>
        {
            var names = connected ? Zapret.Strategies(root) : [];
            if (!names.SequenceEqual(strategyNames) || names.Length == 0)
            {
                strategyNames = names;
                FilterStrategies();
            }
            VersionLabel.Text = connected ? Zapret.Version(root) : "—";
            PathLabel.Text = string.IsNullOrWhiteSpace(root) ? "Выбери распакованную папку Zapret." : root;

            YoutubeWsLabel.Visibility = Visibility.Collapsed;
            if (connected)
            {
                var settings = Zapret.Settings(root);
                if (settings.YoutubeWs is string mode)
                {
                    YoutubeWsLabel.Text = "YouTube WS · " + mode;
                    YoutubeWsLabel.Visibility = Visibility.Visible;
                }
                GameLabel.Text = "Game Filter · " + settings.Game;
                IpLabel.Text = "IPSet · " + settings.IpSet;
                UpdateLabel.Text = "Проверка обновлений в скриптах Zapret · " + (settings.Updates ? "включена" : "выключена");
            }
            else
            {
                GameLabel.Text = "Game Filter · —";
                IpLabel.Text = "IPSet · —";
                UpdateLabel.Text = "Проверка обновлений в скриптах Zapret · —";
            }
            RefreshReports();
            UpdateButtons();
        });
    }

    private void RefreshState()
    {
        connected = Zapret.ValidRoot(root);
        state = null;
        if (connected) Guard(() => state = Zapret.ReadState(root));
        var service = state?.Service;
        var runningService = service is { IsLocal: true, Status: 4 };
        var hasManual = state?.ManualProcesses.Length > 0;
        var other = state?.OtherProcesses > 0 || service is { IsLocal: false };
        if (!hasManual && !busy) manualStrategy = null;

        StateLabel.Text = !connected ? "Папка не найдена" :
            state is null ? "Статус недоступен" :
            runningService || hasManual ? "Запущен" :
            service is { IsLocal: true, Status: 2 } ? "Запускается" :
            service is { IsLocal: true, Status: 3 } ? "Останавливается" : "Остановлен";
        StatusDot.SetResourceReference(System.Windows.Shapes.Shape.FillProperty,
            runningService || hasManual ? "Accent" : other ? "Warning" : "Muted");
        ActivityLabel.Text = !connected ? "Укажи папку Zapret в настройках." :
            runningService ? "Работает как служба Windows." :
            hasManual ? manualStrategy is null ? "Запущен вручную." : "Вручную · " + manualStrategy :
            other ? "Обнаружен Zapret из другой папки или экземпляр с недоступным путём." :
            "Выбери стратегию для запуска.";

        ServiceLabel.Text = !connected || state is null ? "—" : service is null ? "Не установлена" :
            !service.IsLocal ? "Из другой папки" :
            service is { Status: 1, ExecutableExists: false } ? "Нужно переустановить" : service.Status switch
            {
                1 => "Остановлена", 2 => "Запускается", 3 => "Останавливается",
                4 => "Работает", 5 => "Продолжает работу", 6 => "Приостанавливается",
                7 => "Приостановлена", _ => "Статус неизвестен"
            };
        InstalledLabel.Text = service is { IsLocal: true, Status: 1, ExecutableExists: false }
            ? "Файл службы отсутствует · Запуск вручную"
            : service is { IsLocal: true }
            ? $"{service.Strategy ?? "Стратегия неизвестна"} · Автозапуск {(service.Auto ? "включён" : "выключен")}"
            : "Автозапуск этой копии " + (state is null ? "не определён" : "выключен");
        UpdateButtons();
    }

    private void UpdateButtons()
    {
        var service = state?.Service;
        var canStart = state is { ManualProcesses.Length: 0, OtherProcesses: 0 }
            && (service is null || service is { IsLocal: true, Status: 1 });
        StartButton.IsEnabled = connected && !busy && canStart && Strategies.SelectedItem is string;
        StopButton.IsEnabled = connected && !busy &&
            (state?.ManualProcesses.Length > 0 || service is { IsLocal: true, Status: 4 });
        ServiceButton.IsEnabled = SettingsMenuButton.IsEnabled = connected && !busy;
        ChooseButton.IsEnabled = !busy && !gitBusy;
        TestButton.IsEnabled = connected && !busy && File.Exists(Zapret.TestScript(root)) &&
            state is { Service: null, OtherProcesses: 0, ManualProcesses.Length: 0 };
        TestRestriction.Text = service is not null ? "Чтобы запустить штатные тесты, удали службу Zapret в меню управления." :
            state?.ManualProcesses.Length > 0 ? "Останови текущую стратегию перед проверкой." :
            state?.OtherProcesses > 0 ? "Для проверки нужно закрыть экземпляр Zapret из другой папки." :
            connected && !File.Exists(Zapret.TestScript(root)) ? "Скрипт проверки отсутствует в этой папке." : "";
        TestRestriction.Visibility = TestRestriction.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        TestsServiceButton.Visibility = service is not null ? Visibility.Visible : Visibility.Collapsed;
        TestsServiceButton.IsEnabled = !busy;
        OpenRootButton.IsEnabled = connected;
        OpenReportsButton.IsEnabled = connected && Directory.Exists(Zapret.ReportDirectory(root));
        SelectBestButton.IsEnabled = BestAvailable();
        UpdateGitButtons();
    }

    private bool MatchesService() =>
        string.Equals(Path.GetFileNameWithoutExtension(Strategies.SelectedItem as string), state?.Service?.Strategy,
            StringComparison.OrdinalIgnoreCase) && Strategies.SelectedItem is string && state?.Service?.Strategy is not null;

    private void FilterChanged(object sender, TextChangedEventArgs e)
    {
        if (ClearSearch is not null) ClearSearch.Visibility = Search.Text.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        if (SearchHint is not null) SearchHint.Visibility = Search.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        if (Strategies is not null) FilterStrategies();
    }

    private void ClearSearchClicked(object sender, RoutedEventArgs e)
    {
        Search.Clear();
        Search.Focus();
    }

    private void SearchKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key != System.Windows.Input.Key.Escape || Search.Text.Length == 0) return;
        Search.Clear();
        e.Handled = true;
    }

    private void FilterStrategies()
    {
        var query = Search.Text.Trim();
        var visible = strategyNames.Where(name => name.Contains(query, StringComparison.OrdinalIgnoreCase)).ToArray();
        settingItems = true;
        try
        {
            Strategies.ItemsSource = visible;
            Strategies.SelectedItem = visible.FirstOrDefault(name =>
                string.Equals(name, selection, StringComparison.OrdinalIgnoreCase))
                ?? visible.FirstOrDefault(name =>
                    string.Equals(Path.GetFileNameWithoutExtension(name), state?.Service?.Strategy,
                        StringComparison.OrdinalIgnoreCase))
                ?? visible.FirstOrDefault();
        }
        finally { settingItems = false; }
        if (query.Length == 0) selection = Strategies.SelectedItem as string ?? selection;
        EmptyStrategies.Visibility = visible.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        EmptyStrategies.Text = !connected ? "Выбери папку Zapret в настройках." :
            strategyNames.Length == 0 ? "В папке нет файлов general*.bat." : "Совпадений нет. Измени запрос или сбрось поиск.";
        StrategyCount.Text = $"Показано {visible.Length} из {strategyNames.Length}";
        ScrollToSelection();
        UpdateButtons();
    }

    private void ScrollToSelection()
    {
        if (Strategies.SelectedItem is string name) Strategies.ScrollIntoView(name);
    }

    private void SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (settingItems) return;
        selection = Strategies.SelectedItem as string ?? selection;
        UpdateButtons();
    }

    private async void StartClicked(object sender, RoutedEventArgs e)
    {
        RefreshState();
        if (!StartButton.IsEnabled || Strategies.SelectedItem is not string name) return;
        var asService = state?.Service is { ExecutableExists: true } && MatchesService();
        var updateAutostart = !asService && state?.Service is { IsLocal: true, Auto: true };
        Notice.Text = "Запускаю " + name + "…";
        try
        {
            busy = true;
            UpdateButtons();
            using var process = asService ? Zapret.ChangeActivity(root, startService: true) : Zapret.LaunchStrategy(root, name, updateAutostart);
            await process.WaitForExitAsync();
            var autosaveFailed = updateAutostart && process.ExitCode == Zapret.AutosaveFailed;
            if (process.ExitCode != 0 && !autosaveFailed)
                throw new IOException($"Команда завершилась с кодом {process.ExitCode}.");
            for (var i = 0; i < 20; i++)
            {
                RefreshState();
                if (asService ? state?.Service?.Status == 4 : state?.ManualProcesses.Length > 0) break;
                await Task.Delay(300);
            }
            if (asService ? state?.Service?.Status != 4 : state?.ManualProcesses.Length is not > 0)
                throw new IOException("Запуск не подтверждён. Проверь состояние и диагностику.");
            if (!asService) manualStrategy = name;
            selection = name;
            Notice.Text = autosaveFailed ? "Запущено · " + name + " · Не удалось обновить автозапуск." :
                updateAutostart ? "Запущено и сохранено для автозапуска · " + name : "Запущено · " + name;
        }
        catch (Exception ex) { ShowError(ex); }
        finally { busy = false; RefreshAll(); }
    }

    private async void StopClicked(object sender, RoutedEventArgs e)
    {
        RefreshState();
        if (!StopButton.IsEnabled) return;
        Notice.Text = "Останавливаю Zapret…";
        try
        {
            busy = true;
            UpdateButtons();
            using var process = Zapret.ChangeActivity(root, startService: false);
            await process.WaitForExitAsync();
            if (process.ExitCode != 0) throw new IOException($"Остановка завершилась с кодом {process.ExitCode}.");
            for (var i = 0; i < 20; i++)
            {
                RefreshState();
                if (state is { ManualProcesses.Length: 0 } && state.Service is not { IsLocal: true, Status: not 1 }) break;
                await Task.Delay(300);
            }
            if (state is not { ManualProcesses.Length: 0 } || state.Service is { IsLocal: true, Status: not 1 })
                throw new IOException("Остановка пока не подтверждена. Проверь состояние.");
            Notice.Text = "Zapret остановлен.";
        }
        catch (Exception ex) { ShowError(ex); }
        finally { busy = false; RefreshAll(); }
    }

    private async void ServiceClicked(object sender, RoutedEventArgs e)
    {
        if (page is 0 or 1)
        {
            var name = Strategies.SelectedItem as string;
            Notice.Text = name is null
                ? "В меню службы доступны Install Service и Remove Services."
                : $"Для автозапуска выбери Install Service, затем {name}. Для удаления службы выбери Remove Services.";
        }
        await RunInteractive(() => Zapret.LaunchMenu(root), "Меню Zapret закрыто.");
    }

    private async void TestClicked(object sender, RoutedEventArgs e)
    {
        RefreshState();
        if (!TestButton.IsEnabled) return;
        Notice.Text = "Выбери тип проверки и стратегии в открывшемся окне PowerShell.";
        await RunInteractive(() => Zapret.LaunchTests(root), "Окно проверки закрыто. Сохранённые отчёты обновлены.");
        LoadReport();
    }

    private async Task RunInteractive(Func<Process> launch, string completed)
    {
        if (!connected || busy) return;
        try
        {
            busy = true;
            UpdateButtons();
            using var process = launch();
            await process.WaitForExitAsync();
            Notice.Text = process.ExitCode == 0 ? completed : $"Окно закрыто · код {process.ExitCode}.";
        }
        catch (Exception ex) { ShowError(ex); }
        finally { busy = false; RefreshAll(); }
    }

    private void RefreshReports()
    {
        var directory = Zapret.ReportDirectory(root);
        var next = connected && Directory.Exists(directory)
            ? Directory.EnumerateFiles(directory, "test_results_*.txt")
                .OrderByDescending(path => path, StringComparer.OrdinalIgnoreCase).Select(path => new Report(path)).ToArray()
            : [];
        if (next.SequenceEqual(reports))
        {
            if (next.Length == 0) ReportText.Text = "Сохранённых отчётов пока нет.";
            return;
        }
        var previous = Reports.SelectedItem as Report;
        var wasFirst = previous is null || Equals(previous, reports.FirstOrDefault());
        reports = next;
        Reports.DisplayMemberPath = nameof(Report.Label);
        Reports.ItemsSource = reports;
        Reports.SelectedItem = wasFirst ? reports.FirstOrDefault() : reports.FirstOrDefault(item => item == previous);
        if (Reports.SelectedItem is null && reports.Length > 0) Reports.SelectedIndex = 0;
    }

    private void ReportChanged(object sender, SelectionChangedEventArgs e) => LoadReport();

    private void LoadReport()
    {
        reportStrategy = null;
        ReportText.Text = "Сохранённых отчётов пока нет.";
        if (Reports.SelectedItem is Report report)
        {
            Guard(() =>
            {
                ReportText.Text = File.ReadAllText(report.Path);
                const string prefix = "Best strategy:";
                reportStrategy = ReportText.Text.Split('\n')
                    .LastOrDefault(line => line.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))?[prefix.Length..].Trim();
            });
        }
        SelectBestButton.IsEnabled = BestAvailable();
    }

    private string? ReportStrategyName() => reportStrategy is null ? null :
        strategyNames.FirstOrDefault(name => string.Equals(name, reportStrategy, StringComparison.OrdinalIgnoreCase) ||
            string.Equals(Path.GetFileNameWithoutExtension(name), reportStrategy, StringComparison.OrdinalIgnoreCase));

    private bool BestAvailable() => ReportStrategyName() != null;

    private void SelectBestClicked(object sender, RoutedEventArgs e)
    {
        var best = ReportStrategyName();
        if (best is null) return;
        Search.Clear();
        SetPage(0);
        Strategies.SelectedItem = best;
        Strategies.ScrollIntoView(best);
        Notice.Text = "Выбрана стратегия из отчёта · " + best;
    }

    private void ChooseClicked(object sender, RoutedEventArgs e) => Guard(() =>
    {
        var picker = new Microsoft.Win32.OpenFolderDialog { Title = "Выбери папку zapret-discord-youtube" };
        if (Directory.Exists(root)) picker.InitialDirectory = root;
        if (picker.ShowDialog(this) != true) return;
        if (!Zapret.ValidRoot(picker.FolderName))
            throw new IOException("В выбранной папке должны быть service.bat, папка lists и bin\\winws2.exe или bin\\winws.exe.");
        Zapret.SaveRoot(picker.FolderName);
        root = picker.FolderName;
        manualStrategy = null;
        Notice.Text = "Папка Zapret подключена.";
        RefreshAll();
        ResetUpdates();
    });

    private void OpenRootClicked(object sender, RoutedEventArgs e) => OpenFolder(root);
    private void OpenReportsClicked(object sender, RoutedEventArgs e) => OpenFolder(Zapret.ReportDirectory(root));

    private void OpenFolder(string path) => Guard(() =>
    {
        using var process = Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
    });

    private void Guard(Action action)
    {
        try { action(); }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception or ArgumentException)
        { ShowError(ex); }
    }

    private void ShowError(Exception ex) =>
        Notice.Text = ex is Win32Exception { NativeErrorCode: 1223 } ? "Действие отменено." : ex.Message;
}
