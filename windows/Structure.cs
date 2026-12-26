using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using static PszKod.Outline;

namespace PszKod;

public sealed partial class MainWindow
{
    Outline outline = new("");
    bool rebuilding;
    readonly List<Button> categories = [];
    Document? listedDocument;
    int listedScope = -1;
    Section? listedCategory;
    string listedLocale = "";
    string[] routineNames = [];
    Section Category => (Section)current.Section;
    Entry? Selected => (Entries.SelectedItem as ListViewItem)?.Tag as Entry;
    void Pane(bool debug)
    {
        bool switchingPane = debug != (DebugPane.Visibility == Visibility.Visible);
        Grid.SetColumn(PaneLine, debug ? 1 : 0);
        MarkActive(StructureMode, !debug);
        MarkActive(DebugMode, debug);
        StructurePane.Visibility = debug ? Visibility.Collapsed : Visibility.Visible;
        DebugPane.Visibility = debug ? Visibility.Visible : Visibility.Collapsed;
        if (switchingPane) SideScroll.ChangeView(null, 0, null, true);
    }

    void MarkActive(Button button, bool active)
    {
        AutomationProperties.SetItemStatus(button, active ? T("Kijelölve", "Selected") : "");
        button.FontWeight = active ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal;
    }

    void SetupStructure()
    {
        Localize(() =>
        {
            StructureMode.Content = T("Szerkezet", "Structure");
            DebugMode.Content = DebugLabel.Text;
        });
        DebugLabel.Visibility = Visibility.Collapsed;
        StructureMode.Click += (_, _) => Pane(false);
        DebugMode.Click += (_, _) => Pane(true);
        Pane(false);
        GenericType.Click += async (_, _) => await Guard(() => Form(null));
        SetupDesigners();
        foreach (var label in new Func<string>[] { () => T("Változók", "Variables"), () => T("Konstansok", "Constants"), () => T("Típusok", "Types") })
        {
            int index = categories.Count;
            var button = new Button
            {
                Style = StructureMode.Style,
                Padding = new Thickness(2, 6, 2, 6),
                FontSize = 13,
                HorizontalAlignment = HorizontalAlignment.Stretch
            };
            Localize(() => button.Content = label());
            button.Click += (_, _) => { current.Section = index; RefreshStructure(); };
            Grid.SetColumn(button, index); Kinds.Children.Add(button); categories.Add(button);
        }
        Routine.SelectionChanged += (_, _) =>
        {
            if (rebuilding || Routine.SelectedItem?.Tag is not int scope || scope == current.Scope) return;
            if (phase != "idle") { RefreshStructure(); return; }
            current.Scope = scope;
            current.Section = 0;
            RefreshStructure();
            GoToCode();
        };

        void Label(Control c, string text)
        {
            AutomationProperties.SetName(c, text);
            ToolTipService.SetToolTip(c, text);
        }
        Localize(() =>
        {
            NewRoutine.Content = Caption("\uE710", T("Új alprogram", "New routine"));
            RoutineTools.Content = T("Műveletek", "Actions");
            NewArray.Text = T("Tömb", "Array");
            NewRecord.Text = T("Rekord", "Record");
            NewShort.Text = T("Rövid sztring", "Short string");
            NewTyped.Text = T("Típusos fájl", "Typed file");
            GenericType.Text = T("Egyéb típus", "Other type");
            TypeTools.Content = Caption("\uE710", T("Új típus", "New type"));
            Label(Routine, T("Programrész", "Scope"));
            Label(DeleteEntry, T("Kijelölt sor törlése", "Delete selected row"));
            EditEntry.Content = Glyph("\uE70F");
            Label(EditEntry, T("Szerkesztés", "Edit"));
        });
        Entries.SelectionChanged += (_, _) =>
        {
            if (rebuilding) return;
            UpdateEntryActions();
        };
        Entries.KeyDown += async (_, e) =>
        {
            if (e.Key != VirtualKey.Enter || !EditEntry.IsEnabled) return;
            e.Handled = true;
            await Guard(EditSelected);
        };
        AddEntry.Click += async (_, _) => await Guard(() => Form(null));
        EditEntry.Click += async (_, _) => await Guard(EditSelected);
        DeleteEntry.Click += async (_, _) => await Guard(DeleteDeclaration);
    }

    void GoToCode()
    {
        RefreshStructure();
        if (outline.Scopes.Count == 0) return;
        Editor.Focus(FocusState.Programmatic);
        Editor.Select(outline.Starts[outline.Scopes[current.Scope].Code], 0);
    }

