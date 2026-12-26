using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using System.Text.RegularExpressions;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;
using Windows.UI;

namespace PszKod;

// The editor exposes plain text with CR line breaks, just like TextBox. RichEdit
// offsets and LSP offsets are both UTF-16. The final RichEdit paragraph is synthetic.
public sealed partial class SyntaxEditor : UserControl
{
    readonly RichEditBox box = new()
    {
        AcceptsReturn = true,
        TextWrapping = TextWrapping.NoWrap,
        FontFamily = new FontFamily("Cascadia Mono, Consolas"),
        FontSize = 15,
        IsSpellCheckEnabled = false,
        IsTextPredictionEnabled = false,
        DisabledFormattingAccelerators = DisabledFormattingAccelerators.All,
        ClipboardCopyFormat = RichEditClipboardFormat.PlainText,
        Padding = new Thickness(14, 10, 14, 10)
    };

    RichEditTextDocument Doc => box.TextDocument;
    readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(24) };
    bool painting, replay;
    string last = "";
    public event EventHandler? TextChanged;
    public event EventHandler? SelectionChanged;

    public SyntaxEditor()
    {
        HorizontalContentAlignment = HorizontalAlignment.Stretch;
        VerticalContentAlignment = VerticalAlignment.Stretch;
        ScrollViewer.SetHorizontalScrollBarVisibility(box, ScrollBarVisibility.Auto);
        ScrollViewer.SetVerticalScrollBarVisibility(box, ScrollBarVisibility.Auto);
        SetupMargin();
        // RichEdit records foreground colour changes in its native undo stack.
        // Store only plain-text deltas so Ctrl+Z never just reverts a colour.
        Doc.UndoLimit = 0;
        box.TextChanged += (_, _) => Changed();
        int lastSelectionLine = -1;
        box.SelectionChanged += (_, _) =>
        {
            if (painting || rendering) return;
            int line = DisplayLine;
            if (line != lastSelectionLine || markers.Count == 0)
            {
                lastSelectionLine = line;
                InvalidateLines();
            }
            SelectionChanged?.Invoke(this, EventArgs.Empty);
        };
        box.Paste += async (_, e) =>
        {
            e.Handled = true;
            if (IsReadOnly) return;
            try
            {
                var clip = Clipboard.GetContent();
                if (!clip.Contains(StandardDataFormats.Text)) return;
                int start = SelectionStart, length = SelectionLength;
                string snapshot = Text;
                string value = await clip.GetTextAsync();
                if (IsLoaded && !IsReadOnly && start == SelectionStart && length == SelectionLength && snapshot == Text)
                    SelectedText = value;
            }
            catch (Exception ex) when (ex is UnauthorizedAccessException or System.Runtime.InteropServices.COMException)
            {
                // Clipboard ownership can change between the availability check and the read.
            }
        };
        box.PreviewKeyDown += (_, e) =>
        {
            if (e.Key is not (VirtualKey.A or VirtualKey.Z or VirtualKey.Y)) return;
            static bool Down(VirtualKey k) => Microsoft.UI.Input.InputKeyboardSource
                .GetKeyStateForCurrentThread(k).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
            if (!Down(VirtualKey.Control) || Down(VirtualKey.Menu)) return;
            if (e.Key == VirtualKey.A)
            {
                if (!Down(VirtualKey.Shift)) { e.Handled = true; SelectAll(); }
                return;
            }
            if (IsReadOnly) return;
            e.Handled = true;
            if (e.Key == VirtualKey.Y || Down(VirtualKey.Shift)) Redo(); else Undo();
        };
        timer.Tick += (_, _) => Paint();
        Loaded += (_, _) => RefreshPalette();
        Unloaded += (_, _) => timer.Stop();
        RegisterPropertyChangedCallback(VisibilityProperty, (_, _) =>
        {
            if (Visibility == Visibility.Visible && IsLoaded) { Paint(); InvalidateLines(); }
        });
        box.RegisterPropertyChangedCallback(Control.ForegroundProperty, (_, _) =>
        {
            if (IsLoaded) RefreshPalette();
        });
        ActualThemeChanged += (_, _) => { if (IsLoaded) RefreshPalette(); };
    }

    public void Configure(double size, bool wrap)
    {
        // Layout settings apply to the existing RichEditBox. Replacing the document
        // here would clear its selection and the plain-text undo history.
        painted = null;
        box.FontSize = size;
        box.TextWrapping = wrap ? TextWrapping.Wrap : TextWrapping.NoWrap;
        ScrollViewer.SetHorizontalScrollMode(box, wrap ? ScrollMode.Disabled : ScrollMode.Enabled);
        ScrollViewer.SetHorizontalScrollBarVisibility(box, wrap ? ScrollBarVisibility.Disabled : ScrollBarVisibility.Auto);
        Schedule();
    }

    public new bool Focus(FocusState state) => box.Focus(state);
    public bool IsReadOnly
    {
        get => box.IsReadOnly; set
        {
            if (value == box.IsReadOnly) return;
            if (value) Paint();
            box.IsReadOnly = value;
        }
    }
    // All callers (LSP, DAP, forms, save and undo) address the whole source.
    // RichEdit owns only one contiguous algorithm. Even native Ctrl+A and
    // Backspace at its start cannot touch a declaration or a sibling routine.
    bool rendering;
    int tail;
    internal int ViewStart { get; private set; }
    internal int ViewEnd => last.Length - tail;
    internal int ActiveScope { get; private set; }
    internal bool FullSource { get; private set; }
    internal string VisibleText => Doc.GetRange(0, Math.Max(0, Doc.Selection.StoryLength - 1)).Text;
    internal event Action? ScopeChanged;

    public string Text
    {
        get => last;
        set
        {
            undo.Clear();
            redo.Clear();
            last = value.ReplaceLineEndings("\r");
            Render(0, false, 0);
            TextChanged?.Invoke(this, EventArgs.Empty);
        }
    }

    internal static (int start, int end) Bounds(Outline model, int index)
    {
        var scope = model.Scopes[index];
        int row = (scope.Entries.LastOrDefault()?.Row ?? scope.Separator) + 1;
        int stop = index + 1 < model.Scopes.Count ? model.Scopes[index + 1].Header : model.Lines.Length;
        // Reserve the first blank separator, but retain comments, user-created
        // blank lines and the final newline of the last algorithm.
        if (row + 1 < stop && string.IsNullOrWhiteSpace(model.Lines[row])) row++;
        int end = stop == model.Lines.Length ? model.Source.Length : model.Starts[stop] - 1;
        int start = row >= stop ? end : model.Starts[row];
        return (start, end);
    }

    Outline? cachedOutline;
    internal Outline Model => cachedOutline?.Source == last ? cachedOutline : cachedOutline = new Outline(last);

    internal void ShowSource(bool full)
    {
        var model = Model;
        int at = SelectionStart;
        int scope = model.Scopes.FindLastIndex(s => model.Starts[s.Header] <= at);
        Render(Math.Max(0, scope), full, at, model);
    }

    void Render(int scope, bool full, int caret, Outline? model = null)
    {
        model ??= Model;
        if (model.Scopes.Count == 0) full = true;
        ActiveScope = Math.Clamp(scope, 0, Math.Max(0, model.Scopes.Count - 1));
        FullSource = full;
        var (start, end) = full ? (0, last.Length) : Bounds(model, ActiveScope);
        ViewStart = start;
        tail = last.Length - end;
        string next = last[start..end];
        rendering = true;
        try
        {
            if (VisibleText != next)
            {
                firstLine = afterLine = 0;
                // WinUI refuses even programmatic writes to a locked RichEdit.
                // Keep this synchronous, and restore the lock before dispatch.
                bool locked = box.IsReadOnly;
                try
                {
                    if (locked) box.IsReadOnly = false;
                    Doc.SetText(TextSetOptions.None, next);
                    painted = null;
                    Paint();
                }
                finally { if (locked) box.IsReadOnly = true; }
            }
            InvalidateLines();
            int pos = Math.Clamp(caret, start, end) - start;
            Doc.Selection.SetRange(pos, pos);
        }
        finally { rendering = false; }
        ScopeChanged?.Invoke();
        SelectionChanged?.Invoke(this, EventArgs.Empty);
    }

    public int SelectionStart => ViewStart + Math.Clamp(Doc.Selection.StartPosition, 0, ViewEnd - ViewStart);
    public int SelectionLength => Math.Clamp(Doc.Selection.EndPosition + ViewStart - SelectionStart, 0, ViewEnd - SelectionStart);
    public string SelectedText
    {
        get => Text.Substring(SelectionStart, SelectionLength);
        set
        {
            if (IsReadOnly) return;
            int start = SelectionStart;
            string insert = value.ReplaceLineEndings("\r");
            Doc.Selection.SetText(TextSetOptions.None, insert);
            Changed();
            Select(start + insert.Length, 0);
        }
    }

    internal void ReplaceRange(int start, int count, string insert)
    {
        if (IsReadOnly) return;
        insert = insert.ReplaceLineEndings("\r");
        string next = last.Remove(start, count).Insert(start, insert);
        if (next == last) return;
        int caret = SelectionStart;
        if (start + count <= caret) caret += insert.Length - count;
        else if (start < caret) caret = start + insert.Length;
        Record(next);
        Render(ActiveScope, FullSource, caret);
        TextChanged?.Invoke(this, EventArgs.Empty);
    }
    // Selection and debugger offsets stay relative to the complete document.
    internal int DisplayLine => last.AsSpan(ViewStart, SelectionStart - ViewStart).Count('\r') + 1;
    public void SelectAll() => Select(ViewStart, ViewEnd - ViewStart);
    public void Select(int start, int length)
    {
        start = Math.Clamp(start, 0, last.Length);
        if (start < ViewStart || start > ViewEnd)
        {
            var model = Model;
            int i = model.Scopes.FindLastIndex(s => model.Starts[s.Header] <= start);
            if (i >= 0 && i != ActiveScope) Render(i, false, start, model);
        }
        start = Math.Clamp(start, ViewStart, ViewEnd);
        Doc.Selection.SetRange(start - ViewStart, start - ViewStart + Math.Clamp(length, 0, ViewEnd - start));
        if (IsLoaded) { Doc.Selection.ScrollIntoView(PointOptions.None); InvalidateLines(); }
    }

    sealed record Edit(int Start, string Before, string After);
    readonly List<Edit> undo = [], redo = [];
    public void Undo() => Replay(undo, redo, false);
    public void Redo() => Replay(redo, undo, true);
    void Replay(List<Edit> from, List<Edit> to, bool forward)
    {
        if (IsReadOnly || from.Count == 0) return;
        var edit = from[^1];
        replay = true;
        try
        {
            int oldSize = (forward ? edit.Before : edit.After).Length;
            string value = forward ? edit.After : edit.Before;
            bool inBody = edit.Start >= ViewStart && edit.Start + oldSize <= ViewEnd;
            ReplaceRange(edit.Start, oldSize, value);
            if (inBody) Select(edit.Start + value.Length, 0);
            from.RemoveAt(from.Count - 1);
            to.Add(edit);
        }
        finally { replay = false; }
    }

    void Changed()
    {
        if (painting || rendering) return;
        string next = last[..ViewStart] + VisibleText + last[ViewEnd..];
        if (next == last) return;
        Record(next);
        Schedule();
        TextChanged?.Invoke(this, EventArgs.Empty);
        if (!replay && undo.Count > 0)
        {
            var edit = undo[^1];
            Typed?.Invoke(edit.Start + edit.After.Length, edit.After.Length);
        }
    }

    void Record(string next)
    {
        if (!replay)
        {
            int prefix = 0, suffix = 0, common = Math.Min(last.Length, next.Length);
            while (prefix < common && last[prefix] == next[prefix]) prefix++;
            while (prefix + suffix < common && last[^(suffix + 1)] == next[^(suffix + 1)]) suffix++;
            undo.Add(new Edit(prefix, last[prefix..^suffix], next[prefix..^suffix]));
            if (undo.Count > 500) undo.RemoveAt(0);
            redo.Clear();
        }
        last = next;
    }

    void Schedule()
    {
        InvalidateLines();
        timer.Stop();
        if (IsLoaded) timer.Start();
    }

    enum Kind { Plain, Keyword, Type, Builtin, Literal, Number, Operator, Comment }
    static readonly HashSet<string> Keywords = new((
        "if else while do repeat until for return AND OR NOT DIV MOD IN " +
        "Constant Type Read Write true false Konstans Típus Be Ki igaz hamis " +
        "Funkció Azonosító Jelleg Description Identifier Nature").Split(' '));
    static readonly HashSet<string> Types = new((
        "Integer Float Character Logical String Record One Two dimensional array set " +
        "Textfile Typed file element type Egész Valós Karakter Logikai Sztring Rekord " +
        "Egydimenziós Kétdimenziós tömb Egészhalmaz Karakterhalmaz Szövegfájl Típusos fájl").Split(' '));
    static readonly HashSet<string> Builtins = new((
        "ABS EXP LOG SIN COS SQR SQRT RANDOM POW ASC CHR STR VAL INT ROUND LENGTH COPY POS " +
        "VSTR JOBBTOLT JOBBTOLTCH BALTOLT BALTOLTCH JELBE BILLBE MERET TIPUS SZAM FAJLVAN " +
        "FAJLVEGE FAJLMERET POZICIO NYIT ZAR POZICIONAL IR KIIRAS KARSZIN KEPTORLES INVERZIR " +
        "NORMALIR VARAKOZAS FSTR RFILL RFILLCH LFILL LFILLCH READCHAR READKEY SIZE TYPE ISNUM " +
        "FILEEXISTS EOF FILESIZE POSITION OPEN CLOSE SEEK PRINTXY PRINTXYMC COLOR CLRSCR " +
        "INVERSE NORMAL WAIT RANDOMSEED").Split(' '));
    static readonly Regex Token = new(
        """(?<comment>/\*[\s\S]*?(?:\*/|\z))|(?<literal>"[^"\r\n]*"?|'[^'\r\n]*'?)|(?<number>#[0-9]+|[0-9]+(?:\.(?!\.)[0-9]*)?(?:E[+-]?[0-9]+)?)|(?<word>\p{L}\w*)(?<call>(?=[ \t]*\())?|<-|<>|<=|>=|//|\*\*|\.\.|[+*/%=<>-]""",
        RegexOptions.CultureInvariant);

    static Kind Classify(Match m)
    {
        if (m.Groups["comment"].Success) return Kind.Comment;
        if (m.Groups["literal"].Success) return Kind.Literal;
        if (m.Groups["number"].Success) return Kind.Number;
        if (!m.Groups["word"].Success) return Kind.Operator;
        if (Keywords.Contains(m.Value)) return Kind.Keyword;
        if (Types.Contains(m.Value)) return Kind.Type;
        return Builtins.Contains(m.Value) ? Kind.Builtin : Kind.Plain;
    }

    static readonly int[] Dark = [0xEEEEEE, 0x7FCCFF, 0xD5ACFF, 0x64E0CB, 0xACDF92, 0xFFC487, 0xFF9BCA, 0xA4ADB9];
    static readonly int[] Light = [0x191919, 0x004FAA, 0x7235A0, 0x00675B, 0x21641D, 0x964300, 0xA51760, 0x545F68];
    readonly Windows.UI.ViewManagement.AccessibilitySettings accessibility = new();
    readonly SolidColorBrush pointBrush = new(), arrowBrush = new();
    Color? systemText;
    void RefreshPalette()
    {
        bool dark = ActualTheme == ElementTheme.Dark;
        systemText = accessibility.HighContrast ?
            new Windows.UI.ViewManagement.UISettings().UIElementColor(Windows.UI.ViewManagement.UIElementType.WindowText) : null;
        pointBrush.Color = systemText ?? (dark ? Color.FromArgb(255, 255, 124, 138) : Color.FromArgb(255, 174, 23, 52));
        arrowBrush.Color = systemText ?? (dark ? Color.FromArgb(255, 99, 231, 211) : Color.FromArgb(255, 0, 100, 86));
        painted = null;
        Paint();
        InvalidateLines();
    }
    Color Ink(Kind kind) => systemText ?? Ink(kind, ActualTheme);
    static Color Ink(Kind kind, ElementTheme theme)
    {
        int rgb = (theme == ElementTheme.Dark ? Dark : Light)[(int)kind];
        return Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);
    }
    string? painted;
    ElementTheme paintedTheme;
    int paintedFrom, paintedTo;
    int firstLine, afterLine;
    int[] lineOffsets = [0];
    string? indexedSource;
    int indexedStart, indexedEnd;

    // Keep the index across scroll/resize events. Both gutter and highlighter
    // use offsets in the same RichEdit projection (UTF-16, CR line endings).
    int[] Lines()
    {
        if (ReferenceEquals(indexedSource, last) && indexedStart == ViewStart && indexedEnd == ViewEnd) return lineOffsets;
        indexedSource = last;
        indexedStart = ViewStart;
        indexedEnd = ViewEnd;
        var body = last.AsSpan(ViewStart, ViewEnd - ViewStart);
        var offsets = new int[body.Count('\r') + 1];
        for (int i = 1; i < offsets.Length; i++)
        {
            int pos = offsets[i - 1];
            offsets[i] = pos + 1 + body[pos..].IndexOf('\r');
        }
        return lineOffsets = offsets;
    }

    void Paint()
    {
        timer.Stop();
        if (painting || !IsLoaded || Visibility != Visibility.Visible) return;
        var lines = Lines();
        string text = last[ViewStart..ViewEnd];
        if (text.Length == 0) { painted = null; return; }
        int first = Math.Min(firstLine, lines.Length - 1);
        int limit = Math.Min(lines.Length, Math.Max(first + 1, afterLine));
        int Offset(int index) => index >= lines.Length ? text.Length : lines[Math.Max(0, index)];
        int from = Offset(first - 8), to = Offset(Math.Max(first + 32, limit + 8));
        bool sameTheme = paintedTheme == ActualTheme;
        if (sameTheme && painted == text && paintedFrom <= lines[first] && paintedTo >= Offset(limit)) return;

        int start = from, end = to;
        // Outside a block comment a single edit can only affect the changed
        // paragraphs. Validate the entire unchanged suffix before reusing its
        // formatting, including when a paste inserts or removes line breaks.
        if (sameTheme && painted is { } old && paintedFrom == from && old != text &&
            !text.Contains("/*", StringComparison.Ordinal) && !old.Contains("/*", StringComparison.Ordinal))
        {
            int shared = Math.Min(text.Length, old.Length);
            int left = 0, right = 0;
            while (left < shared && old[left] == text[left]) left++;
            while (right < shared - left && old[^(right + 1)] == text[^(right + 1)]) right++;
            start = Math.Max(from, text.AsSpan(0, left).LastIndexOf('\r') + 1);
            if (paintedTo + text.Length - old.Length >= to)
            {
                int next = text.IndexOf('\r', text.Length - right);
                if (next >= 0) end = Math.Min(to, next + 1);
            }
        }
        // While debugging, scrolls can reveal unformatted paragraphs. The
        // temporary unlock is synchronous, within a single display batch.
        painting = true;
        bool locked = box.IsReadOnly;
        try
        {
            if (locked) box.IsReadOnly = false;
            Doc.BatchDisplayUpdates();
            try
            {
                if (start < end) PaintRange(text, start, end);
                painted = text; paintedFrom = from; paintedTo = to; paintedTheme = ActualTheme;
            }
            finally { Doc.ApplyDisplayUpdates(); }
        }
        finally
        {
            if (locked) box.IsReadOnly = true;
            painting = false;
        }
    }

    void PaintRange(string text, int start, int end)
    {
        int previous = start;
        void Set(int until, Kind kind)
        {
            until = Math.Min(until, end);
            if (until <= previous) return;
            var format = Doc.GetRange(previous, until).CharacterFormat;
            var color = Ink(kind);
            if (!format.ForegroundColor.Equals(color)) format.ForegroundColor = color;
            previous = until;
        }
        // A comment can start before the viewport. Only run the lexer from
        // the beginning when an earlier opening delimiter is present.
        int scan = text.AsSpan(0, start).Contains("/*", StringComparison.Ordinal) ? 0 : start;
        for (var match = Token.Match(text, scan); match.Success && match.Index < end; match = match.NextMatch())
        {
            if (match.Index + match.Length <= start) continue;
            var kind = Classify(match);
            if (kind == Kind.Plain) continue;
            Set(match.Index, Kind.Plain);
            Set(match.Index + match.Length, kind);
        }
        Set(end, Kind.Plain);
    }

    public bool Highlighted(int offset)
    {
        Paint();
        offset -= ViewStart;
        if (offset < 0 || offset >= ViewEnd - ViewStart) return false;
        var ink = Doc.GetRange(offset, offset + 1).CharacterFormat.ForegroundColor;
        return Enum.GetValues<Kind>().Any(k => k != Kind.Plain && Ink(k).Equals(ink));
    }
}
