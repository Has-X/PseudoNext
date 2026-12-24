using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using System.Text.RegularExpressions;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    sealed record Issue(Place Location, string Detail = "", bool Warning = false);
    Issue[] problemRows = [];
    string problemLanguage = "";
    void SetupProblems()
    {
        Problems.ItemContainerTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection();
        Problems.ItemClick += (_, e) =>
        {
            if (e.ClickedItem is Grid { Tag: Issue issue }) OpenProblem(issue);
        };
        var next = new KeyboardAccelerator { Key = VirtualKey.F8 };
        next.Invoked += (_, e) =>
        {
            if (live || phase != "idle" || problemRows.Length == 0) return;
            e.Handled = true;
            var target = problemRows.FirstOrDefault(x => x.Location.Start > Editor.SelectionStart) ?? problemRows[0];
            Tab(1);
            OpenProblem(target);
        };
        Root.KeyboardAccelerators.Add(next);
        UpdateProblems();
    }

    void OpenProblem(Issue issue)
    {
        if (!problemRows.Contains(issue) || phase != "idle") return;
        if (Editor.Text != current.CheckedText && current.RunIssues.Length == 0) { _ = Guard(ValidateProject); return; }
        DismissHints();
        if (NarrowWorkspace && SideVisible) SetSideVisible(false);
        var p = issue.Location;
        // A single UTF-16 position is reported for most syntax errors.
        // Select the identifier or keyword only if the range starts at its first character.
        string source = Editor.Text;
        if (p.Length == 1 && p.Start < source.Length && char.IsLetter(source[p.Start]) &&
            (p.Start == 0 || !WordChar(source[p.Start - 1])))
        {
            int end = p.Start + 1;
            while (end < source.Length && WordChar(source[end])) end++;
            p = p with { Length = end - p.Start };
        }
        Jump(p);
        if (!Editor.FullSource && (p.Start < Editor.ViewStart || p.Start > Editor.ViewEnd) && Editor.Editing)
        {
            Editor.ShowSource(true);
            Editor.Select(p.Start, p.Length);
        }
    }

    void UpdateProblems()
    {
        Issue[] rows = current.RunIssues.Length > 0 ? current.RunIssues :
            errors.Distinct().OrderBy(p => p.Start).Select(p => new Issue(p)).ToArray();
        if (problemLanguage == lang && rows.SequenceEqual(problemRows)) return;
        problemLanguage = lang;
        problemRows = rows;
        NoProblems.Text = T("Nincs jelzett hiba.", "No problems reported.");
        NoProblems.Visibility = rows.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        Problems.Visibility = rows.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        Problems.ItemsSource = rows.Select(ProblemRow).ToArray();
        SetResultTabLabels();
    }

    Grid ProblemRow(Issue issue)
    {
        var p = issue.Location;
        var grid = new Grid { Tag = issue, ColumnSpacing = 12, MinHeight = 30 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(18) });
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        string severity = issue.Warning ? T("Figyelmeztetés", "Warning") : T("Hiba", "Error");
        string location = T($"{p.Line}. sor, {p.Column}. oszlop", $"Line {p.Line}, column {p.Column}");
        var icon = Glyph(issue.Warning ? "\uE7BA" : "\uEA39");
        icon.Foreground = (Brush)Application.Current.Resources[issue.Warning ? "SystemFillColorCautionBrush" : "SystemFillColorCriticalBrush"];
        var message = new TextBlock { Text = p.Message, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        var position = new TextBlock
        {
            Text = $"{p.Line}:{p.Column}",
            VerticalAlignment = VerticalAlignment.Center,
            FontFamily = new FontFamily("Cascadia Mono, Consolas"),
            FontSize = 13
        };
        Grid.SetColumn(message, 1); Grid.SetColumn(position, 2);
        grid.Children.Add(icon); grid.Children.Add(message); grid.Children.Add(position);
        AutomationProperties.SetName(grid, $"{severity}. {p.Message}. {location}");
        ToolTipService.SetToolTip(position, location);
        if (issue.Detail.Length > 0)
        {
            var details = new TextBlock { Text = issue.Detail, FontFamily = position.FontFamily, TextWrapping = TextWrapping.Wrap, MaxWidth = 480 };
            ToolTipService.SetToolTip(message, details);
        }
        var copy = new MenuFlyoutItem { Text = T("Hiba másolása", "Copy diagnostic"), Icon = new SymbolIcon(Symbol.Copy) };
        copy.Click += (_, _) =>
        {
            var data = new Windows.ApplicationModel.DataTransfer.DataPackage();
            data.SetText(issue.Detail.Length > 0 ? issue.Detail : $"{location}  {p.Message}");
            try { Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(data); }
            catch (System.Runtime.InteropServices.COMException) { Notify(T("A vágólap foglalt.", "Clipboard unavailable.")); }
        };
        grid.ContextFlyout = new MenuFlyout { Items = { copy } };
        return grid;
    }

    // The CLI reports one-based positions. Keep its full trace for inspection
    // but never put the trace or the temporary file path in program output.
    bool ReportRun(string diagnostic, int exitCode)
    {
        if (string.IsNullOrWhiteSpace(diagnostic)) return false;
        // Rust canonicalizes DAP launch paths to Windows extended-length paths.
        string raw = diagnostic.Replace(@"\\?\" + snapshot!, name, StringComparison.OrdinalIgnoreCase)
            .Replace(snapshot!, name, StringComparison.OrdinalIgnoreCase).TrimEnd();
        var pattern = new Regex(@"^" + Regex.Escape(name) + @":(\d+):(\d+): (.+)$", RegexOptions.Multiline);
        var matches = pattern.Matches(raw);
        if (matches.Count == 0) { Notify(raw); return false; }
        var rows = new List<Issue>();
        var model = new Outline(Editor.Text);
        for (int i = 0; i < matches.Count; i++)
        {
            var hit = matches[i];
            int line = Math.Clamp(int.Parse(hit.Groups[1].Value), 1, model.Lines.Length);
            int col = Math.Clamp(int.Parse(hit.Groups[2].Value), 1, model.Lines[line - 1].Length + 1);
            int end = i + 1 < matches.Count ? matches[i + 1].Index : raw.Length;
            bool warning = exitCode == 0 || i + 1 < matches.Count;
            string message = hit.Groups[3].Value.Trim();
            foreach (string prefix in new[] { "feldolgozási hiba: ", "parse: ", "futási hiba: ", "runtime: " })
                if (message.StartsWith(prefix, StringComparison.Ordinal)) message = message[prefix.Length..];
            var p = new Place(line, col, model.Starts[line - 1] + col - 1, col <= model.Lines[line - 1].Length ? 1 : 0, message);
            rows.Add(new Issue(p, raw[hit.Index..end].TrimEnd(), warning));
        }
        current.RunIssues = rows.Distinct().OrderBy(x => x.Warning).ThenBy(x => x.Location.Start).ToArray();
        UpdateProblems();
        Tab(1);
        return true;
    }
}
