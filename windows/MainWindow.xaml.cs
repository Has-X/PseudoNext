using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Automation;
using System.Text;
using Windows.System;
using ButtonBaseAlias = Microsoft.UI.Xaml.Controls.Primitives.ButtonBase;
using Windows.Storage.Pickers;

namespace PszKod;

public sealed partial class MainWindow : Window
{
    static readonly string[] Args = Environment.GetCommandLineArgs().Skip(1).ToArray();
    static readonly string Engine = Path.Combine(AppContext.BaseDirectory, "engine", "pszkod.exe");
    static readonly string[] Samples = ["debug", "structures", "parameters", "files", "screen", "stock", "inspect"];
    string lang = "hu";
    Language server;
    readonly Encoding legacy;
    readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(200) };
    readonly Dictionary<string, Control> buttons = new();
    readonly Dictionary<string, Func<Task>> commands = new();
    string T(string hu, string en) => lang == "hu" ? hu : en;

    bool closed, asking;
    bool Dirty => saved != Editor.Text;
    int Line => Editor.Text.AsSpan(0, Editor.SelectionStart).Count('\r') + 1;
    async Task Guard(Func<Task> action)
    {
        try { await action(); }
        catch (Exception ex) { if (!closed) Notify(ex.Message); }
    }

    static void ApplyWindowMaterial(Window window, Microsoft.UI.Xaml.Controls.Grid surface, bool tabbed)
    {
        if (!Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported()) return;

        window.SystemBackdrop = new Microsoft.UI.Xaml.Media.MicaBackdrop
        {
            Kind = tabbed ? Microsoft.UI.Composition.SystemBackdrops.MicaKind.BaseAlt
                          : Microsoft.UI.Composition.SystemBackdrops.MicaKind.Base
        };
        surface.Background = null;
    }

    public MainWindow()
    {
        InitializeComponent();
        ApplyWindowMaterial(this, Root, tabbed: true);
        ExtendsContentIntoTitleBar = true;
        AppWindow.TitleBar.PreferredHeightOption = Microsoft.UI.Windowing.TitleBarHeightOption.Tall;
        SetTitleBar(Chrome);
        Root.SizeChanged += (_, e) =>
        {
            Chrome.Title = e.NewSize.Width < 680 ? "" : "PseudoNext";
            bool small = e.NewSize.Width < 660;
            RunText.Visibility = small ? Visibility.Collapsed : Visibility.Visible;
            RunButton.Padding = small ? new Thickness(10, 8, 10, 8) : new Thickness(16, 6, 16, 6);
            EncodingLabel.Visibility = e.NewSize.Width < 500 ? Visibility.Collapsed : Visibility.Visible;
            bool compact = e.NewSize.Width < 1000;
            if (compact && ReferenceEquals(Chrome.Content, Menus))
            {
                Chrome.Content = null;
                CompactMenu.Content = Menus;
                CompactMenu.Visibility = Visibility.Visible;
            }
            else if (!compact && ReferenceEquals(CompactMenu.Content, Menus))
            {
                CompactMenu.Content = null;
                CompactMenu.Visibility = Visibility.Collapsed;
                Chrome.Content = Menus;
            }
        };
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        legacy = Encoding.GetEncoding(1250, EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1270, 870));
        LoadSettings();
        server = NewLanguage(lang);
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "PszKod.ico"));
        SetupNotices();
        SetupHints();
        Setup();
        SetupBreakpoints();
        SetupTerminal();
        SetupDocuments();
        SetupDrop();
        SetupStructure();
        SetupEditTools();
        SetupProjectTools();
        SetupSettings();
        Bind("help", HelpButton, () => T("Súgó", "Help") + "   F1", () => Help(), VirtualKey.F1);
        SetupPanels();
        SetupMenus();
        timer.Tick += async (_, _) => { timer.Stop(); if (outline.Source != Editor.Text) RefreshStructure(); await Guard(() => server.Sync(Editor.Text, path)); };
        AppWindow.Closing += Closing;
        Closed += (_, _) => { closed = true; DismissHints(); helpWindow?.Close(); noticeTimeout.Stop(); timer.Stop(); runPhaseDelay.Stop(); debugFlushTimer.Stop(); End(); server.Dispose(); };
        Root.Loaded += async (_, _) =>
        {
            ApplyPanelChoices();
            if (Args.Contains("--self-test")) { await Test(); return; }
            await Guard(async () =>
            {
                await OpenFiles(LaunchPaths());
                if (docs.Count == 0) await New();
                await server.Sync(Editor.Text, path);
                Editor.Focus(FocusState.Programmatic);
            });
        };
    }

    void Bind(string id, Control button, Func<string> label, Func<Task> action,
              VirtualKey key = VirtualKey.None, VirtualKeyModifiers mod = VirtualKeyModifiers.None)
    {
        buttons[id] = button;
        // The narrow sidebar replaces the editor. Returning to a document or
        // running a program should reveal its code, input and output immediately.
        if (id is "new" or "open" or "run" or "debug" or "terminal")
        {
            var invoke = action;
            action = () =>
            {
                if (NarrowWorkspace && SideVisible) SetSideVisible(false);
                return invoke();
            };
        }
        commands[id] = action;
        AutomationProperties.SetAutomationId(button, id);
        Localize(() =>
        {
            AutomationProperties.SetName(button, label());
            ToolTipService.SetToolTip(button, label());
        });
        if (button is MenuFlyoutItem entry)
        {
            Localize(() => entry.Text = label());
            entry.Click += async (_, _) => await Guard(action);
        }
        else ((ButtonBaseAlias)button).Click += async (_, _) => await Guard(action);

        if (key == VirtualKey.None) return;
        var shortcut = new KeyboardAccelerator { Key = key, Modifiers = mod };
        shortcut.Invoked += async (_, e) => { if (ReadingKey && id != "stop") return; if (ContentDialogOpen()) return; e.Handled = true; if (button.IsEnabled) await Guard(action); };
        Root.KeyboardAccelerators.Add(shortcut);
    }

    void Setup()
    {
        Localize(() =>
        {
            EncodingLabel.Text = "Windows-1250    " + lang.ToUpperInvariant();
            Inputs.PlaceholderText = T("Szóközzel elválasztott értékek", "Space-separated values");
            AutomationProperties.SetName(Inputs, T("Bemenet", "Input"));
            ShowCaption();
            DebugLabel.Text = T("Hibakereső", "Debugger");
            Frames.PlaceholderText = T("Hívási lánc", "Call stack");
            VarsLabel.Text = T("Változók és konstansok", "Variables and constants");
            WatchLabel.Text = T("Figyelőkifejezés", "Watch expression");
            Value.PlaceholderText = T("Új érték", "New value");
            Set.Content = T("Beállítás", "Set");
        });
        Set.Click += async (_, _) => await Guard(Change);
        Frames.SelectionChanged += async (_, _) => await Guard(RefreshFrame);
        Watch.TextChanged += async (_, _) => await Guard(Evaluate);
        SetupTree();
        Localize(() => RunText.Text = T("Futtatás", "Run"));
        var ctrl = VirtualKeyModifiers.Control;
        var shift = VirtualKeyModifiers.Shift;
        Bind("run", RunButton, () => RunText.Text + "  Ctrl+F5", Run, VirtualKey.F5, ctrl);
        void FileItem(string id, Func<string> label, Symbol icon, Func<Task> task, VirtualKey key, string hint, VirtualKeyModifiers mod)
        {
            var item = new MenuFlyoutItem { Icon = new SymbolIcon(icon), KeyboardAcceleratorTextOverride = hint };
            FileMenu.Items.Add(item);
            Bind(id, item, label, task, key, mod);
        }
        FileItem("new", () => T("Új", "New"), Symbol.Add, New, VirtualKey.N, "Ctrl+N", ctrl);
        FileItem("open", () => T("Megnyitás…", "Open…"), Symbol.OpenFile, Open, VirtualKey.O, "Ctrl+O", ctrl);
        FileItem("save", () => T("Mentés", "Save"), Symbol.Save, async () => { await Save(false); }, VirtualKey.S, "Ctrl+S", ctrl);
        FileItem("saveAs", () => T("Mentés másként…", "Save as…"), Symbol.SaveLocal, async () => { await Save(true); }, VirtualKey.S, "Ctrl+Shift+S", ctrl | shift);
        Bind("debug", DebugButton, () => T("Hibakeresés", "Debug") + "   F5", Debug, VirtualKey.F5);
        Bind("stop", StopButton, () => T("Leállítás", "Stop") + "   Shift+F5", () => { End(); return Task.CompletedTask; }, VirtualKey.F5, shift);
        void Step(string id, Func<string> label, string glyph, VirtualKey k, VirtualKeyModifiers mod = VirtualKeyModifiers.None)
        {
            var button = new Button { Content = new FontIcon { Glyph = glyph, FontSize = 16 } };
            Steps.Children.Add(button);
            Bind(id, button, label, () => Move(id), k, mod);
        }
        Step("pause", () => T("Szünet", "Pause") + "  F6", "\uE769", VirtualKey.F6);
        Step("next", () => T("Átlépés", "Step over") + "  F10", "\uE72A", VirtualKey.F10);
        Step("stepIn", () => T("Belépés", "Step into") + "  F11", "\uE74B", VirtualKey.F11);
        Step("stepOut", () => T("Kilépés", "Step out") + "  Shift+F11", "\uE74A", VirtualKey.F11, shift);
        Bind("break", Points, () => T("Töréspont váltása", "Toggle breakpoint") + "  F9", Toggle, VirtualKey.F9);
        SetupCode();
        ShowPoints();
        Phase("idle");
    }

    void UpdateTitle()
    {
        string title = name + (Dirty ? " *" : "");
        if (current.Item.Header as string == title && Title == title + " — PseudoNext") return;
        current.Item.Header = title;
        ToolTipService.SetToolTip(current.Item, path ?? name);
        Title = title + " — PseudoNext";
    }
    void LoadFile(string file, bool copy = false)
    {
        if (!copy && Find(file) is { } existing) { ActivateDocument(existing); return; }
        string text = legacy.GetString(File.ReadAllBytes(file));
        AddDocument(text, Path.GetFileName(file), copy ? null : file, text.Contains("\r\n") ? "\r\n" : "\n");
    }
    void Sample(int i)
    {
        LoadFile(Path.Combine(AppContext.BaseDirectory, "examples", Samples[i] + "_" + lang + ".txt"), true);
        Inputs.Text = i == 2 ? "5" : i == 4 ? "SPACE A F1" : "";
    }
    async Task New()
    {
        string stem = T("Projekt", "Project");
        int number = 1;
        while (docs.Any(d => d.Name == stem + number + ".txt")) number++;
        AddDocument(EditorTemplate(), stem + number + ".txt", null, "\r\n");
        Pane(false);
        await Task.CompletedTask;
    }
    string EditorTemplate() => T("Funkció         Azonosító       Típus           Jelleg", "Description     Identifier      Type            Nature")
        + "\r" + new string('_', 56) + "\r\r";
    async Task Open()
    {
        var picker = new FileOpenPicker();
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        picker.FileTypeFilter.Add(".txt");
        var files = await picker.PickMultipleFilesAsync();
        await OpenFiles(files.Select(f => f.Path));
    }
    byte[] Bytes() => legacy.GetBytes(Editor.Text.ReplaceLineEndings(newline));
    async Task<bool> Save(bool choose)
    {
        var origin = current;
        string? target = path;
        if (choose || target == null)
        {
            var picker = new FileSavePicker { SuggestedFileName = Path.GetFileNameWithoutExtension(name) };
            WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
            picker.FileTypeChoices.Add("PseudoNext", new List<string> { ".txt" });
            target = (await picker.PickSaveFileAsync())?.Path;
            if (target == null) return false;
        }
        if (closed || origin != current || !docs.Contains(origin)) return false;
        byte[] bytes = Bytes();
        if (Find(target) is { } other && current != other)
            throw new IOException(T("A fájl már nyitva van egy másik fülön.", "File already open in another tab."));
        string temp = target + "." + Guid.NewGuid() + ".tmp";
        try { File.WriteAllBytes(temp, bytes); File.Move(temp, target, true); }
        finally
        {
            try { if (File.Exists(temp)) File.Delete(temp); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
        path = target; name = Path.GetFileName(target); saved = Editor.Text; UpdateTitle();
        await server.Sync(saved, path);
        return true;
    }
}
