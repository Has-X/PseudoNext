using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    string[] HintLabels() => Suggestions.Items.Cast<ListViewItem>().Select(row => ((Language.Suggestion)row.Tag).Label).ToArray();
    async Task TestHints(Action<bool, string> check)
    {
        string source = Editor.Text;
        Editor.Focus(FocusState.Programmatic);
        int p = source.LastIndexOf("SCORE", StringComparison.Ordinal);
        async Task Shown()
        {
            for (int i = 0; i < 60 && HintBox.Visibility != Visibility.Visible; i++) await Task.Delay(35);
            check(HintBox.Visibility == Visibility.Visible && Editor.Editing, $"inline hints keep focus {HintBox.Visibility} editing={Editor.Editing} pos={Editor.SelectionStart} end={pendingCaret} anchor={anchor} count={Suggestions.Items.Count}");
        }
        Editor.Select(p, 5);
        Editor.SelectedText = "s";
        await Shown();
        check(HintLabels().First() == "SCORE" && HintLabels().Length > 1, "automatic local name first");
        if (Args.Contains("--capture")) await Capture("completion");
        check(HandleHintKey(VirtualKey.Down) && Suggestions.SelectedIndex == 1 && HandleHintKey(VirtualKey.Up), "navigate suggestions");
        check(HandleHintKey(VirtualKey.Tab) && Editor.Text == source && Editor.SelectionStart == p + 5, "accept with Tab");
        Editor.Undo();
        check(Editor.Text == source.Remove(p, 5).Insert(p, "s"), "undo only completion");
        Editor.Undo();
        check(Editor.Text == source, "restore after completion");
        Editor.Select(p + 2, 0);
        await Assist("complete");
        check(HandleHintKey(VirtualKey.Enter) && Editor.Text == source, "manual completion replaces whole word");
        Editor.Select(p, 5); Editor.SelectedText = "BONUS"; Editor.SelectedText = "(";
        await Shown();
        check(CallHint.Text.Contains("BONUS") && HandleHintKey(VirtualKey.Escape), "automatic parameter hint");
        if (Args.Contains("--capture")) { await Assist("signature"); await Capture("signature-help"); DismissHints(); }
        Editor.Undo(); Editor.Undo();
        foreach (string prefix in new[] { "\"", "/* " })
        {
            Editor.Select(p, 0); Editor.SelectedText = prefix; Editor.SelectedText = "s";
            await Task.Delay(350);
            check(HintBox.Visibility == Visibility.Collapsed, "suppress suggestions in " + prefix);
            Editor.Undo(); Editor.Undo();
        }
        Editor.Select(p, 5); Editor.SelectedText = "s"; Editor.Select(p - 1, 0);
        await Task.Delay(350);
        check(HintBox.Visibility == Visibility.Collapsed, "ignore moved caret");
        Editor.Undo();
        prefs.AutoHints = false;
        Editor.Select(p, 5); Editor.SelectedText = "s";
        await Task.Delay(350);
        check(HintBox.Visibility == Visibility.Collapsed, "automatic hints disabled");
        await Assist("complete");
        check(HandleHintKey(VirtualKey.Escape), "manual hints still available");
        prefs.AutoHints = true;
        Editor.Undo();
        check(Editor.Text == source, "suggestion tests restore original");
    }
}
