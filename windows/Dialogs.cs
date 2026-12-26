using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;

namespace PszKod;

public sealed partial class MainWindow
{
    static bool HasOpenDialog(XamlRoot? root) => root != null &&
        VisualTreeHelper.GetOpenPopupsForXamlRoot(root)
            .Any(p => p.Child is ContentDialog || (p.Child != null && Descendants<ContentDialog>(p.Child).Any()));

    static IEnumerable<Rectangle> DialogShades(XamlRoot? root) => root == null
        ? []
        : VisualTreeHelper.GetOpenPopupsForXamlRoot(root)
            .Select(popup => popup.Child).OfType<Rectangle>()
            .Where(layer => layer.Name == "SmokeLayerBackground");

    static Rectangle? DialogShade(ContentDialog dialog) =>
        DialogShades(dialog.XamlRoot).LastOrDefault();

    static Task<ContentDialogResult> ShowDialog(ContentDialog dialog)
    {
        if (HasOpenDialog(dialog.XamlRoot)) return Task.FromResult(ContentDialogResult.None);
        if (dialog.Style == null && Application.Current.Resources.TryGetValue("DefaultContentDialogStyle", out var style) && style is Style defaultStyle)
            dialog.Style = defaultStyle;
        return dialog.ShowAsync().AsTask();
    }
}
