using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    // DAP handles are ephemeral. Only names and ranges are carried across
    // setVariable; each rebuilt branch gets handles from fresh responses.
    sealed record Branch(string Path, bool ReadOnly, int Reference, long Start, long Count,
                         DebugVariable? Variable = null)
    {
        public bool Busy;
    }

    readonly Dictionary<TreeViewNode, Branch> branches = new();
    readonly HashSet<string> expandedPaths = new();
    // DAP IDs are reallocated at every pause, including single steps.
    // Preserve UI identity by routine and stack depth, never by handle.
    (string Name, int Depth)? treeFrame;
    string? selectionPath;
    bool TreeReady { get; set; }
    DebugVariable? SelectedVariable => TreeReady && phase == "paused" &&
        Vars.SelectedNode is { } node && branches.TryGetValue(node, out var b) && !b.ReadOnly
        ? b.Variable : null;

    void SetupTree()
    {
        Localize(() =>
        {
            Watch.PlaceholderText = T("Kifejezés megadása", "Enter an expression");
            AutomationProperties.SetName(Watch, WatchLabel.Text);
            AutomationProperties.SetName(Vars, VarsLabel.Text);
            AutomationProperties.SetName(Frames, Frames.PlaceholderText);
            ShowEmptyInspector();
        });
        Value.KeyDown += async (_, args) =>
        {
            if (args.Key != VirtualKey.Enter || !Set.IsEnabled) return;
            args.Handled = true;
            await Guard(Change);
        };
        // Single-selection notifications can precede SelectedNode updates.
        Vars.SelectionChanged += (_, _) => DispatcherQueue.TryEnqueue(TreeSelection);
        Vars.Expanding += async (_, args) =>
        {
            if (TreeReady && session is { } d && phase == "paused")
                await Guard(() => FillBranch(d, args.Node, epoch));
        };
        TreeSelection();
    }

    TreeViewNode? editingNode;
    void TreeSelection()
    {
        if (!TreeReady)
        {
            Value.IsEnabled = Set.IsEnabled = false;
            editingNode = null;
            return;
        }
        var variable = SelectedVariable;
        var node = Vars.SelectedNode;
        if (editingNode != node) Value.Text = "";
        editingNode = node;
        bool editable = variable != null;
        Set.IsEnabled = Value.IsEnabled = editable;
        VariableEdit.Visibility = editable ? Visibility.Visible : Visibility.Collapsed;
        if (variable != null)
        {
            Value.PlaceholderText = T($"{variable.Name} új értéke", $"New value for {variable.Name}");
            AutomationProperties.SetName(Value, Value.PlaceholderText);
        }
    }

    // TreeView can bind a new container before releasing the previous one.
    // Share the data across containers, never a parented XAML element.
    sealed class VariableItem(MainWindow owner, DebugVariable value, bool readOnly)
    {
        public DebugVariable Current { get; private set; } = value;
        public WeakReference<Grid>? View { get; private set; }

        public Grid CreateView()
        {
            var row = owner.VariableRow(Current, readOnly);
            View = new(row);
            return row;
        }

        public void Update(DebugVariable next)
        {
            Current = next;
            if (View != null && View.TryGetTarget(out var row))
                owner.UpdateRow(row, next, readOnly);
        }
    }

    public static object TreeContent(object content) =>
        content is VariableItem item ? item.CreateView() : content;

    Grid VariableRow(DebugVariable v, bool readOnly)
    {
        var mono = new FontFamily("Cascadia Mono, Consolas");
        var row = new Grid { ColumnSpacing = 8, Margin = new Thickness(0, 4, 0, 4) };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(92) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        row.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        var label = new StackPanel();
        label.Children.Add(new TextBlock { Text = v.Name, FontFamily = mono, TextTrimming = TextTrimming.CharacterEllipsis });
        label.Children.Add(new TextBlock { Text = v.Type, FontSize = 12, TextWrapping = TextWrapping.Wrap, MaxLines = 2, TextTrimming = TextTrimming.CharacterEllipsis });
        row.Children.Add(label);
        var result = new TextBlock
        {
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
            TextWrapping = TextWrapping.Wrap,
            MaxLines = 2
        };
        Grid.SetColumn(result, 1);
        row.Children.Add(result);
        row.Tag = result;
        // A deep branch loses several indent levels' worth of space. Use
        // the next line for the value instead of squeezing it to zero width.
        row.SizeChanged += static (sender, args) =>
        {
            var panel = (Grid)sender;
            var key = (StackPanel)panel.Children[0];
            var field = (TextBlock)panel.Tag;
            bool narrow = args.NewSize.Width < 176;
            if ((Grid.GetRow(field) == 1) == narrow) return;
            Grid.SetColumnSpan(key, narrow || field.Visibility == Visibility.Collapsed ? 2 : 1);
            Grid.SetColumnSpan(field, narrow ? 2 : 1);
            Grid.SetColumn(field, narrow ? 0 : 1);
            Grid.SetRow(field, narrow ? 1 : 0);
            panel.ColumnDefinitions[0].Width = narrow ? new GridLength(0) : new GridLength(92);
        };
        UpdateRow(row, v, readOnly);
        return row;
    }

    void UpdateRow(Grid row, DebugVariable v, bool readOnly)
    {
        bool missing = v.Value is "<uninitialized>" or "<nincs érték>";
        string value = missing ? T("Nincs érték", "Not set") : v.Value;
        var result = (TextBlock)row.Tag;
        result.Text = v.Type == value ? "" : value;
        result.Visibility = result.Text.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        // Aggregate values often repeat the type. Give that type the whole
        // width instead of truncating the dimensions next to a blank column.
        Grid.SetColumnSpan((StackPanel)row.Children[0], result.Visibility == Visibility.Collapsed || Grid.GetRow(result) == 1 ? 2 : 1);
        result.FontFamily = new FontFamily(missing ? "Segoe UI" : "Cascadia Mono, Consolas");
        result.FontSize = missing ? 13 : 14;
        var description = $"{v.Name} ({v.Type})\n{value}";
        if (readOnly) description += "\n" + T("Csak olvasható", "Read only");
        ToolTipService.SetToolTip(row, description);
        AutomationProperties.SetName(row, description);
    }

    void ShowEmptyInspector()
    {
        VariablesHint.Text = T("Az értékek a program megállásakor jelennek meg.",
            "Values appear when execution pauses.");
        VariablesHint.Visibility = Visibility.Visible;
    }

    async Task LabelRunningSnapshot(int version)
    {
        await Task.Delay(170);
        if (closed || epoch != version || TreeReady || phase != "running") return;
        if (Vars.RootNodes.Count > 0) VarsLabel.Text = T("Előző megállás értékei", "Last paused values");
        VariableEdit.Visibility = Visibility.Collapsed;
        WatchResult.Text = "";
    }

    void ClearTree()
    {
        if (TreeReady)
        {
            expandedPaths.Clear();
            foreach (var (node, branch) in branches)
                if (node.IsExpanded) expandedPaths.Add(branch.Path);
            selectionPath = Vars.SelectedNode is { } n && branches.TryGetValue(n, out var item) ? item.Path : null;
        }
        TreeReady = false;
        Vars.IsHitTestVisible = false;
        if (phase == "idle")
        {
            treeFrame = null;
            expandedPaths.Clear();
            selectionPath = null;
            branches.Clear();
            Vars.RootNodes.Clear();
            VarsLabel.Text = T("Változók és konstansok", "Variables and constants");
            ShowEmptyInspector();
            VariableEdit.Visibility = Visibility.Collapsed;
        }
        else if (phase == "running") _ = LabelRunningSnapshot(epoch);
        TreeSelection();
    }

    // Fetch every expanded branch before touching the visible tree. During
    // this interval TreeReady prevents interaction with expired DAP handles.
    sealed record RowData(string Title, Branch Data, List<RowData>? Children = null);

    async Task LoadTree(DebugSession d, DebugFrame frame, int version)
    {
        if (version != epoch || session != d) return;
        var key = (frame.Name, Frames.Items.Count - Frames.SelectedIndex);
        bool restore = treeFrame == key;
        if (!restore)
        {
            expandedPaths.Clear();
            selectionPath = null;
        }
        var scopes = await d.Scopes(frame.Id);
        if (version != epoch || session != d) return;
        var pending = new List<RowData>();
        foreach (var scope in scopes)
        {
            if (scope.Count == 0) continue;
            string path = scope.ReadOnly ? "const" : "local";
            var data = new Branch(path, scope.ReadOnly, scope.Reference, 0, scope.Count);
            var children = !restore || expandedPaths.Contains(path) ? await ReadChildren(d, data, version) : null;
            if (version != epoch || session != d) return;
            pending.Add(new RowData($"{scope.Name} ({scope.Count})", data, children));
        }
        if (!restore)
        {
            Vars.RootNodes.Clear();
            branches.Clear();
        }
        treeFrame = key;
        ApplyRows(Vars.RootNodes, pending);
        VarsLabel.Text = T("Változók és konstansok", "Variables and constants");
        VariablesHint.Visibility = pending.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        VariablesHint.Text = T("Ebben a hívásban nincs változó vagy konstans.", "This frame has no variables or constants.");
        Vars.IsHitTestVisible = true;
        TreeReady = true;
        if (selectionPath != null && branches.FirstOrDefault(e => e.Value.Path == selectionPath).Key is { } match &&
            Vars.SelectedNode != match) Vars.SelectedNode = match;
        TreeSelection();
    }

    void Forget(TreeViewNode node)
    {
        foreach (var child in node.Children) Forget(child);
        branches.Remove(node);
    }

    void ApplyRows(IList<TreeViewNode> nodes, List<RowData> rows)
    {
        // Preserve the actual containers, selection and viewport on F10 and
        // setVariable. Only changed values need a new text layout.
        for (int i = 0; i < rows.Count; i++)
        {
            var row = rows[i];
            var b = row.Data;
            var node = i < nodes.Count ? nodes[i] : null;
            if (node != null)
            {
                var old = branches[node];
                if (old.Path != b.Path || old.Variable?.Type != b.Variable?.Type ||
                   (b.Variable == null && !Equals(node.Content, row.Title)))
                {
                    Forget(node);
                    nodes.RemoveAt(i);
                    node = null;
                }
                else if (b.Variable is { } v && v.Value != old.Variable?.Value)
                    ((VariableItem)node.Content).Update(v);
            }
            bool added = node == null;
            node ??= new TreeViewNode { Content = b.Variable is { } variable ? new VariableItem(this, variable, b.ReadOnly) : row.Title };
            branches[node] = b;
            if (row.Children != null || node.Children.Count > 0) ApplyRows(node.Children, row.Children ?? []);
            node.HasUnrealizedChildren = row.Children == null && b.Reference > 0 && b.Count > 0;
            if (node.IsExpanded != (node.Children.Count > 0)) node.IsExpanded = node.Children.Count > 0;
            if (added) nodes.Insert(i, node);
        }
        while (nodes.Count > rows.Count)
        {
            Forget(nodes[nodes.Count - 1]);
            nodes.RemoveAt(nodes.Count - 1);
        }
    }

    async Task<List<RowData>> ReadChildren(DebugSession d, Branch b, int version)
    {
        var result = new List<RowData>();
        const long page = DebugSession.PageSize;
        if (b.Count > page)
        {
            long step = page;
            while ((b.Count - 1) / step >= page) step *= page;
            for (long offset = 0; offset < b.Count;)
            {
                long start = b.Start + offset;
                long size = Math.Min(step, b.Count - offset);
                string label = $"[{start + 1}…{start + size}]";
                result.Add(new RowData(label, new Branch($"{b.Path}/@{start}", b.ReadOnly, b.Reference, start, size)));
                offset += size;
            }
        }
        else
        {
            foreach (var v in await d.Children(b.Reference, b.Start))
                result.Add(new RowData(v.Name, new Branch($"{b.Path}/{v.Name}", b.ReadOnly, v.Reference, 0, v.ChildCount, v)));
        }
        for (int i = 0; i < result.Count; i++)
        {
            if (version != epoch || session != d) break;
            var row = result[i];
            if (row.Data.Reference > 0 && row.Data.Count > 0 && expandedPaths.Contains(row.Data.Path))
                result[i] = row with { Children = await ReadChildren(d, row.Data, version) };
        }
        return result;
    }

    async Task FillBranch(DebugSession d, TreeViewNode node, int version)
    {
        if (!branches.TryGetValue(node, out var b) || b.Busy || !node.HasUnrealizedChildren) return;
        b.Busy = true;
        try
        {
            var rows = await ReadChildren(d, b, version);
            if (version != epoch || session != d || !TreeReady || !branches.ContainsKey(node)) return;
            ApplyRows(node.Children, rows);
            node.HasUnrealizedChildren = false;
        }
        catch (Exception) when (version != epoch || session != d || !branches.ContainsKey(node))
        {
            // Resume, stop and frame changes invalidate in-flight requests.
        }
        finally { b.Busy = false; }
    }

    Action BeginDebugStability(Action<bool, string> check)
    {
        SelectFirstVariable();
        var root = Vars.RootNodes[0];
        var selected = Vars.SelectedNode;
        var content = selected.Content;
        int previousParent = SelectedVariable!.Parent;
        bool focused = Watch.Focus(FocusState.Programmatic);
        return () =>
        {
            check(!focused || Watch.FocusState != FocusState.Unfocused, "F10 retains watch focus");
            check(Vars.RootNodes[0] == root && Vars.SelectedNode == selected && ReferenceEquals(content, selected.Content),
                "F10 preserves tree, selection and row");
            check(SelectedVariable?.Value == "10" && SelectedVariable.Parent != previousParent &&
                content is VariableItem item && item.View != null && item.View.TryGetTarget(out var view) && AutomationProperties.GetName(view).Contains("10"), "F10 fresh DAP handles and displayed value");
        };
    }

    void SelectFirstVariable()
    {
        Vars.SelectedNode = branches.First(x => !x.Value.ReadOnly && x.Value.Variable != null).Key;
        TreeSelection();
    }

    async Task TestTree(Action<bool, string> check)
    {
        TreeViewNode FindNode(string name) => branches.First(e => e.Value.Variable?.Name == name).Key;
        async Task OpenNode(TreeViewNode node)
        {
            Vars.Expand(node);
            for (int i = 0; i < 120 && node.Children.Count == 0; i++) await Task.Delay(20);
            if (node.Children.Count == 0) throw new Exception("No children: " + node.Content);
        }
        async Task SelectNode(TreeViewNode node)
        {
            // Let the virtualized rows attach after expanding a branch.
            await Task.Delay(60);
            Vars.SelectedNode = node;
            for (int i = 0; i < 100; i++)
            {
                if (Vars.SelectedNode == node && editingNode == node) return;
                await Task.Delay(20);
            }
            throw new Exception($"Selection failed for {branches[node].Path}");
        }
        check(TreeReady && Vars.RootNodes.Count == 2, "debug scopes");
        var limit = FindNode("LIMIT");
        await SelectNode(limit);
        check(limit.Content is VariableItem data && data.View != null && data.View.TryGetTarget(out var g) && AutomationProperties.GetName(g).Contains("205") &&
            branches[limit].Variable!.Value == "205" && SelectedVariable == null && !Set.IsEnabled && !Value.IsEnabled &&
            VariableEdit.Visibility == Visibility.Collapsed, "constant read-only");
        var scale = FindNode("SCALE");
        await OpenNode(scale);
        var last = scale.Children.Last();
        if (branches[last].Reference != 0) { await OpenNode(last); last = last.Children.Last(); }
        await SelectNode(last);
        check(branches[last].Variable!.Value == "4" && SelectedVariable == null, "constant matrix read-only");
        var rows = FindNode("ROWS");
        await OpenNode(rows);
        check(rows.Children.Count == 3 && rows.Children[0].Children.Count == 0, "lazy pages");
        var tail = rows.Children.Last();
        await OpenNode(tail);
        check(tail.Children.Count == 5 && branches[tail].Start == 200, "last page");
        var row = FindNode("[201]");
        await OpenNode(row);
        var field = row.Children.Single(n => branches[n].Variable?.Name == "X");
        await SelectNode(field);
        check(SelectedVariable?.Value == "42" && Set.IsEnabled && Value.IsEnabled &&
            VariableEdit.Visibility == Visibility.Visible && Value.PlaceholderText.Contains("X"), "nested field editable");
        Value.Text = "43";
        await Change();
        check(Vars.SelectedNode == field && FindNode("[201]") == row && FindNode("ROWS") == rows, "nested edit retains row containers");
        check(TreeReady && SelectedVariable?.Name == "X" && SelectedVariable.Value == "43" && FindNode("[201]").IsExpanded,
            "tree refresh after nested edit");
    }
}
