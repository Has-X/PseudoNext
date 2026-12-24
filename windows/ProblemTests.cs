using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace PszKod;

public sealed partial class MainWindow
{
    async Task TestProblems(Action<bool, string> check)
    {
        var first = problemRows.Single();
        check(!Notice.IsOpen && Problems.Items.Count == 1 && !Status.Text.Contains(first.Location.Message), "one problem surface");
        var row = Problems.Items[0];
        await ValidateProject();
        check(ReferenceEquals(row, Problems.Items[0]), "stable problem row");
        OpenProblem(first);
        check(Editor.SelectionStart == first.Location.Start, "problem navigation");
        check(Editor.SelectedText == "UNKNOWN", "problem selects full identifier");
        if (Args.Contains("--capture")) await Capture("problem");
        await Debug();
        check(phase == "idle" && !Notice.IsOpen && tab == 1 && problemRows.Length == 1 && problemRows[0].Detail.StartsWith(name + ":"), "debug launch problem");
        await Run();
        check(problemRows.Length == 1 && Output.Text == "" && !Notice.IsOpen, "parse problem without duplicate");
        Editor.Undo();
        await ValidateProject();
        check(problemRows.Length == 0 && NoProblems.Visibility == Visibility.Visible, "clean problem panel");
        string original = Editor.Text;
        Editor.Text = original.Replace("SCORE <- 10", "SCORE <- 10 DIV 0");
        await Run();
        check(tab == 1 && Output.Text == "" && !Notice.IsOpen && problemRows.Length == 1, "runtime diagnostic separate from output");
        var runtime = problemRows.Single();
        check(runtime.Location.Line == 5 && !runtime.Detail.Contains("pszkod-") && runtime.Detail.Contains("^"), "runtime diagnostic retains location and trace");
        OpenProblem(runtime);
        check(Line == 5, "runtime problem navigation");
        if (Args.Contains("--capture")) await Capture("runtime");
        Editor.Text = original.Replace("SCORE <- 10", T("Ki: 42", "Write: 42") + "\rSCORE <- 10 DIV 0");
        await Run();
        check(Output.Text.Trim() == "42" && problemRows.Length == 1, "partial output preserved on runtime problem");
        Editor.Text = original.Replace("SCORE <- 10", "SCORE <- 10 DIV 0");
        await Interactive();
        check(problemRows.Length == 1 && tab == 1 && Output.Text == "", "terminal problem reporting");
        await Debug();
        for (int i = 0; i < 120 && (phase != "paused" || !TreeReady); i++) await Task.Delay(30);
        check(phase == "paused", "runtime problem debug entry");
        await Move("continue");
        for (int i = 0; i < 120 && phase != "idle"; i++) await Task.Delay(30);
        check(phase == "idle" && tab == 1 && problemRows.Length == 1 && Output.Text == "" && !Notice.IsOpen, "debug problem reporting");
        Editor.Text = original;
        check(current.RunIssues.Length == 0, "runtime problem invalidated immediately");
        await ValidateProject();
        check(problemRows.Length == 0, "runtime problem cleared on edit");
    }
}
