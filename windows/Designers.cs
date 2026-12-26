using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using static PszKod.Outline;

namespace PszKod;

public sealed partial class MainWindow
{
    readonly MenuFlyoutItem moveUp = new(), moveDown = new();

    void SetupDesigners()
    {
        void ButtonAction(MenuFlyoutItem button, Func<Task> action)
        {
            button.Click += async (_, _) => await Guard(async () =>
            {
                if (!ReadyForDesign()) return;
                await action();
            });
        }
        void Item(MenuFlyoutItem item, Func<string> title, Func<Task> action)
        {
            Localize(() => item.Text = title());
            item.Click += async (_, _) => await Guard(async () =>
            {
                if (!ReadyForDesign() || current.Scope == 0) return;
                await action();
            });
            RoutineMenu.Items.Add(item);
        }

        ButtonAction(NewArray, () => ArrayForm(null));
        ButtonAction(NewRecord, () => RecordForm(null));
        ButtonAction(NewShort, () => SpecialType(false, null));
        ButtonAction(NewTyped, () => SpecialType(true, null));
        NewRoutine.Click += async (_, _) => await Guard(() => RoutineForm(-1));
        moveUp.Icon = Glyph("\uE74A"); moveDown.Icon = Glyph("\uE74B");
        Item(new() { Icon = new SymbolIcon(Symbol.Edit) }, () => T("Alprogram szerkesztése", "Edit routine"), () => RoutineForm(current.Scope));
        Item(moveUp, () => T("Feljebb", "Move up"), () => MoveRoutine(-1));
        Item(moveDown, () => T("Lejjebb", "Move down"), () => MoveRoutine(1));
        RoutineMenu.Items.Add(new MenuFlyoutSeparator());
        Item(new() { Icon = new SymbolIcon(Symbol.Delete) }, () => T("Alprogram törlése…", "Delete routine…"), RemoveRoutine);
    }

    bool ReadyForDesign()
    {
        if (phase != "idle") return false;
        if (Editor.Text != outline.Source)
        {
            RefreshStructure();
            Notify(T("A lista frissült. Válaszd ki újra a műveletet.", "List refreshed. Select the action again."));
            return false;
        }
        return outline.Scopes.Count > 0;
    }

    void UpdateDesigners()
    {
        TypeTools.Visibility = Category == Section.Types ? Visibility.Visible : Visibility.Collapsed;
        NewShort.IsEnabled = NewTyped.IsEnabled = NewRoutine.IsEnabled = NewArray.IsEnabled = NewRecord.IsEnabled = uiPhase == "idle" && outline.Scopes.Count > 0;
        RoutineTools.IsEnabled = NewRoutine.IsEnabled && current.Scope > 0;
        moveUp.IsEnabled = current.Scope > 1;
        moveDown.IsEnabled = current.Scope + 1 < outline.Scopes.Count;
    }

    Task EditSelected()
    {
        if (!ReadyForDesign() || Selected is not { Protected: false } entry) return Task.CompletedTask;
        if (Category == Section.Types)
        {
            if (RecordDetail(entry.Detail)) return RecordForm(entry);
            if (IsShortTextType(entry.Detail)) return SpecialType(false, entry);
            if (IsTypedFileType(entry.Detail)) return SpecialType(true, entry);
            if (IsArrayType(entry.Detail)) return ArrayForm(entry);
        }
        return Form(entry);
    }

    // Treat a routine as a block of whole lines. Keep the final line ending
    // of the file even when the last routine becomes an interior one.
    int RoutineEnd(int index) => index + 1 < outline.Scopes.Count
        ? outline.Scopes[index + 1].Header : outline.Lines.Length - (outline.Source.EndsWith('\r') ? 1 : 0);

    Task MoveRoutine(int direction)
    {
        int target = current.Scope + direction;
        if (phase != "idle" || current.Scope < 1 || target < 1 || target >= outline.Scopes.Count ||
            Math.Abs(direction) != 1 || Editor.Text != outline.Source) return Task.CompletedTask;
        int first = Math.Min(current.Scope, target);
        int a = outline.Scopes[first].Header, b = outline.Scopes[first + 1].Header, c = RoutineEnd(first + 1);
        int start = outline.Starts[a], end = outline.Starts[c - 1] + outline.Lines[c - 1].Length;
        string swapped = string.Join('\r', outline.Lines[b..c].Concat(outline.Lines[a..b]));
        Editor.ReplaceRange(start, end - start, swapped);
        current.Scope = target;
        RefreshStructure();
        GoToCode();
        return Task.CompletedTask;
    }

    async Task RemoveRoutine()
    {
        int index = current.Scope;
        if (index == 0) return;
        var source = outline;
        var routine = source.Scopes[index];
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Title = T("Alprogram törlése", "Delete routine"),
            Content = routine.Label + "\n\n" + T("A törlés a helyi változókra és a teljes kódblokkra is vonatkozik. A hívások megmaradnak.",
                "This removes the local declarations and the entire body. Calls remain in the source."),
            CloseButtonText = T("Mégse", "Cancel"),
            PrimaryButtonText = T("Törlés", "Delete"),
            DefaultButton = ContentDialogButton.Primary
        };
        if (await ShowDialog(dialog) != ContentDialogResult.Primary || source != outline || !ReadyForDesign()) return;
        DeleteRoutineBlock(index);
    }

    void DeleteRoutineBlock(int index)
    {
        if (index < 1 || index >= outline.Scopes.Count || phase != "idle" || Editor.Text != outline.Source) return;
        int start = outline.Starts[outline.Scopes[index].Header];
        int end = index + 1 < outline.Scopes.Count ? outline.Starts[outline.Scopes[index + 1].Header] : outline.Source.Length;
        Editor.ReplaceRange(start, end - start, "");
        current.Scope = index - 1;
        RefreshStructure();
        GoToCode();
    }
}