    // Columns are shared by the heading and list rows. Use the normal theme
    // foreground for names, reserving accent colour for the active tab.
    void SetColumns(Grid row)
    {
        row.ColumnSpacing = 6;
        row.ColumnDefinitions.Clear();
        int[] widths = Category == Section.Variables ? [30, 24, 30, 16] : [34, 66];
        foreach (int width in widths)
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(width, GridUnitType.Star) });
    }

    static void AddCell(Grid row, int index, string value, bool heading = false)
    {
        var cell = new TextBlock
        {
            Text = value,
            FontSize = heading ? 12 : 13,
            VerticalAlignment = VerticalAlignment.Center,
            TextWrapping = TextWrapping.Wrap,
            FontWeight = heading ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal
        };
        if (!heading && index == 0) cell.FontFamily = new FontFamily("Cascadia Mono, Consolas");
        Grid.SetColumn(cell, index);
        if (!heading && value.Length > 0) ToolTipService.SetToolTip(cell, value);
        row.Children.Add(cell);
    }

    void UpdateColumns()
    {
        ColumnLabels.Children.Clear();
        SetColumns(ColumnLabels);
        AddCell(ColumnLabels, 0, T("Azonosító", "Identifier"), true);
        AddCell(ColumnLabels, 1, Category switch
        {
            Section.Constants => T("Érték", "Value"),
            Section.Types => T("Meghatározás", "Definition"),
            _ => T("Típus", "Type")
        }, true);
        if (Category == Section.Variables)
        {
            AddCell(ColumnLabels, 2, T("Leírás", "Description"), true);
            AddCell(ColumnLabels, 3, T("Jelleg", "Role"), true);
        }
    }

    Grid DeclarationRow(Entry entry)
    {
        var row = new Grid { Margin = new Thickness(10, 6, 10, 6) };
        SetColumns(row);
        AddCell(row, 0, entry.Id);
        if (Category == Section.Types && entry.Detail.Contains('\r'))
        {
            var block = CodeBlock(new TextBlock { Text = entry.Detail.ReplaceLineEndings("\n") }, selectable: false);
            Grid.SetColumn(block, 1);
            row.Children.Add(block);
        }
        else AddCell(row, 1, entry.Detail);
        if (Category == Section.Variables)
        {
            AddCell(row, 2, entry.Description);
            AddCell(row, 3, entry.Role);
            ToolTipService.SetToolTip((FrameworkElement)row.Children[3], RoleName(entry.Role));
        }
        return row;
    }

    ListViewItem NewDeclarationRow(Entry entry)
    {
        var item = new ListViewItem
        {
            Content = DeclarationRow(entry),
            Tag = entry,
            Padding = new Thickness(0),
            Margin = new Thickness(0),
            MinHeight = 36,
            HorizontalContentAlignment = HorizontalAlignment.Stretch
        };
        item.DoubleTapped += async (_, _) =>
        {
            if (ReferenceEquals(item, Entries.SelectedItem) && EditEntry.IsEnabled) await Guard(EditSelected);
        };
        return item;
    }

    // Called by navigation from references, diagnostics and go-to-definition.
    // The full-file offsets never become a selection in the body editor.
    bool SelectDeclaration(int offset)
    {
        if (rebuilding || offset < 0) return false;
        if (Editor.Text != outline.Source) RefreshStructure();
        if (outline.Scopes.Count == 0) return false;
        int line = Array.BinarySearch(outline.Starts, offset);
        if (line < 0) line = ~line - 1;
        int scope = outline.Scopes.FindLastIndex(s => s.Header <= line);
        foreach (var kind in new[] { Section.Variables, Section.Constants, Section.Types })
        {
            if (kind == Section.Variables && scope < 0) continue;
            var rows = outline.Rows(kind, Math.Max(scope, 0));
            int index = rows.FindIndex(e => line >= e.Row && offset <= outline.Starts[e.Row] + outline.Length(e));
            if (index < 0) continue;
            if (kind == Section.Variables && scope != Editor.ActiveScope)
                Editor.Select(outline.Starts[outline.Scopes[scope].Code], 0);
            if (kind == Section.Variables) current.Scope = scope;
            current.Section = (int)kind;
            Pane(false);
            RefreshStructure();
            if (!SideVisible) SetSideVisible(true);
            Entries.SelectedIndex = index;
            Entries.ScrollIntoView(Entries.SelectedItem);
            Entries.Focus(FocusState.Programmatic);
            return true;
        }
        return false;
    }

    void RefreshStructure()
    {
        if (rebuilding) return;
        rebuilding = true;
        try
        {
            string source = Editor.Text;
            if (outline.Source != source) outline = Editor.Model;
            UpdateInputTab();
            var scopes = outline.Scopes;
            current.Scope = Math.Clamp(current.Scope, 0, Math.Max(0, scopes.Count - 1));
            var names = scopes.Select((s, i) => i == 0 ? T("Főprogram", "Main program") : s.Label).ToArray();
            if (!names.SequenceEqual(routineNames))
            {
                routineNames = names;
                while (Routine.Items.Count > names.Length) Routine.Items.RemoveAt(Routine.Items.Count - 1);
                for (int n = 0; n < names.Length; n++)
                {
                    if (n == Routine.Items.Count) Routine.Items.Add(new SelectorBarItem { Tag = n });
                    var item = Routine.Items[n];
                    item.Text = names[n].Split('(')[0].Trim();
                    ToolTipService.SetToolTip(item, names[n]);
                    AutomationProperties.SetName(item, names[n]);
                }
            }
            int routine = scopes.Count == 0 ? -1 : current.Scope;
            var active = routine < 0 ? null : Routine.Items[routine];
            if (Routine.SelectedItem != active) Routine.SelectedItem = active;
            ShowCaption();
            Routine.IsEnabled = scopes.Count > 0;
            bool changed = listedCategory != Category || listedLocale != lang;
            if (changed)
            {
                UpdateColumns();
                Grid.SetColumn(CategoryLine, current.Section);
                for (int i = 0; i < categories.Count; i++) MarkActive(categories[i], i == current.Section);
                AddEntry.Content = Caption("\uE710", Category == Section.Variables ? T("Új változó", "New variable") : T("Új konstans", "New constant"));
                AddEntry.Visibility = Category == Section.Types ? Visibility.Collapsed : Visibility.Visible;
            }
            // Preserve item containers and selection on every ordinary keystroke.
            // Offsets can move even if all displayed fields are unchanged.
            string? previous = listedDocument == current && listedScope == current.Scope && listedCategory == Category ? Selected?.Id : null;
            List<Entry> rows = scopes.Count == 0 ? [] : outline.Rows(Category, current.Scope);
            int selected = -1;
            for (int i = 0; i < rows.Count; i++)
            {
                var entry = rows[i];
                if (i == Entries.Items.Count) Entries.Items.Add(NewDeclarationRow(entry));
                else
                {
                    var item = (ListViewItem)Entries.Items[i];
                    var old = (Entry)item.Tag;
                    if (changed || old.Id != entry.Id || old.Detail != entry.Detail || old.Description != entry.Description || old.Role != entry.Role)
                        item.Content = DeclarationRow(entry);
                    if (old != entry) item.Tag = entry;
                }
                if (entry.Id == previous) selected = i;
            }
            while (Entries.Items.Count > rows.Count) Entries.Items.RemoveAt(Entries.Items.Count - 1);
            if (Entries.SelectedIndex != selected) Entries.SelectedIndex = selected;
            listedScope = current.Scope; listedCategory = Category; listedDocument = current; listedLocale = lang;
            UpdateEntryActions();
        }
        finally { rebuilding = false; }
    }

    void UpdateEntryActions()
    {
        UpdateDesigners();
        RoutineTools.Visibility = current.Scope > 0 ? Visibility.Visible : Visibility.Collapsed;
        bool idle = uiPhase == "idle";
        TypeTools.IsEnabled = AddEntry.IsEnabled = idle && outline.Scopes.Count != 0;
        EditEntry.IsEnabled = DeleteEntry.IsEnabled = idle && Selected is { Protected: false };
        Entries.Visibility = Entries.Items.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        DeclarationHeading.Visibility = DeleteEntry.Visibility = EditEntry.Visibility = Entries.Visibility;
        string hint = outline.Scopes.Count == 0 ? T("Nem olvasható a deklarációs tábla.", "Cannot read the declarations table.")
            : Selected?.Protected == true ? T("A sor megjegyzést tartalmaz. Módosítsd a teljes fájl nézetében.", "Edit this commented row in the full file view.")
            : Entries.Items.Count > 0 ? "" : Category switch
            {
                Section.Variables => T("Nincsenek változók ebben a programrészben.", "No variables in this scope."),
                Section.Constants => T("Nincsenek konstansok.", "No constants declared."),
                _ => T("Nincsenek saját típusok.", "No custom types.")
            };
        OutlineHint.Visibility = hint.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        if (OutlineHint.Text != hint) OutlineHint.Text = hint;
    }

    void Commit(Outline snapshot, Entry? old, Entry? value)
    {
        if (phase != "idle" || Editor.Text != snapshot.Source || outline != snapshot)
            throw new InvalidOperationException(T("A forrás megváltozott. Nyisd meg újra a sort.", "Source changed. Reopen this entry."));
        var (start, count, insert) = snapshot.Edit(Category, current.Scope, old, value, lang == "hu");
        legacy.GetBytes(insert);
        Editor.ReplaceRange(start, count, insert);
        RefreshStructure();
        if (value != null)
            foreach (ListViewItem item in Entries.Items)
                if (((Entry)item.Tag).Id == value.Id) { Entries.SelectedItem = item; Entries.ScrollIntoView(item); break; }
    }

    async Task DeleteDeclaration()
    {
        if (Selected is not { } entry) return;
        if (phase != "idle") return;
        var snapshot = outline;
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Title = T("Deklaráció törlése", "Delete declaration"),
            Content = T($"Törlöd a(z) {entry.Id} sort? A hivatkozásai megmaradnak.", $"Delete {entry.Id}? References will remain."),
            PrimaryButtonText = T("Törlés", "Delete"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        if (await ShowDialog(dialog) == ContentDialogResult.Primary) Commit(snapshot, entry, null);
    }
}
