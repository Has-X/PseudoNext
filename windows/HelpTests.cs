using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;

namespace PszKod;

public sealed partial class HelpView
{
    internal async Task Exercise(Action<bool, string> check, Func<Task> capture)
    {
        async Task SetQuery(string query)
        {
            Query.Text = query;
            await Task.Delay(100);
        }
        await Task.Delay(180);
        bool initial = hu;
        var size = ActualSize;
        var origin = Query.TransformToVisual(null).TransformPoint(new Windows.Foundation.Point());
        bool Stable() => ActualSize == size && Query.TransformToVisual(null).TransformPoint(new Windows.Foundation.Point()).Equals(origin);
        check(results.Length == 29 && results.Select(t => t.Id).Distinct().Count() == 29, "help index");
        await SetQuery("tombok arrays");
        check(Selected?.Id == "structures", "help bilingual accent insensitive");
        Locale.SelectedIndex = initial ? 1 : 0;
        await Task.Delay(100);
        check(hu != initial && Selected?.Id == "structures" && Heading.Text == Selected.Title(hu), "help locale keeps article");
        await SetQuery("NO_TOPIC_99000");
        check(Selected == null && !OpenExample.IsEnabled && !Execute.IsEnabled, "help empty search");
        check(Stable(), "stable search position with zero matches");
        await SetQuery("");
        Section.SelectedIndex = 3;
        await Task.Delay(80);
        check(results.Length == 9 && !OpenExample.IsEnabled && Stable(), "help IDE guides");
        Locale.SelectedIndex = initial ? 0 : 1;
        Section.SelectedIndex = 0;
        await Task.Delay(100);
        async Task InvokeRun(string expected, string id)
        {
            ((IInvokeProvider)new ButtonAutomationPeer(Execute).GetPattern(PatternInterface.Invoke)).Invoke();
            for (int i = 0; i < 350 && (!Execute.IsEnabled || ResultLabel.Text == L("Várt kimenet", "Expected output")); i++) await Task.Delay(20);
            check(ResultLabel.Text == L("Kimenet", "Output") && Result.Text.Trim() == expected, "help run " + id + " " + Result.Text.ReplaceLineEndings(" "));
        }
        foreach (var topic in results.Where(t => t.Runnable))
        {
            SelectTopic(Array.IndexOf(results, topic));
            await Task.Delay(25);
            var model = new Outline(topic.Code(hu).ReplaceLineEndings("\r"));
            check(code.TextHighlighters.Count > 0 && code.Text.Length > 0 && topic.Code(hu).Contains(code.Text) &&
                !code.Text.Contains("____") && Examples.Children.Count == Math.Max(0, model.Scopes.Count - 1), "help highlighted " + topic.Id);
            check((Arguments.Visibility == Visibility.Visible) == (topic.Input.Length > 0), "context input " + topic.Id);
            await InvokeRun(topic.Expected(hu), topic.Id);
            check(Stable(), "fixed help bounds " + topic.Id);
        }
        await SetQuery("input");
        check(Selected?.Id == "input", "help direct search");
        Arguments.Text = "12";
        await InvokeRun("24", "custom input");
        check(Stable(), "stable search position after running short example");
        await capture();
        var open = OpenExample;
        ((IInvokeProvider)new ButtonAutomationPeer(open).GetPattern(PatternInterface.Invoke)).Invoke();
    }
}

public sealed partial class MainWindow
{
    async Task TestHelp(Action<bool, string> check)
    {
        var original = current;
        var source = Editor.Text;
        Editor.Select(0, 0); Editor.SelectedText = "/* draft */\r";
        string draft = Editor.Text;
        int count = docs.Count;
        await Help();
        await Task.Delay(350);
        var first = helpWindow!;
        check(Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported()
            ? first.SystemBackdrop is Microsoft.UI.Xaml.Media.MicaBackdrop { Kind: Microsoft.UI.Composition.SystemBackdrops.MicaKind.Base } && helpPage!.Surface.Background == null
            : first.SystemBackdrop == null && helpPage!.Surface.Background != null, "help Mica or opaque fallback");
        var scale = Root.XamlRoot.RasterizationScale;
        var originalSize = AppWindow.Size;
        first.AppWindow.Resize(new Windows.Graphics.SizeInt32((int)(624 * scale), (int)(540 * scale)));
        await Task.Delay(350);
        check(helpPage!.ActualWidth < 650 && AppWindow.Size.Equals(originalSize) && first.ExtendsContentIntoTitleBar, "independent help resize");
        if (Args.Contains("--capture")) await Capture("help-small", helpPage);
        first.Close();
        await Task.Delay(150);
        check(helpPage == null && current == original && Editor.Text == draft && docs.Count == count, "help close preserves draft");
        await Help();
        try
        {
            var view = helpPage ?? throw new Exception("Help not opened");
            await Task.Delay(350);
            check(view.XamlRoot != Root.XamlRoot && view.IsLoaded && Root.KeyboardAccelerators.Any(k => k.IsEnabled), "independent editor and help");
            var presenter = (Microsoft.UI.Windowing.OverlappedPresenter)helpWindow!.AppWindow.Presenter;
            presenter.Minimize();
            await Task.Delay(200);
            check(presenter.State == Microsoft.UI.Windowing.OverlappedPresenterState.Minimized, "help minimizes");
            await Help();
            await Task.Delay(300);
            check(ReferenceEquals(view, helpPage) && presenter.State != Microsoft.UI.Windowing.OverlappedPresenterState.Minimized, "F1 restores help");
            await view.Exercise(check, () => Args.Contains("--capture") ? Capture("help", view) : Task.CompletedTask);
            await Task.Delay(300);
            check(helpPage == view, "example keeps help open");
        }
        finally { helpWindow?.Close(); }
        check(current != original && Inputs.Text == "12" && path == null && name == "input_" + lang + ".txt", "help editable copy");
        await Run(); check(Output.Text.Trim() == "24", "help copy output");
        await CloseDocument(current);
        ActivateDocument(original);
        check(Editor.Text == draft && Dirty, "help draft preserved");
        Editor.Undo(); check(Editor.Text == source, "help undo preserved");
    }
}
