using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace PszKod;

public sealed partial class MainWindow
{
    static FontIcon Glyph(string glyph) => new() { Glyph = glyph, FontSize = 15 };
    static StackPanel Caption(string glyph, string text) => new()
    {
        Orientation = Orientation.Horizontal,
        Spacing = 8,
        VerticalAlignment = VerticalAlignment.Center,
        Children = { Glyph(glyph), new TextBlock { Text = text, VerticalAlignment = VerticalAlignment.Center } }
    };

    // Dialogs have their own visual layer. Route errors to the InfoBar inside
    // the active dialog so that it remains readable above the modal scrim.
    readonly DispatcherTimer noticeTimeout = new() { Interval = TimeSpan.FromSeconds(8) };
    static InfoBar FormNotice()
    {
        var bar = new InfoBar { Severity = InfoBarSeverity.Error, IsClosable = true };
        AutomationProperties.SetLiveSetting(bar, Microsoft.UI.Xaml.Automation.Peers.AutomationLiveSetting.Assertive);
        return bar;
    }
    internal static void ShowNotice(InfoBar target, string message, InfoBarSeverity severity = InfoBarSeverity.Error)
    {
        target.Severity = severity;
        target.Message = message.Trim();
        target.IsOpen = true;
        if (target.IsLoaded) target.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
    }
    void SetupNotices()
    {
        noticeTimeout.Tick += (_, _) => { noticeTimeout.Stop(); Notice.IsOpen = false; };
        Notice.PointerEntered += (_, _) => noticeTimeout.Stop();
        Notice.PointerExited += (_, _) => { if (Notice.IsOpen) noticeTimeout.Start(); };
        Notice.Closed += (_, _) => noticeTimeout.Stop();
    }
    void Notify(string message, InfoBarSeverity severity = InfoBarSeverity.Error)
    {
        if (closed || string.IsNullOrWhiteSpace(message)) return;
        noticeTimeout.Stop();
        string first = message.Trim().ReplaceLineEndings("\n").Split('\n', 2)[0];
        ShowNotice(Notice, first.Length > 300 ? first[..299] + "…" : first, severity);
        noticeTimeout.Start();
    }
}
