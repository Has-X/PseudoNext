using Microsoft.UI.Xaml;
using Windows.UI;
using Windows.UI.ViewManagement;

namespace PszKod;

public sealed partial class MainWindow
{
    readonly UISettings systemColors = new();

    void SetupBrand()
    {
        Root.ActualThemeChanged += (_, _) => RefreshBrand();
        systemColors.ColorValuesChanged += SystemColorsChanged;
        Closed += (_, _) => systemColors.ColorValuesChanged -= SystemColorsChanged;
        RefreshBrand();
    }

    void SystemColorsChanged(UISettings sender, object args)
    {
        DispatcherQueue.TryEnqueue(() => { if (!closed) RefreshBrand(); });
    }

    static Color BrandColor(Color baseColor, Color accent, bool dark)
    {
        // Tint only the P. Keep the terminal prompt and its background constant.
        int weight = dark ? 14 : 9;
        byte Mix(int channel, int tint) => (byte)((channel * (100 - weight) + tint * weight) / 100);
        return Color.FromArgb(255, Mix(baseColor.R, accent.R), Mix(baseColor.G, accent.G), Mix(baseColor.B, accent.B));
    }

    void RefreshBrand()
    {
        bool dark = Root.ActualTheme == ElementTheme.Dark;
        Color accent = systemColors.GetColorValue(dark ? UIColorType.Accent : UIColorType.AccentDark1);
        BlueStart.Color = BrandColor(Color.FromArgb(255, 20, 99, 255), accent, dark);
        BlueMiddle.Color = BrandColor(Color.FromArgb(255, 38, 135, 255), accent, dark);
        BlueEnd.Color = BrandColor(Color.FromArgb(255, 98, 183, 255), accent, dark);
    }
}
