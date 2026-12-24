using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;

namespace PszKod;

public sealed partial class MainWindow
{
    async Task TestWorkspace(Action<bool, string> check)
    {
        await Task.Delay(150);
        check(Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported()
            ? SystemBackdrop is Microsoft.UI.Xaml.Media.MicaBackdrop { Kind: Microsoft.UI.Composition.SystemBackdrops.MicaKind.BaseAlt } && Root.Background == null
            : SystemBackdrop == null && Root.Background != null, "tabbed Mica or opaque fallback");
        check(Routine.Items.Count == 2 && ScopeSlot.Visibility == Visibility.Visible, "main and routine tabs");
        await commands["outputPanel"]();
        for (int attempt = 0; attempt < 40 && Lower.ActualHeight > 40; attempt++) await Task.Delay(25);
        check(Lower.ActualHeight <= 40 && BottomContent.Visibility == Visibility.Collapsed, "collapse bottom panel");
        check(Tabs.Children[0].Visibility == Visibility.Visible && !outline.NeedsInput, "input tab available before first read");
        check(!new Outline(EditorTemplate() + "/* Be: X */\rWrite: \"Read: A, READKEY()\"\rRead F: X").NeedsInput, "ignore comments, literals and file input");
        check(new Outline(EditorTemplate() + T("VARAKOZAS", "WAIT")).NeedsInput, "keyboard input visible");
        check(ViewMenu.Items.Count == 3 && ViewMenu.Items.All(item => item is MenuFlyoutItem { Icon: not null }), "consistent view menu column");
        var priorSource = Editor.Text;
        Editor.Select(Editor.ViewStart, 0);
        Editor.SelectedText = T("Be: SCORE\r", "Read: SCORE\r");
        RefreshStructure();
        check(Tabs.Children[0].Visibility == Visibility.Visible, "input follows read statement");
        Tab(4);
        for (int attempt = 0; attempt < 40 && Lower.ActualHeight <= 40; attempt++) await Task.Delay(25);
        check(Lower.ActualHeight > 40 && Inputs.Visibility == Visibility.Visible && BottomContent.Visibility == Visibility.Visible, "restore bottom panel");
        Tab(0);
        double height = EditorHost.ActualHeight;
        string bad = T("Hiányzó idézőjel", "Missing quote");
        Inputs.Text = "\"";
        await Guard(Run);
        Inputs.Text = "";
        await Task.Delay(100);
        check(Notice.IsOpen && Notice.Message == bad && Notice.Severity == InfoBarSeverity.Error && Notice.ActualWidth > 0 &&
            EditorHost.ActualHeight == height, "global notification without editor movement");
        var noticeBottom = Notice.TransformToVisual(WorkspaceGrid).TransformPoint(new Windows.Foundation.Point(0, Notice.ActualHeight)).Y;
        check(Math.Abs(WorkspaceGrid.ActualHeight - noticeBottom - 12) < 2, "notice above status bar");
        if (Args.Contains("--capture")) await Capture("notice");
        Notice.IsOpen = false;
        Tab(4);
        Editor.Undo();
        RefreshStructure();
        check(Editor.Text == priorSource && tab == 4 && Tabs.Children[0].Visibility == Visibility.Visible, "input remains available after last read removed");
        var before = Editor.Text;
        ContentDialog? modal = null;
        var task = Form(null, d => modal = d);
        try
        {
            for (int i = 0; i < 100 && modal == null && !task.IsCompleted; i++) await Task.Delay(25);
            var dialog = modal ?? throw new Exception("Variable dialog missing");
            var id = Descendants<TextBox>(dialog).Single(b => b.Tag as string == "identifier");
            var type = Descendants<ComboBox>(dialog).Single(b => b.Tag as string == "type");
            check(type.Text == T("Egész", "Integer") && type.SelectedIndex == 0, "default variable type");
            id.Text = "SCORE";
            await Task.Yield();
            var primary = Descendants<Button>(dialog).First(b => b.Name == "PrimaryButton");
            ((IInvokeProvider)new ButtonAutomationPeer(primary).GetPattern(PatternInterface.Invoke)).Invoke();
            var bar = Descendants<InfoBar>(dialog).Single();
            for (int i = 0; i < 100 && !bar.IsOpen && !task.IsCompleted; i++) await Task.Delay(25);
            check(bar.IsOpen && bar.Message == T("Az azonosító már foglalt.", "Identifier already in use.") &&
                !task.IsCompleted && Editor.Text == before, "duplicate identifier notification preserves draft");
            await Task.Delay(300);
            check(bar.IsOpen && bar.ActualHeight > 0 && bar.ActualWidth > 0, "visible dialog notification");
            if (Args.Contains("--capture")) await Capture("duplicate", dialog);
            id.Text = "TOTAL";
            await Task.Delay(60);
            check(!bar.IsOpen, "clear notification on correction");
        }
        finally { if (!task.IsCompleted) modal?.Hide(); await task; }
    }
}
