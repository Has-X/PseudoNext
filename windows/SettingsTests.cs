using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;

namespace PszKod;

public sealed partial class MainWindow
{
    async Task TestSettings(Action<bool, string> check)
    {
        check(ExtendsContentIntoTitleBar && Chrome.ActualHeight >= 32 && ReferenceEquals(Chrome.Content, Menus) && FileMenu.Items.Count == 4, "native command title bar");
        var blue = Windows.UI.Color.FromArgb(255, 0, 80, 224);
        var teal = Windows.UI.Color.FromArgb(255, 8, 210, 175);
        check(BrandColor(blue, teal, true) != BrandColor(blue, teal, false) &&
            BrandColor(blue, teal, true) != BrandColor(blue, blue, true) && BlueStart.Color != BlueEnd.Color,
            "logo reacts to accent and light or dark theme");
        Pane(false);
        RefreshStructure();
        var size = AppWindow.Size;
        var source = Editor.Text;
        int caret = Editor.SelectionStart, selection = Editor.SelectionLength;
        var row = Entries.Items.FirstOrDefault();
        var preferred = prefs with { };
        async Task ResizeForTest(int width, int height)
        {
            double scale = Root.XamlRoot.RasterizationScale;
            AppWindow.Resize(new Windows.Graphics.SizeInt32((int)Math.Round(width * scale), (int)Math.Round(height * scale)));
            await Task.Delay(320);
        }
        try
        {
            Editor.Configure(24, true);
            await ResizeForTest(840, 600);
            check(ReferenceEquals(CompactMenu.Content, Menus) &&
                Chrome.Title == "PseudoNext" && RunButton.ActualWidth > 50 && SettingsButton.ActualWidth > 20, "compact title bar");
            check(SideVisible && SidePanel.ActualWidth >= 308 && Editor.ActualWidth >= 350 && Editor.ActualHeight >= 100
                && Lower.ActualHeight >= 95, "compact panels");
            check(TabScroller.ScrollableWidth < 1 && tabs[1].Content is FontIcon && tabs[2].Content is FontIcon,
                "compact panel commands fit without scrolling");
            if (Args.Contains("--capture")) await Capture("compact");
            // TextBlock.ActualWidth may be just the glyph run (e.g. "Role").
            // Check the space allocated to each header and the rendered label.
            check(Entries.Items.Count > 0 && ColumnLabels.ActualWidth > 225 &&
                ColumnLabels.ColumnDefinitions.All(column => column.ActualWidth >= 32) &&
                ColumnLabels.Children.OfType<TextBlock>().All(cell => cell.ActualWidth > 0 && !cell.IsTextTrimmed) &&
                categories.All(button => button.ActualWidth > 75), "compact declaration headings");
            check(Grid.GetRow(ScopeSlot) == 1 && Menus.ActualWidth > 200 && Documents.ActualWidth > 225 &&
                ScopeSlot.ActualWidth >= Documents.ActualWidth, "compact commands");
            await commands["sidebar"]();
            await Task.Delay(120);
            check(!SideVisible && Editor.ActualWidth > 700 && Menus.ActualWidth > 200, "hide sidebar");
            await commands["sidebar"]();
            await ResizeForTest(620, 560);
            check(Menus.ActualWidth <= Root.ActualWidth && RunMenu.ActualWidth > 40 && NarrowWorkspace && !SideVisible && Editor.ActualWidth > 485 && PanelButton.ActualWidth > 20, "narrow editor");
            await commands["sidebar"]();
            await Task.Delay(150);
            check(SideVisible && SidePanel.ActualWidth > 485 && SideHandle.Visibility == Visibility.Collapsed
                && SideScroll.ViewportHeight > 200, "narrow sidebar");
            ((IInvokeProvider)new ButtonAutomationPeer(ReturnToEditor).GetPattern(PatternInterface.Invoke)).Invoke();
            await Task.Delay(150);
            check(!SideVisible && PanelButton.ActualWidth > 20, "return from narrow sidebar");
            await ResizeForTest(1050, 730);
            check(ReferenceEquals(Chrome.Content, Menus) && RunMenu.ActualWidth > 40 &&
                AppWindow.TitleBar.PreferredHeightOption == Microsoft.UI.Windowing.TitleBarHeightOption.Tall, "restore tall caption and menu");
            check(SideVisible && Math.Abs(PanelSize(true) - preferred.SideWidth) < 1 && prefs == preferred
                && Editor.Text == source && ReferenceEquals(row, Entries.Items.FirstOrDefault()), "restore preferred layout and rows");
            await TestPanels(check);
        }
        finally
        {
            hideDock = showCompactSide = false;
            Editor.Configure(preferred.FontSize, preferred.Wrap);
            Editor.Select(caret, selection);
            AppWindow.Resize(size);
            await Task.Delay(350);
            ApplyPanels();
        }
        var original = preferences.Copy();
        original.Language = lang;
        var first = current;
        var snapshot = Editor.Text;
        Editor.Select(0, 0); Editor.SelectedText = "/* test */\r";
        string draft = Editor.Text;
        Editor.Select(Editor.ViewStart + 3, 4);
        int shortcuts = Root.KeyboardAccelerators.Count;
        int menuCount = RunMenu.Items.Count;
        string other = T("en", "hu");
        string theme = lang == "hu" ? "light" : "dark";
        async Task Visit(bool commit)
        {
            ContentDialog? modal = null;
            var task = SettingsDialog(d => modal = d);
            try
            {
                for (int i = 0; i < 120 && modal == null && !task.IsCompleted; i++) await Task.Delay(25);
                var dialog = modal ?? throw new Exception("Settings dialog missing");
                ComboBox Box(string tag) => Descendants<ComboBox>(dialog).Single(b => b.Tag as string == tag);
                Box("profile").SelectedIndex = 1;
                Box("language").SelectedIndex = other == "hu" ? 0 : 1;
                Box("theme").SelectedIndex = theme == "light" ? 1 : 2;
                Descendants<NumberBox>(dialog).Single().Value = 18;
                var panels = Descendants<Expander>(dialog).Single(t => t.Tag as string == "panels");
                panels.IsExpanded = true;
                foreach (var box in ((Grid)panels.Content).Children.OfType<CheckBox>())
                    if (box.Tag as string is "panel3" or "panel5") box.IsChecked = false;
                Descendants<ToggleSwitch>(dialog).Single(t => t.Tag as string == "autoHints").IsOn = false;
                await Task.Delay(250);
                check(Root.ActualTheme == (theme == "light" ? ElementTheme.Light : ElementTheme.Dark), "live theme");
                check(Descendants<TextBlock>(dialog).Any(b => b.TextHighlighters.Count > 0), "settings code block");
                if (commit && Args.Contains("--capture")) await Capture("settings", dialog);
                var button = Descendants<Button>(dialog).First(b => b.Name == (commit ? "PrimaryButton" : "CloseButton"));
                ((IInvokeProvider)new ButtonAutomationPeer(button).GetPattern(PatternInterface.Invoke)).Invoke();
                await task.WaitAsync(TimeSpan.FromSeconds(10));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }
        await Visit(false);
        check(lang == original.Language && Root.RequestedTheme == ElementTheme.Default && preferences.Active == 0, "settings cancel");
        await Visit(true);
        check(lang == other && RunText.Text == T("Futtatás", "Run") &&
            StructureMode.Content.ToString() == T("Szerkezet", "Structure") &&
            FileMenu.Title == T("Fájl", "File") && ViewMenu.Title == T("Nézet", "View") &&
            RunMenu.Items.Contains(TerminalRun) && TerminalRun.Text == T("Futtatás élő bemenettel", "Run with live input") &&
            ((MenuFlyoutItem)RunMenu.Items[0]).Text == T("Szintaktikai ellenőrzés", "Check syntax"), "live language");
        check(current == first && Editor.Text == draft && Dirty && Editor.SelectedText == "test", "unsaved selection preserved");
        Editor.Undo();
        check(Editor.Text == snapshot, "undo across languages");
        SetPanel(true, 402); SetPanel(false, 191); SaveSettings();
        var disk = Preferences.Load(settingsFile);
        check(prefs.HiddenPanels == 40 && tabHosts[3].Visibility == Visibility.Collapsed && !TabEnabled(2), "saved panel visibility");
        Tab(2); check(tabHosts[2].Visibility == Visibility.Visible, "explicit references");
        Tab(0); check(tabHosts[2].Visibility == Visibility.Collapsed, "restore preferred tabs");
        check(disk.Active == 1 && disk.Language == other && disk.Profiles[1] == prefs && !prefs.AutoHints && prefs.Wrap && prefs.FontSize == 18 &&
            disk.Profiles[0] == original.Profiles[0], "settings persisted and profiles isolated");
        var quiet = disk.Copy();
        quiet.Profiles[1].HiddenPanels = 63;
        await ApplySettings(quiet);
        check(Lower.Visibility == Visibility.Collapsed && !SideVisible, "quiet workspace");
        await commands["outputPanel"]();
        check(Lower.Visibility == Visibility.Visible && !outputHidden, "reopen hidden panel");
        await ApplySettings(disk);
        Sample(5); Pane(false); RefreshStructure();
        await Run(); check(Output.Text.Trim().EndsWith(T("Összesen", "Total") + " 520"), "run after language switch");
        await ValidateProject();
        check(errors.Length == 0, "restarted language server");
        Tab(0);
        await Task.Delay(350);
        check(ReferenceEquals(Documents.SelectedItem, current.Item) && current.Item.Header.ToString() == name, "selected document after switch");
        check(Editor.Highlighted(Editor.Text.IndexOf("for I", StringComparison.Ordinal)), "themed syntax");
        if (Args.Contains("--capture")) await Capture("workspace-" + theme);
        await ApplySettings(original);
        check(lang == original.Language && menuCount == RunMenu.Items.Count && shortcuts == Root.KeyboardAccelerators.Count, "restore without duplicate commands");
        File.WriteAllText(settingsFile, "{");
        check(Preferences.Load(settingsFile).Profiles[0] == WorkspaceProfile.Default(0), "invalid settings fallback");
        SaveSettings();
    }
}
