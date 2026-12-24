using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using System.Diagnostics;
using Windows.UI;
using System.Runtime.InteropServices.WindowsRuntime;

namespace PszKod;

public sealed partial class SyntaxEditor
{
    static double Contrast(Color a, Color b)
    {
        static double Component(double value)
        {
            double c = value / 255;
            return c <= .04045 ? c / 12.92 : Math.Pow((c + .055) / 1.055, 2.4);
        }
        static double L(Color c) => .2126 * Component(c.R) + .7152 * Component(c.G) + .0722 * Component(c.B);
        double x = L(a), y = L(b);
        return (Math.Max(x, y) + .05) / (Math.Min(x, y) + .05);
    }
    internal async Task<(double text, double marks, string colors)> MeasureContrast()
    {
        // Use the surface rendered behind the text, including the parent card.
        var shot = new RenderTargetBitmap();
        var root = (FrameworkElement)XamlRoot.Content;
        await shot.RenderAsync(root).AsTask().WaitAsync(TimeSpan.FromSeconds(5));
        var pixels = (await shot.GetPixelsAsync()).ToArray();
        Color BackgroundAt(FrameworkElement element, double fraction)
        {
            var here = element.TransformToVisual(root).TransformPoint(new Windows.Foundation.Point(
                element.ActualWidth * fraction, element.ActualHeight * .62));
            int x = (int)(here.X * shot.PixelWidth / root.ActualWidth), y = (int)(here.Y * shot.PixelHeight / root.ActualHeight);
            int i = 4 * (y * shot.PixelWidth + x);
            if (pixels[i + 3] != 255) throw new Exception("Expected solid backdrop");
            return Color.FromArgb(255, pixels[i + 2], pixels[i + 1], pixels[i]);
        }
        var body = BackgroundAt(box, .84);
        var gutter = BackgroundAt(margin, .06);
        var text = Enum.GetValues<Kind>().Min(k => Contrast(Ink(k), body));
        var marks = Math.Min(Contrast(arrowBrush.Color, gutter), Contrast(pointBrush.Color, gutter));
        return (text, marks, $"{body} gutter={gutter}");
    }

    internal bool MarkerAt(int line) => markers.Any(m => m.Row.Visibility == Visibility.Visible && m.Label.Text == line.ToString());
}
public sealed partial class MainWindow
{
    static async Task CheckFrame(FrameworkElement element)
    {
        var frame = new RenderTargetBitmap();
        await frame.RenderAsync(element, 480, 260).AsTask().WaitAsync(TimeSpan.FromSeconds(5));
        byte[] pixels = (await frame.GetPixelsAsync()).ToArray();
        // Inspect the body of the editor. Exclude the gutter, borders and scrollbar.
        int w = frame.PixelWidth, h = frame.PixelHeight, ink = 0;
        for (int y = 4; y < h - 5; y++)
        {
            int bg = (y * w + w * 3 / 4) * 4;
            for (int x = w / 10; x < w / 2; x++)
            {
                int k = (y * w + x) * 4;
                if (Math.Abs(pixels[k + 1] - pixels[bg + 1]) > 48) ink++;
            }
        }
        if (ink < 35) throw new Exception($"Empty editor frame: {ink} contrasting pixels");
    }

    async Task TestRendering(Action<bool, string> check, Action<string> log)
    {
        var before = Editor.Text;
        try
        {
            var theme = Root.RequestedTheme;
            try
            {
                Editor.Text = before + "SCORE <- 10\r";
                foreach (var mode in new[] { ElementTheme.Light, ElementTheme.Dark })
                {
                    Root.RequestedTheme = mode;
                    string? inactive = null;
                    foreach (bool active in new[] { false, true })
                    {
                        if (active) Editor.Focus(FocusState.Programmatic);
                        else Inputs.Focus(FocusState.Programmatic);
                        await Task.Delay(280);
                        var (text, marks, colors) = await Editor.MeasureContrast();
                        log(FormattableString.Invariant($"CONTRAST {mode} active={active} text={text:F2} marks={marks:F2} bg={colors}"));
                        if (!active) inactive = colors;
                        else check(inactive == colors, "stable editor background across focus changes");
                        check(text >= 4.5 && marks >= 3, "editor and debugger marker contrast");
                    }
                }
            }
            finally
            {
                Root.RequestedTheme = theme;
            }
            Editor.Text = before + "/* start\rSCORE <- 1\r*/\rSCORE <- 2\r";
            Editor.Select(Editor.ViewStart, 0);
            await Task.Delay(120);
            check(Editor.Highlighted(Editor.ViewStart + 9) && !Editor.Highlighted(Editor.Text.LastIndexOf("SCORE", StringComparison.Ordinal)),
                "multiline comment preserves identifier colour");
            Editor.Select(Editor.ViewStart, 2);
            Editor.SelectedText = "";
            check(!Editor.Highlighted(Editor.ViewStart + 7), "removing comment opener restores colour");
            foreach (int count in new[] { 12, 2500 })
            {
                string line = "SCORE <- SCORE + 1\r";
                Editor.Text = before + string.Concat(Enumerable.Repeat(line, count));
                Editor.Focus(FocusState.Programmatic);
                int start = Editor.ViewStart;
                Editor.Select(start + line.Length - 1, 0);
                await Task.Delay(320);
                check(Editor.Highlighted(start + 6), "operator before typing");
                var timings = new List<double>();
                var color = new List<double>();
                for (int n = 0; n < 10; n++)
                {
                    var sw = Stopwatch.StartNew();
                    Editor.SelectedText = "1";
                    var edited = sw.Elapsed.TotalMilliseconds;
                    bool ink = Editor.Highlighted(start + line.Length - 1 + n);
                    color.Add(sw.Elapsed.TotalMilliseconds - edited);
                    if (!ink) throw new Exception("digit without colour");
                    timings.Add(sw.Elapsed.TotalMilliseconds);
                    if (count < 100)
                    {
                        await CheckFrame(Editor);
                    }
                    else await Task.Delay(20);
                }
                if (count == 12) check(timings.Count == 10, "ten nonempty editor frames");
                double Median(List<double> values) => values.Order().Skip((values.Count - 1) / 2).Take(2).Average();
                log(FormattableString.Invariant($"PERF {count} lines, sample=10, edit+highlight median={Median(timings):F2}ms max={timings.Max():F2}ms, highlight median={Median(color):F2}ms max={color.Max():F2}ms"));
                if (count > 100)
                {
                    int bottom = Editor.Text.LastIndexOf("<-", StringComparison.Ordinal);
                    Editor.Select(bottom, 0);
                    await Task.Delay(250);
                    check(Editor.MarkerAt(Editor.DisplayLine), "last statement gutter follows scroll");
                    check(Editor.Highlighted(bottom) && Editor.SelectionStart == bottom && Editor.VisibleLines > 1, "scrolled syntax at end");
                    Editor.Select(start, 0);
                    for (int i = 0; i < 40 && (!Editor.Highlighted(start + 6) || !Editor.MarkerAt(Editor.DisplayLine)); i++)
                        await Task.Delay(25);
                    check(Editor.Highlighted(start + 6) && Editor.MarkerAt(Editor.DisplayLine), "scrolled syntax at start");
                }
            }
        }
        finally
        {
            Editor.Text = before;
            Editor.Select(Editor.ViewStart, 0);
            RefreshStructure();
        }
    }
}
