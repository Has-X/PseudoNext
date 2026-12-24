using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;

namespace PszKod;

internal sealed record HelpTopic(string Id, string HuTitle, string EnTitle, string HuBody, string EnBody, string Keywords,
    string HuCode = "", string EnCode = "", string HuExpected = "", string EnExpected = "", string Input = "")
{
    public string Title(bool hu) => hu ? HuTitle : EnTitle;
    public string Body(bool hu) => hu ? HuBody : EnBody;
    public string Code(bool hu) => (hu ? HuCode : EnCode).ReplaceLineEndings("\n");
    public string Expected(bool hu) => (hu ? HuExpected : EnExpected).ReplaceLineEndings("\n").Trim();
    public bool Runnable => HuCode.Length > 0;
}

internal static partial class HelpCatalog
{
    static string Sample(string id, string lang) => Encoding.GetEncoding(1250).GetString(
        File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "examples", id + "_" + lang + ".txt")));

    static string Fold(string value) => string.Concat(value.Normalize(NormalizationForm.FormD)
        .Where(c => CharUnicodeInfo.GetUnicodeCategory(c) != UnicodeCategory.NonSpacingMark)).ToLowerInvariant();

    sealed class Entry(HelpTopic topic, string section)
    {
        public readonly HelpTopic Topic = topic;
        public readonly string Section = section;
        readonly string title = Fold(topic.HuTitle + " " + topic.EnTitle);
        readonly string keys = Fold(topic.Id + " " + topic.Keywords);
        readonly string body = Fold(topic.HuBody + " " + topic.EnBody);
        readonly string code = Fold(topic.HuCode + " " + topic.EnCode);
        public int Score(string[] words)
        {
            int score = 0;
            foreach (string word in words)
            {
                if (word == Topic.Id || keys.Split(' ').Contains(word)) score += 12;
                else if (title.Contains(word)) score += 8;
                else if (keys.Contains(word)) score += 5;
                else if (body.Contains(word)) score += 3;
                else if (code.Contains(word)) score++;
                else return -1;
            }
            return score;
        }
    }

    static readonly Lazy<Entry[]> Index = new(() => Basics().Select(t => new Entry(t, "basics"))
        .Concat(Advanced().Select(t => new Entry(t, "examples")))
        .Concat(Guides().Select(t => new Entry(t, "ide"))).ToArray());

    internal static HelpTopic[] Find(string query, string section = "")
    {
        var words = Regex.Split(Fold(query.Trim()), @"\s+").Where(w => w.Length > 0).Distinct().ToArray();
        return Index.Value.Where(e => section == "" || section == e.Section)
            .Select(e => (e.Topic, Score: e.Score(words))).Where(t => t.Score >= 0)
            .OrderByDescending(t => t.Score).Select(t => t.Topic).ToArray();
    }
}
