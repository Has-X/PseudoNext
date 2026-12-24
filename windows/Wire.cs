using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Threading.Channels;

namespace PszKod;

/// <summary>One Rust stdio service. Only the reader dispatches protocol events.</summary>
internal sealed class Wire : IDisposable
{
    private const int RequestLimit = 16 * 1024 * 1024; // cli/src/wire.rs
    private readonly Process process;
    private readonly bool dap;
    private readonly Channel<Packet> outgoing = Channel.CreateUnbounded<Packet>(
        new UnboundedChannelOptions { SingleReader = true });
    private readonly Dictionary<int, TaskCompletionSource<JsonElement>> pending = new();
    private readonly Lock gate = new();
    private int sequence;
    private bool closed;

    private sealed record Packet(int Id, byte[] Body);
    public event Action<string, JsonElement>? Event;
    public event Action<string>? Failed;

    public Wire(string exe, string lang, bool dap)
    {
        this.dap = dap;
        var start = new ProcessStartInfo(exe)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardInput = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardErrorEncoding = Encoding.UTF8,
            ArgumentList = { "--lang", lang, dap ? "--dap" : "--lsp" }
        };
        process = Process.Start(start) ?? throw new IOException(exe);
        var errors = process.StandardError.ReadToEndAsync();
        var input = process.StandardInput.BaseStream;
        var output = process.StandardOutput.BaseStream;
        _ = Task.Run(() => WriteLoop(input));
        _ = Task.Run(() => ReadLoop(output, errors));
    }

    public Task<JsonElement> Request(string method, object args) => Send(method, args, false);
    public Task Notify(string method, object args) => Send(method, args, true);

    private Task<JsonElement> Send(string method, object args, bool notification)
    {
        lock (gate)
        {
            ObjectDisposedException.ThrowIf(closed, this);
            int id = ++sequence;
            object message = notification
                ? new { jsonrpc = "2.0", method, @params = args }
                : dap ? new { type = "request", seq = id, command = method, arguments = args }
                      : new { jsonrpc = "2.0", id, method, @params = args };
            var bytes = JsonSerializer.SerializeToUtf8Bytes(message);
            if (bytes.Length > RequestLimit)
                throw new InvalidDataException("Content-Length > 16 MiB");
            var completion = new TaskCompletionSource<JsonElement>(
                TaskCreationOptions.RunContinuationsAsynchronously);
            pending.Add(id, completion);
            // Negative IDs mark notifications, which complete on flush rather than reply.
            outgoing.Writer.TryWrite(new Packet(notification ? -id : id, bytes));
            return completion.Task;
        }
    }

    private async Task WriteLoop(Stream input)
    {
        try
        {
            await foreach (var packet in outgoing.Reader.ReadAllAsync())
            {
                var header = Encoding.ASCII.GetBytes($"Content-Length: {packet.Body.Length}\r\n\r\n");
                await input.WriteAsync(header);
                await input.WriteAsync(packet.Body);
                await input.FlushAsync();
                if (packet.Id < 0) Complete(-packet.Id, default, null);
            }
        }
        catch (Exception ex) { Stop(ex); }
    }

    private async Task ReadLoop(Stream output, Task<string> errors)
    {
        try
        {
            using var stream = new BufferedStream(output);
            while (true)
            {
                int length = ReadLength(stream);
                if (length == -1)
                {
                    var detail = (await errors.WaitAsync(TimeSpan.FromSeconds(2))).Trim();
                    throw new EndOfStreamException(detail.Length == 0 ? "pszkod: EOF" : detail);
                }
                var payload = new byte[length];
                stream.ReadExactly(payload);
                Dispatch(JsonSerializer.Deserialize<JsonElement>(payload));
            }
        }
        catch (Exception ex) { Stop(ex); }
    }

    private static int ReadLength(Stream stream)
    {
        // Never mix a text reader with the binary payload. Length counts UTF-8 bytes.
        Span<byte> header = stackalloc byte[4096];
        for (int i = 0; i < header.Length; i++)
        {
            int b = stream.ReadByte();
            if (b < 0) return i == 0 ? -1 : throw new EndOfStreamException();
            header[i] = (byte)b;
            if (b != '\n' || !header[..(i + 1)].EndsWith("\r\n\r\n"u8)) continue;
            int? length = null;
            foreach (string field in Encoding.ASCII.GetString(header[..(i + 1)]).Split("\r\n"))
            {
                if (!field.StartsWith("Content-Length:", StringComparison.OrdinalIgnoreCase)) continue;
                if (length.HasValue || !int.TryParse(field.AsSpan(15), out int size) || size is <= 0 or > 128 * 1024 * 1024)
                    throw new InvalidDataException("pszkod: Content-Length");
                length = size;
            }
            if (length.HasValue) return length.Value;
            break;
        }
        throw new InvalidDataException("pszkod: Content-Length");
    }

    private void Dispatch(JsonElement message)
    {
        if (message.TryGetProperty(dap ? "event" : "method", out var name))
        {
            if (!message.TryGetProperty(dap ? "body" : "params", out var data))
                data = JsonSerializer.SerializeToElement(new { });
            Event?.Invoke(name.GetString()!, data);
            return;
        }

        int id = message.GetProperty(dap ? "request_seq" : "id").GetInt32();
        string? error = null;
        if (dap && !message.GetProperty("success").GetBoolean())
            error = message.TryGetProperty("message", out var reason) ? reason.ToString() : "DAP";
        if (!dap && message.TryGetProperty("error", out var problem))
            error = problem.GetProperty("message").ToString();
        message.TryGetProperty(dap ? "body" : "result", out var result);
        Complete(id, result, error);
    }

    private void Complete(int id, JsonElement result, string? error)
    {
        TaskCompletionSource<JsonElement>? completion;
        lock (gate)
            if (!pending.Remove(id, out completion)) return;
        if (error == null) completion.TrySetResult(result);
        else completion.TrySetException(new InvalidOperationException(error));
    }

    public void Dispose() => Stop(null);

    private void Stop(Exception? error)
    {
        lock (gate)
        {
            if (closed) return;
            closed = true;
            outgoing.Writer.TryComplete();
            foreach (var request in pending.Values)
                if (error == null) request.TrySetCanceled();
                else request.TrySetException(error);
            pending.Clear();
        }
        try
        {
            if (!process.HasExited) process.Kill();
        }
        catch (InvalidOperationException) { } // Already exited.
        catch (System.ComponentModel.Win32Exception ex) { error ??= ex; }
        finally { process.Dispose(); }
        if (error != null) Failed?.Invoke(error.Message);
    }
}
