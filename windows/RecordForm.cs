using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Media;
using System.Text.RegularExpressions;

namespace PszKod;

public sealed partial class MainWindow
{
    // Match the source forms Record X Integer, Y Float, Record(...), Rekord;
    // and indented continuation lines. A matrix dimension contains a comma too.
    static IEnumerable<(string Id, string Type)> RecordFields(string detail)
    {
        var lines = detail.ReplaceLineEndings("\r").Split('\r');
        string head = lines[0][6..].Trim();
        if (head.StartsWith(';')) head = head[1..].Trim();
        if (head.StartsWith('(') && head.EndsWith(')')) head = head[1..^1];
        lines[0] = head;
        foreach (var line in lines)
        {
            if (string.IsNullOrWhiteSpace(line)) continue;
            int start = 0;
            bool bounds = false;
            for (int i = 0; i <= line.Length; i++)
            {
                if (i < line.Length)
                {
                    if (line[i] == '[') bounds = true;
                    if (line[i] == ']') bounds = false;
                    if (bounds || line[i] is not (',' or ';')) continue;
                }
                var item = Regex.Match(line[start..i].Trim(), @"^(\p{L}[\p{L}\p{N}_]*)\s+(.+)$");
                if (!item.Success || bounds) throw new FormatException(line);
                yield return (item.Groups[1].Value, item.Groups[2].Value.Trim());
                start = i + 1;
            }
        }
    }

