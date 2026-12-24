using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;

namespace PszKod;

public sealed partial class MainWindow
{
    bool opening;
    static IEnumerable<string> LaunchPaths()
    {
        for (int i = 0; i < Args.Length; i++)
        {
            if (Args[i] == "--lang") { i++; continue; }
            if (Args[i] is "hu" or "en" || Args[i].StartsWith("--")) continue;
            yield return Args[i];
        }
    }

    bool CanImport() => !opening && !closed && !asking && phase == "idle" && !ContentDialogOpen();

    void SetupDrop()
    {
        Root.AllowDrop = true;
        Root.DragOver += (_, e) =>
        {
            if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
            e.Handled = true;
            e.AcceptedOperation = CanImport() ? DataPackageOperation.Copy : DataPackageOperation.None;
            e.DragUIOverride.Caption = T("Megnyitás külön füleken", "Open in separate tabs");
        };
        Root.Drop += async (_, e) =>
        {
            if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
            e.Handled = true;
            if (!CanImport()) return;
            var deferral = e.GetDeferral();
            try
            {
                await Guard(() => OpenDrop(e.DataView));
            }
            finally { deferral.Complete(); }
        };
    }

    async Task OpenDrop(DataPackageView data)
    {
        var items = await data.GetStorageItemsAsync();
        await OpenFiles(items.Select(item => item is StorageFile ? item.Path : item.Name + Path.DirectorySeparatorChar));
    }

    async Task OpenFiles(IEnumerable<string> paths)
    {
        if (!CanImport()) return;
        opening = true;
        try
        {
            var pending = new List<string>();
            var failures = new List<string>();
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var known = docs.Where(d => d.Path != null).ToDictionary(d => d.Path!, StringComparer.OrdinalIgnoreCase);
            var loaded = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            foreach (string raw in paths)
            {
                try
                {
                    string file = Path.GetFullPath(raw);
                    if (!seen.Add(file)) continue;
                    if (!file.EndsWith(".txt", StringComparison.OrdinalIgnoreCase))
                    {
                        failures.Add(Path.GetFileName(Path.TrimEndingDirectorySeparator(file)) + T(" – csak .txt", " – .txt only"));
                        continue;
                    }
                    if (!known.ContainsKey(file))
                    {
                        byte[] bytes = await File.ReadAllBytesAsync(file);
                        if (bytes.Contains((byte)0)) throw new InvalidDataException(T("Bináris adat", "Binary data"));
                        loaded[file] = legacy.GetString(bytes);
                    }
                    pending.Add(file);
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException or InvalidDataException)
                {
                    failures.Add(Path.GetFileName(raw) + " – " + ex.Message);
                }
            }
            if (closed) return;
            if (asking || phase != "idle" || ContentDialogOpen())
            {
                Notify(T("A megnyitás megszakadt. Próbáld újra.", "Opening interrupted. Try again."));
                return;
            }
            // The user may have changed tabs while file I/O was in flight.
            known = docs.Where(d => d.Path != null).ToDictionary(d => d.Path!, StringComparer.OrdinalIgnoreCase);
            Document? last = null;
            foreach (var file in pending)
            {
                if (known.TryGetValue(file, out var open)) { last = open; continue; }
                if (!loaded.TryGetValue(file, out string? text)) { failures.Add(Path.GetFileName(file)); continue; }
                last = AddDocument(text, Path.GetFileName(file), file, text.Contains("\r\n") ? "\r\n" : "\n", false);
            }
            if (last != null) ActivateDocument(last);
            if (failures.Count > 0) Notify(T($"Kihagyva ({failures.Count}) – ", $"Skipped ({failures.Count}) – ") + string.Join(", ", failures.Take(3)), InfoBarSeverity.Warning);
        }
        finally { opening = false; }
    }

    async Task TestImports(Action<bool, string> check)
    {
        var before = current;
        int count = docs.Count;
        var dir = Directory.CreateTempSubdirectory("pn-import-");
        try
        {
            string a = Path.Combine(dir.FullName, "ár víz.TXT"), b = Path.Combine(dir.FullName, "test.txt");
            string bad = Path.Combine(dir.FullName, "binary.txt");
            File.WriteAllBytes(bad, [0, 1]);
            File.WriteAllText(a, EditorTemplate() + T("Ki: 7", "Write: 7"), legacy);
            File.WriteAllText(b, EditorTemplate() + T("Ki: 8", "Write: 8"), legacy);
            var single = new DataPackage();
            single.SetStorageItems(new IStorageItem[] { await StorageFile.GetFileFromPathAsync(a) });
            await OpenDrop(single.GetView());
            check(path == a && docs.Count == count + 1, "storage item drop opens file");
            await OpenFiles([a, bad, Path.Combine(dir.FullName, "missing.txt"), "wrong.png", a, b]);
            check(Root.AllowDrop && docs.Count == count + 2 && path == b && Notice.IsOpen && Notice.Message.Contains("(3)"), "mixed batch and duplicate paths");
            Editor.SelectedText = " /* draft */";
            string draft = Editor.Text;
            var package = new DataPackage();
            package.SetStorageItems(new IStorageItem[] { await StorageFile.GetFileFromPathAsync(a), await StorageFile.GetFileFromPathAsync(b) });
            await OpenDrop(package.GetView());
            check(Dirty && Editor.Text == draft && docs.Count == count + 2, "import preserves unsaved tab");
            Editor.Undo();
            await CloseDocument(Find(b)!);
            await CloseDocument(Find(a)!);
            ActivateDocument(before);
            Notice.IsOpen = false;
        }
        finally { dir.Delete(true); }
    }
}
