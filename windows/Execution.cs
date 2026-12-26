using Microsoft.UI.Xaml.Controls;
using System.Diagnostics;
using System.Text;
namespace PszKod;

public sealed partial class MainWindow
{
    DebugSession? session;
    Process? runner;
    string? snapshot;
    string phase = "idle";
    string uiPhase = "idle";
    bool phaseInitialized;
    bool runOutputPending;
    int epoch;
    string draft = "";
    readonly Microsoft.UI.Xaml.DispatcherTimer runPhaseDelay = new() { Interval = TimeSpan.FromMilliseconds(140) };
    readonly Microsoft.UI.Xaml.DispatcherTimer debugFlushTimer = new() { Interval = TimeSpan.FromMilliseconds(32) };
    readonly StringBuilder debugOutput = new();
    (string Text, string Colors)? pendingDebugScreen;
    bool debugTimersReady;

    void EnsureDebugTimers()
    {
        if (debugTimersReady) return;
        debugTimersReady = true;
        runPhaseDelay.Tick += (_, _) =>
        {
            runPhaseDelay.Stop();
            if (!closed && phase == "running") EnsureRunningChrome();
        };
        debugFlushTimer.Tick += (_, _) => FlushDebugOutput();
    }

    void EnsureRunningChrome()
    {
        runPhaseDelay.Stop();
        if (phase != "running" || uiPhase == "running") return;
        if (runOutputPending)
        {
            runOutputPending = false;
            if (Output.Text.Length != 0) Output.Text = "";
            PaintFrame("", "");
        }
        ApplyPhaseChrome("running");
        if (session != null) ClearTree();
    }

    void FlushDebugOutput()
    {
        debugFlushTimer.Stop();
        if (debugOutput.Length > 0)
        {
            string chunk = debugOutput.ToString().ReplaceLineEndings("\r");
            debugOutput.Clear();
            string existing = Output.Text;
            if (existing.Length == 0)
                Output.Text = chunk.Length > 100_000 ? chunk[^100_000..] : chunk;
            else if (existing.Length + chunk.Length > 100_000)
            {
                string combined = existing + chunk;
                Output.Text = combined[^100_000..];
            }
            else Output.Text = existing + chunk;
        }
        if (pendingDebugScreen is { } frame)
        {
            pendingDebugScreen = null;
            PaintFrame(frame.Text, frame.Colors);
        }
    }

    void ApplyPhaseChrome(string state)
    {
        if (phaseInitialized && uiPhase == state) return;
        phaseInitialized = true;
        uiPhase = state;
        bool idle = state == "idle", paused = state == "paused";
        UpdateInputTab();
        ShowCaption();
        StructureMode.IsEnabled = idle;
        if (!idle && session == null) Pane(false);
        UpdateEntryActions();
        if (session != null) Pane(true);
        SettingsButton.IsEnabled = idle;
        Documents.IsHitTestVisible = idle;
        TerminalRun.IsEnabled = idle;
        foreach (var item in editItems) item.IsEnabled = idle;
        if (RunMenu.Items.FirstOrDefault() is MenuFlyoutItem verify) verify.IsEnabled = idle;
        Editor.IsReadOnly = !idle;
        fullView.IsEnabled = Inputs.IsEnabled = idle;
        CollapseOutput.IsEnabled = !live;
        foreach (var key in new[] { "new", "open", "save", "saveAs", "run" }) buttons[key].IsEnabled = idle;
        foreach (var key in new[] { "stepIn", "stepOut", "next" }) buttons[key].IsEnabled = paused;
        buttons["pause"].IsEnabled = !idle && !paused && session != null;
        buttons["stop"].IsEnabled = !idle;
        buttons["debug"].IsEnabled = idle || paused;
        string debugAction = (paused ? T("Folytatás", "Continue") : T("Hibakeresés", "Debug")) + "   F5";
        ToolTipService.SetToolTip(DebugButton, debugAction);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(DebugButton, debugAction);
        Frames.IsEnabled = paused;
        Status.Text = idle ? T("Kész", "Ready") : paused ? T("Megállítva", "Paused") : T("Fut", "Running");
    }

