using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Windows.System;
using System.Text.RegularExpressions;

namespace PszKod;

public sealed partial class MainWindow
{
    string findText = "";
    bool matchCase;
    enum LineAction { Indent, Unindent, Comment, Uncomment }

    void SetupEditTools()
    {
        var lineTools = new MenuFlyoutSubItem { Icon = Glyph("\uE8E4") };
        Localize(() => lineTools.Text = T("Sorműveletek", "Line actions"));
        editItems.Add(lineTools);
        EditMenu.Items.Add(new MenuFlyoutSeparator());
        EditMenu.Items.Add(lineTools);
        SearchMenu.Items.Add(new MenuFlyoutSeparator());
        void Add(Func<string> label, Func<Task> run, VirtualKey key = VirtualKey.None,
                 VirtualKeyModifiers modifiers = VirtualKeyModifiers.None, string hint = "", string? icon = null)
        {
            var item = new MenuFlyoutItem
            {
                KeyboardAcceleratorTextOverride = hint,
                Icon = Glyph(icon ?? (key == VirtualKey.F ? "\uE721" : modifiers == VirtualKeyModifiers.Shift ? "\uE74A" : "\uE74B"))
            };
            Localize(() => item.Text = label());
            item.Click += async (_, _) => await Guard(run);
            if (key == VirtualKey.None) lineTools.Items.Add(item); else SearchMenu.Items.Add(item);
            if (key == VirtualKey.None) return;
            var shortcut = new KeyboardAccelerator { Key = key, Modifiers = modifiers };
            shortcut.Invoked += async (_, e) =>
            {
                if (ReadingKey || asking || ContentDialogOpen()) return;
                e.Handled = true;
                await Guard(run);
            };
            Root.KeyboardAccelerators.Add(shortcut);
        }
        Add(() => T("Keresés…", "Find…"), () => FindDialog(), VirtualKey.F, VirtualKeyModifiers.Control, "Ctrl+F");
        Add(() => T("Következő találat", "Find next"), () => FindAgain(false), VirtualKey.F3, VirtualKeyModifiers.None, "F3");
        Add(() => T("Előző találat", "Find previous"), () => FindAgain(true), VirtualKey.F3, VirtualKeyModifiers.Shift, "Shift+F3");
        void Lines(Func<string> label, LineAction action) => Add(label, () => { ChangeLines(action); return Task.CompletedTask; },
            icon: action switch
            {
                LineAction.Indent => "\uE8EA",
                LineAction.Unindent => "\uE8E9",
                LineAction.Comment => "\uE90A",
                _ => "\uE894"
            });
        Lines(() => T("Behúzás növelése", "Indent"), LineAction.Indent);
        Lines(() => T("Behúzás csökkentése", "Unindent"), LineAction.Unindent);
        Lines(() => T("Sorok megjegyzésbe", "Comment lines"), LineAction.Comment);
        Lines(() => T("Megjegyzés feloldása", "Uncomment lines"), LineAction.Uncomment);
    }

    async Task FindDialog(bool previous = false, Action<ContentDialog>? opened = null)
    {
        var selected = Editor.SelectedText;
        var query = new TextBox
        {
            Text = selected.Length > 0 && !selected.Contains('\r') ? selected : findText,
            PlaceholderText = T("Keresett szöveg", "Search text"),
            IsSpellCheckEnabled = false
        };
        var exact = new CheckBox { Content = T("Kis- és nagybetűk megkülönböztetése", "Match case"), IsChecked = matchCase };
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Title = T("Keresés az aktuális fülön", "Find in current tab"),
            Content = new StackPanel { Spacing = 10, Children = { query, exact } },
            PrimaryButtonText = T("Következő", "Next"),
            SecondaryButtonText = T("Előző", "Previous"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = previous ? ContentDialogButton.Secondary : ContentDialogButton.Primary
        };
        void Enable() => dialog.IsPrimaryButtonEnabled = dialog.IsSecondaryButtonEnabled = query.Text.Length > 0;
        Enable();
        query.TextChanged += (_, _) => Enable();
        dialog.Opened += (_, _) => { query.Focus(FocusState.Programmatic); query.SelectAll(); opened?.Invoke(dialog); };
        var answer = await ShowDialog(dialog);
        if (answer == ContentDialogResult.None || query.Text.Length == 0) return;
        findText = query.Text;
        matchCase = exact.IsChecked == true;
        await FindAgain(answer == ContentDialogResult.Secondary);
    }

    Task FindAgain(bool previous)
    {
        if (findText == "") return FindDialog(previous);
        string text = Editor.VisibleText;
        int start = Editor.SelectionStart - Editor.ViewStart, end = start + Editor.SelectionLength;
        var comparison = matchCase ? StringComparison.Ordinal : StringComparison.OrdinalIgnoreCase;
        int at = previous ? (start == 0 ? -1 : text.LastIndexOf(findText, start - 1, start, comparison))
                       : text.IndexOf(findText, end, comparison);
        bool wrap = at < 0;
        if (wrap) at = previous ? text.LastIndexOf(findText, comparison) : text.IndexOf(findText, comparison);
        Editor.Focus(FocusState.Programmatic);
        if (at >= 0) Editor.Select(Editor.ViewStart + at, findText.Length);
        Status.Text = at < 0 ? T("Nincs találat", "No match") :
            wrap ? T("A keresés körbeért", "Search wrapped") : T("Találat", "Match");
        return Task.CompletedTask;
    }

