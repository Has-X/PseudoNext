using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using System.Text.RegularExpressions;

namespace PszKod;

public sealed partial class MainWindow
{
    static string? SpecialPart(bool file, string source)
    {
        if (!file)
        {
            var m = Regex.Match(source, @"^(?:String|Sztring)\s*\[([^\[\],]+)\]$");
            return m.Success ? m.Groups[1].Value.Trim() : null;
        }
        foreach (string suffix in new[] { " element typed file", " typed file", " elemű típusos fájl", " típusos fájl" })
            if (source.EndsWith(suffix, StringComparison.Ordinal)) return source[..^suffix.Length].Trim();
        foreach (string prefix in new[] { "Typed file ", "Típusos fájl " })
            if (source.StartsWith(prefix, StringComparison.Ordinal)) return source[prefix.Length..].Trim();
        return null;
    }

    static bool IsShortTextType(string detail) => SpecialPart(false, detail) != null;
    static bool IsTypedFileType(string detail) => SpecialPart(true, detail) != null;

    async Task SpecialType(bool file, Outline.Entry? old, Action<ContentDialog>? opened = null)
    {
        if (Category != Outline.Section.Types || !ReadyForDesign()) return;
        var snapshot = outline;
        bool hu = snapshot.Hungarian;
        string? part = old == null ? null : SpecialPart(file, old.Detail);
        if (old != null && (old.Protected || part == null)) throw new FormatException(T("Szerkeszd a forrásban.", "Edit this in the source."));
        var body = new StackPanel { Spacing = 12, MinWidth = 310 };
        var id = new TextBox
        {
            Name = "SpecialId",
            Header = T("Azonosító", "Identifier"),
            Text = old?.Id ?? "",
            PlaceholderText = file ? "ARCHIVE" : "LABEL",
            IsReadOnly = old != null,
            IsSpellCheckEnabled = false
        };
        body.Children.Add(id);
        var length = new TextBox
        {
            Name = "ShortBound",
            Header = T("Legnagyobb hossz", "Maximum length"),
            Text = part ?? "30",
            IsSpellCheckEnabled = false
        };
        var element = new ComboBox
        {
            Name = "FileElement",
            Header = T("Fájlelem típusa", "File element type"),
            HorizontalAlignment = HorizontalAlignment.Stretch
        };
        if (file)
        {
            string[] scalar = hu
                ? ["Egész", "Valós", "Karakter", "Logikai", "Sztring", "Egészhalmaz", "Karakterhalmaz"]
                : ["Integer", "Float", "Character", "Logical", "String", "Integer set", "Character set"];
            var options = scalar.ToList();
            var excluded = new HashSet<string> { "Textfile", "TextFile", "Text file", "Szövegfájl" };
            foreach (var entry in snapshot.Types)
            {
                if (old != null && entry.Row >= old.Row) break;
                if (IsTypedFileType(entry.Detail) || excluded.Contains(entry.Detail)) excluded.Add(entry.Id);
                else options.Add(entry.Id);
            }
            if (part != null && !options.Contains(part)) options.Add(part);
            element.ItemsSource = options;
            element.SelectedIndex = part == null ? 0 : options.IndexOf(part);
            body.Children.Add(element);
        }
        else
        {
            body.Children.Add(length);
            if (snapshot.Constants.Count != 0)
            {
                var menu = new MenuFlyout();
                foreach (var constant in snapshot.Constants)
                {
                    var option = new MenuFlyoutItem { Text = constant.Id + " = " + constant.Detail };
                    option.Click += (_, _) => length.Text = constant.Id;
                    menu.Items.Add(option);
                }
                body.Children.Add(new DropDownButton { Content = T("Konstans kiválasztása", "Choose constant"), Flyout = menu });
            }
            body.Children.Add(new TextBlock
            {
                Text = T("Adj meg pozitív egészet vagy egész konstansnevet.",
                "Enter a positive integer or integer constant name."),
                TextWrapping = TextWrapping.Wrap,
                FontSize = 13
            });
        }
        var preview = new TextBlock();
        var error = FormNotice();
        body.Children.Add(CodeBlock(preview));
        body.Children.Add(error);
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Content = body,
            Title = file ? T("Típusos fájl", "Typed file") : T("Rövid sztring", "Short string"),
            PrimaryButtonText = old == null ? T("Hozzáadás", "Add") : T("Alkalmaz", "Apply"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        string Detail()
        {
            string target = file ? element.SelectedItem?.ToString() ?? "" : length.Text.Trim();
            if (target == part && old != null) return old.Detail;
            return file ? target + (hu ? " elemű típusos fájl" : " element typed file")
                : (hu ? "Sztring" : "String") + "[" + target + "]";
        }
        void Update()
        {
            string bound = length.Text.Trim();
            bool positive = Regex.IsMatch(bound, @"^\+?[0-9]+$") && int.TryParse(bound, out int n) && n > 0;
            dialog.IsPrimaryButtonEnabled = Outline.Identifier(id.Text.Trim()) &&
                (file ? element.SelectedIndex >= 0 : positive || snapshot.Constants.Any(c => c.Id == bound));
            preview.Text = id.Text.Trim() + " " + Detail();
            error.IsOpen = false;
        }
        id.TextChanged += (_, _) => Update();
        length.TextChanged += (_, _) => Update();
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
        dialog.Opened += (_, _) =>
        {
            Control first = old == null ? id : file ? element : length;
            first.Focus(FocusState.Programmatic);
            opened?.Invoke(dialog);
        };
        await dialog.ShowAsync();
    }

    async Task TestSpecialType(Action<bool, string> check)
    {
        current.Section = (int)Outline.Section.Constants;
        RefreshStructure();
        Commit(outline, null, new Outline.Entry(-1, "LIMIT", "8"));
        current.Section = (int)Outline.Section.Types;
        RefreshStructure();
        async Task Edit(bool file, Outline.Entry? old)
        {
            ContentDialog? modal = null;
            var task = SpecialType(file, old, d => modal = d);
            try
            {
                for (int i = 0; i < 100 && modal == null; i++) await Task.Delay(30);
                if (modal == null) throw new Exception("Special type dialog missing");
                var id = Descendants<TextBox>(modal).First(b => b.Name == "SpecialId");
                if (old == null) id.Text = file ? "ARCHIVE" : "LABEL";
                else check(id.IsReadOnly && id.Text == old.Id, "special edit keeps identifier");
                if (file)
                {
                    var choice = Descendants<ComboBox>(modal).First(b => b.Name == "FileElement");
                    if (old != null)
                    {
                        check(choice.SelectedItem?.ToString() == T("Egész", "Integer"), "typed file prefill");
                        choice.SelectedItem = "LABEL";
                    }
                }
                else
                {
                    var bound = Descendants<TextBox>(modal).First(b => b.Name == "ShortBound");
                    if (old == null)
                    {
                        bound.Text = "0";
                        await Task.Delay(120);
                        check(!modal.IsPrimaryButtonEnabled, "invalid length rejected");
                        bound.Text = "5";
                    }
                    else
                    {
                        check(bound.Text == "5", "short string prefill");
                        bound.Text = "LIMIT";
                    }
                }
                for (int i = 0; i < 60 && !modal.IsPrimaryButtonEnabled; i++) await Task.Delay(25);
                var button = Descendants<Button>(modal).First(b => b.Name == "PrimaryButton");
                ((IInvokeProvider)new ButtonAutomationPeer(button).GetPattern(PatternInterface.Invoke)).Invoke();
                await task.WaitAsync(TimeSpan.FromSeconds(6));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }
        await Edit(false, null);
        await Edit(false, outline.Types.Single());
        check(outline.Types.Single().Detail == T("Sztring[LIMIT]", "String[LIMIT]"), "short string constant");
        await Edit(true, null);
        await Edit(true, outline.Types.Last());
        check(outline.Types.Last().Detail == T("LABEL elemű típusos fájl", "LABEL element typed file"), "named typed file");
        current.Section = (int)Outline.Section.Variables;
        RefreshStructure();
        Commit(outline, null, new Outline.Entry(-1, "F", "ARCHIVE", "Data", "M"));
        Commit(outline, null, new Outline.Entry(-1, "S", "LABEL", "Label", "M"));
        int start = outline.Starts[outline.Scopes[0].Code];
        Editor.Select(start, Editor.Text.Length - start);
        string open = T("NYIT", "OPEN"), close = T("ZAR", "CLOSE"), write = T("Ki", "Write");
        Editor.SelectedText = $"S <- \"HELLO\"\r{open}(F, \"labels.bin\", \"O\")\r{write} F: S\r{close}(F)\r"
            + $"S <- \"\"\r{open}(F, \"labels.bin\", \"I\")\r{T("Be", "Read")} F: S\r{close}(F)\r{write}: S\r";
        await Run();
        check(Output.Text.Trim() == "HELLO", "typed file round trip");
    }
}
