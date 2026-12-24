using Microsoft.UI.Xaml;
namespace PszKod;

public partial class App : Application
{
    private Window? window;
    public App() => InitializeComponent();
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        if (Environment.GetCommandLineArgs().Contains("--self-test"))
            UnhandledException += (_, e) => File.AppendAllText(Path.Combine(AppContext.BaseDirectory, "failure.log"), e.Exception.ToString() + "\n");
        window = new MainWindow();
        window.Activate();
    }
}
