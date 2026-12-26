using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    sealed class Document
    {
        public readonly TabViewItem Item = new();
        public readonly SyntaxEditor View = new();
        public readonly SortedSet<int> Points = new();
        public readonly Dictionary<int, string> Conditions = new();
        public string Name = "program.txt", Saved = "", Newline = "\r\n", Input = "", Output = "", Frame = "", Colors = "", Watch = "";
        public string? Path;
        public Place[] Errors = [], Links = [];
        public Issue[] RunIssues = [];
        public string? CheckedText;
        public int Tab, Scope, Section;
    }
    readonly List<Document> docs = new();
    Document current = new();
    bool switching, exitApproved;
    SyntaxEditor Editor => current.View;
    string name { get => current.Name; set => current.Name = value; }
    string saved { get => current.Saved; set => current.Saved = value; }
    string? path { get => current.Path; set => current.Path = value; }
    string newline => current.Newline;
    SortedSet<int> points => current.Points;
    Dictionary<int, string> conditions => current.Conditions;
    Document? Find(string file) => docs.FirstOrDefault(d => string.Equals(file, d.Path, StringComparison.OrdinalIgnoreCase));

    void SetupDocuments()
    {
        Documents.SelectionChanged += (_, _) =>
        {
            if (switching || Documents.SelectedItem is not TabViewItem item) return;
            if (phase != "idle") { Documents.SelectedItem = current.Item; return; }
            if (docs.FirstOrDefault(x => x.Item == item) is { } next) ActivateDocument(next);
        };
        Documents.AddTabButtonClick += async (_, _) => { if (phase == "idle") await Guard(New); };
        Documents.TabCloseRequested += async (_, e) =>
        {
            if (docs.FirstOrDefault(x => x.Item == e.Tab) is { } target)
                await Guard(() => CloseDocument(target));
        };
        var close = new KeyboardAccelerator { Key = VirtualKey.W, Modifiers = VirtualKeyModifiers.Control };
        close.Invoked += async (_, e) => { if (ContentDialogOpen()) return; e.Handled = true; await Guard(() => CloseDocument(current)); };
        Root.KeyboardAccelerators.Add(close);
    }

    Document AddDocument(string text, string title, string? file, string endings, bool activate = true)
    {
        var doc = new Document { Name = title, Path = file, Newline = endings };
        doc.View.Configure(prefs.FontSize, prefs.Wrap);
        doc.View.Breakpoints = doc.Points;
        doc.View.LineClicked += async offset =>
        {
            if (current != doc || live) return;
            Editor.Select(offset, 0);
            await Guard(Toggle);
        };
        doc.View.Text = text.ReplaceLineEndings("\r");
        doc.View.ScopeChanged += () =>
        {
            if (doc != current) return;
            if (!Editor.FullSource && current.Scope != Editor.ActiveScope)
            {
                current.Scope = Editor.ActiveScope;
                current.Section = 0;
                RefreshStructure();
            }
            ShowCaption();
        };
        AttachHints(doc);
        doc.Saved = doc.View.Text;
        string prior = doc.Saved;
        doc.View.TextChanged += (_, _) =>
        {
            string next = doc.View.Text;
            if (doc.Points.Count > 0) MovePoints(doc, prior, next);
            prior = next;
            if (doc != current) return;
            current.RunIssues = [];
            if (problemRows.Length > 0) UpdateProblems();
            timer.Stop(); timer.Start();
            if (links.Length > 0) { links = []; if (tab == 2) Tab(2); }
            UpdateTitle();
        };
        doc.View.SelectionChanged += (_, _) =>
        {
            if (doc == current) UpdatePosition();
        };
        docs.Add(doc);
        doc.View.Visibility = Visibility.Collapsed;
        EditorHost.Children.Add(doc.View);
        switching = true;
        doc.Item.Header = doc.Name;
        Documents.TabItems.Add(doc.Item);
        switching = false;
        if (activate) ActivateDocument(doc);
        return doc;
    }

    // Keep breakpoints attached to unchanged lines after inserting or
    // deleting declarations, including undo and redo in the source editor.
    void MovePoints(Document doc, string before, string after)
    {
        var a = before.Split('\r'); var b = after.Split('\r');
        int delta = b.Length - a.Length;
        if (delta == 0)
        {
            // A whole-routine swap keeps the line count unchanged. Re-map by
            // signature, also on undo, only when both signatures are unique.
            if (a.Length < 6 || !before.Contains('(')) return;
            int first = 0;
            while (first < a.Length && a[first] == b[first]) first++;
            if (first >= a.Length - 1 || a.AsSpan(first + 1).SequenceEqual(b.AsSpan(first + 1))) return;
            var oldScopes = new Outline(before).Scopes;
            if (oldScopes.Count < 3) return;
            var newScopes = new Outline(after).Scopes;
            if (oldScopes.Count != newScopes.Count) return;
            var mapped = new List<(int line, string? condition)>();
            foreach (int line in doc.Points)
            {
                var scope = oldScopes.Skip(1).LastOrDefault(s => s.Header < line);
                int moved = line;
                if (scope != null && oldScopes.Count(s => s.Label == scope.Label) == 1 && newScopes.Count(s => s.Label == scope.Label) == 1)
                {
                    int proposed = line + newScopes.First(s => s.Label == scope.Label).Header - scope.Header;
                    if (proposed > 0 && proposed <= b.Length && a[line - 1] == b[proposed - 1]) moved = proposed;
                }
                mapped.Add((moved, doc.Conditions.GetValueOrDefault(line)));
            }
            if (mapped.Select(m => m.line).Distinct().Count() != mapped.Count) return;
            doc.Points.Clear(); doc.Conditions.Clear();
            foreach (var m in mapped)
            {
                doc.Points.Add(m.line);
                if (m.condition != null) doc.Conditions[m.line] = m.condition;
            }
            if (doc == current) ShowPoints();
            return;
        }
        int tail = 0;
        while (tail < Math.Min(a.Length, b.Length) && a[^(tail + 1)] == b[^(tail + 1)]) tail++;
        var existing = doc.Points.Select(i => (line: i, condition: doc.Conditions.GetValueOrDefault(i))).ToArray();
        doc.Points.Clear(); doc.Conditions.Clear();
        foreach (var point in existing)
        {
            int moved = point.line > a.Length - tail ? point.line + delta : point.line;
            if (delta < 0 && point.line > b.Length - tail && point.line <= a.Length - tail) continue;
            doc.Points.Add(moved);
            if (point.condition != null) doc.Conditions[moved] = point.condition;
        }
        if (doc == current) ShowPoints();
    }

    void ActivateDocument(Document doc)
    {
        switching = true;
        try
        {
            Documents.SelectedItem = doc.Item;
            if (current == doc) return;
            DismissHints();
            current.Frame = Display.Text; current.Input = Inputs.Text; current.Output = Output.Text;
            current.Watch = Watch.Text;
            current.Errors = errors; current.Links = links; current.Tab = tab;
            Editor.Visibility = Visibility.Collapsed;
            current = doc;
            Editor.Visibility = Visibility.Visible;
            Editor.IsReadOnly = phase != "idle";
            PaintFrame(doc.Frame, doc.Colors); Inputs.Text = doc.Input; Output.Text = doc.Output;
            Watch.Text = doc.Watch;
            errors = doc.Errors; links = doc.Links;
            Tab(doc.Tab, false); UpdateProblems(); UpdateTitle(); ShowPoints(); RefreshStructure();
            UpdatePosition(); ShowCaption();
            timer.Stop(); timer.Start();
            Editor.Focus(FocusState.Programmatic);
        }
        finally { switching = false; }
    }

    async Task CloseDocument(Document doc)
    {
        if (phase != "idle" || asking || !docs.Contains(doc)) return;
        asking = true;
        try
        {
            if (doc.Saved != doc.View.Text)
            {
                ActivateDocument(doc);
                if (!await ConfirmChanges([doc])) return;
            }
            int i = docs.IndexOf(doc);
            if (docs.Count == 1) await New();
            if (doc == current) ActivateDocument(docs[i == 0 ? 1 : i - 1]);
            switching = true;
            docs.Remove(doc);
            Documents.TabItems.Remove(doc.Item);
            Documents.SelectedItem = current.Item;
            EditorHost.Children.Remove(doc.View);
        }
        finally { switching = false; asking = false; }
    }

    Document[] Unsaved() => docs.Where(x => x.Saved != x.View.Text).ToArray();

    async Task<bool> ConfirmChanges(Document[] pending, Action<ContentDialog>? shown = null)
    {
        if (pending.Length == 0) return true;
        bool many = pending.Length > 1;
        var list = new StackPanel { Spacing = 8 };
        foreach (var doc in pending)
        {
            bool duplicate = pending.Any(x => x != doc && string.Equals(x.Name, doc.Name, StringComparison.OrdinalIgnoreCase));
            var row = new TextBlock { Text = duplicate ? doc.Path ?? doc.Name : doc.Name, TextWrapping = TextWrapping.Wrap };
            if (doc.Path != null) ToolTipService.SetToolTip(row, doc.Path);
            list.Children.Add(row);
        }
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Title = T("Mented a módosításokat?", "Save your changes?"),
            Content = new ScrollViewer { MaxHeight = 220, Content = list },
            PrimaryButtonText = many ? T("Mind mentése", "Save all") : T("Mentés", "Save"),
            SecondaryButtonText = many ? T("Mind elvetése", "Discard all") : T("Elvetés", "Discard"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        var result = ShowDialog(dialog);
        shown?.Invoke(dialog);
        var answer = await result;
        if (answer != ContentDialogResult.Primary) return answer == ContentDialogResult.Secondary;
        foreach (var doc in pending)
        {
            ActivateDocument(doc);
            if (!await Save(false)) return false;
        }
        return Unsaved().All(doc => !pending.Contains(doc));
    }

    async void Closing(AppWindow sender, AppWindowClosingEventArgs e)
    {
        if (exitApproved) return;
        if (asking || ContentDialogOpen()) { e.Cancel = true; return; }
        var pending = Unsaved();
        if (pending.Length == 0) return;
        e.Cancel = true;
        asking = true;
        try
        {
            await Guard(async () =>
            {
                if (!await ConfirmChanges(pending)) return;
                if (phase != "idle") End();
                exitApproved = true;
                Close();
            });
        }
        finally { asking = false; }
    }
}
