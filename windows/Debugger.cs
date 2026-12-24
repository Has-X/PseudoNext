using System.Text.Json;

namespace PszKod;

internal sealed record DebugFrame(int Id, string Name, int Line)
{
    public bool Hungarian { get; init; }
    public override string ToString()
    {
        var title = Name == "main" ? (Hungarian ? "Főprogram" : "Main program") : Name;
        return Hungarian ? $"{title}   ({Line}. sor)" : $"{title}   (line {Line})";
    }
}

internal sealed record DebugScope(string Name, int Reference, int Count, bool ReadOnly);

internal sealed record DebugVariable(string Name, string Value, string Type, int Parent, int Reference)
{
    public long ChildCount { get; init; }
    public override string ToString() => $"{Name} = {Value} ({Type})";
}

/// One Rust DAP process per launch. Events originate on the wire reader,
/// so subscribers must dispatch UI work and never block the reader.
internal sealed class DebugSession : IDisposable
{
    readonly Wire wire;
    readonly bool hu;
    readonly TaskCompletionSource initialized = new(TaskCreationOptions.RunContinuationsAsynchronously);
    string path = "";
    int finished;
    int disposed;
    int revision;
    Task? pendingBreakpoints;
    int moving;
    public const int PageSize = 100;
    public event Action<string>? Phase;
    public event Action<string>? Status;
    public event Action<string>? Output, Diagnostic;
    public event Action<int, string>? Input;
    public event Action<string, string>? Screen;
    public Task SendInput(int id, string value) => wire.Request("pszkodInput", new { id, value });

    public DebugSession(string exe, string lang)
    {
        hu = lang == "hu";
        wire = new Wire(exe, lang, true);
        wire.Event += OnEvent;
        wire.Failed += OnFailure;
    }

    void OnFailure(string error)
    {
        if (Interlocked.Exchange(ref finished, 1) != 0) return;
        initialized.TrySetCanceled();
        Status?.Invoke(error);
        Phase?.Invoke("idle");
    }

    void OnEvent(string name, JsonElement body)
    {
        if (Volatile.Read(ref finished) != 0) return;
        switch (name)
        {
            case "initialized":
                initialized.TrySetResult();
                break;
            case "output":
                string value = body.GetProperty("output").GetString() ?? "";
                if (body.TryGetProperty("category", out var category) && category.GetString() == "stderr")
                    Diagnostic?.Invoke(value);
                else Output?.Invoke(value);
                break;
            case "pszkodInput":
                Input?.Invoke(body.GetProperty("id").GetInt32(), body.GetProperty("type").ToString());
                break;
            case "pszkodScreen":
                Screen?.Invoke(body.GetProperty("text").ToString(), body.GetProperty("colors").ToString());
                break;
            case "continued":
                Phase?.Invoke("running");
                break;
            case "stopped":
                Interlocked.Exchange(ref moving, 0);
                if (body.TryGetProperty("description", out var description))
                    Status?.Invoke(description.ToString());
                Phase?.Invoke("paused");
                break;
            case "exited":
                Status?.Invoke((hu ? "Kilépési kód " : "Exit code ") + body.GetProperty("exitCode"));
                break;
            case "terminated":
                if (Interlocked.Exchange(ref finished, 1) == 0)
                    Phase?.Invoke("idle");
                break;
        }
    }

    public async Task Start(string path, string[] args, IEnumerable<int> lines, IReadOnlyDictionary<int, string> conditions)
    {
        this.path = Path.GetFullPath(path);
        var initial = lines.ToArray();
        var initialConditions = new Dictionary<int, string>(conditions);
        Phase?.Invoke("running");
        await wire.Request("initialize", new
        {
            adapterID = "pszkod",
            linesStartAt1 = true,
            columnsStartAt1 = true,
            pathFormat = "path",
            supportsVariablePaging = true
        });
        await wire.Request("launch", new { program = this.path, args, interactive = true, stopOnEntry = true });
        await initialized.Task.WaitAsync(TimeSpan.FromSeconds(10));
        // Apply any edits made while starting before the program runs.
        var sent = pendingBreakpoints ?? Breakpoints(initial, initialConditions);
        while (true)
        {
            await sent;
            if (pendingBreakpoints is not { } latest || latest == sent) break;
            sent = latest;
        }
        await wire.Request("configurationDone", new { });
    }

