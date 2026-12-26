using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using System.Text.RegularExpressions;
using static PszKod.Outline;

namespace PszKod;

public sealed partial class MainWindow
{
    // Do not infer formal parameters from I/O flags. Only the signature establishes
    // membership and order. The table is kept in place, including local variables.
    async Task RoutineForm(int index, Action<ContentDialog>? opened = null)
    {
        if (phase != "idle") return;
        if (Editor.Text != outline.Source) RefreshStructure();
        var src = outline;
        var owner = current;
        bool create = index == -1;
        if (src.Scopes.Count == 0 || (!create && (index <= 0 || index >= src.Scopes.Count))) return;
        var scope = create ? null : src.Scopes[index];
        bool hu = scope == null ? src.Hungarian : src.Lines[scope.Header].StartsWith("Funkció");
        var declarations = scope?.Entries ?? [];
        int end = scope == null ? 0 : index + 1 < src.Scopes.Count ? src.Scopes[index + 1].Header : src.Lines.Length;
        const string pattern = @"^(\p{L}\w*)\s*\(([^()]*)\)\s*$";
        string name = "", body = "", result = "";
        var args = new List<Entry>();
        if (scope != null)
        {
            var head = Regex.Match(src.Lines[scope.Code], pattern);
            if (!head.Success) throw new FormatException(T("A fejlécet a forrásban szerkeszd.", "Edit this signature in the source."));
            name = head.Groups[1].Value;
            if (head.Groups[2].Value.Trim() != "")
            {
                foreach (string word in head.Groups[2].Value.Split(','))
                {
                    var entry = declarations.FirstOrDefault(e => e.Id == word.Trim());
                    if (entry == null || args.Contains(entry)) throw new FormatException(T("Hibás paraméterlista.", "Invalid parameters."));
                    args.Add(entry);
                }
            }
            // Keep trailing comments and the next routine outside the replacement.
            var mask = Regex.Replace(src.Source, "\"[^\"\\r]*\"|'[^'\\r]*'|/\\*[\\s\\S]*?(?:\\*/|\\z)",
                m => m.Value.StartsWith("/*") ? Regex.Replace(m.Value, @"[^\r]", " ") : m.Value).Split('\r');
            while (end > scope.Code + 1 && string.IsNullOrWhiteSpace(mask[end - 1])) end--;
            if (end > scope.Code + 1 && Regex.IsMatch(mask[end - 1], @"^return\s"))
            {
                if (mask[end - 1] != src.Lines[end - 1])
                    throw new FormatException(T("A megjegyzéses return sort a kódban módosítsd.", "Edit this commented return in the source."));
                result = src.Lines[end - 1][6..].Trim();
            }
            body = string.Join("\r", src.Lines[(scope.Code + 1)..(end - (result == "" ? 0 : 1))]);
        }

        string[] scalar = hu ? ["Egész", "Valós", "Karakter", "Logikai", "Sztring", "Egészhalmaz", "Karakterhalmaz", "Szövegfájl"]
                          : ["Integer", "Float", "Character", "Logical", "String", "Integer set", "Character set", "Textfile"];
        var panel = new StackPanel { Spacing = 10, MinWidth = 430 };
        TextBox Input(string title, string text, string tag) => new()
        {
            Header = title,
            Text = text,
            Tag = tag,
            IsSpellCheckEnabled = false,
            IsTextPredictionEnabled = false
        };
        var id = Input(T("Név", "Name"), name, "routine");
        AutomationProperties.SetAutomationId(id, "RoutineName");
        id.IsReadOnly = !create;
        panel.Children.Add(id);
        var mode = new ComboBox
        {
            ItemsSource = new[] { T("Eljárás", "Procedure"), T("Függvény", "Function") },
            SelectedIndex = result == "" ? 0 : 1,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            Tag = "mode"
        };
        panel.Children.Add(mode);
        var preview = new TextBlock();
        panel.Children.Add(CodeBlock(preview));
        var rows = new StackPanel { Spacing = 6 };
        panel.Children.Add(rows);
        var controls = new List<(Entry? Original, TextBox Id, ComboBox Type, ComboBox Role, TextBox Argument)>();
        void Preview() => preview.Text = $"{id.Text.Trim()}({string.Join(", ", controls.Select(c => c.Id.Text.Trim()))})";
        id.TextChanged += (_, _) => Preview();
        void Add(Entry? old)
        {
            var grid = new Grid { ColumnSpacing = 4 };
            foreach (var width in new[] { 1.15, 1.4, 0.0, 0.0, 0.0, 0.0 }) grid.ColumnDefinitions.Add(new ColumnDefinition
            {
                Width = width == 0 ? GridLength.Auto : new GridLength(width, GridUnitType.Star)
            });
            var param = new TextBox
            {
                Text = old?.Id ?? "",
                IsReadOnly = old?.Protected == true,
                PlaceholderText = T("Név", "Name"),
                Tag = "parameter",
                IsSpellCheckEnabled = false,
                IsTextPredictionEnabled = false
            };
            ComboBox Choice(IEnumerable<string> options, string initial, string title)
            {
                var box = new ComboBox
                {
                    ItemsSource = options.Append(initial).Distinct().ToArray(),
                    HorizontalAlignment = HorizontalAlignment.Stretch,
                    SelectedItem = initial,
                    MinWidth = 68
                };
                AutomationProperties.SetName(box, title); ToolTipService.SetToolTip(box, title);
                return box;
            }
            var type = Choice(scalar.Concat(src.Types.Select(t => t.Id)), old?.Detail ?? scalar[0], T("Típus", "Type"));
            var role = new ComboBox { Width = 124 };
            AutomationProperties.SetName(role, T("Jelleg", "Role"));
            var initial = old?.Role ?? "I";
            foreach (var key in new[] { "I", "O", "I,O", initial }.Distinct())
                role.Items.Add(new ComboBoxItem { Tag = key, Content = key == "I,O" ? T("Be és ki", "In and out") : RoleName(key) });
            role.SelectedItem = role.Items.Cast<ComboBoxItem>().First(item => (string)item.Tag == initial);
            ToolTipService.SetToolTip(role, T("A bemenet érték szerint, a többi paraméter és a fájlok referencia szerint adódnak át.",
                "Inputs pass by value. Other parameters and files pass by reference."));
            var remove = new Button { Content = Glyph("\uE74D"), Padding = new Thickness(10, 4, 10, 4), MinWidth = 32 };
            string removeLabel = T("Kivétel a paraméterlistából", "Remove from parameters");
            AutomationProperties.SetName(remove, removeLabel); ToolTipService.SetToolTip(remove, removeLabel + T(". Helyi változó marad.", ". Kept as a local variable."));
            type.IsEnabled = role.IsEnabled = old?.Protected != true;
            var arg = Input(T("Érték a meglévő hívásokban", "Argument for existing calls"), "", "argument");
            arg.PlaceholderText = T("Kifejezés, például 1", "Expression, e.g. 1");
            var row = new StackPanel { Spacing = 4 };
            row.Children.Add(grid);
            if (!create && old == null) row.Children.Add(arg);
            void Move(int delta)
            {
                int from = controls.FindIndex(x => x.Id == param), to = from + delta;
                if (from < 0 || to < 0 || to >= controls.Count) return;
                var field = controls[from];
                controls.RemoveAt(from); controls.Insert(to, field);
                rows.Children.Remove(row); rows.Children.Insert(to, row);
                Preview();
            }
            Button Arrow(int delta)
            {
                var button = new Button
                {
                    Content = new FontIcon { Glyph = delta < 0 ? "\uE74A" : "\uE74B", FontSize = 12 },
                    Padding = new Thickness(6),
                    Tag = delta < 0 ? "param-up" : "param-down"
                };
                string hint = delta < 0 ? T("Feljebb", "Move up") : T("Lejjebb", "Move down");
                AutomationProperties.SetName(button, hint); ToolTipService.SetToolTip(button, hint);
                button.Click += (_, _) => Move(delta);
                return button;
            }
            int column = 0;
            foreach (Control item in new Control[] { param, type, role, Arrow(-1), Arrow(1), remove })
            {
                Grid.SetColumn(item, column++); grid.Children.Add(item);
            }
            rows.Children.Add(row);
            controls.Add((old, param, type, role, arg));
            param.TextChanged += (_, _) => Preview();
            remove.Click += (_, _) => { rows.Children.Remove(row); controls.RemoveAll(e => e.Id == param); Preview(); };
            Preview();
        }
        foreach (var arg in args) Add(arg);
        Preview();
        var add = new Button { Content = Caption("\uE710", T("Paraméter", "Parameter")), Tag = "add", HorizontalAlignment = HorizontalAlignment.Stretch };
        add.Click += (_, _) => Add(null);
        panel.Children.Add(add);
        var code = Input(T("Törzs", "Body"), "", "body");
        code.AcceptsReturn = true; code.Text = body; code.MinHeight = 94; code.MaxHeight = 180;
        code.FontFamily = preview.FontFamily; code.TextWrapping = TextWrapping.NoWrap;
        ScrollViewer.SetHorizontalScrollBarVisibility(code, ScrollBarVisibility.Auto);
        ScrollViewer.SetVerticalScrollBarVisibility(code, ScrollBarVisibility.Auto);
        if (!create) panel.Children.Add(code);
        var expression = Input(T("Visszatérési kifejezés", "Return expression"), result, "return");
        expression.FontFamily = preview.FontFamily;
        if (!create) panel.Children.Add(expression);
        void UpdateKind() => expression.Visibility = mode.SelectedIndex == 1 ? Visibility.Visible : Visibility.Collapsed;
        mode.SelectionChanged += (_, _) => UpdateKind();
        UpdateKind();
        var error = FormNotice();
        panel.Children.Add(error);
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Content = new ScrollViewer { Content = panel, MaxHeight = 520 },
            Title = create ? T("Új alprogram", "New routine") : T("Alprogram szerkesztése", "Edit routine"),
            PrimaryButtonText = create ? T("Létrehozás", "Create") : T("Alkalmaz", "Apply"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        dialog.Opened += (_, _) => opened?.Invoke(dialog);
        var form = (ScrollViewer)dialog.Content;
        string? pending = null;
        dialog.SecondaryButtonClick += (_, e) =>
        {
            e.Cancel = true; pending = null;
            dialog.Content = form;
            dialog.Title = T("Alprogram szerkesztése", "Edit routine");
            dialog.SecondaryButtonText = "";
            dialog.PrimaryButtonText = T("Alkalmaz", "Apply");
        };
        dialog.PrimaryButtonClick += async (_, e) =>
        {
            var deferral = e.GetDeferral();
            try
            {
                if (phase != "idle" || current != owner || Editor.Text != src.Source)
                    throw new InvalidOperationException(T("A forrás megváltozott.", "The source changed."));
                if (pending != null)
                {
                    if (Editor.IsReadOnly) return;
                    Editor.ReplaceRange(0, Editor.Text.Length, pending);
                    current.Scope = index; current.Section = (int)Section.Variables;
                    links = []; if (tab == 2) Tab(2);
                    RefreshStructure();
                    var selected = outline.Scopes[index];
                    Editor.Select(outline.Starts[selected.Code], selected.Label.Length);
                    return;
                }
                string routine = id.Text.Trim();
                if (!Identifier(routine))
                    throw new FormatException(T("Betűvel kezdd a nevet. Csak betűt, számot és aláhúzást használj.",
                        "Start with a letter. Use only letters, digits and underscores."));
                if (src.Scopes.Skip(1).Any(s => s != scope && s.Label.Split('(')[0].Trim() == routine))
                    throw new FormatException(T($"Már van {routine} nevű alprogram.", $"A routine named {routine} already exists."));
                bool function = mode.SelectedIndex == 1;
                string statements = code.Text.ReplaceLineEndings("\r");
                if (!create && !function && string.IsNullOrWhiteSpace(statements) && body.Length > 0)
                    throw new FormatException(T("Az eljárás törzse nem lehet üres.", "A procedure needs a body."));
                if (create && function) expression.Text = "0";
                if (function && string.IsNullOrWhiteSpace(expression.Text))
                    throw new FormatException(T("Adj meg visszatérési kifejezést.", "Enter a return expression."));
                if (statements.Split('\r').Any(s => Regex.IsMatch(s, @"^return(?:\s|$)")))
                    throw new FormatException(T("A return helyett a függvény külön mezőjét használd.", "Use the return field instead of a return statement."));
                var names = new HashSet<string>();
                var extra = new List<string>();
                var lines = scope == null ? new List<string> {
                    hu?"Funkció         Azonosító               Típus                           Jelleg"
                      :"Description     Identifier              Type                            Nature",
                    new string('_',80)
                } : src.Lines[scope.Header..scope.Code].ToList();
                var cols = scope?.Columns ?? [0, 16, 40, 72];
                foreach (var field in controls)
                {
                    string key = field.Id.Text.Trim();
                    if (!Identifier(key) || !names.Add(key) || src.Constants.Any(c => c.Id == key))
                        throw new FormatException(T("Hibás vagy ismételt paraméternév.", "Invalid or duplicate parameter."));
                    var orig = field.Original;
                    if (orig == null && declarations.Any(d => d.Id == key))
                        throw new FormatException(T("Már van ilyen helyi változó.", "A local variable already uses this name."));
                    string type = (string)field.Type.SelectedItem;
                    string role = (string)((ComboBoxItem)field.Role.SelectedItem).Tag;
                    if (orig != null)
                    {
                        if (orig.Id != key || orig.Detail != type || orig.Role != role)
                        {
                            var patch = src.Edit(Section.Variables, index, orig, orig with { Id = key, Detail = type, Role = role }, lang == "hu");
                            lines[orig.Row - scope!.Header] = patch.insert;
                        }
                    }
                    else
                    {
                        if (key.Length > cols[2] - cols[1] || type.Length > cols[3] - cols[2] ||
                           (cols.Length > 4 && role.Length > cols[4] - cols[3]))
                            throw new FormatException(T("A paraméter nem fér a táblázatba.", "Parameter exceeds the table column width."));
                        extra.Add((new string(' ', cols[1]) + key).PadRight(cols[2]) + type.PadRight(cols[3] - cols[2]) + role);
                    }
                }
                int insertion = scope == null ? 2 : (declarations.LastOrDefault()?.Row ?? scope.Separator) - scope.Header + 1;
                lines.InsertRange(insertion, extra);
                if (create) lines.Add("");
                string signature = routine + "(" + string.Join(", ", controls.Select(c => c.Id.Text.Trim())) + ")";
                if (scope != null && args.Select(a => a.Id).SequenceEqual(controls.Select(c => c.Id.Text.Trim())))
                    signature = src.Lines[scope.Code];
                lines.Add(signature);
                int declarationLength = lines.Count;
                if (statements.Length > 0) lines.Add(statements);
                if (function) lines.Add(result != "" && expression.Text.Trim() == result ? src.Lines[end - 1] : "return " + expression.Text.Trim());
                int start = scope == null ? src.Source.Length : src.Starts[scope.Header];
                int stop = scope == null ? start : src.Starts[end - 1] + src.Lines[end - 1].Length;
                string replacement = string.Join("\r", lines);
                if (create) replacement = (src.Source.EndsWith('\r') ? "\r" : "\r\r") + replacement + "\r";
                legacy.GetBytes(replacement);
                string updated = src.Source[..start] + replacement + src.Source[stop..];
                var projected = new Outline(updated);
                int target = create ? src.Scopes.Count : index;
                if (projected.Scopes.Count != src.Scopes.Count + (create ? 1 : 0))
                {
                    if (create && Regex.IsMatch(src.Source, "(?:/\\*(?:(?!\\*/)[\\s\\S])*)\\z"))
                        throw new FormatException(T("Zárd le a nyitott megjegyzést a */ jellel.",
                            "Close the unfinished comment with */."));
                    throw new FormatException(T($"A(z) {routine} alprogram táblája nem különül el az előző alprogramtól.",
                        $"Cannot separate the declaration table of {routine} from the preceding code."));
                }
                if (projected.Scopes[target].Label != signature.Trim())
                    throw new FormatException(T($"A(z) {projected.Scopes[target].Code + 1}. sorban ez a fejléc szükséges: {signature}",
                        $"Expected {signature} on line {projected.Scopes[target].Code + 1}."));
                if (scope != null && (!args.SequenceEqual(controls.Select(c => c.Original)) ||
                    controls.Any(c => c.Original!.Id != c.Id.Text.Trim() || c.Original.Detail != (string)c.Type.SelectedItem ||
                        c.Original.Role != (string)((ComboBoxItem)c.Role.SelectedItem).Tag)))
                {
                    e.Cancel = true;
                    object[] parameters = controls.Select(c => (object)new
                    {
                        index = c.Original == null ? (int?)null : args.IndexOf(c.Original),
                        old = c.Original?.Id,
                        name = c.Id.Text.Trim(),
                        argument = c.Argument.Text.Trim(),
                        row = c.Original?.Row,
                        column = c.Original == null ? 0 : src.Lines[c.Original.Row].IndexOf(c.Original.Id, scope.Columns[1], StringComparison.Ordinal)
                    }).ToArray();
                    form.IsEnabled = false;
                    await server.Sync(src.Source, path);
                    var plan = await server.ChangeSignature(src.Source, name, scope.Header, scope.Code, end,
                        string.Join("\r", lines.Take(declarationLength)), string.Join("\r", lines.Skip(declarationLength)), parameters, extra);
                    if (owner != current || Editor.Text != src.Source || phase != "idle") throw new InvalidOperationException(T("A forrás megváltozott.", "Source changed."));
                    legacy.GetByteCount(plan.Text);
                    var review = SignatureReview(src, scope, end, plan.Text, plan.Calls);
                    pending = plan.Text;
                    dialog.Content = review;
                    dialog.Title = T("Hívások előnézete", "Call preview") + ", " + name;
                    dialog.PrimaryButtonText = T("Alkalmaz", "Apply");
                    dialog.SecondaryButtonText = T("Vissza", "Back");
                    return;
                }
                if (updated != src.Source)
                {
                    Editor.ReplaceRange(start, stop - start, replacement);
                }
                current.Scope = target;
                current.Section = (int)Section.Variables;
                RefreshStructure();
                int header = outline.Starts[outline.Scopes[target].Code];
                if (create)
                {
                    Editor.Select(header + signature.Length + 1 + (function ? 7 : 0), function ? 1 : 0);
                }
                else Editor.Select(header, signature.Length);
            }
            catch (Exception ex)
            {
                e.Cancel = true; ShowNotice(error, ex.Message);
            }
            finally { form.IsEnabled = true; deferral.Complete(); }
        };
        await ShowDialog(dialog);
        if (create && current == owner && outline.Scopes.Count > src.Scopes.Count)
            Editor.Focus(FocusState.Programmatic);
    }

    async Task TestRoutineForm(Action<bool, string> check)
    {
        static void Press(Button b) => ((IInvokeProvider)new ButtonAutomationPeer(b).GetPattern(PatternInterface.Invoke)).Invoke();
        async Task Visit(int index, Func<ContentDialog, Task> fill, bool cancel = false)
        {
            ContentDialog? modal = null;
            var task = RoutineForm(index, d => modal = d);
            try
            {
                for (int i = 0; i < 100 && modal == null; i++) await Task.Delay(30);
                if (modal == null) throw new Exception("Routine dialog missing");
                await fill(modal);
                if (!cancel && index == -1 && Args.Contains("--capture") && outline.Scopes.Count == 1) await Capture("routine", modal);
                Press(Descendants<Button>(modal).First(b => cancel
                    ? b.Name == "CloseButton" && Equals(b.Content, modal.CloseButtonText)
                    : b.Name == "PrimaryButton"));
                await task.WaitAsync(TimeSpan.FromSeconds(5));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }
        static TextBox Box(ContentDialog d, string tag) => Descendants<TextBox>(d).Single(x => x.Tag as string == tag);
        var initialEditor = Editor;
        var initialTab = Routine.Items[0];
        var material = SystemBackdrop;
        string blank = Editor.Text;
        for (int attempt = 0; attempt < 2; attempt++)
        {
            await Visit(-1, d =>
            {
                check(DialogShade(d) != null, "WinUI exposes the routine dialog shade");
                Box(d, "routine").Text = "draft";
                return Task.CompletedTask;
            }, cancel: true);
            check(Editor == initialEditor && Editor.Text == blank && Routine.Items[0] == initialTab &&
                SystemBackdrop == material && !ContentDialogOpen(), "cancel routine keeps editor, tab and backdrop");
        }
        check(NewRoutine.IsEnabled && outline.Scopes.Count == 1, "new project allows routine creation");
        await Visit(-1, d => { Box(d, "routine").Text = "fox"; return Task.CompletedTask; });
        check(Editor.ActiveScope == 1 && outline.Scopes.Count == 2 && outline.Scopes[0].Entries.Count == 0 &&
            Editor.VisibleText.StartsWith("fox()\r"), "empty main followed by fox procedure");
        Editor.SelectedText = T("Ki: 42", "Write: 42");
        RefreshStructure();
        Routine.SelectedItem = Routine.Items[0];
        check(Editor.ActiveScope == 0 && string.IsNullOrWhiteSpace(Editor.VisibleText), "empty main still editable");
        Editor.SelectedText = "fox()";
        await Run();
        check(Output.Text.Trim() == "42", "new project calls first procedure");
        Editor.Text = blank;
        RefreshStructure();
        Editor.Select(outline.Starts[outline.Scopes[0].Code], Editor.Text.Length - outline.Starts[outline.Scopes[0].Code]);
        Editor.SelectedText = T("Ki: TWICE(3)\r", "Write: TWICE(3)\r");
        RefreshStructure();
        string before = Editor.Text;
        await Visit(-1, async d =>
        {
            Box(d, "routine").Text = "TWICE";
            Descendants<ComboBox>(d).Single(c => c.Tag as string == "mode").SelectedIndex = 1;
            Press(Descendants<Button>(d).Single(b => b.Tag as string == "add"));
            for (int i = 0; i < 80 && !Descendants<TextBox>(d).Any(x => x.Tag as string == "parameter"); i++) await Task.Delay(25);
            Box(d, "parameter").Text = "N";
            check(!Descendants<TextBox>(d).Any(x => x.Tag as string is "body" or "return"), "new routine form has no body");
        });
        check(Editor.SelectedText == "0", "function placeholder selected in editor");
        Editor.SelectedText = "N + N";
        RefreshStructure();
        check(outline.Scopes.Count == 2 && outline.Scopes[1].Label == "TWICE(N)", "routine created");
        await Run();
        check(Output.Text.Trim() == "6", "function executed");
        await Visit(1, d => { Box(d, "return").Text = "N + 1"; return Task.CompletedTask; });
        await Run();
        check(Output.Text.Trim() == "4", "function edited");
        Editor.Undo(); Editor.Undo(); Editor.Undo(); RefreshStructure();
        check(Editor.Text == before, "routine undo");
        await Visit(-1, d => { Box(d, "routine").Text = "PING"; return Task.CompletedTask; });
        check(Editor.Text[..Editor.SelectionStart].EndsWith("PING()\r"), "procedure opens on empty body");
        Editor.Undo(); RefreshStructure();
        check(Editor.Text == before, "undo empty procedure");
        Sample(0);
        string previous = Editor.Text;
        foreach (bool function in new[] { false, true })
        {
            await Visit(-1, d =>
            {
                Box(d, "routine").Text = "fox";
                Descendants<ComboBox>(d).Single(c => c.Tag as string == "mode").SelectedIndex = function ? 1 : 0;
                return Task.CompletedTask;
            });
            check(outline.Scopes.Count == 3 && outline.Scopes[2].Label == "fox()" && Editor.ActiveScope == 2,
                function ? "debug sample fox function" : "debug sample fox procedure");
            Editor.SelectedText = function ? "42" : T("Ki: 42", "Write: 42");
            RefreshStructure();
            Routine.SelectedItem = Routine.Items[0];
            Editor.Select(Editor.ViewStart, 0);
            Editor.SelectedText = (function ? T("Ki: ", "Write: ") : "") + "fox()\r";
            await Run();
            check(Output.Text.Trim().ReplaceLineEndings("\n") == "42\n" + T("Összesen 16", "Total 16"), "fox and BONUS executed");
            Editor.Text = previous;
            RefreshStructure();
        }
        await Visit(1, d =>
        {
            check(Box(d, "body").Text.Contains("N <- N + DELTA"), "multiline body loaded");
            Box(d, "body").Text = Box(d, "body").Text.Replace("DELTA <- 5", "DELTA <- 7");
            return Task.CompletedTask;
        });
        check(Editor.Text == previous.Replace("DELTA <- 5", "DELTA <- 7"), "locals and signature preserved");
        await Run();
        check(Output.Text.Trim() == T("Összesen 18", "Total 18"), "procedure reference edited");
    }
}
