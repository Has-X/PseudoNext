using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using System.Text;

namespace PszKod;

public sealed partial class MainWindow
{
    StackPanel SignatureReview(Outline old, Outline.Scope scope, int end, string result, int[] calls)
    {
        var next = new Outline(result);
        var target = next.Scopes[old.Scopes.IndexOf(scope)];
        var diff = new StringBuilder();
        void Pair(int line, string before, string after)
        {
            if (before == after) diff.AppendLine($"{line + 1}    {before.Trim()}");
            else
            {
                diff.AppendLine($"{line + 1}  −  {before.Trim()}");
                diff.AppendLine($"   +  {after.Trim()}");
            }
        }
        Pair(scope.Code, old.Lines[scope.Code], next.Lines[target.Code]);
        diff.AppendLine();
        diff.AppendLine(T($"Hívások, {calls.Length}", $"Calls, {calls.Length}"));
        int shift = next.Lines.Length - old.Lines.Length;
        int inserted = target.Code - scope.Code;
        foreach (int line in calls.Distinct().Order())
        {
            if (line >= scope.Code && line < end) continue; // Recursive sites are included in the body below.
            Pair(line, old.Lines[line], next.Lines[line >= end ? line + shift : line]);
        }
        diff.AppendLine();
        diff.AppendLine(T("Deklarációk és törzs", "Declarations and body"));
        var prior = old.Lines[scope.Header..scope.Code];
        var updated = next.Lines[scope.Header..target.Code];
        int i = 0;
        foreach (string row in updated)
        {
            if (i < prior.Length && row == prior[i]) { i++; continue; }
            if (inserted > 0 && i >= ((scope.Entries.LastOrDefault()?.Row ?? scope.Separator) - scope.Header + 1))
            {
                diff.AppendLine("   +  " + row.Trim());
                inserted--;
            }
            else if (i < prior.Length)
            {
                Pair(scope.Header + i, prior[i], row); i++;
            }
        }
        int first = scope.Code + 1;
        var body = next.Lines[(target.Code + 1)..(end + shift)];
        if (body.Length == end - first)
        {
            for (int j = 0; j < body.Length; j++)
            {
                int line = first + j;
                if (old.Lines[line] != body[j] || calls.Contains(line)) Pair(line, old.Lines[line], body[j]);
            }
        }
        else
        {
            foreach (string row in old.Lines[first..end]) diff.AppendLine("−  " + row);
            foreach (string row in body) diff.AppendLine("+  " + row);
        }
        var panel = new StackPanel { Spacing = 12, MinWidth = 420 };
        panel.Children.Add(new ScrollViewer
        {
            MaxHeight = 350,
            Content = CodeBlock(
            new TextBlock { Tag = "signature-preview", Text = diff.ToString().TrimEnd().ReplaceLineEndings("\n") }, diff: true)
        });
        panel.Children.Add(new TextBlock
        {
            FontSize = 12,
            TextWrapping = TextWrapping.Wrap,
            Text = T("Az argumentumok kiértékelési sorrendje változhat. Ctrl+Z az egész módosítást visszavonja.",
                "Argument evaluation order may change. Ctrl+Z undoes all changes together.")
        });
        return panel;
    }
}
