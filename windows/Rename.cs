using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using System.Text;
using System.Text.RegularExpressions;

namespace PszKod;

public sealed partial class MainWindow
{
    sealed record RenamePlan(string Source, string Result, string Preview, int Count, int Lines);

    // Every edit uses coordinates in the same version of the active buffer.
    RenamePlan PlanRename(string source, IEnumerable<RenameEdit> edits)
    {
        var ordered = edits.OrderBy(e => e.Span.Start).ToArray();
        var result = new StringBuilder();
        var review = new StringBuilder();
        int offset = 0;
        var lines = source.Split('\r');
        var groups = ordered.GroupBy(e => e.Span.Line).ToArray();
        foreach (var group in groups)
        {
            string before = lines[group.Key - 1];
            if (group.First().Span.Length > before.Length)
                before = source.Substring(group.First().Span.Start, group.First().Span.Length);
            var after = new StringBuilder(before);
            foreach (var edit in group.Reverse())
            {
                int col = edit.Span.Column - 1;
                after.Remove(col, edit.Span.Length).Insert(col, edit.Value);
            }
            if (review.Length > 0) review.AppendLine();
            review.AppendLine($"{group.Key}  −  {before.Trim()}");
            review.AppendLine($"   +  {after.ToString().Trim()}");
        }
        foreach (var (span, value) in ordered)
        {
            if (span.Start < offset) throw new InvalidDataException("LSP overlap");
            result.Append(source, offset, span.Start - offset).Append(value);
            offset = span.Start + span.Length;
        }
        result.Append(source, offset, source.Length - offset);
        return new(source, result.ToString(), review.ToString().TrimEnd(), ordered.Length, groups.Length);
    }

    StackPanel Review(RenamePlan plan)
    {
        var panel = new StackPanel { Spacing = 12, MinWidth = 360 };
        panel.Children.Add(new TextBlock
        {
            Text = T($"{plan.Count} módosítás, {plan.Lines} érintett sor vagy blokk",
            $"{plan.Count} edits, {plan.Lines} affected lines or blocks")
        });
        panel.Children.Add(new ScrollViewer
        {
            MaxHeight = 310,
            Content = CodeBlock(
            new TextBlock { Tag = "rename-preview", Text = plan.Preview.ReplaceLineEndings("\n") }, diff: true)
        });
        panel.Children.Add(new TextBlock
        {
            FontSize = 12,
            Text = T("Ctrl+Z az összes módosítást egyszerre visszavonja.",
            "Ctrl+Z undoes all changes in one step.")
        });
        return panel;
    }

    void ApplyRename(RenamePlan plan, int caret)
    {
        if (Editor.IsReadOnly || phase != "idle" || Editor.Text != plan.Source)
            throw new InvalidOperationException(T("A forrás megváltozott. Kérj új előnézetet.", "Source changed. Preview again."));
        legacy.GetByteCount(plan.Result);
        Editor.ReplaceRange(0, Editor.Text.Length, plan.Result);
        Editor.Select(caret, 0);
        links = [];
        if (tab == 2) Tab(2);
        RefreshStructure();
        Status.Text = T($"Átnevezés kész, {plan.Count} módosítás", $"Renamed, {plan.Count} edits");
    }

    async Task<RenamePlan> RecordRename(Outline snapshot, Outline.Entry old, Outline.Entry value,
        (int Index, string Name)[] rows)
    {
        var (start, count, insert) = snapshot.Edit(Outline.Section.Types, current.Scope, old, value, lang == "hu");
        string source = snapshot.Source;
        // An empty main body has no references. The type was already validated
        // by CheckType. Do not send an incomplete program to LSP rename.
        if (snapshot.Scopes.Count == 1 && string.IsNullOrWhiteSpace(source[SyntaxEditor.Bounds(snapshot, 0).start..]))
            return PlanRename(source, [new RenameEdit(new Place(old.Row + 1, 1, start, count, ""), insert)]);
        var prior = RecordFields(old.Detail).ToArray();
        var next = RecordFields(value.Detail).ToArray();
        bool onlyNames = prior.Length == rows.Length && rows.Select((r, i) => r.Index == i && prior[i].Type == next[i].Type).All(x => x);
        var edits = new List<RenameEdit>();
        if (!onlyNames)
            edits.Add(new(new Place(old.Row + 1, 1, start, count, ""), insert));
        // Resolve field declarations by original row identity, including reordered rows.
        var declaration = source.Substring(start, count);
        var tokens = Regex.Matches(declaration, @"\p{L}[\p{L}\p{N}_]*");
        int token = 2;
        await server.Sync(source, path);
        for (int i = 0; i < prior.Length; i++)
        {
            int position = start + tokens[token].Index;
            if (tokens[token].Value != prior[i].Id) throw new FormatException(prior[i].Id);
            token += 1 + Regex.Matches(prior[i].Type, @"\p{L}[\p{L}\p{N}_]*").Count;
            var target = rows.FirstOrDefault(r => r.Index == i);
            if (target.Name == null || target.Name == prior[i].Id) continue;
            var changes = await server.Rename(position, target.Name);
            if (!changes.Any(e => e.Span.Start == position && e.Span.Length == prior[i].Id.Length))
                throw new FormatException(T("A mező nem azonosítható.", "Cannot identify the field."));
            edits.AddRange(changes.Where(e => onlyNames || e.Span.Start >= start + count));
        }
        return PlanRename(source, edits);
    }
}
