using System.Text.RegularExpressions;

namespace PszKod;

// A source projection for WinUI. The Rust parser remains authoritative.
// WinUI uses CR, and selections are counted in UTF-16 code units.
internal sealed class Outline
{
    internal enum Section { Variables, Constants, Types }
    internal record Entry(int Row, string Id, string Detail, string Description = "", string Role = "", bool Protected = false);
    internal sealed record Scope(int Header, int Separator, int[] Columns, List<Entry> Entries, int Code, string Label);
    internal readonly List<Scope> Scopes = [];
    internal readonly List<Entry> Constants = [], Types = [];
    internal readonly string Source;
    internal readonly string[] Lines;
    internal readonly int[] Starts;
    internal readonly bool Hungarian;
    internal readonly bool NeedsInput;
    // Scan code outside declarations, quotes and block comments. Read F: uses a file.
    static readonly Regex InputToken = new("""\b(?:Be|Read)\s*:|\b(?:JELBE|BILLBE|READCHAR|READKEY)\s*\(|^\s*(?:WAIT|VARAKOZAS)\s*$|"[^"]*"?|'[^']*'?""", RegexOptions.CultureInvariant);
    int constant = -1, type = -1;
    internal static bool Identifier(string text) => Regex.IsMatch(text, @"^\p{L}[\p{L}\p{N}_]*$");

    public Outline(string source)
    {
        Source = source;
        Lines = source.Split('\r');
        Starts = new int[Lines.Length];
        for (int i = 1; i < Lines.Length; i++) Starts[i] = Starts[i - 1] + Lines[i - 1].Length + 1;
        string[] clean = Regex.Replace(source, "\"[^\"\\r]*\"|'[^'\\r]*'|/\\*[\\s\\S]*?(?:\\*/|\\z)",
            m => m.Value.StartsWith("/*") ? Regex.Replace(m.Value, @"[^\r]", " ") : m.Value).Split('\r');
        int[] significant = Enumerable.Range(0, Lines.Length).Where(i => !string.IsNullOrWhiteSpace(clean[i])).ToArray();
        int n = 0;
        while (n < significant.Length)
        {
            int i = significant[n++];
            string line = clean[i].TrimEnd();
            var words = Regex.Matches(line, @"\S+");
            string header = string.Join(" ", words.Select(m => m.Value));
            if (header is "Description Identifier Type Nature" or "Description Identifier Type Nature Error"
                or "Funkció Azonosító Típus Jelleg" or "Funkció Azonosító Típus Jelleg Hiba")
            {
                if (Scopes.Count == 0) Hungarian = header.StartsWith("Funkció");
                if (words[0].Index != 0 || line.Contains('\t') || n >= significant.Length ||
                    !Regex.IsMatch(clean[significant[n]], @"^_+\s*$")) continue;
                int sep = significant[n++];
                var cols = words.Select(m => m.Index).ToArray();
                var entries = new List<Entry>();
                while (n < significant.Length)
                {
                    int j = significant[n];
                    string raw = clean[j];
                    // An empty main program may end immediately at the next table.
                    // Its header also happens to fit the identifier column.
                    if (n + 1 < significant.Length && Regex.IsMatch(clean[significant[n + 1]], @"^_+\s*$")
                        && Regex.IsMatch(raw, @"^(?:Funkció\s+Azonosító\s+Típus\s+Jelleg(?:\s+Hiba)?|Description\s+Identifier\s+Type\s+Nature(?:\s+Error)?)\s*$"))
                        break;
                    string Field(int k) => raw[Math.Min(cols[k], raw.Length)..Math.Min(k + 1 < cols.Length ? cols[k + 1] : raw.Length, raw.Length)].Trim();
                    if (!Identifier(Field(1)) || raw.Contains("<-") || raw.Contains('\t') ||
                       Regex.IsMatch(raw, @"^(?:\s*(?:Write|Ki|Read|Be)[: ]|\p{L}\w*\()")) break;
                    entries.Add(new(j, Field(1), Field(2), Field(0), Field(3), raw != Lines[j]));
                    n++;
                }
                int after = (entries.LastOrDefault()?.Row ?? sep) + 1;
                int empty = Math.Min(after + (after < Lines.Length && Lines[after] == "" ? 1 : 0), Lines.Length - 1);
                int code = n < significant.Length ? significant[n] : empty;
                if (code + 1 < clean.Length && Regex.IsMatch(clean[code + 1], @"^_+\s*$")) code = Math.Min(empty, code - 1);
                Scopes.Add(new(i, sep, cols, entries, code, clean[code].Trim()));
                continue;
            }
            if (Scopes.Count != 0)
            {
                if (!NeedsInput)
                    for (var token = InputToken.Match(line); token.Success; token = token.NextMatch())
                        if (line[token.Index] is not ('"' or '\'')) { NeedsInput = true; break; }
                continue;
            }
            if (line is "Constant" or "Konstans") { constant = i; continue; }
            if (line is "Type" or "Típus") { type = i; continue; }
            if (type < 0 && constant < 0) continue;
            var list = type >= 0 ? Types : Constants;
            if (line.StartsWith(' ') && list.Count > 0)
            {
                var previous = list[^1];
                int prior = previous.Row + previous.Detail.Count(c => c == '\r');
                bool blocked = previous.Protected || type < 0 || !RecordDetail(previous.Detail)
                    || Enumerable.Range(prior + 1, i - prior).Any(k => clean[k] != Lines[k]);
                list[^1] = previous with { Detail = previous.Detail + new string('\r', i - prior) + line, Protected = blocked };
                continue;
            }
            var match = Regex.Match(line, @"^(\p{L}\w*)\s*(.*)$");
            if (!match.Success) continue;
            string detail = match.Groups[2].Value;
            if (type < 0 && detail.StartsWith('=')) detail = detail[1..].TrimStart();
            list.Add(new(i, match.Groups[1].Value, detail, Protected: line != Lines[i].TrimEnd()));
        }
    }

