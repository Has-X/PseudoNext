using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using System.Diagnostics;
using System.Text;

namespace PszKod;

public sealed partial class MainWindow
{
    HelpView? helpPage;
    Window? helpWindow;

    Task Help()
    {
        if (asking || closed) return Task.CompletedTask;
        if (helpWindow is { } existing)
        {
            if (existing.AppWindow.Presenter is Microsoft.UI.Windowing.OverlappedPresenter p &&
               p.State == Microsoft.UI.Windowing.OverlappedPresenterState.Minimized) p.Restore();
            existing.Activate();
            helpPage?.FocusSearch();
            return Task.CompletedTask;
        }
        string query = Editor.SelectedText.Trim();
        if (query.Length > 60 || query.Contains('\r') || HelpCatalog.Find(query).Length == 0) query = "";
        var view = new HelpView { RunExample = RunHelp, RequestedTheme = Root.RequestedTheme };
        var window = new Window { Content = view, Title = T("Súgó", "Help") + " — PseudoNext", ExtendsContentIntoTitleBar = true };
        window.AppWindow.TitleBar.PreferredHeightOption = Microsoft.UI.Windowing.TitleBarHeightOption.Tall;
        SyncTitleBarTheme(window, Root.RequestedTheme);
        ApplyWindowMaterial(window, view.Surface, tabbed: false);
        window.SetTitleBar(view.HelpChrome);
        window.AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "PszKod.ico"));
        var scale = Root.XamlRoot.RasterizationScale;
        var area = Microsoft.UI.Windowing.DisplayArea.GetFromWindowId(AppWindow.Id, Microsoft.UI.Windowing.DisplayAreaFallback.Primary).WorkArea;
        int w = Math.Min(area.Width, (int)(990 * scale)), h = Math.Min(area.Height, (int)(680 * scale));
        window.AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(
            area.X + (area.Width - w) / 2, area.Y + (area.Height - h) / 2, w, h));
        helpWindow = window;
        helpPage = view;
        window.Closed += (_, _) =>
        {
            if (helpWindow == window) { helpWindow = null; helpPage = null; }
        };
        view.Connect(() =>
        {
            if (phase != "idle" || asking || closed || ContentDialogOpen())
            {
                view.Warn(T("Előbb fejezd be a szerkesztőben folyó műveletet.", "Finish the current editor operation first."));
                return;
            }
            if (view.Selected is not { Runnable: true } topic) return;
            AddDocument(topic.Code(view.TopicLanguage == "hu"), $"{topic.Id}_{view.TopicLanguage}.txt", null, "\r\n");
            Inputs.Text = view.Input;
            if (NarrowWorkspace && SideVisible) SetSideVisible(false);
            Activate();
            Editor.Focus(FocusState.Programmatic);
        }, window.Close);
        view.Start(lang, query);
        DismissHints();
        window.Activate();
        return Task.CompletedTask;
    }

    bool ContentDialogOpen() => Microsoft.UI.Xaml.Media.VisualTreeHelper.GetOpenPopupsForXamlRoot(Root.XamlRoot)
        .Any(p => p.Child is ContentDialog || (p.Child != null && Descendants<ContentDialog>(p.Child).Any()));

    // Only the displayed example is written. The editor and its process state
    // are untouched. CLI file operations use the default in-memory filesystem.
    async Task<string> RunHelp(string source, string input, string language, CancellationToken cancel)
    {
        var values = InputValues(input);
        string file = Path.Combine(Path.GetTempPath(), $"pszkod-help-{Guid.NewGuid():N}.txt");
        using var process = new Process
        {
            StartInfo = new ProcessStartInfo(Engine)
            {
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardInput = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                StandardOutputEncoding = Encoding.UTF8,
                StandardErrorEncoding = Encoding.UTF8,
                ArgumentList = { "--lang", language, "--", file }
            }
        };
        foreach (var value in values) process.StartInfo.ArgumentList.Add(value);
        try
        {
            await File.WriteAllBytesAsync(file, legacy.GetBytes(source.ReplaceLineEndings("\r\n")), cancel);
            process.Start();
            process.StandardInput.Close();
            var output = process.StandardOutput.ReadToEndAsync();
            var errors = process.StandardError.ReadToEndAsync();
            try { await process.WaitForExitAsync(cancel); }
            catch (OperationCanceledException)
            {
                if (!process.HasExited) process.Kill();
                await process.WaitForExitAsync();
                throw;
            }
            var diagnostics = (await errors).Replace(file + ":", "").Trim();
            if (process.ExitCode != 0)
            {
                string first = diagnostics.ReplaceLineEndings("\n").Split('\n', 2)[0];
                var match = System.Text.RegularExpressions.Regex.Match(first, @"^\d+:\d+: (?:futási hiba|runtime|parse|feldolgozási hiba): (.+)$");
                throw new InvalidOperationException(match.Success ? match.Groups[1].Value : first);
            }
            return ((await output) + diagnostics).ReplaceLineEndings("\n").TrimEnd();
        }
        finally
        {
            try { if (File.Exists(file)) File.Delete(file); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }
}
