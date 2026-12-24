using System.Text.Json;

namespace PszKod;

internal sealed record WorkspaceProfile
{
    public double SideWidth { get; set; } = 350;
    public double OutputHeight { get; set; } = 170;
    public double FontSize { get; set; } = 15;
    public bool Wrap { get; set; }
    public int HiddenPanels { get; set; }
    public bool AutoHints { get; set; } = true;
    public string Theme { get; set; } = "system";

    public static WorkspaceProfile Default(int index) => index switch
    {
        1 => new() { FontSize = 21, Wrap = true, OutputHeight = 210 },
        2 => new() { FontSize = 13, SideWidth = 300, OutputHeight = 130 },
        _ => new()
    };

    public void Normalize()
    {
        HiddenPanels &= 63;
        SideWidth = Math.Clamp(SideWidth, 240, 2400);
        OutputHeight = Math.Clamp(OutputHeight, 90, 1600);
        FontSize = Math.Clamp(FontSize, 11, 32);
        if (Theme is not ("light" or "dark")) Theme = "system";
    }
}

internal sealed record Preferences
{
    public string Language { get; set; } = "hu";
    public int Active { get; set; }
    public WorkspaceProfile[] Profiles { get; set; } = [WorkspaceProfile.Default(0), WorkspaceProfile.Default(1), WorkspaceProfile.Default(2)];
    public Preferences Copy() => this with { Profiles = Profiles.Select(p => p with { }).ToArray() };

    public static Preferences Load(string path)
    {
        try
        {
            if (!File.Exists(path)) return new();
            var value = JsonSerializer.Deserialize<Preferences>(File.ReadAllText(path));
            if (value?.Profiles is not { Length: 3 } || value.Profiles.Any(p => p == null)) return new();
            foreach (var p in value.Profiles) p.Normalize();
            if (value.Language != "en") value.Language = "hu";
            value.Active = Math.Clamp(value.Active, 0, 2);
            return value;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException) { return new(); }
    }

    public void Save(string file)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(file)!);
        string temp = file + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try
        {
            File.WriteAllText(temp, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
            File.Move(temp, file, true);
        }
        finally { if (File.Exists(temp)) File.Delete(temp); }
    }
}
