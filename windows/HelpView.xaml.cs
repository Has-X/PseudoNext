using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace PszKod;

public sealed partial class HelpView : UserControl
{
    static readonly string[] sections = ["", "basics", "examples", "ide"];
    readonly TextBlock code = new();
    HelpTopic[] results = [];
    bool hu, updating;
    int revision;
    CancellationTokenSource? active;
    internal HelpTopic? Selected { get; private set; }
    internal string TopicLanguage => hu ? "hu" : "en";
    internal string Input => Arguments.Text;
    internal Func<string, string, string, CancellationToken, Task<string>> RunExample = null!;
    string L(string h, string e) => hu ? h : e;

    internal Microsoft.UI.Xaml.Controls.Grid Surface => Page;

    public HelpView()
    {
        InitializeComponent();
        Topics.ItemContainerTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection();
        CodeHost.Content = MainWindow.CodeBlock(code);
        code.TextWrapping = TextWrapping.NoWrap;
        Locale.ItemsSource = new[] { "Magyar", "English" };
        Locale.SelectionChanged += (_, _) =>
        {
            if (updating) return;
            hu = Locale.SelectedIndex == 0;
            Translate();
        };
        Query.TextChanged += (_, _) => { if (!updating) Filter(); };
        Section.SelectionChanged += (_, _) => { if (!updating) Filter(); };
        Topics.SelectionChanged += (_, _) => { if (!updating) SelectTopic(Topics.SelectedIndex); };
        Compact.SelectionChanged += (_, _) => { if (!updating) SelectTopic(Compact.SelectedIndex); };
        Query.KeyDown += (_, e) =>
        {
            if (e.Key is not (VirtualKey.Down or VirtualKey.Up or VirtualKey.Enter) || results.Length == 0) return;
            e.Handled = true;
            if (e.Key == VirtualKey.Enter) { if (Selected?.Runnable == true) Execute.Focus(FocusState.Keyboard); return; }
            SelectTopic(Math.Clamp(Topics.SelectedIndex + (e.Key == VirtualKey.Down ? 1 : -1), 0, results.Length - 1));
        };
        Execute.Click += async (_, _) => await RunSelected();
        Loaded += (_, _) => { Resize(); FocusSearch(); };
        SizeChanged += (_, _) => Resize();
        Unloaded += (_, _) => Cancel();
    }

    internal TitleBar HelpChrome => HelpTitle;
    internal void FocusSearch()
    {
        Query.Focus(FocusState.Programmatic);
        Query.SelectAll();
    }

    internal void Connect(Action open, Action close)
    {
        OpenExample.Click += (_, _) => open();
        var key = new KeyboardAccelerator { Key = VirtualKey.Escape };
        key.Invoked += (_, e) => { e.Handled = true; close(); };
        KeyboardAccelerators.Add(key);
    }
    internal void Warn(string message) => MainWindow.ShowNotice(HelpNotice, message);
    void Resize()
    {
        HelpTitle.Title = ActualWidth < 720 ? "" : "PseudoNext";
        Query.Width = Math.Clamp(ActualWidth - (ActualWidth < 720 ? 398 : 480), 80, 420);
        bool narrow = ActualWidth < 680;
        // A hidden category filter must not make topics unreachable.
        if (narrow && Section.SelectedIndex > 0) Section.SelectedIndex = 0;
        Navigation.Visibility = narrow ? Visibility.Collapsed : Visibility.Visible;
        Columns.ColumnDefinitions[0].Width = new GridLength(narrow ? 0 : 222);
        Columns.ColumnSpacing = narrow ? 0 : 16;
        Compact.Visibility = narrow ? Visibility.Visible : Visibility.Collapsed;
    }

    internal void Start(string language, string query)
    {
        updating = true;
        hu = language == "hu";
        Locale.SelectedIndex = hu ? 0 : 1;
        Query.Text = query;
        updating = false;
        Translate();
    }

    void Translate()
    {
        updating = true;
        int section = Math.Max(0, Section.SelectedIndex);
        OpenExample.Content = L("Szerkesztés", "Edit example");
        HelpTitle.Title = ActualWidth < 720 ? "" : "PseudoNext";
        Query.PlaceholderText = L("Keresés magyarul vagy angolul", "Search in English or Hungarian");
        AutomationProperties.SetName(Query, Query.PlaceholderText);
        AutomationProperties.SetName(Locale, L("Súgó nyelve", "Help language"));
        AutomationProperties.SetName(Section, L("Kategória", "Category"));
        AutomationProperties.SetName(Topics, L("Témák", "Topics"));
        AutomationProperties.SetName(Compact, L("Témák", "Topics"));
        Section.ItemsSource = new[]{L("Minden téma","All topics"),L("Nyelvi alapok","Language basics"),
            L("Mintaprogramok","Example programs"),L("Az IDE használata","Using the IDE")};
        Section.SelectedIndex = section;
        RunLabel.Text = L("Példa futtatása", "Run example");
        Arguments.Header = L("Bemenet", "Input");
        Arguments.PlaceholderText = L("Opcionális", "Optional");
        updating = false;
        Filter(Selected?.Id);
    }

