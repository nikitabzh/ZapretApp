using System;
using System.IO;

namespace ZapretApp;

internal enum ThemeSetting { Dark, Light }

internal static class UiTheme
{
    private static readonly string Location = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ZapretDesktop", "theme.txt");

    internal static ThemeSetting Load(string? preview)
    {
        try
        {
            var value = preview ?? (File.Exists(Location) ? File.ReadAllText(Location).Trim() : null);
            return string.Equals(value, "Light", StringComparison.OrdinalIgnoreCase) ? ThemeSetting.Light : ThemeSetting.Dark;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return ThemeSetting.Dark;
        }
    }

    internal static void Save(ThemeSetting value)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(Location)!);
        var temporary = Location + "." + Environment.ProcessId + ".tmp";
        File.WriteAllText(temporary, value.ToString());
        File.Move(temporary, Location, overwrite: true);
    }
}
