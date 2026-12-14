using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace ZapretApp;

internal sealed record ServiceState(int Status, int ProcessId, bool IsLocal, bool ExecutableExists, bool Auto, string? Strategy);
internal sealed record Snapshot(ServiceState? Service, int[] ManualProcesses, int OtherProcesses);
internal sealed record Report(string Path)
{
    public string Label => System.IO.Path.GetFileNameWithoutExtension(Path).Replace("test_results_", "");
}

internal static class Zapret
{
    public const string ServiceName = "zapret";
    internal const int AutosaveFailed = 239;
    private static readonly string[] ExecutableNames = ["winws", "winws2"];
    internal static string AppFolder => Path.GetDirectoryName(
        Path.TrimEndingDirectorySeparator(AppContext.BaseDirectory))!;
    internal static string DefaultRoot => Path.Combine(Path.GetDirectoryName(AppFolder)!, "zapret-discord-youtube");
    private static readonly string Config = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ZapretDesktop", "folder.txt");
    internal static string LoadRoot() => File.Exists(Config) ? File.ReadAllText(Config).Trim() : DefaultRoot;

    internal static void SaveRoot(string path)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(Config)!);
        var temporary = Config + "." + Environment.ProcessId + ".tmp";
        File.WriteAllText(temporary, path);
        File.Move(temporary, Config, overwrite: true);
    }

    internal static bool ValidRoot(string root) => File.Exists(Path.Combine(root, "service.bat")) &&
        Executables(root).Any(File.Exists) && Directory.Exists(Path.Combine(root, "lists"));

    internal static string[] Strategies(string root) => Directory.EnumerateFiles(root, "general*.bat")
        .Select(Path.GetFileName)
        .OfType<string>()
        .OrderBy(name => Regex.Replace(name, @"\d+", match => match.Value.PadLeft(8, '0')),
            StringComparer.OrdinalIgnoreCase)
        .ToArray();

    private static IEnumerable<string> Executables(string root) => ExecutableNames.Select(name =>
        Path.GetFullPath(Path.Combine(root, "bin", name + ".exe")));
    internal static string ReportDirectory(string root) => Path.Combine(root, "utils", "test results");
    internal static string TestScript(string root) => Path.Combine(root, "utils", "test zapret.ps1");
    internal static string Version(string root) => ReadOptional(Path.Combine(root, ".service", "version.txt"))?.Trim() ?? "Не определена";
    private static string? ReadOptional(string path) => File.Exists(path) ? File.ReadAllText(path) : null;

    internal static (string Game, string IpSet, bool Updates, string? YoutubeWs) Settings(string root)
    {
        var game = "выключен";
        foreach (var raw in (ReadOptional(Path.Combine(root, "utils", "game_filter.enabled")) ?? "").Split('\n'))
        {
            var line = raw.Trim().ToLowerInvariant();
            if (line is "mode=all" or "all") game = "TCP и UDP";
            if (line is "mode=tcp" or "tcp") game = "TCP";
            if (line is "mode=udp" or "udp") game = "UDP";
            if (line is "mode=disabled") game = "выключен";
        }
        var list = ReadOptional(Path.Combine(root, "lists", "ipset-all.txt"));
        var ipset = list is null ? "файл отсутствует" :
            list.Length == 0 ? "все адреса" :
            list.Contains("203.0.113.113/32", StringComparison.Ordinal) ? "выключен" : "по списку";
        var ws = ReadOptional(Path.Combine(root, "utils", "youtube_ws.enabled"));
        var mode = ws?.Split('\n').LastOrDefault(line => line.StartsWith("mode=", StringComparison.OrdinalIgnoreCase))
            ?[5..].Trim().ToLowerInvariant();
        var youtubeWs = ws is null ? null : mode switch
        {
            "disabled" => "выключен",
            "ws-fake" or "ws-disorder" or "ws-disorder2" => mode,
            _ => "режим не распознан"
        };
        return (game, ipset, File.Exists(Path.Combine(root, "utils", "check_updates.enabled")), youtubeWs);
    }

    internal static Snapshot ReadState(string root)
    {
        var service = ReadService(root);
        var local = new List<int>();
        var other = 0;
        foreach (var process in ExecutableNames.SelectMany(name => Process.GetProcessesByName(name)))
        {
            using (process)
            {
                if (process.Id == service?.ProcessId) continue;
                if (IsLocalExecutable(root, ProcessImage(process.Id))) local.Add(process.Id);
                else other++;
            }
        }
        return new(service, local.ToArray(), other);
    }

    internal static ServiceState? ReadService(string root)
    {
        var manager = OpenSCManager(null, null, 1);
        if (manager == IntPtr.Zero) throw new Win32Exception();
        try
        {
            var service = OpenService(manager, ServiceName, 4);
            if (service == IntPtr.Zero)
            {
                var error = Marshal.GetLastWin32Error();
                if (error == 1060) return null;
                throw new Win32Exception(error);
            }
            try
            {
                if (!QueryServiceStatusEx(service, 0, out var status, Marshal.SizeOf<NativeServiceStatus>(), out _))
                    throw new Win32Exception();
                using var key = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\zapret");
                var command = key?.GetValue("ImagePath") as string ?? "";
                var path = Regex.Match(command.TrimStart(), "^\"([^\"]+)\"|^([^\\s]+)").Groups;
                var image = Environment.ExpandEnvironmentVariables(path[1].Success ? path[1].Value : path[2].Value);
                return new(status.CurrentState, status.ProcessId, IsLocalExecutable(root, image), File.Exists(image),
                    key?.GetValue("Start") is 2, key?.GetValue("zapret-discord-youtube") as string);
            }
            finally { CloseServiceHandle(service); }
        }
        finally { CloseServiceHandle(manager); }
    }

    private static bool IsLocalExecutable(string root, string? image) =>
        !string.IsNullOrEmpty(image) && Executables(root).Contains(image, StringComparer.OrdinalIgnoreCase);

    internal static Process LaunchStrategy(string root, string name, bool updateAutostart)
    {
        if (!Regex.IsMatch(name, @"\Ageneral[A-Za-z0-9 ._()-]*\.bat\z", RegexOptions.IgnoreCase) ||
            !File.Exists(Path.Combine(root, name)))
            throw new IOException("Файл стратегии отсутствует или его имя не поддерживается.");
        if (!ValidRoot(root)) throw new IOException("Папка Zapret недоступна.");
        return Start(BatchStartInfo(root, name, menu: false, updateAutostart));
    }

    internal static Process LaunchMenu(string root)
    {
        if (!ValidRoot(root)) throw new IOException("Папка Zapret недоступна.");
        return Start(BatchStartInfo(root, "service.bat", menu: true));
    }

    internal static ProcessStartInfo BatchStartInfo(string root, string name, bool menu, bool updateAutostart = false)
    {
        var start = Elevated(WindowsPowerShell, root);
        start.WindowStyle = menu ? ProcessWindowStyle.Normal : ProcessWindowStyle.Hidden;

        // UAC can start a process in System32. Set the directory inside the elevated console.
        var location = "'" + Path.GetFullPath(root).Replace("'", "''", StringComparison.Ordinal) + "'";
        var invocation = menu ? "& './service.bat' 'admin'" : BackgroundStrategy(name);
        var waitOnFailure = menu
            ? """
              Write-Host "Консоль Zapret завершилась с кодом $result." -ForegroundColor Red
              [void](Read-Host 'Нажми Enter, чтобы закрыть окно')
              """
            : "";
        var captureProcesses = updateAutostart ? CaptureStrategyProcesses : "";
        var saveStrategy = updateAutostart ? SaveServiceStrategy(root, name) : "";
        var script = $$"""
            $ErrorActionPreference = 'Stop'
            $result = 1
            try {
                Set-Location -LiteralPath {{location}}
                {{captureProcesses}}
                $global:LASTEXITCODE = 0
                {{invocation}}
                $result = $LASTEXITCODE
            } catch {
                Write-Host $_.Exception.Message -ForegroundColor Red
            }
            if ($result -ne 0) {
                {{waitOnFailure}}
            }
            {{saveStrategy}}
            exit $result
            """;

        foreach (var arg in new[] { "-NoLogo", "-NoProfile", "-EncodedCommand",
            Convert.ToBase64String(Encoding.Unicode.GetBytes(script)) })
            start.ArgumentList.Add(arg);
        return start;
    }

    // START /B shares the hidden launcher's console. Keep %~dp0 and the original batch encoding intact.
    private static string BackgroundStrategy(string name) => $$"""
        $source = Join-Path (Get-Location).Path '{{name}}'
        $encoding = [Text.Encoding]::GetEncoding(28591)
        $batch = $encoding.GetString([IO.File]::ReadAllBytes($source))
        $launch = [regex]'(?im)^([ \t]*@?start[ \t]+(?:"[^"\r\n]*"[ \t]+)?)(?:/min[ \t]+)?(?="(?:%BIN%|%~dp0bin\\)winws2?\.exe")'
        if ($launch.Matches($batch).Count -ne 1) {
            throw 'Не удалось определить команду запуска стратегии.'
        }
        $batch = $launch.Replace($batch, '$1/b ')
        $temporary = Join-Path (Get-Location).Path ('.zapret-' + [guid]::NewGuid() + '.bat')
        $file = [IO.File]::Open($temporary, 'CreateNew', 'Write', 'Read')
        try {
            $bytes = $encoding.GetBytes($batch)
            $file.Write($bytes, 0, $bytes.Length)
            $file.Dispose()
            & $temporary
        } finally {
            $file.Dispose()
            [IO.File]::Delete($temporary)
        }
        """;

    private const string CaptureStrategyProcesses = """
        function Get-ZapretProcess {
            Get-CimInstance Win32_Process -Filter "Name = 'winws.exe' OR Name = 'winws2.exe'"
        }
        $capturedProcesses = $false
        try {
            $previousProcessIds = @(Get-ZapretProcess | ForEach-Object ProcessId)
            $capturedProcesses = $true
        } catch {
            Write-Host $_.Exception.Message -ForegroundColor Red
        }
        """;

    private static string SaveServiceStrategy(string root, string name)
    {
        var executables = string.Join(", ", Executables(root).Select(path => "'" + path.Replace("'", "''") + "'"));
        var strategy = Path.GetFileNameWithoutExtension(name);
        return $$"""
            if ($result -eq 0) {
                try {
                    if (!$capturedProcesses) { exit {{AutosaveFailed}} }
                    $localExecutables = @({{executables}})
                    for ($attempt = 0; $attempt -lt 10; $attempt++) {
                        Start-Sleep -Milliseconds 300
                        $started = @(Get-ZapretProcess | Where-Object {
                            $_.ProcessId -notin $previousProcessIds -and $_.ExecutablePath -in $localExecutables
                        })
                        if ($started.Count -gt 1) { exit {{AutosaveFailed}} }
                        if ($started.Count -eq 1) { break }
                    }
                    if ($started.Count -ne 1) { exit {{AutosaveFailed}} }

                    $process = $started[0]
                    Start-Sleep -Milliseconds 1500
                    $running = @(Get-ZapretProcess)
                    if ($running.Count -ne 1 -or $running[0].ProcessId -ne $process.ProcessId -or
                        $running[0].CreationDate -ne $process.CreationDate -or
                        $running[0].ExecutablePath -ne $process.ExecutablePath) { exit {{AutosaveFailed}} }
                    $service = Get-CimInstance Win32_Service -Filter "Name = 'zapret'"
                    $serviceImage = [regex]::Match($service.PathName, '^\s*(?:"([^"]+)"|(\S+))')
                    $imagePath = [Environment]::ExpandEnvironmentVariables(
                        $serviceImage.Groups[1].Value + $serviceImage.Groups[2].Value)
                    if ($service.State -ne 'Stopped' -or $service.StartMode -ne 'Auto' -or
                        $imagePath -notin $localExecutables) { exit {{AutosaveFailed}} }

                    $command = [regex]::Match($process.CommandLine, '^\s*(?:"[^"]+"|\S+)\s+(.+)$')
                    if (!$command.Success) { exit {{AutosaveFailed}} }
                    $arguments = $command.Groups[1].Value
                    if ($arguments -notmatch '^--chdir(?:\s|$)') { $arguments = '--chdir ' + $arguments }
                    $path = '"' + $process.ExecutablePath + '" ' + $arguments
                    $change = Invoke-CimMethod -InputObject $service -MethodName Change -Arguments @{PathName = $path}
                    if ($change.ReturnValue -ne 0) { exit {{AutosaveFailed}} }
                    try {
                        Set-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\zapret' -Name 'zapret-discord-youtube' -Value '{{strategy}}'
                    } catch {
                        Invoke-CimMethod -InputObject $service -MethodName Change -Arguments @{PathName = $service.PathName} |
                            Out-Null
                        exit {{AutosaveFailed}}
                    }
                } catch {
                    exit {{AutosaveFailed}}
                }
            }
            """;
    }

    private static string WindowsPowerShell =>
        Path.Combine(Environment.SystemDirectory, "WindowsPowerShell", "v1.0", "powershell.exe");

    internal static Process LaunchTests(string root)
    {
        var test = TestScript(root);
        if (!File.Exists(test)) throw new IOException("Скрипт проверки не найден.");
        var start = Elevated(WindowsPowerShell, root);
        foreach (var arg in new[] { "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", test })
            start.ArgumentList.Add(arg);
        return Start(start);
    }

    internal static Process ChangeActivity(string root, bool startService)
    {
        var start = Elevated(Environment.ProcessPath!, root);
        start.ArgumentList.Add(startService ? "--start-service" : "--stop");
        start.ArgumentList.Add(root);
        return Start(start);
    }

    private static ProcessStartInfo Elevated(string path, string root) => new(path)
    {
        WorkingDirectory = root, UseShellExecute = true, Verb = "runas"
    };

    private static Process Start(ProcessStartInfo start) => Process.Start(start) ??
        throw new IOException("Windows не запустила команду.");

    internal static int ApplyActivity(string root, bool startService)
    {
        if (!ValidRoot(root)) return 2;
        var state = ReadState(root);
        if (startService)
        {
            if (state.Service is not { IsLocal: true, Status: 1, ExecutableExists: true } || state.ManualProcesses.Length > 0 ||
                state.OtherProcesses > 0) return 3;
            return ServiceCommand("start");
        }

        if (state.Service is { IsLocal: true, Status: 4 } && ServiceCommand("stop") != 0) return 4;
        foreach (var id in state.ManualProcesses)
        {
            using var handle = OpenProcess(0x1001, false, id);
            if (handle.IsInvalid) continue;
            if (IsLocalExecutable(root, ProcessImage(handle)) && !TerminateProcess(handle, 0))
                return 5;
        }
        return 0;
    }

    private static int ServiceCommand(string command)
    {
        var start = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "sc.exe"))
        {
            UseShellExecute = false, CreateNoWindow = true
        };
        start.ArgumentList.Add(command);
        start.ArgumentList.Add(ServiceName);
        using var process = Start(start);
        return process.WaitForExit(15000) ? process.ExitCode : 6;
    }

    private static string? ProcessImage(int processId)
    {
        using var handle = OpenProcess(0x1000, false, processId);
        return handle.IsInvalid ? null : ProcessImage(handle);
    }

    private static string? ProcessImage(Microsoft.Win32.SafeHandles.SafeProcessHandle handle)
    {
        var size = 32768;
        var buffer = new StringBuilder(size);
        return QueryFullProcessImageName(handle, 0, buffer, ref size) ? buffer.ToString() : null;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeServiceStatus
    {
        public int ServiceType, CurrentState, ControlsAccepted, Win32ExitCode, ServiceSpecificExitCode;
        public int CheckPoint, WaitHint, ProcessId, ServiceFlags;
    }

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr OpenSCManager(string? machine, string? database, int access);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr OpenService(IntPtr manager, string name, int access);
    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool QueryServiceStatusEx(IntPtr service, int level, out NativeServiceStatus status, int size, out int needed);
    [DllImport("advapi32.dll")]
    private static extern bool CloseServiceHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern Microsoft.Win32.SafeHandles.SafeProcessHandle OpenProcess(int access, bool inherit, int processId);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool QueryFullProcessImageName(Microsoft.Win32.SafeHandles.SafeProcessHandle process,
        int flags, StringBuilder name, ref int size);
    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool TerminateProcess(Microsoft.Win32.SafeHandles.SafeProcessHandle process, int exitCode);
}