    void ChangeLines(LineAction action)
    {
        if (phase != "idle" || Editor.IsReadOnly) return;
        string text = Editor.Text;
        int caret = Editor.SelectionStart, end = caret + Editor.SelectionLength;
        int first = caret == 0 ? 0 : text.LastIndexOf('\r', caret - 1) + 1;
        if (end > caret && text[end - 1] == '\r') end--;
        end = text.IndexOf('\r', end);
        if (end < 0) end = text.Length;
        if (first >= end) return;

        // Only edit algorithm lines in a single scope. Fixed-width columns and
        // subroutine signatures must remain at their original offsets.
        var doc = new Outline(text);
        int index = doc.Scopes.FindLastIndex(s => doc.Starts[s.Header] <= first);
        if (index < 0 || first < doc.Starts[doc.Scopes[index].Entries.LastOrDefault()?.Row ?? doc.Scopes[index].Separator]
            + doc.Lines[doc.Scopes[index].Entries.LastOrDefault()?.Row ?? doc.Scopes[index].Separator].Length
            || index > 0 && first <= doc.Starts[doc.Scopes[index].Code]
            || index + 1 < doc.Scopes.Count && end >= doc.Starts[doc.Scopes[index + 1].Header])
        {
            Notify(T("Csak egyetlen programrész utasításait jelöld ki.", "Select only statements in one routine."));
            return;
        }

        string original = text[first..end];
        var lines = original.Split('\r');
        bool commenting = action is LineAction.Comment or LineAction.Uncomment;
        if (commenting)
        {
            // A comment may have started on a previous line. Ignore quoted delimiters.
            var spans = Regex.Matches(text, "\"[^\"\\r]*\"|'[^'\\r]*'|/\\*[\\s\\S]*?(?:\\*/|\\z)");
            if (spans.Any(m => m.Index < first && m.Index + m.Length > first && m.Value.StartsWith("/*")))
            {
                Notify(T("A kijelölés megjegyzésben kezdődik.", "Selection starts inside a comment."));
                return;
            }
        }
        for (int i = 0; i < lines.Length; i++)
        {
            string line = lines[i], body = line.TrimStart(' ');
            if (body.Length == 0) continue;
            int indent = line.Length - body.Length;
            if (action == LineAction.Indent) lines[i] = "  " + line;
            else if (action == LineAction.Unindent) lines[i] = line[Math.Min(indent, 2)..];
            else if (action == LineAction.Comment && !body.Contains("/*") && !body.Contains("*/"))
                lines[i] = line[..indent] + "/*" + body + "*/";
            else if (action == LineAction.Uncomment && body.StartsWith("/*") && body.EndsWith("*/")
                && body.IndexOf("*/", StringComparison.Ordinal) == body.Length - 2 && body.Length >= 4)
                lines[i] = line[..indent] + body[2..^2];
            else
            {
                Notify(T("Csak teljes, nem egymásba ágyazott sorok módosíthatók.",
                              "Select complete lines without nested comments."));
                return;
            }
        }
        string replacement = string.Join('\r', lines);
        if (original == replacement) return;
        Editor.Focus(FocusState.Programmatic);
        Editor.Select(first, end - first);
        Editor.SelectedText = replacement;
        Editor.Select(first, replacement.Length);
        Status.Text = T("Módosított sorok", "Edited lines") + ", " + lines.Length;
    }

    async Task TestEditTools(Action<bool, string> check)
    {
        string prior = Editor.Text;
        int start = new Outline(prior).Starts[3];
        string line = T("Ki: \"Árvíz\"", "Write: \"Sample\"");
        string body = line + "\r" + line;
        Editor.Select(start, prior.Length - start);
        Editor.SelectedText = body + "\r";
        string baseline = Editor.Text;
        Editor.Select(0, 0);
        ContentDialog? modal = null;
        var task = FindDialog(false, d => modal = d);
        try
        {
            for (int i = 0; i < 80 && modal == null; i++) await Task.Delay(30);
            var dialog = modal ?? throw new Exception("Search dialog missing");
            var query = Descendants<TextBox>(dialog).First();
            query.Text = T("árvíz", "sample");
            await Task.Delay(100);
            var button = Descendants<Button>(dialog).First(b => b.Name == "PrimaryButton");
            ((IInvokeProvider)new ButtonAutomationPeer(button).GetPattern(PatternInterface.Invoke)).Invoke();
            await task.WaitAsync(TimeSpan.FromSeconds(4));
        }
        finally { if (!task.IsCompleted) modal?.Hide(); }
        check(Editor.SelectedText == T("Árvíz", "Sample") && Line == 4, "find in tab");
        await FindAgain(false);
        check(Line == 5, "find next");
        await FindAgain(false);
        check(Line == 4, "wrap search");
        await FindAgain(true);
        check(Line == 5, "find previous");
        Editor.ShowSource(true);
        Editor.SelectAll();
        ChangeLines(LineAction.Indent);
        check(Editor.Text == baseline, "table protected");
        Editor.ShowSource(false);
        Editor.Select(start, body.Length + 1);
        ChangeLines(LineAction.Indent);
        check(Editor.SelectedText == "  " + line + "\r  " + line, "indent selection");
        ChangeLines(LineAction.Unindent);
        check(Editor.Text == baseline, "unindent selection");
        ChangeLines(LineAction.Comment);
        string commented = Editor.Text;
        check(Editor.SelectedText == "/*" + line + "*/\r/*" + line + "*/", "comment selection");
        ChangeLines(LineAction.Comment);
        check(Editor.Text == commented, "nested comment refused");
        ChangeLines(LineAction.Uncomment);
        check(Editor.Text == baseline, "uncomment selection");
        Editor.Undo();
        check(Editor.Text == commented, "single edit undo");
        Editor.Redo();
        check(Editor.Text == baseline, "single edit redo");
        Editor.ReplaceRange(0, Editor.Text.Length, prior);
        RefreshStructure();
    }
}
