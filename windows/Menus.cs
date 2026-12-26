using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace PszKod;

public sealed partial class MainWindow
{
    readonly MenuFlyoutItem TerminalRun = new() { Icon = Glyph("\uE756"), KeyboardAcceleratorTextOverride = "Ctrl+Enter" };
    readonly List<Control> editItems = [];

    event Action? ViewChanged;

    void SetupMenus()
    {
        Localize(() =>
        {
            FileMenu.Title = T("Fájl", "File");
            EditMenu.Title = T("Szerkesztés", "Edit");
            SearchMenu.Title = T("Keresés", "Search");
            ViewMenu.Title = T("Nézet", "View");
            RunMenu.Title = "Program";
        });
        void Mirror(MenuBarItem menu, string id, Func<string> label, string shortcut, string glyph)
        {
            var control = buttons[id];
            var item = new MenuFlyoutItem { Icon = Glyph(glyph), KeyboardAcceleratorTextOverride = shortcut, IsEnabled = control.IsEnabled };
            control.RegisterPropertyChangedCallback(Control.IsEnabledProperty, (_, _) => item.IsEnabled = control.IsEnabled);
            Localize(() => item.Text = label());
            if (menu == ViewMenu) ViewChanged += () => item.Text = label();
            item.Click += async (_, _) => { if (control.IsEnabled) await Guard(commands[id]); };
            menu.Items.Add(item);
        }
        void History(bool redo)
        {
            var item = new MenuFlyoutItem { Icon = Glyph(redo ? "\uE7A6" : "\uE7A7"), KeyboardAcceleratorTextOverride = redo ? "Ctrl+Y" : "Ctrl+Z" };
            Localize(() => item.Text = redo ? T("Újra", "Redo") : T("Visszavonás", "Undo"));
            item.Click += (_, _) =>
            {
                Editor.Focus(FocusState.Programmatic);
                if (redo) Editor.Redo(); else Editor.Undo();
            };
            editItems.Add(item);
            EditMenu.Items.Insert(0, item);
        }
        EditMenu.Items.Insert(0, new MenuFlyoutSeparator());
        var selectAll = new MenuFlyoutItem { Icon = Glyph("\uE8B3"), KeyboardAcceleratorTextOverride = "Ctrl+A" };
        Localize(() => selectAll.Text = T("Összes kijelölése", "Select all"));
        selectAll.Click += (_, _) => { Editor.Focus(FocusState.Programmatic); Editor.SelectAll(); };
        EditMenu.Items.Insert(0, selectAll);
        History(true); History(false);
        Mirror(ViewMenu, "sidebar", () => SideVisible ? T("Oldalsáv elrejtése", "Hide sidebar") : T("Oldalsáv mutatása", "Show sidebar"), "Ctrl+B", "\uE89F");
        Mirror(ViewMenu, "outputPanel", () => outputHidden ? T("Alsó panel mutatása", "Show bottom panel") : T("Alsó panel elrejtése", "Hide bottom panel"), "Ctrl+J", "\uE8A1");
        Mirror(RunMenu, "run", () => T("Futtatás", "Run"), "Ctrl+F5", "\uE768");
        RunMenu.Items.Add(TerminalRun);
        RunMenu.Items.Add(new MenuFlyoutSeparator());
        Mirror(RunMenu, "debug", () => T("Hibakeresés / folytatás", "Debug / continue"), "F5", "\uEBE8");
        Mirror(RunMenu, "stop", () => T("Leállítás", "Stop"), "Shift+F5", "\uE71A");
    }
}
