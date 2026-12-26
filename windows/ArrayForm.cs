using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using System.Diagnostics;
using System.Text;
using System.Text.RegularExpressions;

namespace PszKod;

public sealed partial class MainWindow
{
    // Match the source forms accepted by types::type_ref. String[N] is short text.
    static (string Element, string[] Bounds)? ArrayParts(string detail)
    {
        int open = detail.IndexOf('[');
        if (open < 1 || !detail.EndsWith(']')) return null;
        string head = Regex.Replace(detail[..open].Trim(), @"\s+", " ");
        string[] bounds = detail[(open + 1)..^1].Split(',', StringSplitOptions.TrimEntries);
        if (bounds.Length > 2 || bounds.Length == 1 && head is "String" or "Sztring") return null;
        head = Regex.Replace(head, @"^(?:One dimensional|Two dimensional|Egydimenziós|Kétdimenziós) ", "");
        head = Regex.Replace(head, @" (?:element type array|típusú adatokból álló tömb|array|tömb)$", "");
        if (!Regex.IsMatch(head, @"^\p{L}\w*(?: (?:set|halmaz))?$")) return null;
        return (head, bounds);
    }

    static bool IsArrayType(string detail) => ArrayParts(detail) != null;

    // Check just the declarations, so unfinished algorithm bodies remain editable.
    async Task CheckType(Outline snapshot, Outline.Entry? old, Outline.Entry value)
    {
        var (start, count, insert) = snapshot.Edit(Outline.Section.Types, current.Scope, old, value, lang == "hu");
        string prefix = snapshot.Source[..snapshot.Starts[snapshot.Scopes[0].Header]];
        string source = prefix.Remove(start, count).Insert(start, insert) + EditorTemplate() + T("Ki: 0", "Write: 0");
        var data = legacy.GetBytes(source.ReplaceLineEndings("\r\n"));
        string file = Path.Combine(Path.GetTempPath(), $"pszkod-type-{Guid.NewGuid():N}.txt");
        try
        {
            await File.WriteAllBytesAsync(file, data);
            using var p = new Process
            {
                StartInfo = new ProcessStartInfo(Engine)
                {
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardError = true,
                    StandardErrorEncoding = Encoding.UTF8,
                    ArgumentList = { "--lang", lang, "--check", "--", file }
                }
            };
            p.Start();
            var err = p.StandardError.ReadToEndAsync();
            await p.WaitForExitAsync();
            string diagnostic = await err;
            if (p.ExitCode != 0)
                throw new FormatException(diagnostic.Replace(file + ":", "").Trim());
        }
        finally
        {
            try { if (File.Exists(file)) File.Delete(file); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }

    async Task ArrayForm(Outline.Entry? old, Action<ContentDialog>? opened = null)
    {
        if (phase != "idle" || Category != Outline.Section.Types) return;
        if (Editor.Text != outline.Source)
        {
            RefreshStructure();
            if (old != null) throw new InvalidOperationException(T("Válaszd ki újra a sort.", "Reselect the entry."));
        }
        var snapshot = outline;
        if (snapshot.Scopes.Count == 0) return;
        var parts = old == null ? null : ArrayParts(old.Detail);
        if (old != null && (parts == null || old.Protected)) throw new FormatException(T("Szerkeszd a forrásban.", "Edit this in the source."));
        bool hu = snapshot.Hungarian;
        string[] scalar = hu
            ? ["Egész", "Valós", "Karakter", "Logikai", "Sztring", "Egészhalmaz", "Karakterhalmaz"]
            : ["Integer", "Float", "Character", "Logical", "String", "Integer set", "Character set"];
        var options = scalar.Concat(snapshot.Types.Where(t => (old == null || t.Row < old.Row)
            && !Regex.IsMatch(t.Detail, @"^(?:Textfile|TextFile|Text file|Szövegfájl|Typed file |Típusos fájl )|(?: typed file| típusos fájl)$"))
            .Select(t => t.Id)).ToList();
        string initial = parts?.Element ?? scalar[0];
        if (!options.Contains(initial)) options.Add(initial);
        var body = new StackPanel { Spacing = 12, MinWidth = 320 };
        var id = new TextBox
        {
            Name = "ArrayId",
            Header = T("Azonosító", "Identifier"),
            IsReadOnly = old != null,
            Text = old?.Id ?? "",
            PlaceholderText = "DATA",
            IsSpellCheckEnabled = false
        };
        var element = new ComboBox
        {
            Name = "ArrayElement",
            Header = T("Elemtípus", "Element type"),
            ItemsSource = options,
            SelectedIndex = options.IndexOf(initial),
            HorizontalAlignment = HorizontalAlignment.Stretch
        };
        var rank = new ComboBox
        {
            Name = "ArrayRank",
            Header = T("Dimenzió", "Dimensions"),
            ItemsSource = new[] { T("1D Vektor", "1D Vector"), T("2D Mátrix", "2D Matrix") },
            SelectedIndex = (parts?.Bounds.Length ?? 1) - 1,
            HorizontalAlignment = HorizontalAlignment.Stretch
        };
        Grid Pair(FrameworkElement left, FrameworkElement right)
        {
            var grid = new Grid { ColumnSpacing = 12 };
            grid.ColumnDefinitions.Add(new ColumnDefinition());
            grid.ColumnDefinitions.Add(new ColumnDefinition());
            Grid.SetColumn(right, 1);
            grid.Children.Add(left); grid.Children.Add(right);
            return grid;
        }
        var first = new TextBox { Name = "ArrayFirst", Text = parts?.Bounds[0] ?? "5", IsSpellCheckEnabled = false };
        var second = new TextBox
        {
            Name = "ArraySecond",
            Header = T("Oszlopok", "Columns"),
            Text = parts?.Bounds.ElementAtOrDefault(1) ?? "3",
            IsSpellCheckEnabled = false
        };
        var bounds = Pair(first, second);
        body.Children.Add(id);
        body.Children.Add(Pair(rank, element));
        body.Children.Add(bounds);
        body.Children.Add(new TextBlock { Text = T("A méret pozitív egész vagy egész konstans neve.", "Use a positive integer or integer constant name."), TextWrapping = TextWrapping.Wrap, FontSize = 13 });
        if (snapshot.Constants.Count != 0)
        {
            var choices = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            foreach (var input in new[] { first, second })
            {
                var menu = new MenuFlyout();
                foreach (var c in snapshot.Constants)
                {
                    var option = new MenuFlyoutItem { Text = c.Id + " = " + c.Detail };
                    option.Click += (_, _) => input.Text = c.Id;
                    menu.Items.Add(option);
                }
                choices.Children.Add(new DropDownButton { Flyout = menu, Content = input == first ? T("1. méret", "Size 1") : T("2. méret", "Size 2") });
            }
            body.Children.Add(choices);
            void ShowSecond() => choices.Children[1].Visibility = rank.SelectedIndex == 1 ? Visibility.Visible : Visibility.Collapsed;
            rank.SelectionChanged += (_, _) => ShowSecond();
            ShowSecond();
        }
        var preview = new TextBlock();
        var error = FormNotice();
        body.Children.Add(CodeBlock(preview)); body.Children.Add(error);
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Content = body,
            Title = old == null ? T("Új tömbtípus", "New array type") : T("Tömbtípus szerkesztése", "Edit array type"),
            PrimaryButtonText = old == null ? T("Hozzáadás", "Add") : T("Alkalmaz", "Apply"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        string Detail()
        {
            bool matrix = rank.SelectedIndex == 1;
            string label = hu ? (matrix ? "Kétdimenziós" : "Egydimenziós") : (matrix ? "Two dimensional" : "One dimensional");
            string size = first.Text.Trim() + (matrix ? ", " + second.Text.Trim() : "");
            return $"{label} {element.SelectedItem} {(hu ? "tömb" : "array")}[{size}]";
        }
        bool Bound(string text) => (Regex.IsMatch(text, @"^\+?[0-9]+$") && int.TryParse(text, out int n) && n > 0)
            || snapshot.Constants.Any(c => c.Id == text);
        void Update()
        {
            bool matrix = rank.SelectedIndex == 1;
            second.Visibility = matrix ? Visibility.Visible : Visibility.Collapsed;
            Grid.SetColumnSpan(first, matrix ? 1 : 2);
            first.Header = matrix ? T("Sorok", "Rows") : T("Elemszám", "Length");
            preview.Text = id.Text.Trim() + " " + Detail();
            dialog.IsPrimaryButtonEnabled = Outline.Identifier(id.Text.Trim()) && element.SelectedIndex >= 0
                && Bound(first.Text.Trim()) && (!matrix || Bound(second.Text.Trim()));
            error.IsOpen = false;
        }
        foreach (var box in new[] { id, first, second }) box.TextChanged += (_, _) => Update();
        rank.SelectionChanged += (_, _) => Update();
        element.SelectionChanged += (_, _) => Update();
        Update();
        dialog.PrimaryButtonClick += async (_, args) =>
        {
            var deferral = args.GetDeferral();
            body.IsHitTestVisible = false;
            try
            {
                var value = new Outline.Entry(-1, id.Text.Trim(), Detail());
                await CheckType(snapshot, old, value);
                if (value.Id != id.Text.Trim() || value.Detail != Detail()) args.Cancel = true;
                else Commit(snapshot, old, value);
            }
            catch (Exception ex)
            {
                args.Cancel = true; ShowNotice(error, ex.Message);
            }
            finally { body.IsHitTestVisible = true; deferral.Complete(); }
        };
        dialog.Opened += (_, _) => { (old == null ? id : first).Focus(FocusState.Programmatic); opened?.Invoke(dialog); };
        await ShowDialog(dialog);
    }

    async Task TestArrayForm(Action<bool, string> check)
    {
        current.Section = (int)Outline.Section.Constants;
        RefreshStructure();
        Commit(outline, null, new Outline.Entry(-1, "LIMIT", "2 + 1"));
        current.Section = (int)Outline.Section.Types;
        RefreshStructure();
        async Task Edit(Outline.Entry? old)
        {
            ContentDialog? modal = null;
            var task = ArrayForm(old, d => modal = d);
            try
            {
                for (int i = 0; i < 100 && modal == null; i++) await Task.Delay(30);
                if (modal == null) throw new Exception("Array dialog missing");
                TextBox Box(string key) => Descendants<TextBox>(modal).First(b => b.Name == key);
                ComboBox Combo(string key) => Descendants<ComboBox>(modal).First(b => b.Name == key);
                var id = Box("ArrayId");
                if (old == null)
                {
                    id.Text = "MATRIXDATA";
                    Box("ArrayFirst").Text = "0";
                    await Task.Delay(120);
                    check(!modal.IsPrimaryButtonEnabled, "array rejects zero");
                    Box("ArrayFirst").Text = "LIMIT";
                }
                else
                {
                    check(id.IsReadOnly && Box("ArrayFirst").Text == "LIMIT", "edit array keeps bound");
                    Combo("ArrayRank").SelectedIndex = 1;
                    Box("ArraySecond").Text = "2";
                }
                for (int i = 0; i < 60 && !modal.IsPrimaryButtonEnabled; i++) await Task.Delay(25);
                if (old != null && Args.Contains("--capture")) await Capture("array", modal);
                check(modal.IsPrimaryButtonEnabled, "valid dimensions");
                var button = Descendants<Button>(modal).First(b => b.Name == "PrimaryButton");
                var peer = new ButtonAutomationPeer(button);
                ((IInvokeProvider)peer.GetPattern(PatternInterface.Invoke)).Invoke();
                await task.WaitAsync(TimeSpan.FromSeconds(6));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }
        await Edit(null);
        var vector = outline.Types.Single();
        check(vector.Detail == T("Egydimenziós Egész tömb[LIMIT]", "One dimensional Integer array[LIMIT]"), "array vector");
        await Edit(vector);
        check(outline.Types.Single().Detail == T("Kétdimenziós Egész tömb[LIMIT, 2]", "Two dimensional Integer array[LIMIT, 2]"), "array matrix");
        current.Section = (int)Outline.Section.Variables;
        RefreshStructure();
        Commit(outline, null, new Outline.Entry(-1, "GRID", "MATRIXDATA", "Data", "M"));
        int start = outline.Starts[outline.Scopes[0].Code];
        Editor.Select(start, Editor.Text.Length - start);
        Editor.SelectedText = "GRID[LIMIT,2] <- 42\r" + T("Ki: GRID[3,2]", "Write: GRID[3,2]") + "\r";
        await Run();
        check(Output.Text.Trim() == "42", "visual matrix execution");
    }
}
