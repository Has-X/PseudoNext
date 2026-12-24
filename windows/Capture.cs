using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using System.Runtime.InteropServices.WindowsRuntime;

namespace PszKod;

public sealed partial class MainWindow
{
    async Task Capture(string prefix = "ide", Microsoft.UI.Xaml.UIElement? target = null)
    {
        await Task.Delay(280);
        var image = new RenderTargetBitmap();
        await image.RenderAsync(target ?? Root);
        var pixels = await image.GetPixelsAsync();
        using var output = File.Create(Path.Combine(AppContext.BaseDirectory, $"{prefix}-{lang}.png"));
        using var stream = output.AsRandomAccessStream();
        var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied,
            (uint)image.PixelWidth, (uint)image.PixelHeight, 96, 96, pixels.ToArray());
        await encoder.FlushAsync();
    }
}
