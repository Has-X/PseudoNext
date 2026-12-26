using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Controls.Primitives;
using Windows.System;
namespace PszKod;

public sealed partial class MainWindow
{
    Place[] errors = [], links = [];
    readonly List<Button> tabs = new();
    readonly List<Border> marks = new();
    readonly MenuFlyoutItem fullView = new() { Icon = Glyph("\uE8A5") };
    void ViewLabel() => fullView.Text = Editor.FullSource ? T("Vissza a kódhoz", "Back to code") : T("Teljes fájl megjelenítése", "Show full file");
    void ShowCaption()
    {
        ViewLabel();
        bool picker = !Editor.FullSource;
        Routine.IsHitTestVisible = uiPhase == "idle";
        Routine.IsTabStop = uiPhase == "idle";
        ScopeSlot.Visibility = Editor.FullSource || outline.Scopes.Count > 1 ? Visibility.Visible : Visibility.Collapsed;
        Routine.Visibility = picker ? Visibility.Visible : Visibility.Collapsed;
        ScopeCaption.Visibility = picker ? Visibility.Collapsed : Visibility.Visible;
        ScopeCaption.Text = Editor.FullSource ? T("Teljes fájl", "Full file") :
            Editor.ActiveScope == 0 ? T("Főprogram", "Main program") :
            outline.Scopes.ElementAtOrDefault(Editor.ActiveScope)?.Label ?? "";
    }
    int tab;

    void SetupCode()
    {
        void Item(string id, Func<string> label, VirtualKey key, VirtualKeyModifiers mod = VirtualKeyModifiers.None)
        {
            var item = new MenuFlyoutItem
            {
                Icon = Glyph(id switch
                {
                    "complete" => "\uE8EF",
                    "signature" => "\uE946",
                    "definition" => "\uE8A7",
                    "references" => "\uE71B",
                    "rename" => "\uE8AC",
                    _ => "\uE8E9"
                })
            };
            Localize(() => item.Text = label());
            item.KeyboardAccelerators.Add(new KeyboardAccelerator { Key = key, Modifiers = mod });
            item.Click += async (_, _) => await Guard(() => Assist(id));
            if (id is "complete" or "rename" or "format") editItems.Add(item);
            (id is "definition" or "references" ? SearchMenu : EditMenu).Items.Add(item);
        }
        var c = VirtualKeyModifiers.Control;
        var s = VirtualKeyModifiers.Shift;
        Item("complete", () => T("Kiegészítés", "Complete"), VirtualKey.Space, c);
        Item("signature", () => T("Paramétersúgó", "Parameter info"), VirtualKey.Space, c | s);
        Item("definition", () => T("Definíció", "Definition"), VirtualKey.F12);
        Item("references", () => T("Hivatkozások", "References"), VirtualKey.F12, s);
        Item("rename", () => T("Átnevezés", "Rename"), VirtualKey.F2);
        Item("format", () => T("Formázás", "Format"), VirtualKey.I, c | s);
        ViewMenu.Items.Add(fullView);
        Localize(ViewLabel);
        fullView.Click += (_, _) =>
        {
            Editor.ShowSource(!Editor.FullSource);
            ViewLabel();
            Editor.Focus(FocusState.Programmatic);
        };
        foreach (var label in new Func<string>[] { () => T("Kimenet", "Output"), () => T("Hibák", "Problems"), () => T("Hivatkozások", "References"), () => "40 × 80", () => T("Bemenet", "Input") })
        {
            int index = tabs.Count;
            var b = new Button { Style = (Style)Application.Current.Resources["SubtleButtonStyle"] };
            var mark = new Border
            {
                Height = 2,
                CornerRadius = new CornerRadius(1),
                Margin = new Thickness(10, 0, 10, 0),
                Background = PaneLine.Background
            };
            PaneLine.RegisterPropertyChangedCallback(Border.BackgroundProperty, (_, _) => mark.Background = PaneLine.Background);
            marks.Add(mark);
            Localize(() => { if (index is not (1 or 2)) b.Content = label(); });
            b.Click += (_, _) =>
            {
                Tab(index);
                if (index == 4) Inputs.Focus(FocusState.Programmatic);
            };
            tabs.Add(b); tabHosts.Add(new StackPanel { Children = { b, mark } }); Tabs.Children.Add(tabHosts[index]);
        }
        // The default staggered ListView entrance fades rows on every refresh.
        Results.ItemContainerTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection();
        Entries.ItemContainerTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection();
        // Keep stable IDs used by diagnostics and saved document views.
        var inputTab = Tabs.Children[4];
        Tabs.Children.RemoveAt(4); Tabs.Children.Insert(0, inputTab);
        var screenTab = Tabs.Children[4];
        Tabs.Children.RemoveAt(4); Tabs.Children.Insert(2, screenTab);
        Results.ItemClick += (_, e) => { if (e.ClickedItem is FrameworkElement { Tag: Place p }) Jump(p); };
        SetupProblems();
        SetResultTabLabels();
        Tab(0);
        UpdateInputTab();
    }