    void Filter(string? keep = null)
    {
        updating = true;
        results = HelpCatalog.Find(Query.Text, sections[Math.Max(0, Section.SelectedIndex)]);
        var names = results.Select(t => t.Title(hu)).ToArray();
        Topics.ItemsSource = names; Compact.ItemsSource = names;
        updating = false;
        SelectTopic(names.Length == 0 ? -1 : Math.Max(0, Array.FindIndex(results, t => t.Id == keep)));
    }

    void Cancel()
    {
        revision++;
        active?.Cancel();
        active = null;
    }

    void SelectTopic(int index)
    {
        Cancel();
        HelpNotice.IsOpen = false;
        updating = true;
        Topics.SelectedIndex = Compact.SelectedIndex = index;
        if (index >= 0) Topics.ScrollIntoView(Topics.SelectedItem);
        updating = false;
        Selected = index < 0 ? null : results[index];
        Heading.Text = Selected?.Title(hu) ?? L("Nincs találat", "No matches");
        Explanation.Text = Selected?.Body(hu) ?? L("Próbálj rövidebb kifejezést vagy válaszd a Minden téma kategóriát.",
            "Try a shorter search or select All topics.");
        bool runnable = Selected?.Runnable == true;
        OpenExample.IsEnabled = Execute.IsEnabled = runnable;
        CodeHost.Visibility = Actions.Visibility = OutputPanel.Visibility = runnable ? Visibility.Visible : Visibility.Collapsed;
        ShowExample(Selected?.Code(hu) ?? "");
        Arguments.Text = Selected?.Input ?? "";
        Arguments.Visibility = Arguments.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        Arguments.IsEnabled = true;
        ResultLabel.Text = L("Várt kimenet", "Expected output");
        Result.Text = Selected?.Expected(hu) ?? "";
        Article.ChangeView(null, 0, null, true);
        CodeHost.ChangeView(0, null, null, true);
    }

    void ShowExample(string source)
    {
        Examples.Children.Clear();
        Examples.Visibility = Visibility.Collapsed;
        DeclarationRows.Children.Clear();
        Definitions.IsExpanded = false;
        Definitions.Visibility = Visibility.Collapsed;
        Definitions.Header = L("Deklarációk", "Declarations");
        var model = new Outline(source.ReplaceLineEndings("\r"));
        if (model.Scopes.Count == 0) { code.Text = source.TrimEnd(); return; }
        void Group(string title, List<Outline.Entry> entries)
        {
            if (entries.Count == 0) return;
            DeclarationRows.Children.Add(new TextBlock { Text = title, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold });
            foreach (var item in entries)
            {
                var row = new Grid { ColumnSpacing = 12 };
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(2, GridUnitType.Star) });
                var name = new TextBlock { Text = item.Id, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true };
                var detail = new TextBlock { Text = item.Detail, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true };
                Grid.SetColumn(detail, 1);
                row.Children.Add(name); row.Children.Add(detail);
                DeclarationRows.Children.Add(row);
            }
        }
        Group(L("Konstansok", "Constants"), model.Constants);
        Group(L("Típusok", "Types"), model.Types);
        for (int i = 0; i < model.Scopes.Count; i++)
        {
            var scope = model.Scopes[i];
            Group(i == 0 ? L("Változók", "Variables") : scope.Label, scope.Entries);
            var (start, end) = SyntaxEditor.Bounds(model, i);
            var text = model.Source[start..end].TrimEnd().ReplaceLineEndings("\n");
            if (i == 0) code.Text = text;
            else
            {
                var block = new TextBlock();
                var frame = MainWindow.CodeBlock(block);
                block.Text = text;
                Examples.Children.Add(new ScrollViewer
                {
                    HorizontalScrollMode = ScrollMode.Enabled,
                    HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
                    VerticalScrollMode = ScrollMode.Disabled,
                    VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
                    Content = frame
                });
            }
        }
        Examples.Visibility = Examples.Children.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
        if (DeclarationRows.Children.Count != 0) Definitions.Visibility = Visibility.Visible;
    }

    async Task RunSelected()
    {
        if (Selected is not { Runnable: true } topic || active != null) return;
        HelpNotice.IsOpen = false;
        int ticket = revision;
        using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        active = cts;
        Execute.IsEnabled = Arguments.IsEnabled = OpenExample.IsEnabled = false;
        ResultLabel.Text = L("Fut…", "Running…"); Result.Text = "";
        try
        {
            var output = await RunExample(topic.Code(hu), Input, TopicLanguage, cts.Token);
            if (ticket != revision) return;
            Result.Text = output;
            ResultLabel.Text = L("Kimenet", "Output");
        }
        catch (Exception ex)
        {
            if (ticket != revision) return;
            Warn(ex is OperationCanceledException ? L("Időtúllépés", "Timed out") : ex.Message);
            ResultLabel.Text = "";
        }
        finally
        {
            if (ticket == revision)
            {
                active = null;
                Execute.IsEnabled = Arguments.IsEnabled = OpenExample.IsEnabled = true;
            }
        }
    }
}
