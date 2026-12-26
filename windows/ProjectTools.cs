using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Text;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    void SetupProjectTools()
    {
        var verify = new MenuFlyoutItem { Icon = new SymbolIcon(Symbol.Accept), Text = T("Szintaktikai ellenőrzés", "Check syntax"), KeyboardAcceleratorTextOverride = "Ctrl+F9" };
        Localize(() => verify.Text = T("Szintaktikai ellenőrzés", "Check syntax"));
        verify.Click += async (_, _) => await Guard(ValidateProject);
        RunMenu.Items.Insert(0, new MenuFlyoutSeparator());
        RunMenu.Items.Insert(0, verify);
        var key = new KeyboardAccelerator { Key = VirtualKey.F9, Modifiers = VirtualKeyModifiers.Control };
        key.Invoked += async (_, e) =>
        {
            if (live) return;
            e.Handled = true;
            await Guard(ValidateProject);
        };
        Root.KeyboardAccelerators.Add(key);
        void ClearMenu(FrameworkElement element, Action clear)
        {
            var menu = new MenuFlyout();
            var item = new MenuFlyoutItem { Text = T("Tartalom törlése", "Clear contents") };
            Localize(() => item.Text = T("Tartalom törlése", "Clear contents"));
            item.Click += (_, _) => { if (phase == "idle") clear(); };
            menu.Opening += (_, _) => item.IsEnabled = phase == "idle";
            menu.Items.Add(item);
            element.ContextFlyout = menu;
        }
        ClearMenu(Display, () => PaintFrame("", ""));
        ClearMenu(Output, () => Output.Text = "");
        Root.ActualThemeChanged += (_, _) => PaintFrame(Display.Text, current.Colors, force: true);
    }

    void UpdatePosition()
    {
        int start = Editor.SelectionStart;
        int column = start - (start == 0 ? -1 : Editor.Text.LastIndexOf('\r', start - 1));
        int row = Editor.DisplayLine;
        Position.Text = T($"Sor {row}   Oszlop {column}", $"Line {row}   Column {column}") +
            (Editor.SelectionLength == 0 ? "" : T($"   Kijelölve {Editor.SelectionLength}", $"   Selected {Editor.SelectionLength}"));
    }

    async Task ValidateProject()
    {
        var origin = current;
        string text = Editor.Text;
        try
        {
            var results = await server.Validate(text, path);
            if (closed || origin != current || Editor.Text != text) return;
            RefreshStructure();
            current.CheckedText = text;
            errors = results;
            current.RunIssues = [];
            DismissHints();
            Notice.IsOpen = false;
            UpdateProblems();
            Tab(1);
            if (phase == "idle") Status.Text = T("Kész", "Ready");
        }
        catch (OperationCanceledException) when (closed || origin != current || Editor.Text != text) { }
    }

    // One highlighter per ink, with disjoint ranges for each run. Palette 0
    // inherits the system foreground so the normal text follows the theme.
    static readonly int[] DarkInk = [0,0x829fff,0x64bf91,0x87ceeb,0xe68c85,0xc28ec4,0xc8a95b,0xcacaca,
        0x9b9b9b,0x64bcff,0x69ed88,0x64eaea,0xff726e,0xff91ee,0xffe267];
    static readonly int[] LightInk = [0,0x000080,0x006134,0x1d7194,0x840000,0x830080,0x796100,0x686868,
        0x494949,0x004bd7,0x00852c,0x007e89,0xcc1919,0xac1396,0x936a00];

    ElementTheme? frameTheme;
    string? renderedFrameColors;
    void PaintFrame(string text, string colors, bool force = false)
    {
        var theme = Root.ActualTheme;
        if (!force && Display.Text == text && renderedFrameColors == colors && frameTheme == theme) return;
        current.Colors = colors;
        renderedFrameColors = colors;
        frameTheme = theme;
        Display.TextHighlighters.Clear();
        Display.Text = text;
        if (colors.Length != 3200) return;
        var palette = theme == ElementTheme.Dark ? DarkInk : LightInk;
        var pens = new TextHighlighter?[palette.Length];
        for (int i = 0; i < colors.Length;)
        {
            char ink = colors[i];
            int begin = i++;
            while (i % 80 != 0 && colors[i] == ink) i++;
            int index = ink <= '9' ? ink - '0' : ink - 'a' + 10;
            if (index <= 0 || index >= pens.Length) continue;
            int rgb = palette[index];
            var pen = pens[index] ??= new TextHighlighter
            {
                Foreground = new SolidColorBrush(Windows.UI.Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb)),
                Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent)
            };
            pen.Ranges.Add(new TextRange { StartIndex = begin + begin / 80, Length = i - begin });
        }
        foreach (var pen in pens) if (pen != null) Display.TextHighlighters.Add(pen);
    }
}
