using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;

namespace PszKod;

public sealed partial class MainWindow
{
    static IEnumerable<T> Descendants<T>(DependencyObject root) where T : DependencyObject
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(root); i++)
        {
            var child = VisualTreeHelper.GetChild(root, i);
            if (child is T match) yield return match;
            foreach (var value in Descendants<T>(child)) yield return value;
        }
    }

    async Task TestForm(params string[] values)
    {
        ContentDialog? modal = null;
        var task = Form(null, d => modal = d);
        try
        {
            for (int i = 0; i < 80 && modal == null; i++) await Task.Delay(30);
            if (modal == null) throw new Exception("Dialog missing");
            TextBox Field(string tag) => Descendants<TextBox>(modal).Single(t => t.Tag as string == tag);
            Field("identifier").Text = values[0];
            if (Category == Outline.Section.Constants) Field("value").Text = values[1];
            else
            {
                var picker = Descendants<ComboBox>(modal).Single(c => c.Tag as string == "type");
                if (Category == Outline.Section.Variables)
                {
                    Field("description").Text = values[1];
                    picker.SelectedItem = values[2];
                    var role = Descendants<ComboBox>(modal).Single(c => c.Tag as string == "role");
                    role.SelectedItem = role.Items.Cast<ComboBoxItem>().Single(item => (string)item.Tag == values[3]);
                    if (Args.Contains("--capture")) await Capture("variable", modal);
                }
                else picker.Text = values[1];
            }
            var button = Descendants<Button>(modal).First(b => b.Name == "PrimaryButton");
            var peer = new ButtonAutomationPeer(button);
            ((IInvokeProvider)peer.GetPattern(PatternInterface.Invoke)).Invoke();
            await task.WaitAsync(TimeSpan.FromSeconds(4));
        }
        finally { if (!task.IsCompleted) modal?.Hide(); }
    }

    async Task TestCloseGroup(Action<bool, string> check)
    {
        var original = current;
        var folder = Directory.CreateTempSubdirectory("pn-close-");
        try
        {
            foreach (string label in new[] { T("Pontszám.txt", "Score.txt"), T("Készlet.txt", "Stock.txt") })
            {
                AddDocument(EditorTemplate(), label, Path.Combine(folder.FullName, label), "\r\n");
                Editor.Text += "/* " + label + " */";
            }
            var last = current;
            async Task<bool> Answer(string buttonName)
            {
                ContentDialog? modal = null;
                var task = ConfirmChanges(Unsaved(), d => modal = d);
                try
                {
                    await Task.Delay(350);
                    var rows = (StackPanel)((ScrollViewer)modal!.Content).Content;
                    check(rows.Children.Count == 2 && modal.PrimaryButtonText == T("Mind mentése", "Save all"), "one prompt for two tabs " + buttonName);
                    if (buttonName == "CloseButton" && Args.Contains("--capture")) await Capture("close", modal);
                    var button = Descendants<Button>(modal).First(b => b.Name == buttonName);
                    ((IInvokeProvider)new ButtonAutomationPeer(button).GetPattern(PatternInterface.Invoke)).Invoke();
                    return await task.WaitAsync(TimeSpan.FromSeconds(6));
                }
                finally { if (!task.IsCompleted) modal?.Hide(); }
            }
            check(!await Answer("CloseButton") && current == last && Unsaved().Length == 2, "cancel retains both changes and focus");
            check(await Answer("SecondaryButton") && !folder.EnumerateFiles().Any(), "discard all writes nothing");
            check(await Answer("PrimaryButton") && Unsaved().Length == 0 && folder.EnumerateFiles().Count() == 2, "save both files");
            Editor.Text += "/* saved */";
            check(FileMenu.Items.Count(item => ReferenceEquals(item, buttons["save"])) == 1, "one file save command");
            await commands["save"]();
            check(!Dirty && File.ReadAllText(path!, legacy).Contains("/* saved */"), "file menu save");
            await CloseDocument(current);
            await CloseDocument(current);
            check(current == original, "close group cleanup");
        }
        finally { folder.Delete(true); }
    }

    // Runs inside the real WinUI dispatcher, using the same handlers as the command bar.
    async Task Test()
    {
        string log = Path.Combine(AppContext.BaseDirectory, $"test-{lang}.log");
        void Log(string msg) => File.AppendAllText(log, msg + Environment.NewLine);
        void Check(bool ok, string label)
        {
            if (!ok) throw new Exception($"{label} | {Status.Text} | {Output.Text.Trim()}");
            Log("OK " + label);
        }
        async Task Click(string id)
        {
            if (!buttons[id].IsEnabled) throw new Exception("disabled " + id);
            await commands[id]();
        }
        async Task Wait(Func<bool> ready, string label)
        {
            for (int i = 0; i < 150 && !ready(); i++) await Task.Delay(35);
            Check(ready(), label + " " + phase + " " + WatchResult.Text);
        }
        Task At(int line) => Wait(() => phase == "paused" && Line == line && TreeReady, "pause " + line);
        string file = Path.Combine(Path.GetTempPath(), $"példa {Guid.NewGuid():N}.txt");
        try
        {
            File.WriteAllText(log, lang + Environment.NewLine);
            await Task.Delay(200);
            await New();
            await Click("terminal");
            Check(Notice.IsOpen && phase == "idle" && snapshot == null, "empty program feedback");
            Notice.IsOpen = false;
            Check(Editor.VisibleText == "" && !Dirty && outline.Scopes.Count == 1, "empty projection");
            await Task.Delay(350);
            for (int i = 0; i < 50 && (errors.Length != 0 || Editor.VisibleLines != 1); i++) await Task.Delay(30);
            Log($"Initial diagnostics {errors.Length}, visible lines {Editor.VisibleLines}");
            Check(errors.Length == 0 && Editor.VisibleLines == 1, "clean initial view");
            await TestRendering(Check, Log);
            if (Args.Contains("--visual-only"))
            {
                Log("PASS");
                return;
            }
            if (Args.Contains("--capture")) await Capture("empty");
            await TestImports(Check);
            await TestCloseGroup(Check);
            Sample(0);
            var baseline = Editor.Text;
            await TestWorkspace(Check);
            await TestHints(Check);
            Check(Editor.VisibleText.StartsWith("SCORE <- 10") && !Editor.VisibleText.Contains("DELTA"), "main projection");
            Check(SelectDeclaration(baseline.IndexOf("SCORE")) && Selected?.Id == "SCORE" &&
                Editor.VisibleText.StartsWith("SCORE"), "declaration navigation");
            var stable = Entries.Items[0];
            var caret = Editor.SelectionStart;
            Entries.SelectedIndex = 0;
            RefreshStructure();
            Check(ReferenceEquals(stable, Entries.Items[0]) && Editor.SelectionStart == caret, "stable declaration row");
            Editor.Select(Editor.ViewStart, 0);
            Check(Editor.DisplayLine == 1 && Line > 1, "algorithm starts at one, debugger uses file lines");
            Check(ArrayParts("Kétdimenziós ITEM típusú adatokból álló tömb[N,M]") is { Element: "ITEM" }, "legacy array editor");
            Editor.SelectAll();
            Editor.SelectedText = "/* test */";
            Check(Editor.Text.Contains("DELTA") && Editor.Text.Contains("____") && Editor.VisibleText == "/* test */", "guarded projection");
            Editor.Undo();
            Check(Editor.Text == baseline && Editor.VisibleText.StartsWith("SCORE"), "projection undo");
            Editor.ShowSource(true);
            Check(Editor.VisibleText == baseline, "full view");
            Editor.SelectAll();
            Check(Editor.SelectedText == baseline && Editor.DisplayLine == 1, "full selection includes declarations");
            Editor.Select(0, 0);
            Editor.ShowSource(false);
            Check(Editor.Text == baseline && !Dirty, "lossless projection");
            await TestHelp(Check); await TestSettings(Check);
            string total = T("Összesen", "Total");
            foreach (var (i, expected) in new[] { (0, total + " 16"), (1, "3 6 8"), (2, "B + 15"), (3, "3 4 5"), (4, new string(' ', 79) + "*") })
            {
                Sample(i);
                await Click("run");
                if (i == 4) Check(tab == 3 && Display.Text.Contains(expected) && !Output.Text.Contains(expected) && current.Colors.Length == 3200, "separate colour screen");
                else Check(Output.Text.Contains(expected), Samples[i]);
            }
            Sample(0);
            File.WriteAllBytes(file, Bytes());
            LoadFile(file);
            Editor.Text = Editor.Text.Replace("10", "12");
            await Click("run");
            Check(Output.Text.Trim() == total + " 18" && File.ReadAllText(file, legacy).Contains("10"), "unsaved");
            await Click("save");
            Check(File.ReadAllText(file, legacy).Contains("12\r\n"), "cp1250 CRLF");
            Sample(0);
            string source = Editor.Text;
            int pos = source.IndexOf("BONUS(");
            Editor.Select(pos + 1, 0);
            await Assist("definition");
            Check(Line == 15, "definition");
            await Assist("references");
            Check(links.Length == 2, "references");
            Editor.Select(pos + 6, 0);
            await Assist("signature");
            Check(CallHint.Text.Contains("BONUS") && CallHint.TextHighlighters.Count == 1, "signature with active parameter");
            Check((await server.Complete(pos + 9)).Any(x => x.Label == "SCORE"), "complete");
            Editor.Select(pos + 1, 0);
            await Assist("rename", "EXTRA");
            Check(Editor.Text.Split("EXTRA").Length == 3, "rename");
            Editor.Text = source.Replace("SCORE <- 10", "SCORE<-10");
            await Assist("format");
            Check(Editor.Text.Contains("SCORE <- 10"), "format");
            Editor.Text = source + "UNKNOWN <- 42\r";
            await Wait(() => errors.Length > 0, "diagnostics");
            Sample(0);
            Editor.Select(source.IndexOf(total), 0);
            await Click("break");
            Check(points.SetEquals([8]), "F9");
            await Task.Delay(250);
            Check(Editor.Highlighted(source.IndexOf(T("Ki:", "Write:"))) && Editor.Highlighted(source.IndexOf("10")), "highlight");
            await SetCondition(7, "SCORE < 0"); await SetCondition(8, "SCORE = 17");
            var original = current;
            Inputs.Text = "42";
            await Click("new");
            Check(!Dirty && points.Count == 0 && Inputs.Text == "", "new tab");
            var scratch = current;
            int n = Editor.Text.Length;
            Editor.Select(n, 0); Editor.SelectedText = "/* test */";
            Check(Dirty, "edited");
            Documents.SelectedItem = original.Item;
            await Wait(() => current == original, "switch back");
            Check(Editor.Text == source && Line == 8 && conditions.Count == 2 && Inputs.Text == "42", "document state");
            Inputs.Text = "";
            Documents.SelectedItem = scratch.Item;
            await Wait(() => current == scratch, "switch scratch");
            Check(Dirty && Editor.Text.Contains("test"), "unsaved preserved");
            Editor.Undo(); Check(!Dirty, "undo"); Editor.Redo(); Check(Dirty, "redo"); Editor.Undo();
            if (Dirty) throw new Exception("undo");
            await CloseDocument(scratch);
            Check(!docs.Contains(scratch) && current == original, "close tab");
            foreach (var doc in docs.Where(d => d != original && d != docs[1] && d != docs[2]).ToArray())
            {
                doc.View.Text = doc.Saved;
                await CloseDocument(doc);
            }
            Check(current == original && docs.Count == 3, "background close");
            await Click("debug");
            await At(5);
            var keptPoints = PointRows.Children.ToArray();
            await SetCondition(8, "SCORE +");
            Check(session!.InvalidPoints.ContainsKey(8), "invalid condition");
            await SetCondition(8, "SCORE = 17");
            Check(session.InvalidPoints.Count == 0, "condition repaired");
            Check(keptPoints.SequenceEqual(PointRows.Children), "condition edits retain breakpoint buttons");
            Watch.Text = "SCORE + 1";
            var verifyStep = BeginDebugStability(Check);
            await CheckFrame(Editor);
            await Click("next");
            await At(6);
            await Wait(() => WatchResult.Text == "11", "watch");
            verifyStep();
            await CheckFrame(Editor);
            SelectFirstVariable();
            Value.Text = "11";
            await Change();
            await Wait(() => WatchResult.Text == "12", "setVariable");
            await Task.Delay(200);
            if (Args.Contains("--capture")) await Capture();
            Check(Descendants<TextBlock>(Vars).Any(b => b.Text == "SCORE"), "visible debugger name");
            Check(Editor.VisibleLines >= 4 && Editor.SelectionLength == 0, "debug margin");

            await Click("stepIn"); await At(16);
            Check(Frames.Items.Count == 2, "stack");
            Check(Editor.ActiveScope == 1 && Editor.IsReadOnly && Editor.VisibleText.StartsWith("BONUS(") &&
                !Editor.VisibleText.Contains("____"), "debug routine projection");
            await Click("stepOut"); await At(7);
            await Click("debug"); await At(8);
            await Click("debug");
            await Wait(() => phase == "idle", "terminated");
            Check(Output.Text.Trim() == total + " 17", "debug output");
            await Click("debug"); await At(5);
            await Click("stop");
            Check(!Editor.IsReadOnly && snapshot == null, "stop");
            Sample(0);
            Editor.Text = Editor.Text.Replace(T("Ki: \"Összesen\", SCORE", "Write: \"Total\", SCORE"), "SCORE <- 5");
            await Run();
            Check(Status.Text == T("A program befejeződött kiírás nélkül.", "Program finished without output.") && Output.Text == "", "no output feedback");
            Sample(2);
            var unmodified = Editor.Text;
            Editor.Text = unmodified.Replace("TOTAL <- 10", T("Be: POINTS", "Read: POINTS") + "\rTOTAL <- 10");
            Inputs.Text = "3";
            var mixed = Click("run");
            await Wait(() => request == "line", "supplement preset input");
            await Submit("5");
            await mixed;
            Check(requests == 1 && Output.Text.Contains("B + 15") && Inputs.Text == "3", "queue then prompt");
            Editor.Text = unmodified;
            Inputs.Text = "";
            ((IInvokeProvider)new ButtonAutomationPeer(RunButton).GetPattern(PatternInterface.Invoke)).Invoke();
            await Wait(() => request == "line", "normal run live prompt");
            Check(!Notice.IsOpen && TerminalBar.Visibility == Visibility.Visible && Reply.IsEnabled, "inline live input on normal run");
            if (Args.Contains("--capture")) await Capture("prompt");
            await Submit("5");
            await Wait(() => phase == "idle", "run button finished");
            Check(Output.Text.Contains("B + 15") && phase == "idle", "normal run resumed");
            Inputs.Text = "2";
            var interactive = Click("terminal");
            await Wait(() => request == "line", "line prompt");
            Reply.Text = "5";
            await Submit(Reply.Text);
            await interactive;
            Check(Output.Text.Contains("B + 15") && Inputs.Text == "2", "interactive input overrides queue without editing it");
            Sample(4);
            interactive = Click("terminal");
            await Wait(() => ReadingKey && requests == 1, "wait key");
            Check(Display.Text.Contains(T("Kezdés: szóköz", "Press Space to start")), "screen live");
            Check(Display.TextHighlighters.Count > 0 && current.Colors[2] == '9', "terminal color");
            await Submit(KeyName(Windows.System.VirtualKey.Space)!);
            await Wait(() => ReadingKey && requests == 2, "read char");
            Reply.Text = "A";
            await Wait(() => ReadingKey && requests == 3, "read key");
            if (Args.Contains("--capture")) await Capture("terminal");
            await Submit(KeyName(Windows.System.VirtualKey.F1)!);
            await interactive;
            Check(Output.Text.Trim() == "A F1" && Display.Text.EndsWith("*"), "terminal output");
            interactive = Click("terminal");
            await Wait(() => ReadingKey, "cancel prompt");
            await Click("stop"); await interactive;
            Check(!live && phase == "idle" && snapshot == null, "terminal cancelled");
            Pane(false);
            Sample(0);
            Check(outline.Scopes.Count == 2 && Entries.Items.Count == 1, "main outline");
            Routine.SelectedItem = Routine.Items[1];
            Check(Entries.Items.Count == 2 && Line == 15, "routine outline");
            var arg = outline.Scopes[1].Entries[0];
            Commit(outline, arg, arg with { Description = "Local" });
            Check(Editor.Text.Contains("Local") && outline.Scopes[0].Entries[0].Id == "SCORE", "local edit");
            Editor.Undo();
            Check(Editor.Text == source, "local undo");
            Sample(1);
            Check(outline.Types.Count == 3 && Entries.Items.Count == 5, "records and arrays");
            if (Args.Contains("--capture")) await Capture("structure");
            await New();
            points.Add(4); conditions[4] = "LIMIT = 5";
            void CategoryAt(int index) { current.Section = index; RefreshStructure(); }
            CategoryAt(1);
            await TestForm("LIMIT", "5");
            Check(outline.Constants.Single().Id == "LIMIT", "constant created");
            CategoryAt(2);
            await TestForm("SERIES", T("Egydimenziós Egész tömb[LIMIT]", "One dimensional Integer array[LIMIT]"));
            Check(outline.Types.Single().Id == "SERIES", "type created");
            CategoryAt(0);
            await TestForm("DATA", T("Érték", "Value"), "SERIES", "M");
            Check(outline.Scopes[0].Entries.Single().Detail == "SERIES", "variable created");
            Check(points.SetEquals([9]) && conditions.ContainsKey(9), "breakpoint moved");
            string beforeDuplicate = Editor.Text;
            try { Commit(outline, null, new Outline.Entry(-1, "DATA", "SERIES")); throw new Exception("duplicate"); }
            catch (FormatException) { Check(Editor.Text == beforeDuplicate, "duplicate refused"); }
            Commit(outline, outline.Scopes[0].Entries.Single(), null);
            Check(outline.Scopes[0].Entries.Count == 0, "delete");
            Editor.Undo(); RefreshStructure();
            Check(Editor.Text == beforeDuplicate && points.SetEquals([9]), "delete undo");
            int code = outline.Starts[outline.Scopes[0].Code];
            Editor.Select(code, Editor.Text.Length - code);
            Editor.SelectedText = "DATA[1] <- LIMIT\r" + T("Ki: DATA[1]", "Write: DATA[1]") + "\r";
            await Click("run");
            Check(Output.Text.Trim() == "5", "declarations executed");
            CategoryAt(1);
            Commit(outline, outline.Constants.Single(), new Outline.Entry(-1, "LIMIT", "7"));
            await Click("run");
            Check(Output.Text.Trim() == "7", "constant edit executed");
            await New(); CategoryAt(2); await TestArrayForm(Check);
            await New(); CategoryAt(2); await TestRecordForm(Check);
            CategoryAt(2);
            string recordText = Editor.Text;
            Commit(outline, outline.Types.Single(), null);
            Check(!Editor.Text.Contains("  X ") && !Editor.Text.Contains("  Z ") && Editor.Text.Contains("P.X"), "delete whole record");
            Editor.Undo(); RefreshStructure();
            Check(Editor.Text == recordText, "undo record deletion");
            Sample(0);
            var originalCode = Editor.Text;
            var bonus = outline.Scopes[1];
            Editor.Select(Editor.Text.Length, 0);
            Editor.SelectedText = "\r" + originalCode[outline.Starts[bonus.Header]..].Replace("BONUS(", "OTHER(").TrimEnd();
            RefreshStructure();
            Check(outline.Scopes.Count == 3, "second routine");
            int stop = outline.Scopes[1].Code + 2;
            points.Add(stop); conditions[stop] = "N = 10";
            current.Scope = 1;
            var beforeMove = Editor.Text;
            await MoveRoutine(1);
            Check(outline.Scopes[2].Label == "BONUS(N)" && conditions.ContainsKey(outline.Scopes[2].Code + 2), "move routine with condition");
            await Run(); Check(Output.Text.Trim() == total + " 16", "moved routine executed");
            Editor.Undo(); RefreshStructure();
            Check(Editor.Text == beforeMove && conditions.ContainsKey(stop), "undo routine order");
            DeleteRoutineBlock(2);
            Check(outline.Scopes.Count == 2 && !Editor.Text.Contains("OTHER("), "delete routine");
            Editor.Undo(); RefreshStructure();
            Check(Editor.Text == beforeMove, "undo routine delete");
            await New(); await TestRoutineForm(Check);
            await New(); CategoryAt(2); await TestSpecialType(Check);
            await New(); await TestEditTools(Check);
            Sample(0);
            await ValidateProject();
            Check(tab == 1 && errors.Length == 0, "explicit syntax check");
            Editor.Select(Editor.Text.Length, 0); Editor.SelectedText = "UNKNOWN <- 10\r";
            await ValidateProject();
            Check(tab == 1 && errors.Length > 0, "explicit error check");
            await TestProblems(Check);
            Sample(5); Pane(false); CategoryAt(2);
            Check(outline.Types.Count == 2 && outline.Scopes.Count == 3, "integrated sample");
            Check(RecordFields(outline.Types[0].Detail).Count() == 3 && IsArrayType(outline.Types[1].Detail), "record array projection");
            await Run(); Check(Output.Text.Trim().EndsWith(total + " 520"), "integrated sample executed");
            Editor.Focus(FocusState.Programmatic);
            Editor.Select(Editor.Text.IndexOf("LIST[1].QTY", StringComparison.Ordinal) + 8, 0);
            await Assist("complete");
            Check(HintBox.Visibility == Visibility.Visible && HintLabels().Contains("QTY") && HintLabels().Contains("PRICE") && !HintLabels().Contains("LIST"), "record field completion");
            DismissHints();
            await TestFieldRename(Check);
            await TestSignature(Check);
            var document = Editor.Text;
            var textFile = Path.Combine(Path.GetTempPath(), $"stock-{Guid.NewGuid():N}.txt");
            try
            {
                path = textFile; await Save(false);
                Check(File.ReadAllBytes(textFile).SequenceEqual(File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "examples", "stock_" + lang + ".txt"))), "lossless cp1250 save");
                await CloseDocument(current);
                LoadFile(textFile);
                Check(Editor.Text == document && outline.Scopes.Count == 3, "reopen routine file");
                await Run(); Check(Output.Text.Trim().EndsWith(total + " 520"), "reopened sample executed");
            }
            finally { File.Delete(textFile); }
            Sample(1);
            await Click("debug");
            await At(15);
            var locals = Vars.RootNodes[0];
            var matrix = locals.Children[0];
            Vars.Expand(matrix);
            await Wait(() => matrix.Children.Count > 0, "expand points matrix");
            for (int repeat = 0; repeat < 5; repeat++)
            {
                Vars.SelectedNode = locals;
                Vars.Collapse(locals);
                await Task.Delay(60);
                Vars.Expand(locals);
                await Task.Delay(80);
            }
            Check(locals.IsExpanded && matrix.Children.Count > 0 && TreeReady, "reopen locals with expanded matrix");
            await Click("next");
            await At(16);
            await Click("stop");
            await Wait(() => phase == "idle", "stop after reopening locals");
            Sample(6); Watch.Text = "ROWS[201].X";
            await Click("debug"); await At(15);
            await Click("next"); await At(16);
            await TestTree(Check);
            if (Args.Contains("--capture")) await Capture("tree");
            await Click("debug");
            await Wait(() => request == "line", "debug line");
            Reply.Text = "3";
            int first = debugRequest;
            await Click("pause"); await At(17);
            Check(request == "" && await session!.Evaluate(((DebugFrame)Frames.SelectedItem).Id, "ROWS[201].X") == "43", "inspect pending input");
            await Click("debug");
            await Wait(() => request == "line" && debugRequest != first, "resume input");
            if (Args.Contains("--capture")) await Capture("debug-input");
            Check(Reply.Text == "3", "debug draft restored"); await Submit(Reply.Text);
            await Wait(() => phase == "idle", "debug line exit");
            Check(Output.Text.Trim().EndsWith("49"), "modified debug result");
            Sample(4); Inputs.Text = "";
            await Click("debug"); await At(7); await Click("debug");
            await Wait(() => ReadingKey && requests == 1, "debug key");
            Check(Display.TextHighlighters.Count > 0 && current.Colors[2] == '9', "debug screen colors");
            await Submit("SPACE");
            await Wait(() => ReadingKey && requests == 2, "debug char");
            Reply.Text = "A";
            await Wait(() => ReadingKey && requests == 3, "debug function key");
            await Submit("F1");
            await Wait(() => phase == "idle", "debug key exit");
            Check(Output.Text.Trim() == "A F1" && Display.Text.EndsWith("*"), "debug key output");
            await Click("debug"); await At(7); await Click("debug");
            await Wait(() => ReadingKey, "debug cancel");
            await Click("stop");
            Check(phase == "idle" && !live && request == "", "debug cancel clean");
            Sample(2); await Click("debug"); await Wait(() => TreeReady, "queued entry"); await Click("debug");
            await Wait(() => phase == "idle", "queued exit");
            Check(requests == 0, "queued before interactive");
            Log("PASS");
        }
        catch (Exception e) { Log(e.ToString()); Environment.ExitCode = 1; }
        finally { exitApproved = true; File.Delete(file); saved = Editor.Text; Close(); }
    }
}
