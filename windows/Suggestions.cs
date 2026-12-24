using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using Windows.Foundation;

namespace PszKod;

public sealed partial class SyntaxEditor
{
    internal event Action<int, int>? Typed;
    internal event Action? ViewportChanged;
    internal bool Editing => box.FocusState != FocusState.Unfocused && !IsReadOnly;
    internal Rect CaretRect()
    {
        int p = SelectionStart - ViewStart;
        Doc.GetRange(p, p).GetRect(PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var r, out _);
        return new Rect(margin.ActualWidth + box.Padding.Left + r.X - (scroll?.HorizontalOffset ?? 0),
            box.Padding.Top + r.Y - (scroll?.VerticalOffset ?? 0), 1, r.Height);
    }
}

public sealed partial class MainWindow
{
    readonly DispatcherTimer hintTimer = new() { Interval = TimeSpan.FromMilliseconds(165) };
    int hintVersion, anchor = -1, pendingCaret;
    bool inserting;
    static bool WordChar(char c) => char.IsLetterOrDigit(c) || c == '_';

    void DismissHints()
    {
        hintVersion++;
        hintTimer.Stop();
        anchor = -1;
        HintBox.Visibility = Visibility.Collapsed;
    }

    void SetupHints()
    {
        Suggestions.ItemContainerTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection();
        Suggestions.ItemClick += (_, e) => InsertHint(e.ClickedItem as ListViewItem);
        EditorHost.SizeChanged += (_, _) => DismissHints();
        Activated += (_, e) => { if (e.WindowActivationState == WindowActivationState.Deactivated) DismissHints(); };
        hintTimer.Tick += async (_, _) =>
        {
            hintTimer.Stop();
            if (!Editor.Editing || Editor.SelectionLength != 0 || phase != "idle") return;
            int pos = Editor.SelectionStart;
            if (pos == 0 || pos != pendingCaret) return;
            char ch = Editor.Text[pos - 1];
            if (char.IsDigit(ch))
            {
                int i = pos;
                while (i > 0 && WordChar(Editor.Text[i - 1])) i--;
                if (char.IsDigit(Editor.Text[i])) return;
            }
            await Guard(() => RequestHints(ch is '(' or ',', true));
        };
    }

    void AttachHints(Document doc)
    {
        var view = doc.View;
        view.Typed += (end, length) =>
        {
            if (doc != current) return;
            bool updating = HintBox.Visibility == Visibility.Visible;
            DismissHints();
            if (!prefs.AutoHints || inserting || !view.Editing || length > 1 || end == 0) return;
            char ch = view.Text[end - 1];
            if (WordChar(ch) || ch is '.' or '(' or ',')
            {
                pendingCaret = end;
                hintTimer.Interval = TimeSpan.FromMilliseconds(updating ? 16 : 165);
                hintTimer.Start();
            }
        };
        view.SelectionChanged += (_, _) =>
        {
            if (doc == current && anchor >= 0 && (view.SelectionStart != anchor || view.SelectionLength != 0)) DismissHints();
        };
        view.ViewportChanged += () => { if (doc == current && anchor >= 0) DismissHints(); };
        view.LostFocus += (_, _) => { if (doc == current && !view.Editing) DismissHints(); };
        view.PreviewKeyDown += (_, e) =>
        {
            if (doc == current && HandleHintKey(e.Key)) e.Handled = true;
        };
    }

    bool HandleHintKey(VirtualKey key)
    {
        if (key == VirtualKey.Escape && (anchor >= 0 || hintTimer.IsEnabled)) { DismissHints(); return true; }
        if (HintBox.Visibility != Visibility.Visible || Suggestions.Visibility != Visibility.Visible) return false;
        if (key is VirtualKey.Up or VirtualKey.Down)
        {
            int count = Suggestions.Items.Count;
            Suggestions.SelectedIndex = (Suggestions.SelectedIndex + (key == VirtualKey.Up ? -1 : 1) + count) % count;
            Suggestions.ScrollIntoView(Suggestions.SelectedItem);
            return true;
        }
        if (key is not (VirtualKey.Enter or VirtualKey.Tab)) return false;
        InsertHint(Suggestions.SelectedItem as ListViewItem);
        return true;
    }

    void InsertHint(ListViewItem? row)
    {
        if (row?.Tag is not Language.Suggestion choice || anchor != Editor.SelectionStart || Editor.IsReadOnly) return;
        int a = anchor, b = anchor;
        string text = Editor.Text;
        while (a > 0 && WordChar(text[a - 1])) a--;
        while (b < text.Length && WordChar(text[b])) b++;
        DismissHints();
        inserting = true;
        try
        {
            Editor.Select(a, b - a);
            Editor.SelectedText = choice.Label;
            Editor.Focus(FocusState.Programmatic);
        }
        finally { inserting = false; }
    }

