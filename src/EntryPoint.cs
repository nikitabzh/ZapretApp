using System;
using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace ZapretApp;

internal static class EntryPoint
{
    [STAThread]
    public static int Main(string[] args)
    {
        if (args is ["--start-service" or "--stop", var root])
        {
            try { return Zapret.ApplyActivity(root, args[0] == "--start-service"); }
            catch (Exception) { return 1; }
        }

        var app = new Application();
        var preview = args is ["--preview", _, _, ..];
        var page = preview && args.Length >= 4 && int.TryParse(args[3], out var index) ? index : 0;
        var window = new MainWindow(preview ? args[1] : null, page, preview && args.Length >= 5 ? args[4] : null);
        if (preview)
        {
            window.ShowInTaskbar = false;
            window.ContentRendered += (_, _) =>
            {
                var element = (FrameworkElement)window.Content;
                var bitmap = new RenderTargetBitmap((int)element.ActualWidth, (int)element.ActualHeight,
                    96, 96, PixelFormats.Pbgra32);
                bitmap.Render(element);
                var encoder = new PngBitmapEncoder();
                encoder.Frames.Add(BitmapFrame.Create(bitmap));
                using var file = File.Create(args[2]);
                encoder.Save(file);
                window.Close();
            };
        }
        return app.Run(window);
    }
}
