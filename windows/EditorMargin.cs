using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Microsoft.UI.Text;
using Windows.Foundation;

namespace PszKod;

public sealed partial class SyntaxEditor
{
    // Use real RichEdit line geometry, including wrapped paragraphs. Keep a
    // small pool of presenters for the viewport. Never rebuild it on a keypress.
    readonly Canvas margin = new() { Width = 60 };
    readonly List<(Grid Row, TextBlock Label, Ellipse Point, Polygon Arrow)> markers = [];
    ScrollViewer? scroll;
    bool queued;
    int stoppedAt;
    internal int StoppedAt { set { if (stoppedAt == value) return; stoppedAt = value; InvalidateLines(); } }
    internal SortedSet<int> Breakpoints { get; set; } = [];
    internal event Action<int>? LineClicked;
    internal int VisibleLines => markers.Count(item => item.Row.Visibility == Visibility.Visible);

    void SetupMargin()
    {
        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.Children.Add(margin);
        Grid.SetColumn(box, 1);
        grid.Children.Add(box);
        Content = grid;
        margin.SizeChanged += (_, _) =>
        {
            margin.Clip = new RectangleGeometry { Rect = new Rect(0, 0, margin.Width, margin.ActualHeight) };
            InvalidateLines();
        };
        box.SizeChanged += (_, _) => InvalidateLines();
        Loaded += (_, _) =>
        {
            if (scroll == null && FindScroll(box) is { } viewer)
            {
                scroll = viewer;
                viewer.ViewChanged += (_, _) => { InvalidateLines(); ViewportChanged?.Invoke(); };
            }
            InvalidateLines();
        };
    }

    static ScrollViewer? FindScroll(DependencyObject parent)
    {
        if (parent is ScrollViewer viewer) return viewer;
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(parent); i++)
            if (FindScroll(VisualTreeHelper.GetChild(parent, i)) is { } result) return result;
        return null;
    }

    internal void InvalidateLines()
    {
        if (queued || !IsLoaded || Visibility != Visibility.Visible) return;
        queued = true;
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
        {
            queued = false;
            if (IsLoaded && Visibility == Visibility.Visible) DrawLines();
        });
    }

    void AddMarker()
    {
        var row = new Grid { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
        var label = new TextBlock
        {
            FontFamily = box.FontFamily,
            TextAlignment = TextAlignment.Right,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(0, 0, 6, 0),
            Opacity = .84
        };
        var point = new Ellipse
        {
            Width = 9,
            Height = 9,
            Margin = new Thickness(5, 0, 0, 0),
            HorizontalAlignment = HorizontalAlignment.Left,
            Fill = pointBrush
        };
        var arrow = new Polygon
        {
            Points = new PointCollection { new Point(0, 0), new Point(9, 6), new Point(0, 12) },
            HorizontalAlignment = HorizontalAlignment.Left,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(18, 0, 0, 0),
            Fill = arrowBrush
        };
        row.Children.Add(label);
        row.Children.Add(point);
        row.Children.Add(arrow);
        row.Tapped += (_, _) => { if (row.Tag is int offset) LineClicked?.Invoke(offset); };
        margin.Children.Add(row);
        markers.Add((row, label, point, arrow));
    }

    void DrawLines()
    {
        if (margin.ActualHeight < 1) return;
        int used = 0;
        var lines = Lines();
        int number = last.AsSpan(0, ViewStart).Count('\r') + 1;
        double size = Math.Max(11, box.FontSize - 2);
        double width = Math.Max(60, Math.Ceiling(size * .64 * (number + lines.Length).ToString().Length) + 36);
        if (margin.Width != width) margin.Width = width;
        Rect BoundsAt(int index)
        {
            int pos = lines[index];
            Doc.GetRange(pos, pos).GetRect(PointOptions.ClientCoordinates | PointOptions.AllowOffClient, out var rect, out _);
            // WinUI scrolls the RichEdit client inside its ScrollViewer.
            // Client coordinates include the document offset, but not the padding.
            return new Rect(rect.X, rect.Y + box.Padding.Top - (scroll?.VerticalOffset ?? 0), rect.Width, rect.Height);
        }
        try
        {
            int lo = 0, hi = lines.Length;
            while (lo < hi)
            {
                int mid = (lo + hi) / 2;
                if (BoundsAt(mid).Bottom < 0) lo = mid + 1; else hi = mid;
            }
            int limit = lo;
            for (int i = lo; i < lines.Length && used < margin.ActualHeight / 5 + 2; i++)
            {
                var rect = BoundsAt(i);
                if (rect.Top >= margin.ActualHeight) break;
                if (rect.Height <= 0) continue;
                limit = i + 1;
                if (used == markers.Count) AddMarker();
                var (row, label, point, arrow) = markers[used++];
                int line = number + i;
                if (row.Tag is not int at || at != ViewStart + lines[i]) row.Tag = ViewStart + lines[i];
                if (row.Width != margin.Width) row.Width = margin.Width;
                if (row.Height != rect.Height) row.Height = rect.Height;
                if (Canvas.GetTop(row) != rect.Top) Canvas.SetTop(row, rect.Top);
                if (label.FontSize != size) label.FontSize = size;
                string caption = (i + 1).ToString();
                if (label.Text != caption) label.Text = caption;
                var pointVis = Breakpoints.Contains(line) ? Visibility.Visible : Visibility.Collapsed;
                if (point.Visibility != pointVis) point.Visibility = pointVis;
                var arrowVis = line == stoppedAt ? Visibility.Visible : Visibility.Collapsed;
                if (arrow.Visibility != arrowVis) arrow.Visibility = arrowVis;
                if (row.Visibility != Visibility.Visible) row.Visibility = Visibility.Visible;
            }
            if (used == 0) return;
            bool moved = firstLine != lo || afterLine != limit;
            firstLine = lo; afterLine = limit;
            if (moved) Paint();
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            // Preserve the last valid gutter while RichEdit has no layout.
            return;
        }
        for (int n = used; n < markers.Count; n++)
            if (markers[n].Row.Visibility != Visibility.Collapsed) markers[n].Row.Visibility = Visibility.Collapsed;
    }
}