    async Task RecordForm(Outline.Entry? old, Action<ContentDialog>? opened = null)
    {
        if (phase != "idle" || Category != Outline.Section.Types || outline.Scopes.Count == 0) return;
        if (Editor.Text != outline.Source)
        {
            RefreshStructure();
            if (old != null) { Notify(T("Válaszd ki újra a rekordot.", "Reselect the record.")); return; }
        }
        var snapshot = outline;
        bool hu = snapshot.Hungarian;
        string keyword = old == null ? (hu ? "Rekord" : "Record") : old.Detail[..6];
        string[] basic = hu ? ["Egész", "Valós", "Sztring", "Karakter", "Logikai", "Egészhalmaz", "Karakterhalmaz"]
                         : ["Integer", "Float", "String", "Character", "Logical", "Integer set", "Character set"];
        var choices = basic.Concat(snapshot.Types
            .Where(t => (old == null || t.Row < old.Row) && !Regex.IsMatch(t.Detail, @"(?:[Ff]ile|fájl)(?:\s|$)"))
            .Select(t => t.Id)).Distinct().ToArray();
        var body = new StackPanel { Spacing = 10, MinWidth = 355 };
        var id = new TextBox
        {
            Header = T("Rekord neve", "Record name"),
            Text = old?.Id ?? "",
            IsReadOnly = old != null,
            PlaceholderText = "POINT",
            IsSpellCheckEnabled = false,
            Tag = "record-id"
        };
        var rows = new StackPanel { Spacing = 6 };
        var add = new Button { Content = Caption("\uE710", T("Mező", "Field")), Tag = "record-add", HorizontalAlignment = HorizontalAlignment.Stretch };
        var preview = new TextBlock();
        var error = FormNotice();
        body.Children.Add(id);
        if (old != null) body.Children.Add(new TextBlock
        {
            TextWrapping = TextWrapping.Wrap,
            FontSize = 12,
            Text = T("Mező átnevezésekor az alkalmazás előtt áttekintheted a hivatkozásokat.",
                "Renaming a field shows a preview of references before applying changes.")
        });
        body.Children.Add(new TextBlock { Text = T("Mezőnév és típus", "Field name and type") });
        body.Children.Add(new ScrollViewer { MaxHeight = 205, Content = rows, HorizontalScrollMode = ScrollMode.Disabled });
        body.Children.Add(add);
        body.Children.Add(new ScrollViewer { Content = CodeBlock(preview), MaxHeight = 115 });
        body.Children.Add(error);
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Content = body,
            Title = old == null ? T("Új rekord", "New record") : T("Rekord szerkesztése", "Edit record"),
            PrimaryButtonText = old == null ? T("Hozzáadás", "Add") : T("Alkalmaz", "Apply"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        var fields = new List<(TextBox Name, ComboBox Type)>();
        var originals = new Dictionary<TextBox, (int Index, string Name)>();
        RenamePlan? pending = null;
        string Detail() => keyword + string.Concat(fields.Select(f => $"\r  {f.Name.Text.Trim()} {f.Type.SelectedItem}"));
        bool Renaming() => fields.Any(f => originals.TryGetValue(f.Name, out var item) && item.Name != f.Name.Text.Trim());
        void Update()
        {
            preview.Text = id.Text.Trim() + " " + Detail();
            dialog.IsPrimaryButtonEnabled = fields.Count > 0;
            if (old != null && pending == null)
                dialog.PrimaryButtonText = Renaming() ? T("Előnézet", "Preview") : T("Alkalmaz", "Apply");
            error.IsOpen = false;
        }
        void Add(string name, string type)
        {
            var row = new Grid { ColumnSpacing = 6 };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(2, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(3, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var field = new TextBox { Text = name, PlaceholderText = T("Név", "Name"), Tag = "record-field", IsSpellCheckEnabled = false };
            var picker = new ComboBox
            {
                ItemsSource = choices.Append(type).Distinct().ToArray(),
                HorizontalAlignment = HorizontalAlignment.Stretch,
                Tag = "record-type"
            };
            picker.SelectedItem = type;
            var remove = new Button { Content = new FontIcon { Glyph = "\uE74D", FontSize = 14 }, Tag = "record-remove" };
            AutomationProperties.SetName(field, T("Mezőnév", "Field name"));
            AutomationProperties.SetName(picker, T("Mező típusa", "Field type"));
            AutomationProperties.SetName(remove, T("Mező törlése", "Remove field"));
            ToolTipService.SetToolTip(remove, T("Mező törlése", "Remove field"));
            Grid.SetColumn(picker, 1); Grid.SetColumn(remove, 2);
            row.Children.Add(field); row.Children.Add(picker); row.Children.Add(remove);
            if (name != "") originals[field] = (fields.Count, name);
            fields.Add((field, picker)); rows.Children.Add(row);
            void MoveBy(int direction)
            {
                int from = fields.IndexOf((field, picker)), to = from + direction;
                if (from < 0 || to < 0 || to >= fields.Count) return;
                fields.RemoveAt(from);
                fields.Insert(to, (field, picker));
                rows.Children.Remove(row);
                rows.Children.Insert(to, row);
                Update();
                field.Focus(FocusState.Programmatic);
            }
            void Arrow(string glyph, string label, int direction)
            {
                var move = new Button
                {
                    Content = new FontIcon { Glyph = glyph, FontSize = 12 },
                    Padding = new Thickness(6),
                    Tag = direction < 0 ? "record-up" : "record-down"
                };
                AutomationProperties.SetName(move, label);
                ToolTipService.SetToolTip(move, label);
                Grid.SetColumn(move, row.ColumnDefinitions.Count);
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                row.Children.Add(move);
                move.Click += (_, _) => MoveBy(direction);
            }
            Arrow("\uE74A", T("Feljebb", "Move up"), -1);
            Arrow("\uE74B", T("Lejjebb", "Move down"), 1);
            field.TextChanged += (_, _) => Update();
            picker.SelectionChanged += (_, _) => Update();
            remove.Click += (_, _) => { rows.Children.Remove(row); fields.Remove((field, picker)); Update(); };
            Update();
        }
        id.TextChanged += (_, _) => Update();
        add.Click += (_, _) => { Add("", basic[0]); fields[^1].Name.Focus(FocusState.Programmatic); };
        if (old != null)
        {
            try { foreach (var item in RecordFields(old.Detail)) Add(item.Id, item.Type); }
            catch (FormatException) { Notify(T("Ellenőrizd a rekord mezőit a forrásban.", "Check the record fields in the source.")); return; }
        }
        if (fields.Count == 0) Add("", basic[0]);
        dialog.Opened += (_, _) =>
        {
            (old == null ? id : fields[0].Name).Focus(FocusState.Programmatic);
            opened?.Invoke(dialog);
        };
        dialog.SecondaryButtonClick += (_, e) =>
        {
            e.Cancel = true;
            pending = null;
            dialog.Content = body;
            dialog.Title = T("Rekord szerkesztése", "Edit record");
            Update();
            dialog.SecondaryButtonText = "";
        };
        dialog.PrimaryButtonClick += async (_, e) =>
        {
            var deferral = e.GetDeferral();
            try
            {
                if (pending != null)
                {
                    ApplyRename(pending, snapshot.Starts[old!.Row]);
                    return;
                }
                var names = new HashSet<string>();
                foreach (var field in fields)
                {
                    string name = field.Name.Text.Trim();
                    if (!Outline.Identifier(name) || !names.Add(name) || field.Type.SelectedItem == null)
                    {
                        field.Name.Focus(FocusState.Programmatic);
                        throw new FormatException(T("Minden mezőhöz külön érvényes nevet és típust adj meg.",
                            "Each field needs a unique valid name and a type."));
                    }
                }
                var value = new Outline.Entry(-1, id.Text.Trim(), Detail());
                await CheckType(snapshot, old, value);
                if (value.Id != id.Text.Trim() || value.Detail != Detail()) e.Cancel = true;
                else if (old != null && Renaming())
                {
                    e.Cancel = true;
                    var mapping = fields.Select(f => (originals.TryGetValue(f.Name, out var item) ? item.Index : -1, f.Name.Text.Trim())).ToArray();
                    var plan = await RecordRename(snapshot, old, value, mapping);
                    if (value.Detail != Detail() || Editor.Text != snapshot.Source) return;
                    pending = plan;
                    dialog.Content = Review(plan);
                    dialog.Title = T("Átnevezés előnézete", "Rename preview") + ", " + old.Id;
                    dialog.SecondaryButtonText = T("Vissza", "Back");
                    dialog.PrimaryButtonText = T("Átnevezés", "Rename");
                }
                else Commit(snapshot, old, value);
            }
            catch (Exception ex)
            {
                e.Cancel = true; ShowNotice(error, ex.Message);
            }
            finally { deferral.Complete(); }
        };
        await ShowDialog(dialog);
    }

    async Task TestRecordForm(Action<bool, string> check)
    {
        static void Press(Button b) => ((IInvokeProvider)new ButtonAutomationPeer(b).GetPattern(PatternInterface.Invoke)).Invoke();
        async Task Exercise(Outline.Entry? old)
        {
            ContentDialog? modal = null;
            var task = RecordForm(old, d => modal = d);
            try
            {
                for (int i = 0; i < 80 && modal == null; i++) await Task.Delay(30);
                var dialog = modal ?? throw new Exception("No record form");
                Button primary = Descendants<Button>(dialog).First(b => b.Name == "PrimaryButton");
                TextBox[] Fields() => Descendants<TextBox>(dialog).Where(b => b.Tag as string == "record-field").ToArray();
                if (old == null)
                {
                    Descendants<TextBox>(dialog).First(b => b.Tag as string == "record-id").Text = "POINT";
                    Fields()[0].Text = "X";
                    Press(Descendants<Button>(dialog).First(b => b.Tag as string == "record-add"));
                    for (int i = 0; i < 60 && Fields().Length < 2; i++) await Task.Delay(25);
                    check(Fields().Length == 2, "record add field");
                    Fields()[1].Text = "X";
                    Press(primary);
                    await Task.Delay(200);
                    check(!task.IsCompleted && outline.Types.Count == 0, "record duplicate rejected");
                    Fields()[1].Text = "Y";
                }
                else
                {
                    check(Fields().Length == 2 && Fields()[1].Text == "Y", "record reopen");
                    Fields()[1].Text = "Z";
                    Press(Descendants<Button>(dialog).Last(b => b.Tag as string == "record-up"));
                    for (int i = 0; i < 60 && Fields().FirstOrDefault()?.Text != "Z"; i++) await Task.Delay(25);
                    check(Fields().FirstOrDefault()?.Text == "Z", "record reorder");
                }
                if (old != null && Args.Contains("--capture")) await Capture("record", dialog);
                await Task.Delay(120);
                Press(primary);
                if (old != null)
                {
                    for (int i = 0; i < 100 && string.IsNullOrEmpty(dialog.SecondaryButtonText); i++) await Task.Delay(30);
                    await Task.Delay(100);
                    Press(primary);
                }
                await task.WaitAsync(TimeSpan.FromSeconds(4));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }
        check(RecordFields("Record(A Integer[2,3], B Float)").Count() == 2, "matrix field delimiter");
        await Exercise(null);
        check(outline.Types.Single().Detail.Split('\r').Length == 3, "multiline record");
        await Exercise(outline.Types.Single());
        check(!Editor.Text.Contains("\r  Y ") && Editor.Text.Contains("\r  Z "), "record edit");
        current.Section = (int)Outline.Section.Variables;
        RefreshStructure();
        Commit(outline, null, new Outline.Entry(-1, "P", "POINT", "Point", "M"));
        int code = outline.Starts[outline.Scopes[0].Code];
        Editor.Select(code, Editor.Text.Length - code);
        Editor.SelectedText = "P.X <- 4\rP.Z <- 5\r" + T("Ki: P.X + P.Z", "Write: P.X + P.Z") + "\r";
        await Run();
        check(Output.Text.Trim() == "9", "record execution");
    }
}