    void Phase(string state)
    {
        EnsureDebugTimers();
        if (phaseInitialized && phase == state) return;
        runPhaseDelay.Stop();
        DismissHints();
        phase = state;
        if (state == "paused" && request == "line") draft = Reply.Text;
        if (state == "idle") { draft = ""; Editor.StoppedAt = 0; runOutputPending = false; }
        if (state == "idle" || state == "paused") FinishTerminal();
        epoch++;
        if (state == "running")
        {
            if (uiPhase == "paused")
            {
                if (TreeReady || Vars.IsHitTestVisible) ClearTree();
                Frames.IsEnabled = false;
                Value.Text = "";
            }
            runPhaseDelay.Start();
            return;
        }
        if (state == "idle")
        {
            Frames.ItemsSource = null;
            Value.Text = "";
            WatchResult.Text = "";
            if (TreeReady || Vars.RootNodes.Count > 0) ClearTree();
        }
        else if (state == "paused")
        {
            Frames.IsEnabled = true;
            ClearTree();
            Value.Text = "";
        }
        ApplyPhaseChrome(state);
    }
    void End()
    {
        runPhaseDelay.Stop();
        debugFlushTimer.Stop();
        debugOutput.Clear();
        pendingDebugScreen = null;
        var p = runner; runner = null;
        if (p != null && !p.HasExited) { p.Kill(); p.WaitForExit(1500); }
        var old = session; session = null; old?.Dispose(); ShowPoints();
        Phase("idle");
        if (snapshot != null)
        {
            string file = snapshot;
            snapshot = null;
            try { if (File.Exists(file)) File.Delete(file); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }
    string[] Prepare(bool interactive = false, bool deferClear = false)
    {
        debugFlushTimer.Stop();
        debugOutput.Clear();
        pendingDebugScreen = null;
        Notice.IsOpen = false;
        if (outline.Source != Editor.Text) RefreshStructure();
        var args = InputValues(interactive || !outline.NeedsInput ? "" : Inputs.Text);
        var data = Bytes();
        snapshot = Path.Combine(Path.GetTempPath(), $"pszkod-{Guid.NewGuid():N}.txt");
        File.WriteAllBytes(snapshot, data);
        current.RunIssues = []; UpdateProblems();
        if (!deferClear || tab != 3) Tab(0);
        if (deferClear)
        {
            runOutputPending = true;
        }
        else
        {
            runOutputPending = false;
            if (Output.Text.Length != 0) Output.Text = "";
            PaintFrame("", "");
        }
        return args;
    }

    string[] InputValues(string input)
    {
        var args = new List<string>();
        StringBuilder word = new();
        bool quote = false, token = false;
        foreach (char c in input + " ")
        {
            if (c == '"') { quote = !quote; token = true; }
            else if (char.IsWhiteSpace(c) && !quote)
            {
                if (token) args.Add(word.ToString());
                token = false; word.Clear();
            }
            else { word.Append(c); token = true; }
        }
        if (quote) throw new FormatException(T("Hiányzó idézőjel", "Missing quote"));
        return args.ToArray();
    }
    Task Run() => RunProgram(false);

    async Task Debug()
    {
        if (phase == "paused") { await Move("continue"); return; }
        if (phase != "idle") return;
        EnsureDebugTimers();
        var queue = DispatcherQueue;
        DebugSession? d = null;
        try
        {
            var args = Prepare();
            session = d = new DebugSession(Engine, lang);
            Phase("running");
            requests = 0;
            bool drew = false;
            d.Screen += (text, colors) => queue.TryEnqueue(() =>
            {
                if (session != d) return;
                pendingDebugScreen = (text, colors);
                drew = true;
                if (!debugFlushTimer.IsEnabled) debugFlushTimer.Start();
            });
            d.Input += (id, type) => queue.TryEnqueue(() =>
            {
                if (session != d || phase != "running") return;
                EnsureRunningChrome();
                FlushDebugOutput();
                debugRequest = id;
                live = true;
                TemporaryOutput(.40);
                ShowPrompt(type, drew);
                drew = false;
                if (type == "line")
                {
                    Reply.Text = draft;
                    Reply.SelectionStart = draft.Length;
                    draft = "";
                }
                Status.Text = ReadingKey ? T("Billentyűre vár", "Waiting for key") : T("Bemenetre vár", "Waiting for input");
            });
            d.Output += msg => queue.TryEnqueue(() =>
            {
                if (session != d) return;
                debugOutput.Append(msg);
                if (debugOutput.Length > 100_000) debugOutput.Remove(0, debugOutput.Length - 100_000);
                if (!debugFlushTimer.IsEnabled) debugFlushTimer.Start();
            });
            d.Diagnostic += msg => queue.TryEnqueue(() => { if (session == d) ReportRun(msg, 1); });
            d.Status += msg => queue.TryEnqueue(() =>
            {
                if (session != d) return;
                if (msg.StartsWith(T("Kilépési kód ", "Exit code "), StringComparison.Ordinal)) Status.Text = msg;
                else Notify(msg);
            });
            d.Phase += state => queue.TryEnqueue(async () =>
            {
                if (session != d) return;
                if (state == "idle") { FlushDebugOutput(); End(); return; }
                if (state == "running")
                {
                    Phase("running");
                    return;
                }
                runPhaseDelay.Stop();
                FlushDebugOutput();
                if (phase != "paused") Phase("paused");
                else
                {
                    epoch++;
                    if (TreeReady || Vars.IsHitTestVisible) ClearTree();
                    Frames.IsEnabled = true;
                    Value.Text = "";
                }
                int version = epoch;
                await Guard(async () =>
                {
                    var frames = await d.Stack();
                    if (version != epoch) return;
                    Frames.ItemsSource = frames; Frames.SelectedIndex = 0;
                });
            });
            await d.Start(snapshot!, args, points, conditions);
            if (session == d) ShowPoints();
        }
        catch (Exception ex) when (d != null && session == d && snapshot != null && ex.Message.Contains(snapshot + ":", StringComparison.OrdinalIgnoreCase))
        {
            try { ReportRun(ex.Message, 1); } finally { End(); }
        }
        catch { if (d == session) End(); throw; }
    }
    async Task Move(string id)
    {
        if (session is { } d) await d.Command(id);
    }
    Task RefreshFrame() => RefreshFrame(true);

    async Task RefreshFrame(bool navigate)
    {
        if (phase != "paused" || session is not { } d || Frames.SelectedItem is not DebugFrame frame) return;
        int version = ++epoch;
        if (TreeReady || Vars.IsHitTestVisible) ClearTree();
        if (navigate && frame.Line > 0)
        {
            int offset = 0;
            for (int i = 1; i < frame.Line; i++)
            {
                offset = Editor.Text.IndexOf('\r', offset) + 1;
                if (offset == 0) break;
            }
            if (frame.Line == 1 || offset > 0)
            {
                // F10 and call-stack navigation should leave keyboard focus
                // on the user's watch expression, stack or variable row.
                var focus = Microsoft.UI.Xaml.Input.FocusManager.GetFocusedElement(Root.XamlRoot)
                    as Microsoft.UI.Xaml.DependencyObject;
                while (focus != null && focus != DebugPane)
                    focus = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(focus);
                if (focus == null) Editor.Focus(Microsoft.UI.Xaml.FocusState.Programmatic);
                Editor.StoppedAt = frame.Line;
                Editor.Select(offset, 0);
            }
        }
        await LoadTree(d, frame, version);
        if (version != epoch) return;
        await Evaluate();
    }
    async Task Evaluate()
    {
        string expr = Watch.Text;
        if (expr.Trim() == "") WatchResult.Text = "";
        if (phase != "paused" || session is not { } d || Frames.SelectedItem is not DebugFrame f || expr.Trim() == "") return;
        int version = epoch;
        string result;
        try { result = await d.Evaluate(f.Id, expr); }
        catch (Exception ex) { result = ex.Message; }
        if (version == epoch && expr == Watch.Text) WatchResult.Text = result;
    }
    async Task Change()
    {
        if (session is not { } d || SelectedVariable is not { } v) return;
        int version = epoch;
        await d.SetValue(v, Value.Text);
        if (session == d && version == epoch) await RefreshFrame(false);
    }
}
