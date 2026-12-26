using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    // Transparent 14-DIP target above each slim, theme-aware grip.
    sealed partial class PanelGrip : ContentControl
    {
        public PanelGrip(bool side)
        {
            IsTabStop = true;
            UseSystemFocusVisuals = true;
            HorizontalContentAlignment = HorizontalAlignment.Stretch;
            VerticalContentAlignment = VerticalAlignment.Stretch;
            Content = new Border { Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
            ProtectedCursor = InputSystemCursor.Create(side ? InputSystemCursorShape.SizeWestEast : InputSystemCursorShape.SizeNorthSouth);
        }
    }

    double? temporaryOutputRatio;
    // Keep a separate choice for each width so resizing never overwrites the
    // normal splitter positions or the user's preference for a hidden sidebar.
    bool hideDock, showCompactSide;
    bool NarrowWorkspace => WorkspaceGrid.ActualWidth < 690;
    bool SideVisible => NarrowWorkspace ? showCompactSide : !hideDock;
    (bool narrow, bool visible)? previousLayout;
    (bool compact, bool icons)? commandLayout;
    bool outputHidden;

    void SetSideVisible(bool visible)
    {
        if (NarrowWorkspace) showCompactSide = visible;
        else hideDock = !visible;
        ApplyPanels();
        if (visible) (DebugPane.Visibility == Visibility.Visible ? DebugMode : StructureMode).Focus(FocusState.Keyboard);
        else if (request != "") Reply.Focus(FocusState.Programmatic);
        else Editor.Focus(FocusState.Programmatic);
    }

    void PanelLabel()
    {
        ViewChanged?.Invoke();
        string label = SideVisible ? T("Oldalsáv bezárása", "Close sidebar") : T("Oldalsáv megnyitása", "Open sidebar");
        AutomationProperties.SetName(PanelButton, label);
        AutomationProperties.SetName(ReturnToEditor, T("Vissza a kódhoz", "Back to code"));
        ToolTipService.SetToolTip(ReturnToEditor, T("Vissza a kódhoz", "Back to code") + "   Esc");
        ToolTipService.SetToolTip(PanelButton, label + "   Ctrl+B");
        PanelIcon.Glyph = SideVisible ? "\uE89F" : "\uE8A0";
    }

    void AdaptCommands(double width)
    {
        bool compact = width < 650;
        bool icons = width < 480;
        if (commandLayout == (compact, icons)) return;
        commandLayout = (compact, icons);
        SetResultTabLabels();
        Tabs.Spacing = compact ? 0 : 4;
        foreach (var button in tabs) button.Padding = compact ? new Thickness(6, 6, 6, 6) : new Thickness(11, 6, 11, 6);
    }

    void ToggleOutput(bool hidden)
    {
        if (hidden && live) return;
        outputHidden = hidden;
        Lower.Visibility = hidden && (prefs.HiddenPanels & 2) != 0 ? Visibility.Collapsed : Visibility.Visible;
        OutputHandle.Visibility = BottomContent.Visibility = hidden ? Visibility.Collapsed : Visibility.Visible;
        OutputChevron.Glyph = hidden ? "\uE70E" : "\uE70D";
        Lower.RowSpacing = hidden ? 0 : 6;
        CollapseOutput.IsEnabled = !live;
        ApplyPanels();
        OutputLabel();
    }

    void OutputLabel()
    {
        ViewChanged?.Invoke();
        string label = outputHidden ? T("Alsó panel megnyitása", "Expand panel") : T("Alsó panel összecsukása", "Collapse panel");
        AutomationProperties.SetName(CollapseOutput, label);
        ToolTipService.SetToolTip(CollapseOutput, label + "   Ctrl+J");
    }

    void SetupPanels()
    {
        ReturnToEditor.Click += (_, _) => { SetSideVisible(false); PanelButton.Focus(FocusState.Programmatic); };
        InstallGrip(SideHandle, true);
        InstallGrip(OutputHandle, false);
        Bind("sidebar", PanelButton, () => T("Oldalsáv", "Sidebar"), () =>
        {
            SetSideVisible(!SideVisible);
            return Task.CompletedTask;
        }, VirtualKey.B, VirtualKeyModifiers.Control);
        Root.KeyDown += (_, e) =>
        {
            if (e.Handled || e.Key != VirtualKey.Escape || !NarrowWorkspace || !SideVisible || ReadingKey) return;
            SetSideVisible(false);
            e.Handled = true;
        };
        TerminalBar.RegisterPropertyChangedCallback(UIElement.VisibilityProperty, (_, _) =>
        {
            if (TerminalBar.Visibility == Visibility.Visible && showCompactSide)
            {
                showCompactSide = false;
                ApplyPanels();
            }
        });
        LocalizePanels();
        WorkspaceGrid.SizeChanged += (_, _) => ApplyPanels();
        Bind("outputPanel", CollapseOutput, () => T("Alsó panel", "Bottom panel"), () =>
        {
            ToggleOutput(!outputHidden); return Task.CompletedTask;
        }, VirtualKey.J, VirtualKeyModifiers.Control);
        OutputLabel();
        ApplyPanels();
    }

    void LocalizePanels()
    {
        PanelLabel();
        OutputLabel();
        commandLayout = null;
        void Label(Grid host, string name, string keys)
        {
            var control = (PanelGrip)host.Children[1];
            string help = T($"Húzás vagy {keys}, Alaphelyzet dupla kattintással vagy a Home billentyűvel",
                $"Drag or use {keys}, Double-click or press Home to reset");
            AutomationProperties.SetName(control, name);
            AutomationProperties.SetHelpText(control, help);
            ToolTipService.SetToolTip(control, name + "\n" + help);
        }
        Label(SideHandle, T("Oldalsáv szélessége", "Sidebar width"), "← →");
        Label(OutputHandle, T("Kimeneti panel magassága", "Output panel height"), "↑ ↓");
    }

    void TemporaryOutput(double? ratio)
    {
        if (temporaryOutputRatio == ratio) return;
        temporaryOutputRatio = ratio;
        ApplyPanels();
    }

    double BoundPanel(bool side, double value)
    {
        double available = side ? WorkspaceGrid.ActualWidth - 14 :
            WorkspaceGrid.ActualHeight - 14;
        double floor = side ? 310 : live ? 136 : 96;
        double editor = side ? 360 : ScopeSlot.Visibility == Visibility.Visible ? 205 : 170;
        double limit = Math.Max(Math.Min(floor, Math.Max(0, available * .45)), available - editor);
        return Math.Clamp(Math.Round(value), Math.Min(floor, limit), limit);
    }

    // Window constraints are transient. Retain the preferred sizes so restoring
    // the window also restores the layout, without writing on every size event.
    void ApplyPanels()
    {
        if (WorkspaceGrid.ActualWidth <= 0 || WorkspaceGrid.ActualHeight <= 0) return;
        bool narrow = NarrowWorkspace, visible = SideVisible;
        bool docked = visible && !narrow;
        if (previousLayout != (narrow, visible))
        {
            if (!narrow) showCompactSide = false;
            previousLayout = (narrow, visible);
            WorkArea.Visibility = narrow && visible ? Visibility.Collapsed : Visibility.Visible;
            ReturnToEditor.Visibility = narrow && visible ? Visibility.Visible : Visibility.Collapsed;
            SidePanel.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
            SideHandle.Visibility = docked ? Visibility.Visible : Visibility.Collapsed;
            WorkspaceGrid.ColumnDefinitions[1].Width = new GridLength(docked ? 14 : 0);
            Grid.SetColumn(SidePanel, narrow ? 0 : 2);
            PanelLabel();
        }
        double height = prefs.OutputHeight;
        if (temporaryOutputRatio is { } ratio)
            height = Math.Max(height, Math.Clamp(Root.ActualHeight * ratio, 175, 490));
        var col = WorkspaceGrid.ColumnDefinitions[2];
        double width = docked ? BoundPanel(true, prefs.SideWidth) : 0;
        AdaptCommands(WorkspaceGrid.ActualWidth - width - (docked ? 14 : 0));
        if (col.Width.Value != width) col.Width = new GridLength(width);
        height = outputHidden ? 38 : BoundPanel(false, height);
        var rowHeight = outputHidden ? new GridLength(0) : new GridLength(1, GridUnitType.Star);
        if (Lower.RowDefinitions[1].Height != rowHeight) Lower.RowDefinitions[1].Height = rowHeight;
        if (Lower.Height != height) Lower.Height = height;
    }

    double PanelSize(bool side) => side ? WorkspaceGrid.ColumnDefinitions[2].Width.Value : Lower.Height;

    void SetPanel(bool side, double? value)
    {
        if (!side && outputHidden) ToggleOutput(false);
        if (side) prefs.SideWidth = value.HasValue ? BoundPanel(true, value.Value) : 350;
        else
        {
            temporaryOutputRatio = null;
            prefs.OutputHeight = value.HasValue ? BoundPanel(false, value.Value) : 170;
        }
        ApplyPanels();
    }

    bool PanelKey(bool side, VirtualKey key)
    {
        if (key == VirtualKey.Home) SetPanel(side, null);
        else if (key == (side ? VirtualKey.Left : VirtualKey.Up)) SetPanel(side, PanelSize(side) + 16);
        else if (key == (side ? VirtualKey.Right : VirtualKey.Down)) SetPanel(side, PanelSize(side) - 16);
        else return false;
        return true;
    }

    void InstallGrip(Grid host, bool side)
    {
        var control = new PanelGrip(side);
        host.Children.Add(control);
        var mark = (Border)host.Children[0];
        bool hover = false, changed = false;
        uint? pointer = null;
        double origin = 0;
        void Highlight() => mark.Opacity = hover || pointer != null || control.FocusState == FocusState.Keyboard ? 1 : .84;
        control.GotFocus += (_, _) => Highlight();
        control.LostFocus += (_, _) => Highlight();
        control.PointerEntered += (_, _) => { hover = true; Highlight(); };
        control.PointerExited += (_, _) => { hover = false; Highlight(); };
        double Coordinate(Microsoft.UI.Xaml.Input.PointerRoutedEventArgs e)
        {
            var p = e.GetCurrentPoint(WorkspaceGrid).Position;
            return side ? p.X : p.Y;
        }
        control.PointerPressed += (_, e) =>
        {
            if (pointer != null || !e.GetCurrentPoint(control).Properties.IsLeftButtonPressed) return;
            if (!control.CapturePointer(e.Pointer)) return;
            pointer = e.Pointer.PointerId;
            control.Focus(FocusState.Pointer);
            changed = false;
            origin = Coordinate(e) + PanelSize(side);
            Highlight();
            e.Handled = true;
        };
        control.PointerMoved += (_, e) =>
        {
            if (e.Pointer.PointerId != pointer) return;
            double size = origin - Coordinate(e);
            if (Math.Abs(size - PanelSize(side)) < 1) return;
            SetPanel(side, size);
            changed = true;
            e.Handled = true;
        };
        void Finish(uint id)
        {
            if (pointer != id) return;
            pointer = null;
            Highlight();
            if (changed) SaveSettings();
        }
        control.PointerReleased += (_, e) =>
        {
            Finish(e.Pointer.PointerId);
            control.ReleasePointerCapture(e.Pointer);
        };
        control.PointerCaptureLost += (_, e) => Finish(e.Pointer.PointerId);
        control.PointerCanceled += (_, e) => Finish(e.Pointer.PointerId);
        control.DoubleTapped += (_, e) => { SetPanel(side, null); SaveSettings(); e.Handled = true; };
        control.PreviewKeyDown += (_, e) =>
        {
            if (!PanelKey(side, e.Key)) return;
            e.Handled = true;
            SaveSettings();
        };
    }

    async Task TestPanels(Action<bool, string> check)
    {
        var width = prefs.SideWidth;
        var height = prefs.OutputHeight;
        try
        {
            ApplyPanels();
            check(AutomationProperties.GetName(SideHandle.Children[1]) == T("Oldalsáv szélessége", "Sidebar width")
                && ((PanelGrip)OutputHandle.Children[1]).IsTabStop, "accessible splitter");
            SetPanel(true, 398); SetPanel(false, 218);
            await Task.Delay(60);
            check(Math.Abs(SideHandle.ActualWidth - 14) < 2 && Math.Abs(Lower.ActualHeight - BoundPanel(false, 218)) < 2
                && PanelSize(true) == BoundPanel(true, 398), "splitter layout");
            var before = PanelSize(true);
            check(PanelKey(true, VirtualKey.Right) && PanelSize(true) == BoundPanel(true, before - 16)
                && !PanelKey(true, VirtualKey.Down), "sidebar keys");
            before = PanelSize(false);
            check(PanelKey(false, VirtualKey.Down) && PanelSize(false) == BoundPanel(false, before - 16), "output keys");
            SetPanel(true, 100000); SetPanel(false, 100000);
            check(PanelSize(true) < WorkspaceGrid.ActualWidth && PanelSize(false) < WorkspaceGrid.ActualHeight, "splitter limits");
            PanelKey(true, VirtualKey.Home); PanelKey(false, VirtualKey.Home);
            check(prefs.SideWidth == 350 && prefs.OutputHeight == 170, "splitter reset");
            TemporaryOutput(.44); TemporaryOutput(null);
            check(PanelSize(false) == BoundPanel(false, 170) && prefs.OutputHeight == 170, "terminal restores preferred height");
        }
        finally
        {
            prefs.SideWidth = width; prefs.OutputHeight = height;
            TemporaryOutput(null);
        }
    }
}