    readonly List<StackPanel> tabHosts = [];
    void ApplyPanelChoices()
    {
        hideDock = (prefs.HiddenPanels & 1) != 0;
        showCompactSide = false;
        ToggleOutput((prefs.HiddenPanels & 2) != 0);
        Tab(tab, false);
    }

    bool TabEnabled(int i) => i switch
    {
        4 => (prefs.HiddenPanels & 4) == 0,
        3 => (prefs.HiddenPanels & 8) == 0,
        1 => (prefs.HiddenPanels & 16) == 0,
        2 => (prefs.HiddenPanels & 32) == 0,
        _ => true
    };

    bool updatingInputTab;
    void UpdateInputTab()
    {
        if (tabs.Count < 5 || updatingInputTab) return;
        updatingInputTab = true;
        try
        {
            tabs[4].IsEnabled = uiPhase == "idle";
            if (uiPhase != "idle" && tab == 4) { Tab(0, false); return; }
            // Explicit commands can temporarily show their result until the user leaves it.
            for (int n = 0; n < tabs.Count; n++)
            {
                var visibility = n == tab || TabEnabled(n) ? Visibility.Visible : Visibility.Collapsed;
                if (tabHosts[n].Visibility != visibility) tabHosts[n].Visibility = visibility;
            }
        }
        finally { updatingInputTab = false; }
    }

