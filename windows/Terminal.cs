using Microsoft.UI.Xaml;
using System.Diagnostics;
using System.Text;
using System.Text.Json;
using Windows.System;

namespace PszKod;

public sealed partial class MainWindow
{
    bool live;
    string request = "";
    bool ReadingKey => request == "key";
    int requests;
    void SetupTerminal()
    {
        Localize(() =>
        {
            Send.Content = T("Küldés", "Send");
        });
        Bind("terminal", TerminalRun, () => T("Futtatás élő bemenettel", "Run with live input"),
            Interactive, VirtualKey.Enter, VirtualKeyModifiers.Control);
        Send.Click += async (_, _) => await Guard(() => Submit(Reply.Text));
        Reply.TextChanged += async (_, _) =>
        {
            if (ReadingKey && Reply.Text.Length != 0) await Guard(() => Submit(Reply.Text.EnumerateRunes().First().ToString()));
        };
        Reply.PreviewKeyDown += async (_, e) =>
        {
            if (request == "") return;
            if (e.Key == VirtualKey.F5 && Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift)
                .HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down))
            {
                e.Handled = true; End(); return;
            }
            string? value = ReadingKey ? KeyName(e.Key) : e.Key == VirtualKey.Enter ? Reply.Text : null;
            if (value == null) return;
            e.Handled = true;
            await Guard(() => Submit(value));
        };
    }

    static string? KeyName(VirtualKey k) => k switch
    {
        VirtualKey.Space => "SPACE",
        VirtualKey.Escape => "ESC",
        VirtualKey.Back => "BACKSPACE",
        VirtualKey.PageUp => "PGUP",
        VirtualKey.PageDown => "PGDN",
        VirtualKey.Enter or VirtualKey.Tab or VirtualKey.Home or VirtualKey.End or VirtualKey.Insert
            or VirtualKey.Delete or VirtualKey.Left or VirtualKey.Right or VirtualKey.Up or VirtualKey.Down
            or (>= VirtualKey.F1 and <= VirtualKey.F12) => k.ToString().ToUpperInvariant(),
        _ => null
    };

    int debugRequest;
    void ShowPrompt(string type, bool drew)
    {
        EnsureRunningChrome();
        request = type; requests++; CollapseOutput.IsEnabled = false;
        Prompt.Text = ReadingKey ? T("Billentyű", "Key") : T("Bemenet", "Input");
        Reply.PlaceholderText = ReadingKey ? T("Nyomj le egy billentyűt", "Press a key") : T("Írj be egy sort, majd Enter", "Type a line and press Enter");
        Send.Visibility = ReadingKey ? Visibility.Collapsed : Visibility.Visible;
        Reply.IsEnabled = Send.IsEnabled = true;
        Tab(drew ? 3 : 0);
        Status.Text = ReadingKey ? T("Billentyűre vár", "Waiting for key") : T("Bemenetre vár", "Waiting for input");
        Reply.Focus(FocusState.Programmatic);
    }

    void FinishTerminal()
    {
        if (!live && request == "" && debugRequest == 0 && TerminalBar.Visibility == Visibility.Collapsed && temporaryOutputRatio == null)
            return;
        live = false; request = ""; debugRequest = 0;
        if (!CollapseOutput.IsEnabled) CollapseOutput.IsEnabled = true;
        if (Reply.Text.Length != 0) Reply.Text = "";
        if (TerminalBar.Visibility != Visibility.Collapsed) TerminalBar.Visibility = Visibility.Collapsed;
        TemporaryOutput(null);
    }

    async Task Submit(string value)
    {
        if (request == "") return;
        request = "";
        Reply.Text = ""; Reply.IsEnabled = Send.IsEnabled = false;
        Status.Text = Prompt.Text = T("Fut", "Running");
        if (session is { } d)
        {
            int id = debugRequest;
            FinishTerminal();
            Status.Text = Prompt.Text;
            try { await d.SendInput(id, value); }
            catch when (session != d || phase != "running") { }
            return;
        }
        if (runner is not { } p) return;
        // The engine can exit and be disposed before this await resumes.
        var input = p.StandardInput;
        input.AutoFlush = true;
        await input.WriteLineAsync(JsonSerializer.Serialize(value));
    }

    Task Interactive() => RunProgram(true);

    // One session consumes queued values first, then waits for live input.
    // Ctrl+Enter deliberately skips the queue without changing the saved input.
    async Task RunProgram(bool liveOnly)
    {
        if (phase != "idle") return;
        using var p = new Process();
        bool started = false;
        try
        {
            if (Editor.Text == EditorTemplate())
            {
                Editor.Focus(FocusState.Programmatic);
                Notify(T("A főprogram még üres.", "The main program is empty."), Microsoft.UI.Xaml.Controls.InfoBarSeverity.Informational);
                return;
            }
            var input = Prepare(liveOnly, deferClear: true);
            p.StartInfo = new ProcessStartInfo(Engine)
            {
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardInput = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                StandardInputEncoding = new UTF8Encoding(false),
                StandardOutputEncoding = Encoding.UTF8,
                StandardErrorEncoding = Encoding.UTF8,
                ArgumentList = { "--lang", lang, "--ide-terminal", "--", snapshot! }
            };
            foreach (string value in input) p.StartInfo.ArgumentList.Add(value);
            p.Start(); started = true; runner = p; live = true; requests = 0;
            Phase("running");

            var stderr = p.StandardError.ReadToEndAsync();
            bool drew = false;
            int events = 0;
            var output = new StringBuilder();
            int rendered = 0;
            var clock = Stopwatch.StartNew();
            string? screen = null;
            string colors = "";
            void Flush()
            {
                if (output.Length > 100_000) { output.Remove(0, output.Length - 100_000); rendered = -1; }
                if (output.Length != rendered)
                {
                    runOutputPending = false;
                    rendered = output.Length;
                    string text = output.ToString().ReplaceLineEndings("\r");
                    if (Output.Text != text)
                    {
                        Output.Text = text;
                        Output.Select(text.Length, 0);
                    }
                }
                if (screen != null) { runOutputPending = false; PaintFrame(screen, colors); screen = null; }
                clock.Restart();
            }
            while (runner == p && await p.StandardOutput.ReadLineAsync() is { } line)
            {
                if (runner != p) return;
                using var msg = JsonDocument.Parse(line);
                var data = msg.RootElement;
                string type = data.GetProperty("type").GetString()!;
                switch (type)
                {
                    case "write":
                        output.Append(data.GetProperty("text").GetString());
                        break;
                    case "screen":
                        screen = data.GetProperty("text").GetString()!;
                        colors = data.GetProperty("colors").GetString()!;
                        drew = true;
                        break;
                    case "line":
                    case "key":
                        Flush();
                        TemporaryOutput(.40);
                        ShowPrompt(type, drew);
                        drew = false;
                        break;
                }
                if (clock.ElapsedMilliseconds >= 80) Flush();
                if (++events % 64 == 0) await Task.Delay(1);
            }
            await p.WaitForExitAsync();
            var err = await stderr;
            if (runner != p) return;
            Flush();
            if (output.Length == 0 && Output.Text.Length != 0) Output.Text = "";
            if (!drew && Display.Text.Length != 0) PaintFrame("", "");
            runOutputPending = false;
            if (!ReportRun(err, p.ExitCode))
            {
                bool noOutput = Output.Text.Length == 0 && Display.Text.Length == 0;
                Tab(Display.Text != "" && (Output.Text == "" || !liveOnly) ? 3 : 0);
                End();
                Status.Text = noOutput ? T("A program befejeződött kiírás nélkül.", "Program finished without output.") :
                    T("Futtatás kész", "Run complete");
            }
        }
        catch (IOException) when (started && runner != p)
        {
            // The Stop command already disposed this run.
        }
        finally { if (runner == p || !started) End(); }
    }
}