    internal static bool RecordDetail(string detail) => Regex.IsMatch(detail, @"^(Rekord|Record)(?=$|[\s;(])");
    internal int Length(Entry entry)
    {
        int last = entry.Row + entry.Detail.Count(c => c == '\r');
        return Starts[last] + Lines[last].Length - Starts[entry.Row];
    }

    internal List<Entry> Rows(Section kind, int scope) => kind switch
    {
        Section.Constants => Constants,
        Section.Types => Types,
        _ => Scopes[scope].Entries
    };

    internal (int start, int count, string insert) Edit(Section kind, int scope, Entry? old, Entry? value, bool hu)
    {
        string T(string h, string e) => hu ? h : e;
        if (old?.Protected == true) throw new InvalidOperationException(T("Ezt a sort a forrásban szerkeszd.", "Edit this row in the source."));
        if (value == null && old != null)
        {
            int at = Starts[old.Row];
            return (at, Math.Min(Source.Length - at, Length(old) + 1), "");
        }
        ArgumentNullException.ThrowIfNull(value);
        if (!Identifier(value.Id) || string.IsNullOrWhiteSpace(value.Detail) ||
           value.Detail.IndexOfAny(['\n', '\t']) >= 0 ||
           (value.Detail.Contains('\r') && (kind != Section.Types || !RecordDetail(value.Detail)
              || value.Detail.Split('\r').Skip(1).Any(x => !x.StartsWith(' ')))) ||
           new[] { value.Description, value.Role }.Any(x => x.IndexOfAny(['\r', '\n', '\t']) >= 0))
            throw new FormatException(T("Adj meg érvényes azonosítót és egysoros értéket.", "Enter a valid identifier and a single-line value."));
        if (Rows(kind, scope).Any(e => e != old && e.Id == value.Id) ||
           (kind != Section.Constants && Constants.Any(e => e.Id == value.Id)) ||
           (kind == Section.Constants && (Types.Any(e => e.Id == value.Id) || Scopes.Any(s => s.Entries.Any(e => e.Id == value.Id)))))
            throw new FormatException(T("Az azonosító már foglalt.", "Identifier already in use."));
        var table = Scopes[scope];
        int row;
        string result;
        if (kind == Section.Variables)
        {
            var cols = table.Columns;
            row = old?.Row ?? (table.Entries.LastOrDefault()?.Row ?? table.Separator) + 1;
            string[] fields = [value.Description, value.Id, value.Detail, value.Role];
            result = "";
            for (int k = 0; k < 4; k++)
            {
                if (k + 1 < cols.Length && fields[k].Length > cols[k + 1] - cols[k])
                    throw new FormatException(T($"A(z) {k + 1}. oszlop legfeljebb {cols[k + 1] - cols[k]} karakteres.",
                        $"Column {k + 1} holds at most {cols[k + 1] - cols[k]} characters."));
                result = result.PadRight(cols[k]) + fields[k];
            }
            if (old != null && cols.Length > 4 && Lines[row].Length > cols[4])
                result = result.PadRight(cols[4]) + Lines[row][cols[4]..];
        }
        else
        {
            bool c = kind == Section.Constants;
            int heading = c ? constant : type;
            row = old?.Row ?? (c && type >= 0 ? type : Scopes[0].Header);
            result = value.Id + (c ? " = " : " ") + value.Detail;
            if (heading < 0) result = (c ? (Hungarian ? "Konstans" : "Constant") : (Hungarian ? "Típus" : "Type")) + "\r" + result;
        }
        if (old != null) return (Starts[row], Length(old), result);
        if (row >= Lines.Length) return (Source.Length, 0, "\r" + result + "\r");
        return (Starts[row], 0, result + "\r");
    }
}
