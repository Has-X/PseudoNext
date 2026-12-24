using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;

namespace PszKod;

public sealed partial class MainWindow
{
    // Both stock samples declare ADDITEM(P, S) and a separate COST(P).
    async Task TestSignature(Action<bool, string> check)
    {
        string original = Editor.Text;
        int section = current.Section, scope = current.Scope;
        const string call = "ADDITEM(SUM, LIST[I], 1)";
        const string signature = "ADDITEM(S, PRODUCT, BONUS)";
        static void Press(Button button) =>
            ((IInvokeProvider)new ButtonAutomationPeer(button).GetPattern(PatternInterface.Invoke)).Invoke();

        async Task Edit(bool apply)
        {
            ContentDialog? modal = null;
            var task = RoutineForm(1, d => modal = d);
            try
            {
                for (int i = 0; i < 100 && modal == null && !task.IsCompleted; i++) await Task.Delay(25);
                var dialog = modal ?? throw new Exception("Missing ADDITEM form");
                Button ButtonNamed(string name) => Descendants<Button>(dialog).First(b => b.Name == name && (name != "CloseButton" || Equals(b.Content, dialog.CloseButtonText)));
                TextBox[] Boxes(string tag) => Descendants<TextBox>(dialog).Where(b => b.Tag as string == tag).ToArray();
                async Task Until(Func<bool> ready, string label)
                {
                    for (int i = 0; i < 240 && !task.IsCompleted && !ready(); i++) await Task.Delay(25);
                    if (task.IsCompleted || !ready())
                    {
                        var messages = Descendants<TextBlock>(dialog)
                            .Where(b => b.Visibility == Visibility.Visible && b.TextWrapping == TextWrapping.Wrap)
                            .Select(b => b.Text);
                        throw new Exception(label + " | " + string.Join(" | ", messages));
                    }
                }

                Press(Descendants<Button>(dialog).First(b => b.Tag as string == "param-down"));
                await Until(() => Boxes("parameter").FirstOrDefault()?.Text == "S", "move reference parameter");
                Boxes("parameter").Single(b => b.Text == "P").Text = "PRODUCT";
                Press(Descendants<Button>(dialog).Single(b => b.Tag as string == "add"));
                await Until(() => Boxes("parameter").Length == 3 && Boxes("argument").Length > 0, "new parameter controls");
                Boxes("parameter").Last().Text = "BONUS";
                Boxes("argument").Last().Text = "1";
                Boxes("body").Single().Text += "\rBONUS <- BONUS + 1";
                await Task.Yield();
                Press(ButtonNamed("PrimaryButton"));
                TextBlock? Preview() => Descendants<TextBlock>(dialog).FirstOrDefault(b => b.Tag as string == "signature-preview");
                await Until(() => Preview() != null && dialog.IsPrimaryButtonEnabled, "signature preview");
                check(Editor.Text == original && Preview()!.Text.Contains(call), "preview rewrites call without changing source");
                await Task.Delay(80);
                check(Preview()!.TextHighlighters.Count > 0, "highlighted preview");
                if (apply && Args.Contains("--capture")) await Capture("signature", dialog);
                if (!apply)
                {
                    Press(ButtonNamed("SecondaryButton"));
                    await Until(() => Boxes("parameter").Length == 3 && Boxes("argument").Length > 0, "back to signature");
                    check(Boxes("parameter").Select(b => b.Text).SequenceEqual(new[] { "S", "PRODUCT", "BONUS" }) &&
                        Boxes("argument").Last().Text == "1", "back preserves parameter order and argument");
                }
                Press(ButtonNamed(apply ? "PrimaryButton" : "CloseButton"));
                await task.WaitAsync(TimeSpan.FromSeconds(5));
            }
            finally { if (!task.IsCompleted) modal?.Hide(); }
        }

        await Edit(false);
        check(Editor.Text == original, "cancel signature change");
        await Edit(true);
        var changed = Editor.Text;
        check(changed.Contains(call) && changed.Contains(signature) && !changed.Contains("ADDITEM(LIST[I], SUM)"),
            "signature and call applied together");
        check(changed.Contains("S <- S + COST(PRODUCT)") && changed.Contains("PRODUCT.NAME, COST(PRODUCT)") &&
            changed.Contains("COST(P)\rreturn P.QTY * P.PRICE"), "rename scoped to ADDITEM body");
        await Run();
        check(Output.Text.Trim().EndsWith(T("Összesen", "Total") + " 520"), "updated reference call executed");
        Editor.Undo();
        check(Editor.Text == original, "single undo restores signature and calls");
        Editor.Redo();
        check(Editor.Text == changed, "single redo reapplies signature and calls");
        Editor.Undo();
        current.Scope = scope;
        current.Section = section;
        RefreshStructure();
        check(Editor.Text == original && outline.Source == original, "signature source and structure restored");
    }
}
