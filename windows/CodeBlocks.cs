using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using System.Text.RegularExpressions;
using Windows.UI;

namespace PszKod;

public sealed partial class MainWindow
{
    // Keep the text accessible, selectable, and in sync with live declaration forms.
    internal static Border CodeBlock(TextBlock text, bool diff = false, bool selectable = true)
    {
        text.FontFamily = new FontFamily("Cascadia Mono, Consolas");
        text.FontSize = 14;
        text.LineHeight = 20;
        text.TextWrapping = TextWrapping.Wrap;
        text.IsTextSelectionEnabled = selectable;
        text.Loaded += (_, _) => SyntaxEditor.HighlightPreview(text, diff);
        text.ActualThemeChanged += (_, _) => SyntaxEditor.HighlightPreview(text, diff);
        text.RegisterPropertyChangedCallback(TextBlock.TextProperty, (_, _) =>
        {
            if (text.IsLoaded) SyntaxEditor.HighlightPreview(text, diff);
        });
        return new Border { Child = text, Style = (Style)Application.Current.Resources["CodeBlockFrame"] };
    }
}

public sealed partial class SyntaxEditor
{
    static readonly Windows.UI.ViewManagement.AccessibilitySettings PreviewAccessibility = new();

    // Reuse the editor tokenizer and its contrast palettes. Group equal inks so
    // a large rename preview needs only a handful of WinUI text highlighters.
    internal static void HighlightPreview(TextBlock block, bool diff)
    {
        block.TextHighlighters.Clear();
        var text = block.Text;
        if (string.IsNullOrEmpty(text) || PreviewAccessibility.HighContrast) return;
        var theme = block.ActualTheme;
        var pens = new Dictionary<Color, TextHighlighter>();
        void Mark(int offset, int length, Color color)
        {
            if (!pens.TryGetValue(color, out var pen))
            {
                pen = new TextHighlighter
                {
                    Foreground = new SolidColorBrush(color),
                    Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent)
                };
                pens.Add(color, pen);
            }
            pen.Ranges.Add(new TextRange { StartIndex = offset, Length = length });
        }
        foreach (Match token in Token.Matches(text))
        {
            var kind = Classify(token);
            if (kind != Kind.Plain) Mark(token.Index, token.Length, Ink(kind, theme));
        }
        if (diff)
        {
            bool dark = theme == ElementTheme.Dark;
            foreach (Match m in Regex.Matches(text, @"(?m)^(?:[0-9]+  |   )?([−+])  "))
            {
                var marker = m.Groups[1];
                var ink = marker.Value == "+"
                    ? dark ? Color.FromArgb(255, 97, 225, 164) : Color.FromArgb(255, 0, 108, 58)
                    : dark ? Color.FromArgb(255, 255, 158, 148) : Color.FromArgb(255, 171, 31, 38);
                Mark(marker.Index, 1, ink);
            }
        }
        foreach (var pen in pens.Values) block.TextHighlighters.Add(pen);
    }
}
