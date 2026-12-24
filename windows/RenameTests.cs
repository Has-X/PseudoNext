using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;

namespace PszKod;

public sealed partial class MainWindow
{
    // Exercise the real record designer on the open stock_hu / stock_en sample.
    async Task TestFieldRename(Action<bool, string> check)
    {
        string original = Editor.Text;
        int section = current.Section;
        string expected = original.Replace("  QTY ", "  AMOUNT ").Replace(".QTY", ".AMOUNT");
        static void Press(ContentDialog dialog, string name)
        {
            var button = Descendants<Button>(dialog).First(b => b.Name == name && (name != "CloseButton" || Equals(b.Content, dialog.CloseButtonText)));
            ((IInvokeProvider)new ButtonAutomationPeer(button).GetPattern(PatternInterface.Invoke)).Invoke();
        }

        async Task Edit(bool apply)
        {
            current.Section = (int)Outline.Section.Types;
            RefreshStructure();
            ContentDialog? modal = null;
            var task = RecordForm(outline.Types.Single(t => t.Id == "ITEM"), d => modal = d);
            try
            {
                for (int i = 0; i < 100 && modal == null && !task.IsCompleted; i++) await Task.Delay(25);
                var dialog = modal ?? throw new Exception("Missing ITEM record form");
                var qty = Descendants<TextBox>(dialog).Single(b => b.Tag as string == "record-field" && b.Text == "QTY");
                qty.Text = "AMOUNT";
                await Task.Yield();
                Press(dialog, "PrimaryButton");
                bool Ready() => dialog.PrimaryButtonText == T("Átnevezés", "Rename") && dialog.IsPrimaryButtonEnabled &&
                    Descendants<TextBlock>(dialog).Any(b => b.Tag as string == "rename-preview");
                for (int i = 0; i < 240 && !task.IsCompleted && !Ready(); i++) await Task.Delay(25);
                check(!task.IsCompleted && Ready() && Editor.Text == original, "rename preview before applying");
                var preview = Descendants<TextBlock>(dialog).Single(b => b.Tag as string == "rename-preview");
                check(preview.Visibility == Visibility.Visible && preview.Text.Contains("LIST[1].AMOUNT") &&
                    preview.Text.Contains("LIST[2].AMOUNT") && preview.Text.Contains("P.AMOUNT") &&
                    preview.Text.Contains("18") && preview.Text.Contains("21") && preview.Text.Contains("42"),
                    "rename preview includes numbered array and parameter references");
                if (apply && Args.Contains("--capture")) await Capture("rename", dialog);
                if (!apply)
                {
                    Press(dialog, "SecondaryButton");
                    for (int i = 0; i < 100 && !Descendants<TextBox>(dialog).Any(b => b.Text == "AMOUNT"); i++) await Task.Delay(25);
                    check(Descendants<TextBox>(dialog).Any(b => b.Text == "AMOUNT") && Editor.Text == original, "preview back preserves draft");
                }
                Press(dialog, apply ? "PrimaryButton" : "CloseButton");
                await task.WaitAsync(TimeSpan.FromSeconds(5));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }

        async Task CodeRename()
        {
            Editor.Select(original.LastIndexOf("P.PRICE", StringComparison.Ordinal) + 2, 0);
            await Assist("references");
            check(links.Length == 4, "field references from parameter");
            string price = T("Egységár", "UnitPrice");
            ContentDialog? modal = null;
            var task = Assist("rename", opened: d => modal = d);
            try
            {
                for (int i = 0; i < 180 && modal == null && !task.IsCompleted; i++) await Task.Delay(25);
                var prompt = modal ?? throw new Exception("Missing F2 input");
                var box = (TextBox)prompt.Content;
                check(box.Text == "PRICE", "F2 identifier");
                box.Text = price;
                Press(prompt, "PrimaryButton");
                for (int i = 0; i < 180 && modal == prompt && !task.IsCompleted; i++) await Task.Delay(25);
                check(modal != prompt && Editor.Text == original && Descendants<TextBlock>(modal!).Any(
                    b => b.Tag as string == "rename-preview" && b.Text.Contains("P." + price)), "F2 preview");
                Press(modal!, "PrimaryButton");
                await task.WaitAsync(TimeSpan.FromSeconds(5));
                check(Editor.Text == original.Replace("PRICE", price), "field rename from code");
                Editor.Undo(); RefreshStructure(); Tab(0);
                check(Editor.Text == original, "code rename single undo");
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }
        await Edit(false);
        check(Editor.Text == original, "cancel field rename");
        await Edit(true);
        check(Editor.Text == expected, "rename declaration and all stock references");
        await Run();
        check(Output.Text.Trim().EndsWith(T("Összesen", "Total") + " 520"), "renamed stock executed");
        Editor.Undo();
        check(Editor.Text == original, "single undo restores stock source");
        Editor.Redo();
        check(Editor.Text == expected, "single redo restores renamed field");
        Editor.Undo();
        current.Section = section;
        RefreshStructure();
        check(Editor.Text == original && outline.Source == original, "stock source and structure restored");
        await CodeRename();
    }
}
