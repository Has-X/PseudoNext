using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Automation;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    readonly string settingsFile = Args.Contains("--self-test")
        ? Path.Combine(Path.GetTempPath(), $"PszKod-settings-{Guid.NewGuid():N}.json")
        : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "PszKod Next", "settings.json");
    Preferences preferences = new();
    WorkspaceProfile prefs => preferences.Profiles[preferences.Active];
    readonly List<Action> labels = [];

    void Localize(Action refresh)
    {
        labels.Add(refresh);
        refresh();
    }
    void LoadSettings()
    {
        preferences = Preferences.Load(settingsFile);
        lang = Args.Contains("en") ? "en" : Args.Contains("hu") ? "hu" : preferences.Language;
        Theme(prefs.Theme);
    }
    void SaveSettings()
    {
        try { preferences.Save(settingsFile); }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            Notify(T("A beállítások mentése sikertelen. ", "Could not save settings. ") + ex.Message);
        }
    }

    int serverRestarts;
    Language NewLanguage(string locale)
    {
        var next = new Language(Engine, locale);
        var queue = DispatcherQueue;
        next.Failed += msg => queue.TryEnqueue(async () =>
        {
            if (closed || server != next) return;
            if (serverRestarts < 2)
            {
                serverRestarts++;
                var replacement = NewLanguage(lang);
                server = replacement;
                next.Dispose();
                try { await replacement.Sync(Editor.Text, path); return; }
                catch (Exception ex) { msg = ex.Message; }
            }
            if (!closed) Notify(msg);
        });
        next.Diagnostics += (text, items) => queue.TryEnqueue(() =>
        {
            if (closed || server != next) return;
            serverRestarts = 0;
            if (Editor.Text != text) return;
            if (path == null && !Dirty && text == EditorTemplate()) items = [];
            current.CheckedText = text;
            if (errors.SequenceEqual(items)) return;
            errors = items; UpdateProblems();
        });
        return next;
    }

    static void SyncTitleBarTheme(Window window, ElementTheme theme) =>
        window.AppWindow.TitleBar.PreferredTheme = theme switch
        {
            ElementTheme.Dark => Microsoft.UI.Windowing.TitleBarTheme.Dark,
            ElementTheme.Light => Microsoft.UI.Windowing.TitleBarTheme.Light,
            _ => Microsoft.UI.Windowing.TitleBarTheme.UseDefaultAppMode
        };

    ElementTheme? appliedTheme;
    void Theme(string theme)
    {
        var next = theme switch { "dark" => ElementTheme.Dark, "light" => ElementTheme.Light, _ => ElementTheme.Default };
        if (appliedTheme != next)
        {
            appliedTheme = next;
            Root.RequestedTheme = next;
            SyncTitleBarTheme(this, next);
        }
        if (helpPage != null && helpPage.RequestedTheme != next) helpPage.RequestedTheme = next;
        if (helpWindow != null) SyncTitleBarTheme(helpWindow, next);
    }

    void SetupSettings()
    {
        Bind("settings", SettingsButton, () => T("Beállítások", "Settings") + "   Ctrl+,", () => SettingsDialog(),
            (VirtualKey)0xBC, VirtualKeyModifiers.Control);
        Closed += (_, _) => { if (Args.Contains("--self-test")) File.Delete(settingsFile); };
    }

    async Task ApplySettings(Preferences next)
    {
        if (phase != "idle") return;
        if (next.Language != lang)
        {
            var replacement = NewLanguage(next.Language);
            try { await replacement.Sync(Editor.Text, path); }
            catch { replacement.Dispose(); throw; }
            var previous = server;
            server = replacement; lang = next.Language;
            serverRestarts = 0;
            previous.Dispose();
            foreach (var doc in docs) { doc.Errors = []; doc.RunIssues = []; }
            errors = [];
            foreach (var update in labels) update();
            LocalizePanels();
            UpdateProblems(); UpdatePosition(); ShowPoints();
            errors = path == null && !Dirty && Editor.Text == EditorTemplate() ? [] : await server.Validate(Editor.Text, path);
            UpdateProblems();
        }
        var previousProfile = prefs;
        preferences = next;
        if (previousProfile.HiddenPanels != prefs.HiddenPanels) ApplyPanelChoices();
        Theme(prefs.Theme);
        if (previousProfile.FontSize != prefs.FontSize || previousProfile.Wrap != prefs.Wrap)
            foreach (var doc in docs) doc.View.Configure(prefs.FontSize, prefs.Wrap);
        ApplyPanels(); RefreshStructure();
        Status.Text = T("Beállítások alkalmazva", "Settings applied");
        SaveSettings();
    }

    async Task SettingsDialog(Action<ContentDialog>? opened = null)
    {
        if (phase != "idle") return;
        var draft = preferences.Copy();
        draft.Language = lang;
        var layout = new StackPanel { Spacing = 14, MinWidth = 370, Padding = new Thickness(3) };
        ComboBox Options(string title, string tag, params string[] items) => new()
        {
            Header = title,
            Tag = tag,
            ItemsSource = items,
            HorizontalAlignment = HorizontalAlignment.Stretch
        };
        var profile = Options(T("Munkaterület", "Workspace"), "profile", T("Általános", "Standard"), T("Bemutató", "Presentation"), T("Kompakt", "Compact"));
        var language = Options(T("Felület nyelve", "Interface language"), "language", "Magyar", "English");
        language.SelectedIndex = lang == "hu" ? 0 : 1;
        var theme = Options(T("Téma", "Theme"), "theme", T("Rendszer", "System"), T("Világos", "Light"), T("Sötét", "Dark"));
        var size = new NumberBox
        {
            Header = T("Betűméret", "Font size"),
            Minimum = 11,
            Maximum = 32,
            SmallChange = 1,
            SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline,
            Tag = "font"
        };
        var sample = new TextBlock { Text = T("if N > 0\n  Ki: N", "if N > 0\n  Write: N") };
        var reset = new Button { Content = T("Profil alaphelyzetbe", "Reset profile"), Tag = "reset" };

        void Pair(FrameworkElement left, FrameworkElement right)
        {
            var grid = new Grid { ColumnSpacing = 16 };
            grid.ColumnDefinitions.Add(new ColumnDefinition()); grid.ColumnDefinitions.Add(new ColumnDefinition());
            Grid.SetColumn(right, 1);
            grid.Children.Add(left); grid.Children.Add(right); layout.Children.Add(grid);
        }
        Pair(profile, language);
        Pair(theme, size);
        layout.Children.Add(CodeBlock(sample));
        ToggleSwitch Switch(string tag, string label)
        {
            var control = new ToggleSwitch { Tag = tag, OnContent = "", OffContent = "", MinWidth = 0, Width = 52, HorizontalAlignment = HorizontalAlignment.Right };
            AutomationProperties.SetName(control, label);
            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition());
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            Grid.SetColumn(control, 1);
            row.Children.Add(new TextBlock { Text = label, VerticalAlignment = VerticalAlignment.Center });
            row.Children.Add(control);
            layout.Children.Add(row);
            return control;
        }
        var wrap = Switch("wrap", T("Hosszú sorok tördelése", "Wrap long lines"));
        var hints = Switch("autoHints", T("Automatikus kódjavaslatok", "Automatic code suggestions"));
        string[] names = [T("Oldalsáv", "Sidebar"), T("Alsó panel", "Bottom panel"), T("Bemenet", "Input"), "40 × 80", T("Hibák", "Problems"), T("Hivatkozások", "References")];
        var choices = new Grid { ColumnSpacing = 8 };
        choices.ColumnDefinitions.Add(new ColumnDefinition());
        choices.ColumnDefinitions.Add(new ColumnDefinition());
        var boxes = new List<CheckBox>();
        for (int i = 0; i < names.Length; i++)
        {
            if (i % 2 == 0) choices.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            var box = new CheckBox { Tag = "panel" + i, Content = names[i], MinWidth = 0 };
            Grid.SetRow(box, i / 2); Grid.SetColumn(box, i % 2);
            choices.Children.Add(box); boxes.Add(box);
        }
        layout.Children.Add(new Expander
        {
            Tag = "panels",
            Header = T("Látható panelek és fülek", "Visible panels and tabs"),
            Content = choices,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch
        });
        reset.HorizontalAlignment = HorizontalAlignment.Stretch;
        reset.Content = Caption("\uE72C", T("Profil alaphelyzetbe", "Reset profile"));
        layout.Children.Add(reset);
        var dialog = new ContentDialog
        {
            XamlRoot = Root.XamlRoot,
            Content = new ScrollViewer { Content = layout, MaxHeight = 510 },
            Title = T("Beállítások", "Settings"),
            PrimaryButtonText = T("Alkalmaz", "Apply"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        string[] themes = ["system", "light", "dark"];
        bool updating = false;
        WorkspaceProfile Active() => draft.Profiles[draft.Active];
        void Preview()
        {
            if (updating) return;
            var p = Active();
            if (theme.SelectedIndex >= 0) p.Theme = themes[theme.SelectedIndex];
            if (double.IsFinite(size.Value)) p.FontSize = Math.Round(Math.Clamp(size.Value, 11, 32));
            p.HiddenPanels = 0;
            for (int i = 0; i < boxes.Count; i++) if (boxes[i].IsChecked != true) p.HiddenPanels |= 1 << i;
            p.Wrap = wrap.IsOn; p.AutoHints = hints.IsOn;
            sample.FontSize = p.FontSize; sample.LineHeight = p.FontSize * 1.45;
            dialog.RequestedTheme = p.Theme switch { "light" => ElementTheme.Light, "dark" => ElementTheme.Dark, _ => ElementTheme.Default };
            if (DialogShade(dialog) is { } shade) shade.RequestedTheme = dialog.RequestedTheme;
            if (Root.RequestedTheme != dialog.RequestedTheme) Theme(p.Theme);
            sample.RequestedTheme = Root.RequestedTheme;
            sample.DispatcherQueue.TryEnqueue(() => SyntaxEditor.HighlightPreview(sample, false));
        }
        void Populate()
        {
            updating = true;
            var p = Active();
            theme.SelectedIndex = Array.IndexOf(themes, p.Theme);
            for (int i = 0; i < boxes.Count; i++) boxes[i].IsChecked = (p.HiddenPanels & (1 << i)) == 0;
            size.Value = p.FontSize; wrap.IsOn = p.Wrap; hints.IsOn = p.AutoHints;
            updating = false;
            Preview();
        }
        profile.SelectionChanged += (_, _) => { if (profile.SelectedIndex >= 0) { draft.Active = profile.SelectedIndex; Populate(); } };
        theme.SelectionChanged += (_, _) => Preview();
        size.ValueChanged += (_, _) => Preview();
        wrap.Toggled += (_, _) => Preview();
        foreach (var box in boxes) { box.Checked += (_, _) => Preview(); box.Unchecked += (_, _) => Preview(); }
        hints.Toggled += (_, _) => Preview();
        reset.Click += (_, _) => { draft.Profiles[draft.Active] = WorkspaceProfile.Default(draft.Active); Populate(); };
        profile.SelectedIndex = draft.Active;
        Populate();
        dialog.Opened += (_, _) => opened?.Invoke(dialog);
        try
        {
            if (await ShowDialog(dialog) != ContentDialogResult.Primary) return;
            draft.Language = language.SelectedIndex == 1 ? "en" : "hu";
            await ApplySettings(draft);
        }
        finally { Theme(prefs.Theme); }
    }
}