    ListViewItem SuggestionRow(Language.Suggestion choice)
    {
        var grid = new Grid { ColumnSpacing = 10 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(20) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var icon = Glyph(choice.Kind switch { 14 => "\uE943", 6 => "\uE8A1", 5 => "\uE8B3", 21 => "\uE72E", 25 => "\uE8FD", _ => "\uE94E" });
        var label = new TextBlock
        {
            Text = choice.Label,
            FontFamily = new FontFamily("Cascadia Mono, Consolas"),
            TextTrimming = TextTrimming.CharacterEllipsis,
            VerticalAlignment = VerticalAlignment.Center
        };
        var detail = new TextBlock
        {
            Text = choice.Detail == choice.Label ? "" : choice.Detail,
            MaxWidth = HintBox.Width * .46,
            FontSize = 12,
            TextTrimming = TextTrimming.CharacterEllipsis,
            VerticalAlignment = VerticalAlignment.Center,
            Style = (Style)Application.Current.Resources["CaptionTextBlockStyle"]
        };
        Grid.SetColumn(label, 1); Grid.SetColumn(detail, 2);
        grid.Children.Add(icon); grid.Children.Add(label); grid.Children.Add(detail);
        var row = new ListViewItem
        {
            Tag = choice,
            Content = grid,
            AllowFocusOnInteraction = false,
            IsTabStop = false,
            Height = 32,
            MinHeight = 32,
            HorizontalContentAlignment = HorizontalAlignment.Stretch,
            Padding = new Thickness(10, 0, 10, 0)
        };
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(row, choice.Label + " " + choice.Detail);
        return row;
    }

    async Task RequestHints(bool signature, bool automatic)
    {
        if (Editor.IsReadOnly || phase != "idle") return;
        var origin = current;
        var service = server;
        var text = Editor.Text;
        int version = ++hintVersion, pos = anchor = Editor.SelectionStart;
        bool Fresh() => !closed && version == hintVersion && current == origin && server == service &&
            Editor.Text == text && Editor.SelectionStart == pos && (!automatic || Editor.Editing);
        await service.Sync(text, path);
        if (!Fresh()) return;
        Language.Suggestion[] choices = [];
        string call = "", parameter = "";
        if (signature) (call, parameter) = await service.Signature(pos);
        else choices = await service.Complete(pos);
        if (!Fresh()) return;
        if (choices.Length == 0 && call.Length == 0)
        {
            DismissHints();
            if (!automatic) Notify(T("Nincs találat", "No match"), InfoBarSeverity.Informational);
            return;
        }
        int start = pos;
        while (start > 0 && WordChar(text[start - 1])) start--;
        if (automatic && choices.Length == 1 && choices[0].Label == text[start..pos]) { DismissHints(); return; }
        var r = Editor.CaretRect();
        double w = EditorHost.ActualWidth, h = EditorHost.ActualHeight;
        if (w < 160 || r.Bottom < 0 || r.Top >= h) { DismissHints(); return; }
        bool above = h - r.Bottom < Math.Min(240, signature ? 64 : choices.Length * 32 + 16) && r.Top > h - r.Bottom;
        double space = (above ? r.Top : h - r.Bottom) - 6;
        if (space < 42) { DismissHints(); return; }
        HintBox.Width = Math.Min(328, w - 8);
        HintBox.MaxHeight = space;
        CallHint.Visibility = signature ? Visibility.Visible : Visibility.Collapsed;
        CallHint.TextHighlighters.Clear();
        CallHint.Text = call;
        int at = call.IndexOf(parameter, Math.Max(0, call.IndexOf('(') + 1), StringComparison.Ordinal);
        if (at >= 0 && parameter.Length > 0)
        {
            var highlight = new Microsoft.UI.Xaml.Documents.TextHighlighter
            {
                Background = (Brush)Application.Current.Resources["AccentFillColorDefaultBrush"],
                Foreground = (Brush)Application.Current.Resources["TextOnAccentFillColorPrimaryBrush"]
            };
            highlight.Ranges.Add(new Microsoft.UI.Xaml.Documents.TextRange { StartIndex = at, Length = parameter.Length });
            CallHint.TextHighlighters.Add(highlight);
        }
        Suggestions.Visibility = signature ? Visibility.Collapsed : Visibility.Visible;
        Suggestions.Items.Clear();
        if (!signature)
        {
            Suggestions.Height = 32 * Math.Min(Math.Min(7, choices.Length), Math.Floor((space - 10) / 32));
            foreach (var item in choices.OrderBy(c => c.Kind is 5 or 6 ? 0 : 1).ThenBy(c => c.Label, StringComparer.OrdinalIgnoreCase))
                Suggestions.Items.Add(SuggestionRow(item));
            Suggestions.SelectedIndex = 0;
            Suggestions.ScrollIntoView(Suggestions.SelectedItem);
        }
        HintBox.Visibility = Visibility.Visible;
        HintBox.Measure(new Size(HintBox.Width, space));
        Canvas.SetLeft(HintBox, Math.Clamp(r.Left, 4, w - HintBox.Width - 4));
        Canvas.SetTop(HintBox, above ? r.Top - HintBox.DesiredSize.Height - 4 : r.Bottom + 4);
    }
}
