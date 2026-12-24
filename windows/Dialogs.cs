using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.UI.ViewManagement;

namespace PszKod;

public sealed partial class MainWindow
{
    static Rectangle? DialogShade(ContentDialog dialog) =>
        VisualTreeHelper.GetOpenPopupsForXamlRoot(dialog.XamlRoot)
            .Select(popup => popup.Child).OfType<Rectangle>()
            .FirstOrDefault(layer => layer.Name == "SmokeLayerBackground");

    static Windows.Foundation.IAsyncOperation<ContentDialogResult> ShowDialog(ContentDialog dialog)
    {
        if (new UISettings().AnimationsEnabled && !new AccessibilitySettings().HighContrast)
            dialog.Loaded += FadeInDialog;
        return dialog.ShowAsync();
    }

    static void FadeInDialog(object sender, RoutedEventArgs args)
    {
        var dialog = (ContentDialog)sender;
        dialog.Loaded -= FadeInDialog;
        // WinUI hosts the shade in a separate popup. Leave other templates and
        // the native dismissal transition alone.
        if (DialogShade(dialog) is not { } shade) return;
        var panel = ElementCompositionPreview.GetElementVisual(dialog);
        var background = ElementCompositionPreview.GetElementVisual(shade);
        var fade = panel.Compositor.CreateScalarKeyFrameAnimation();
        fade.InsertKeyFrame(0, 0);
        fade.InsertKeyFrame(1, 1, panel.Compositor.CreateLinearEasingFunction());
        fade.Duration = TimeSpan.FromMilliseconds(120);
        background.StartAnimation(nameof(background.Opacity), fade);
        panel.StartAnimation(nameof(panel.Opacity), fade);
    }
}
