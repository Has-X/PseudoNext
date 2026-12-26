using System.Collections.Concurrent;
using System.Text;
using System.Text.Json;

namespace PszKod;

internal sealed record RenameEdit(Place Span, string Value);
internal sealed record Place(int Line, int Column, int Start, int Length, string Message);

// All offsets passed to the UI refer to the unmodified TextBox buffer.
// WinUI may expose CR separators; the Rust server consumes LF lines.
internal sealed class Language : IDisposable
{
    private sealed class Document(string text, string uri, int version)
    {
        public readonly TaskCompletionSource<Place[]> Checked = new(TaskCreationOptions.RunContinuationsAsynchronously);
        public readonly string Text = text;
        public readonly string Uri = uri;
        public readonly int Version = version;
        public object Id => new { uri = Uri };
        private readonly int[] starts = LineStarts(text);

        private static int[] LineStarts(string s)
        {
            var lines = new List<int> { 0 };
            for (int i = 0; i < s.Length; i++)
            {
                if (s[i] is not ('\r' or '\n')) continue;
                if (s[i] == '\r' && i + 1 < s.Length && s[i + 1] == '\n') i++;
                lines.Add(i + 1);
            }
            return lines.ToArray();
        }

        private int End(int line)
        {
            if (line + 1 == starts.Length) return Text.Length;
            int end = starts[line + 1] - 1;
            return end > starts[line] && Text[end - 1] == '\r' ? end - 1 : end;
        }

        public object Position(int caret, bool symbol = false)
        {
            static bool Word(char c) => char.IsLetterOrDigit(c) || c == '_';
            int p = Math.Clamp(caret, 0, Text.Length);
            if (symbol && p > 0 && Word(Text[p - 1]) && (p == Text.Length || !Word(Text[p]))) p--;
            int line = Array.BinarySearch(starts, p);
            if (line < 0) line = ~line - 1;
            return new { line, character = Math.Min(p, End(line)) - starts[line] };
        }

        private int Offset(JsonElement point, bool clamp)
        {
            int line = point.GetProperty("line").GetInt32();
            int col = point.GetProperty("character").GetInt32();
            if (clamp && line >= starts.Length) return Text.Length;
            if (line < 0 || line >= starts.Length || col < 0 || (!clamp && col > End(line) - starts[line]))
                throw new InvalidDataException("LSP range");
            return starts[line] + Math.Min(col, End(line) - starts[line]);
        }

        public Place Read(JsonElement item)
        {
            var range = item.GetProperty("range");
            var point = range.GetProperty("start");
            bool diagnostic = item.TryGetProperty("message", out var message);
            int start = Offset(point, diagnostic);
            int end = Offset(range.GetProperty("end"), diagnostic);
            if (end < start) throw new InvalidDataException("LSP range");
            int line = Math.Min(point.GetProperty("line").GetInt32(), starts.Length - 1);
            return new Place(line + 1, start - starts[line] + 1, start, end - start,
                diagnostic ? message.GetString() ?? "" : Text[starts[line]..End(line)].Trim());
        }

        public string Apply(JsonElement edits)
        {
            if (edits.ValueKind == JsonValueKind.Null) return Text;
            var replacements = edits.EnumerateArray()
                .Select(edit => (Span: Read(edit), Value: edit.GetProperty("newText").GetString()))
                .OrderBy(x => x.Span.Start);
            var result = new StringBuilder(Text.Length);
            int offset = 0;
            foreach (var (span, value) in replacements)
            {
                if (span.Start < offset) throw new InvalidDataException("LSP overlap");
                result.Append(Text, offset, span.Start - offset).Append(value);
                offset = span.Start + span.Length;
            }
            return result.Append(Text, offset, Text.Length - offset).ToString();
        }
    }

    private readonly Wire wire;
    private readonly SemaphoreSlim sync = new(1, 1);
    // The local server publishes exactly once per open/change/close, in order,
    // without attaching versions. A close notification has no active snapshot.
    private readonly ConcurrentQueue<Document?> pending = new();
    private volatile Document? current;
    private bool ready;
    private volatile bool closed;
    public event Action<string, Place[]>? Diagnostics;
    public event Action<string>? Failed;

    public Language(string exe, string lang)
    {
        wire = new Wire(exe, lang, false);
        wire.Event += OnEvent;
        wire.Failed += message =>
        {
            current?.Checked.TrySetException(new InvalidOperationException(message));
            if (!closed) Failed?.Invoke(message);
        };
    }

    private void OnEvent(string method, JsonElement args)
    {
        if (closed || method != "textDocument/publishDiagnostics" ||
            !pending.TryDequeue(out var doc) || doc is null || doc != current ||
            args.GetProperty("uri").GetString() != doc.Uri) return;
        if (args.TryGetProperty("version", out var v) && v.ValueKind == JsonValueKind.Number && v.GetInt32() != doc.Version)
            return;
        var places = args.GetProperty("diagnostics").EnumerateArray().Select(doc.Read).ToArray();
        doc.Checked.TrySetResult(places);
        if (doc == current) Diagnostics?.Invoke(doc.Text, places);
    }

