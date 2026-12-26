using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    void SetupBreakpoints()
    {
        string ActionLabel() => T("Feltétel…", "Condition…") + "   Shift+F9";
        Localize(() =>
        {
            EditPoint.Content = T("Feltétel…", "Condition…");
            Points.Content = T("Váltás (F9)", "Toggle (F9)");
            ShowPoints();
        });
        Bind("condition", EditPoint, ActionLabel, EditCondition, VirtualKey.F9, VirtualKeyModifiers.Shift);
    }

    // One row per stop. Each opens the source line and its own condition,
    // independent of the current text selection.
    int[] drawnPoints = [];
    Document? drawnPointsDoc;
    void ShowPoints()
    {
        int[] ordered = points.Order().ToArray();
        if (drawnPointsDoc != current || !drawnPoints.SequenceEqual(ordered))
        {
            drawnPointsDoc = current;
            drawnPoints = ordered;
            Editor.InvalidateLines();
        }
        PointLabel.Text = T("Töréspontok", "Breakpoints");
        // A DAP validation result changes one line at a time. Never detach
        // the other buttons, which may have keyboard focus or be scrolled.
        var list = PointRows.Children;
        for (int i = list.Count - 1; i >= 0; i--)
            if (!points.Contains(((PointRow)((Button)list[i]).Tag).Line)) list.RemoveAt(i);
        int index = 0;
        foreach (int line in points.Order())
        {
            var row = new PointRow(line, conditions.GetValueOrDefault(line, ""),
                session?.InvalidPoints.GetValueOrDefault(line, "") ?? "", lang);
            var prior = index < list.Count ? (Button)list[index] : null;
            if (prior?.Tag is PointRow old && old == row) { index++; continue; }
            if (prior?.Tag is PointRow current && current.Line == line)
            {
                prior.Content = PointContents(row, out var description);
                prior.Tag = row;
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(prior, description);
                ToolTipService.SetToolTip(prior, PointHint());
                index++;
                continue;
            }
            var button = new Button
            {
                Tag = row,
                Padding = new Thickness(10, 5, 10, 5),
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Stretch
            };
            button.Content = PointContents(row, out var text);
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(button, text);
            ToolTipService.SetToolTip(button, PointHint());
            button.Click += async (_, _) => await Guard(async () =>
            {
                var lines = Editor.Text.Split('\r');
                if (line < 1 || line > lines.Length) return;
                Editor.Select(lines.Take(line - 1).Sum(s => s.Length + 1), lines[line - 1].Length);
                await EditConditionAt(line);
            });
            list.Insert(index++, button);
        }
    }

    sealed record PointRow(int Line, string Expression, string Error, string Lang);
    string PointHint() => T("Feltétel módosítása vagy töréspont törlése", "Edit condition or remove breakpoint");

    StackPanel PointContents(PointRow row, out string description)
    {
        int line = row.Line;
        var content = new StackPanel { Spacing = 3 };
        var label = T($"{line}. sor", $"Line {line}");
        var grid = new Grid { ColumnSpacing = 12 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.Children.Add(new TextBlock { Text = label });
        var expression = new TextBlock
        {
            FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Cascadia Mono, Consolas"),
            Text = row.Expression,
            TextWrapping = TextWrapping.Wrap,
            VerticalAlignment = VerticalAlignment.Center
        };
        Grid.SetColumn(expression, 1);
        grid.Children.Add(expression);
        content.Children.Add(grid);
        if (row.Error.Length != 0)
            content.Children.Add(new TextBlock { Text = row.Error, TextWrapping = TextWrapping.Wrap });
        description = $"{label} {row.Expression} {row.Error} {PointHint()}";
        return content;
    }

    Task Toggle()
    {
        Pane(true);
        int line = Line;
        if (!points.Add(line)) points.Remove(line);
        conditions.Remove(line);
        return PublishPoints();
    }

    Task SetCondition(int line, string condition)
    {
        points.Add(line);
        condition = condition.Trim();
        if (condition.Length == 0) conditions.Remove(line);
        else conditions[line] = condition;
        return PublishPoints();
    }

    async Task PublishPoints()
    {
        if (session is not { } d)
        {
            ShowPoints();
            return;
        }
        var pending = d.Breakpoints(points, conditions);
        ShowPoints();
        await pending;
        if (session == d) ShowPoints();
    }

    Task EditCondition() => EditConditionAt(Line);

    async Task EditConditionAt(int line)
    {
        Pane(true);
        var owner = points;
        var input = new TextBox
        {
            Header = T("Logikai kifejezés", "Boolean expression"),
            Text = conditions.GetValueOrDefault(line, ""),
            FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Cascadia Mono, Consolas"),
            IsSpellCheckEnabled = false,
            IsTextPredictionEnabled = false
        };
        var body = new StackPanel { Spacing = 10 };
        body.Children.Add(input);
        body.Children.Add(new TextBlock
        {
            Text = T("Üres mező esetén a program ezen a soron mindig megáll.",
                     "Leave the field empty to stop every time this line executes."),
            TextWrapping = TextWrapping.Wrap
        });
        if (session is { } d && d.InvalidPoints.TryGetValue(line, out var reason))
            body.Children.Add(new TextBlock { Text = reason, TextWrapping = TextWrapping.Wrap });
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Title = T($"Töréspont szerkesztése ({line}. sor)", $"Breakpoint on line {line}"),
            Content = body,
            PrimaryButtonText = T("Alkalmaz", "Apply"),
            SecondaryButtonText = points.Contains(line) ? T("Törlés", "Remove") : "",
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        dialog.Opened += (_, _) => { input.Focus(FocusState.Programmatic); input.SelectAll(); };
        var result = await ShowDialog(dialog);
        if (closed || !ReferenceEquals(owner, points)) return;
        if (result == ContentDialogResult.Primary)
            await SetCondition(line, input.Text);
        else if (result == ContentDialogResult.Secondary)
        {
            points.Remove(line);
            conditions.Remove(line);
            await PublishPoints();
        }
    }
}