    public IReadOnlyDictionary<int, string> InvalidPoints { get; private set; } = new Dictionary<int, string>();

    public Task Breakpoints(IEnumerable<int> lines, IReadOnlyDictionary<int, string> conditions) =>
        pendingBreakpoints = SendBreakpoints(lines, conditions);

    async Task SendBreakpoints(IEnumerable<int> lines, IReadOnlyDictionary<int, string> conditions)
    {
        var request = Interlocked.Increment(ref revision);
        // Freeze both line and expression before the first await. Replacements can
        // arrive during startup or while the previous setBreakpoints is in flight.
        var points = lines.Distinct().Order().Select(line => new
        {
            line,
            condition = conditions.GetValueOrDefault(line, "")
        }).ToArray();
        InvalidPoints = new Dictionary<int, string>();
        await initialized.Task;
        if (request != Volatile.Read(ref revision)) return;
        var reply = await wire.Request("setBreakpoints", new { source = new { path }, breakpoints = points });
        if (request != Volatile.Read(ref revision)) return;
        var rejected = new Dictionary<int, string>();
        foreach (var (point, result) in points.Zip(reply.GetProperty("breakpoints").EnumerateArray()))
        {
            if (result.GetProperty("verified").GetBoolean()) continue;
            var message = result.GetProperty("message").ToString();
            rejected[point.line] = message;
            Status?.Invoke($"{point.line}: {message}");
        }
        InvalidPoints = rejected;
    }

    public async Task Command(string name)
    {
        if (name == "pause")
        {
            await wire.Request("pause", new { threadId = 1 });
            return;
        }
        if (name is not ("continue" or "stepIn" or "stepOut" or "next"))
            throw new ArgumentOutOfRangeException(nameof(name));
        if (Interlocked.Exchange(ref moving, 1) != 0) return;
        try { await wire.Request(name, new { threadId = 1 }); }
        catch
        {
            Interlocked.Exchange(ref moving, 0);
            throw;
        }
    }

    public async Task<DebugFrame[]> Stack()
    {
        var response = await wire.Request("stackTrace", new { threadId = 1 });
        return response.GetProperty("stackFrames").EnumerateArray().Select(frame =>
            new DebugFrame(frame.GetProperty("id").GetInt32(), frame.GetProperty("name").ToString(),
                frame.GetProperty("line").GetInt32())
            { Hungarian = hu }).ToArray();
    }

    public async Task<DebugScope[]> Scopes(int frameId)
    {
        var response = await wire.Request("scopes", new { frameId });
        return response.GetProperty("scopes").EnumerateArray().Select(scope =>
            new DebugScope(scope.GetProperty("name").ToString(),
                scope.GetProperty("variablesReference").GetInt32(),
                scope.GetProperty("namedVariables").GetInt32(),
                scope.TryGetProperty("presentationHint", out var hint) && hint.GetString() == "globals")).ToArray();
    }

    // Large sparse arrays are paged explicitly by the view, never materialized here.
    public async Task<DebugVariable[]> Children(int reference, long start = 0)
    {
        var reply = await wire.Request("variables", new { variablesReference = reference, start, count = PageSize });
        return reply.GetProperty("variables").EnumerateArray().Select(v =>
            new DebugVariable(v.GetProperty("name").ToString(), v.GetProperty("value").ToString(),
                v.GetProperty("type").ToString(), reference, v.GetProperty("variablesReference").GetInt32())
            {
                ChildCount = (v.TryGetProperty("indexedVariables", out var n) ||
                    v.TryGetProperty("namedVariables", out n)) && n.TryGetInt64(out long size) ? size : 0
            }).ToArray();
    }

    public async Task<string> Evaluate(int frameId, string expression)
    {
        var reply = await wire.Request("evaluate", new { frameId, expression, context = "watch" });
        return reply.GetProperty("result").ToString();
    }

    public async Task SetValue(DebugVariable variable, string expression)
    {
        await wire.Request("setVariable", new
        {
            variablesReference = variable.Parent,
            name = variable.Name,
            value = expression
        });
    }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref disposed, 1) != 0) return;
        Interlocked.Exchange(ref finished, 1);
        initialized.TrySetCanceled();
        wire.Event -= OnEvent;
        wire.Failed -= OnFailure;
        wire.Dispose();
    }
}