    public async Task Sync(string text, string? path = null)
    {
        await sync.WaitAsync();
        try
        {
            ObjectDisposedException.ThrowIf(closed, this);
            if (!ready)
            {
                await wire.Request("initialize", new
                {
                    processId = Environment.ProcessId,
                    rootUri = (string?)null,
                    capabilities = new { workspace = new { workspaceEdit = new { documentChanges = true } } }
                });
                await wire.Notify("initialized", new { });
                ready = true;
            }
            string uri = string.IsNullOrEmpty(path) ? "untitled:pszkod.txt" : new Uri(Path.GetFullPath(path)).AbsoluteUri;
            var old = current;
            if (old?.Uri == uri && old.Text == text) return;
            int version = (old?.Version ?? 0) + 1;
            var doc = new Document(text, uri, version);
            current = doc;
            old?.Checked.TrySetCanceled();
            if (old != null && old.Uri != uri)
            {
                pending.Enqueue(null);
                await wire.Notify("textDocument/didClose", new { textDocument = old.Id });
            }
            string normalized = text.Replace("\r\n", "\n").Replace('\r', '\n');
            pending.Enqueue(doc);
            if (old?.Uri != uri)
                await wire.Notify("textDocument/didOpen", new
                {
                    textDocument = new { uri, version, languageId = "pszkod", text = normalized }
                });
            else
                await wire.Notify("textDocument/didChange", new
                {
                    textDocument = new { uri, version },
                    contentChanges = new[] { new { text = normalized } }
                });
        }
        finally { sync.Release(); }
    }

    private Document Active => current ?? throw new InvalidOperationException("LSP didOpen");

    public async Task<Place[]> Validate(string text, string? path)
    {
        await Sync(text, path);
        var doc = Active;
        if (doc.Text != text) return [];
        return await doc.Checked.Task.WaitAsync(TimeSpan.FromSeconds(8));
    }

    public async Task<Place[]> Locations(string method, int caret)
    {
        if (method is not ("definition" or "references")) throw new ArgumentException(nameof(method));
        var doc = Active;
        var reply = await wire.Request("textDocument/" + method, new
        {
            textDocument = doc.Id,
            position = doc.Position(caret, true),
            context = new { includeDeclaration = true }
        });
        if (doc != current || reply.ValueKind == JsonValueKind.Null) return [];
        bool Here(JsonElement x) => x.GetProperty("uri").GetString() == doc.Uri;
        if (method == "definition") return Here(reply) ? [doc.Read(reply)] : [];
        return reply.EnumerateArray().Where(Here).Select(doc.Read).ToArray();
    }

    internal sealed record Suggestion(string Label, int Kind, string Detail);
    public async Task<Suggestion[]> Complete(int caret)
    {
        var doc = Active;
        var reply = await wire.Request("textDocument/completion", new
        {
            textDocument = doc.Id,
            position = doc.Position(caret)
        });
        if (doc != current || reply.ValueKind != JsonValueKind.Array) return [];
        return reply.EnumerateArray().Select(x => new Suggestion(x.GetProperty("label").GetString()!,
            x.GetProperty("kind").GetInt32(), x.GetProperty("detail").GetString()!)).ToArray();
    }

    public async Task<(string Label, string Parameter)> Signature(int caret)
    {
        var doc = Active;
        var reply = await wire.Request("textDocument/signatureHelp", new
        {
            textDocument = doc.Id,
            position = doc.Position(caret)
        });
        if (doc != current || reply.ValueKind == JsonValueKind.Null) return ("", "");
        var sig = reply.GetProperty("signatures")[reply.GetProperty("activeSignature").GetInt32()];
        string label = sig.GetProperty("label").GetString()!;
        if (reply.TryGetProperty("activeParameter", out var active))
        {
            var parameters = sig.GetProperty("parameters");
            int index = active.GetInt32();
            if (index >= 0 && index < parameters.GetArrayLength())
                return (label, parameters[index].GetProperty("label").GetString() ?? "");
        }
        return (label, "");
    }

    public async Task<(string Text, int[] Calls)> ChangeSignature(string source, string name, int header,
        int code, int end, string declaration, string body, object[] parameters, List<string> extra)
    {
        var doc = Active;
        if (doc.Text != source) throw new InvalidOperationException("LSP version");
        var reply = await wire.Request("pszkod/changeSignature", new
        {
            textDocument = doc.Id,
            version = doc.Version,
            name,
            header,
            code,
            end,
            parameters,
            extra,
            declaration = declaration.ReplaceLineEndings("\n"),
            body = body.ReplaceLineEndings("\n")
        });
        if (doc != current) throw new InvalidOperationException("LSP version");
        return (reply.GetProperty("text").GetString()!.ReplaceLineEndings("\r"),
            reply.GetProperty("calls").EnumerateArray().Select(c => c.GetInt32()).ToArray());
    }

    public async Task<string> Format()
    {
        var doc = Active;
        var edits = await wire.Request("textDocument/formatting", new
        {
            textDocument = doc.Id,
            options = new { tabSize = 2, insertSpaces = true }
        });
        return doc == current ? doc.Apply(edits) : doc.Text;
    }

    public async Task<RenameEdit[]> Rename(int caret, string name)
    {
        var doc = Active;
        var reply = await wire.Request("textDocument/rename", new
        {
            textDocument = doc.Id,
            position = doc.Position(caret, true),
            newName = name
        });
        if (doc != current) throw new InvalidOperationException("LSP version");
        var changes = reply.GetProperty("documentChanges");
        if (changes.GetArrayLength() != 1) throw new InvalidDataException("LSP documentChanges");
        var target = changes[0].GetProperty("textDocument");
        if (target.GetProperty("uri").GetString() != doc.Uri || target.GetProperty("version").GetInt32() != doc.Version)
            throw new InvalidDataException("LSP version");
        return changes[0].GetProperty("edits").EnumerateArray()
            .Select(e => new RenameEdit(doc.Read(e), e.GetProperty("newText").GetString()!)).ToArray();
    }

    public void Dispose()
    {
        if (closed) return;
        closed = true;
        current = null;
        wire.Dispose();
    }
}