    void SetResultTabLabels()
    {
        if (tabs.Count < 3) return;
        void Set(int i, string title, string glyph)
        {
            var button = tabs[i];
            bool icons = commandLayout?.icons == true;
            if (button.Tag is ValueTuple<string, bool> old && old == (title, icons)) return;
            button.Tag = (title, icons);
            button.Content = icons ? Glyph(glyph) : title;
            ToolTipService.SetToolTip(button, icons ? title : null);
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(button, title);
        }
        Set(1, T("Hibák", "Problems") + (problemRows.Length == 0 ? "" : $" ({problemRows.Length})"), "\uE7BA");
        Set(2, T("Hivatkozások", "References"), "\uE71B");
    }
    int? renderedTab;
    Place[]? listedLinks;
    void Tab(int i, bool reveal = true)
    {
        if (!reveal && !TabEnabled(i)) i = 0;
        if (reveal && outputHidden) ToggleOutput(false);
        bool changed = renderedTab != i;
        tab = i;
        renderedTab = i;
        UpdateInputTab();
        var terminalVisibility = live && request != "" ? Visibility.Visible : Visibility.Collapsed;
        if (TerminalBar.Visibility != terminalVisibility) TerminalBar.Visibility = terminalVisibility;
        if (changed)
        {
            if (tabs[i].IsLoaded) tabs[i].StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
            for (int n = 0; n < tabs.Count; n++)
            {
                marks[n].Opacity = i == n ? 1 : 0;
                tabs[n].FontWeight = i == n ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal;
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetItemStatus(tabs[n], i == n ? T("Kijelölve", "Selected") : "");
            }
            Inputs.Visibility = i == 4 ? Visibility.Visible : Visibility.Collapsed;
            DisplayPanel.Visibility = i == 3 ? Visibility.Visible : Visibility.Collapsed;
            ProblemPanel.Visibility = i == 1 ? Visibility.Visible : Visibility.Collapsed;
            Results.Visibility = i == 2 ? Visibility.Visible : Visibility.Collapsed;
            Output.Visibility = i == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        UpdateResultList();
    }
    void UpdateResultList()
    {
        if (tab != 2)
        {
            if (Results.ItemsSource != null) { Results.ItemsSource = null; listedLinks = null; }
            return;
        }
        if (listedLinks != null && ReferenceEquals(listedLinks, links) && Results.ItemsSource != null) return;
        listedLinks = links;
        Results.ItemsSource = links.Select(x =>
        {
            var block = CodeBlock(new TextBlock { Text = $"{x.Line}:{x.Column}   {x.Message}" }, selectable: false);
            block.Tag = x;
            return block;
        }).ToArray();
    }
    void Jump(Place p)
    {
        if (!Editor.FullSource && SelectDeclaration(p.Start)) return;
        Editor.Focus(FocusState.Programmatic);
        Editor.Select(p.Start, p.Length);
    }
    async Task Assist(string id, string? replacement = null, Action<ContentDialog>? opened = null)
    {
        DismissHints();
        if (id is "complete" or "signature")
        {
            Editor.Focus(FocusState.Programmatic);
            await RequestHints(id == "signature", false);
            return;
        }
        string text = Editor.Text;
        int pos = Editor.SelectionStart;
        var origin = current;
        bool Fresh() => current == origin && !closed && text == Editor.Text && pos == Editor.SelectionStart;
        await server.Sync(text, path);
        if (!Fresh()) return;
        if (id is "references" or "definition")
        {
            var places = await server.Locations(id, pos);
            if (!Fresh()) return;
            if (id == "references") { links = places; Tab(2); }
            else if (places.Length > 0) Jump(places[0]);
            if (places.Length == 0) Notify(T("Nincs találat", "No match"), InfoBarSeverity.Informational);
        }
        else if (!Editor.IsReadOnly)
        {
            bool preview = id == "rename" && replacement == null;
            if (preview)
            {
                var def = await server.Locations("definition", pos);
                if (!Fresh() || Editor.IsReadOnly) return;
                if (def.Length != 1) { Notify(T("Nincs átnevezhető azonosító", "No symbol to rename")); return; }
                var input = new TextBox { Text = text.Substring(def[0].Start, def[0].Length), IsSpellCheckEnabled = false };
                var dialog = new ContentDialog
                {
                    RequestedTheme = Root.RequestedTheme,
                    Title = T("Új név", "New name"),
                    Content = input,
                    XamlRoot = Root.XamlRoot,
                    PrimaryButtonText = T("Előnézet", "Preview"),
                    CloseButtonText = T("Mégse", "Cancel"),
                    DefaultButton = ContentDialogButton.Primary
                };
                dialog.Opened += (_, _) => { input.SelectAll(); opened?.Invoke(dialog); };
                if (await ShowDialog(dialog) != ContentDialogResult.Primary || !Fresh()) return;
                replacement = input.Text;
            }
            if (id == "rename")
            {
                var edits = await server.Rename(pos, replacement!.Trim());
                if (!Fresh() || Editor.IsReadOnly || edits.Length == 0) return;
                var plan = PlanRename(text, edits);
                if (preview)
                {
                    var confirm = new ContentDialog
                    {
                        RequestedTheme = Root.RequestedTheme,
                        XamlRoot = Root.XamlRoot,
                        Content = Review(plan),
                        Title = T("Átnevezés előnézete", "Rename preview"),
                        PrimaryButtonText = T("Átnevezés", "Rename"),
                        CloseButtonText = T("Mégse", "Cancel"),
                        DefaultButton = ContentDialogButton.Primary
                    };
                    confirm.Opened += (_, _) => opened?.Invoke(confirm);
                    if (await ShowDialog(confirm) != ContentDialogResult.Primary) return;
                }
                if (Fresh() && !Editor.IsReadOnly) ApplyRename(plan, pos);
                return;
            }
            var result = await server.Format();
            if (!Fresh() || Editor.IsReadOnly || text == result) return;
            Editor.ReplaceRange(0, Editor.Text.Length, result.ReplaceLineEndings("\r"));
            Editor.Select(Math.Min(pos, Editor.Text.Length), 0);
        }
    }
}
