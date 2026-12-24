using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using static PszKod.Outline;

namespace PszKod;

public sealed partial class MainWindow
{
    string RoleName(string code) => code switch
    {
        "M" => T("Munkaváltozó", "Working variable"),
        "I" => T("Bemenet", "Input"),
        "O" => T("Kimenet", "Output"),
        "I,O" => T("Bemenet és kimenet", "Input and output"),
        "" => T("Nincs megadva", "Unspecified"),
        _ => code
    };

    async Task Form(Entry? old, Action<ContentDialog>? opened = null)
    {
        if (phase != "idle" || outline.Scopes.Count == 0) return;
        if (Editor.Text != outline.Source)
        {
            RefreshStructure();
            if (old != null) { Notify(T("Válaszd ki újra a sort.", "Reselect the entry.")); return; }
        }
        var snapshot = outline;
        bool variable = Category == Section.Variables, constant = Category == Section.Constants;
        bool hu = snapshot.Hungarian;
        string integer = hu ? "Egész" : "Integer";
        var body = new StackPanel { Spacing = 14, MinWidth = 332 };
        var error = FormNotice();
        TextBox Input(string header, string initial, string tag) => new()
        {
            Header = header,
            Text = initial,
            Tag = tag,
            IsSpellCheckEnabled = false,
            IsTextPredictionEnabled = false
        };
        var id = Input(T("Azonosító", "Identifier"), old?.Id ?? "", "identifier");
        id.IsReadOnly = old != null;
        body.Children.Add(id);
        var description = Input(T("Leírás", "Description"), old?.Description ?? "", "description");
        if (variable) body.Children.Add(description);

        var value = Input(T("Érték", "Value"), old?.Detail ?? "", "value");
        var type = new ComboBox
        {
            Header = variable ? T("Típus", "Type") : T("Típusleírás", "Type definition"),
            Tag = "type",
            IsEditable = true,
            HorizontalAlignment = HorizontalAlignment.Stretch,
            HorizontalContentAlignment = HorizontalAlignment.Stretch
        };
        string[] choices = hu ? ["Egész", "Valós", "Karakter", "Logikai", "Sztring", "Egészhalmaz", "Karakterhalmaz", "Szövegfájl"]
            : ["Integer", "Float", "Character", "Logical", "String", "Integer set", "Character set", "Textfile"];
        var options = choices.Concat(snapshot.Types.Where(t => variable || old == null || t.Row < old.Row).Select(t => t.Id));
        if (!variable) options = options.Concat(hu ? new[] { "Egydimenziós Egész tömb[5]", "Kétdimenziós Egész tömb[2,3]", "Rekord X Egész, Y Egész" }
            : new[] { "One dimensional Integer array[5]", "Two dimensional Integer array[2,3]", "Record X Integer, Y Integer" });
        string initialType = old?.Detail ?? (variable ? integer : "");
        type.ItemsSource = options.Append(initialType).Where(x => x.Length > 0).Distinct().ToArray();
        if (initialType.Length > 0) type.SelectedItem = initialType;
        body.Children.Add(constant ? value : type);
        var role = new ComboBox { Header = T("Jelleg", "Role"), Tag = "role", HorizontalAlignment = HorizontalAlignment.Stretch };
        if (variable)
        {
            string initial = old?.Role ?? "M";
            foreach (var key in new[] { "M", "I", "O", "I,O", initial }.Distinct())
                role.Items.Add(new ComboBoxItem { Tag = key, Content = RoleName(key) });
            role.SelectedItem = role.Items.Cast<ComboBoxItem>().First(item => (string)item.Tag == initial);
            body.Children.Add(role);
        }
        body.Children.Add(error);
        // An editable ComboBox can send a deferred change when the dialog opens.
        // Keep validation visible until a field actually differs from the rejected values.
        (string, string, string, string, int) State() => (id.Text, description.Text, value.Text, type.Text, role.SelectedIndex);
        var rejected = State();
        void Changed() { if (error.IsOpen && State() != rejected) error.IsOpen = false; }
        id.TextChanged += (_, _) => Changed();
        description.TextChanged += (_, _) => Changed();
        value.TextChanged += (_, _) => Changed();
        type.RegisterPropertyChangedCallback(ComboBox.TextProperty, (_, _) => Changed());
        role.SelectionChanged += (_, _) => Changed();
        string label = variable ? T("Változó", "Variable") : constant ? T("Konstans", "Constant") : T("Típus", "Type");
        var dialog = new ContentDialog
        {
            RequestedTheme = Root.RequestedTheme,
            XamlRoot = Root.XamlRoot,
            Content = body,
            Title = label,
            PrimaryButtonText = old == null ? T("Hozzáadás", "Add") : T("Alkalmaz", "Apply"),
            CloseButtonText = T("Mégse", "Cancel"),
            DefaultButton = ContentDialogButton.Primary
        };
        dialog.Opened += (_, _) => { Control first = old == null ? id : constant ? value : type; first.Focus(FocusState.Programmatic); };
        dialog.PrimaryButtonClick += (_, e) =>
        {
            try
            {
                string detail = constant ? value.Text : type.Text;
                string nature = variable ? (string)((ComboBoxItem)role.SelectedItem).Tag : "";
                Commit(snapshot, old, new Entry(-1, id.Text.Trim(), detail.Trim(), description.Text.Trim(), nature));
            }
            catch (Exception ex)
            {
                e.Cancel = true; rejected = State(); ShowNotice(error, ex.Message);
            }
        };
        if (opened != null) dialog.Opened += (_, _) => opened(dialog);
        await ShowDialog(dialog);
    }
}
