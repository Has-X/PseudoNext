namespace PszKod;

internal static partial class HelpCatalog
{
    internal static IEnumerable<HelpTopic> Guides()
    {
        yield return new HelpTopic("ide-files", "Fülek, mentés és kódolás", "Tabs, saving and encoding",
            "A Ctrl+N új fület nyit. A Ctrl+O meglévő fájlt nyit meg, a Ctrl+S menti az aktív fület. Másolat készítéséhez használd a Ctrl+Shift+S billentyűket. A fület Ctrl+W zárja be.\n\n" +
            "Az IDE Windows-1250 kódolású szövegfájlokat kezel. Ha az ékezetek hibásan jelennek meg, mentés előtt ellenőrizd az eredeti fájl kódolását. Más kódolású fájlból készíts Windows-1250 másolatot.",
            "Press Ctrl+N for a new tab, Ctrl+O to open a file and Ctrl+S to save the active tab. Use Ctrl+Shift+S to save a copy. Ctrl+W closes the tab.\n\n" +
            "The IDE reads and writes Windows-1250 text files. If accented letters look wrong, check the original file’s encoding before saving. For a different encoding, convert a copy to Windows-1250.",
            "txt cp1250 ANSI karakterkészlet ékezetek mentés másként save as file open close");

        yield return new HelpTopic("ide-edit", "Keresés és kódszerkesztés", "Find and edit code",
            "A Ctrl+F az aktív fülön keres. F3 a következő, Shift+F3 az előző találatra ugrik. A Szerkesztés menüben teljes sorok behúzását és megjegyzéseit is módosíthatod.\n\n" +
            "Gépeléskor a kurzornál jelennek meg a javaslatok. A nyilakkal választhatsz, a Tab vagy az Enter beilleszti a nevet. Az Esc bezárja a listát. A Ctrl+Szóköz kézzel is megnyitja. Egy hívás zárójelei között Ctrl+Shift+Szóköz mutatja a paramétereket. A Ctrl+Shift+I formázza a kódot.",
            "Ctrl+F searches the active tab. F3 moves to the next match and Shift+F3 to the previous one. Use the Edit menu to indent or comment complete lines.\n\n" +
            "Suggestions appear as you type. Use the arrow keys to choose a name, Tab or Enter to insert it and Esc to dismiss. Ctrl+Space also opens the list. Inside a call, press Ctrl+Shift+Space to see the parameters. Ctrl+Shift+I formats the code.",
            "gyorsbillentyű billentyűparancs paramétersúgó formázás shortcut keyboard autocomplete signature help indent uncomment");

        yield return new HelpTopic("ide-navigation", "Hivatkozások és átnevezés", "References and renaming",
            "Állj egy azonosítóra. F12 a definícióhoz ugrik, Shift+F12 megmutatja a hivatkozásokat. Egy találatra kattintva az adott sorhoz jutsz.\n\n" +
            "Nyomj F2-t, adj meg új nevet, majd nézd át a módosuló sorokat. Rekordmezőnél ellenőrizd, hogy a kívánt rekord használatait látod. Jóváhagyás után egy Ctrl+Z minden cserét visszavon, a Ctrl+Y újra alkalmazza őket.",
            "Place the cursor on a name. F12 jumps to its definition and Shift+F12 lists references. Select a match to jump to its line.\n\n" +
            "Press F2, enter a new name and review the affected lines. For a record field, check that the references belong to the intended record. After applying, press Ctrl+Z once to undo all replacements or Ctrl+Y to redo them.",
            "definíció rekordmező előnézet visszavonás rename identifier field preview undo redo");

        yield return new HelpTopic("ide-structure", "Deklarációk a Szerkezet panelen", "Declarations in the Structure panel",
            "Először válaszd ki a főprogramot vagy az alprogramot. A Változók lap a kiválasztott programrészhez tartozik, a Konstansok és a Típusok közösek.\n\n" +
            "Kattintással kijelölheted a sort, dupla kattintással szerkesztheted. Ha egy mező nem fér az oszlopba, rövidítsd az értéket. A megjegyzésekkel összefonódó deklarációkat a Nézet menü Teljes fájl megjelenítése nézetében módosítsd.",
            "Start by selecting the main program or a routine. Variables belong to the selected scope. Constants and Types are shared.\n\n" +
            "Click once to select, twice to edit. If a value exceeds its column width, shorten it. Edit declarations interleaved with comments with View → Show full file.",
            "táblázat változó konstans típus helyi table variable scope type constant column width");

        yield return new HelpTopic("ide-signature", "Paraméterek és hívások módosítása", "Change parameters and calls",
            "A kód feletti füleken válassz alprogramot, majd a Műveletek menüben nyisd meg szerkesztésre. A nyilakkal átrendezheted a paramétereket. Új paraméternél olyan kifejezést adj meg, amely minden meglévő hívásnál érvényes.\n\n" +
            "Nézd át az előnézetet, mert az argumentumok kiértékelési sorrendje változhat. A kivett paraméter helyi változó marad. Használat előtt adj neki értéket.",
            "Select a routine above the editor and edit it from Actions. Move parameters with the arrows. For a new parameter, supply an expression that is valid at every existing call site.\n\n" +
            "Review the preview because argument evaluation order can change. A removed parameter remains a local variable. Give it a value before reading it.",
            "eljárás függvény argumentum sorrend alprogram signature refactor reorder procedure function");

        yield return new HelpTopic("ide-run", "Futtatás és élő bemenet", "Run with live input",
            "A Ctrl+F5 a szerkesztő aktuális tartalmát futtatja. A Bemenet lapon már futtatás előtt megadhatod az adatokat. Itt szóközzel válaszd el az értékeket, a több szóból álló szöveget tedd dupla idézőjelek közé.\n\n" +
            "A program a hiányzó adatot futás közben kéri be. A Ctrl+Enter kihagyja az előre megadott bemenetet. A sort Enterrel küldd el. Billentyűkérésnél közvetlenül a kért gombot nyomd meg. A 40 × 80 fülön láthatod a képernyőt. A Shift+F5 várakozás közben is leállítja a programot.",
            "Ctrl+F5 runs the current editor contents. On the Input tab, separate values with spaces and put text containing spaces in double quotes.\n\n" +
            "The program asks for any missing input as it runs. Ctrl+Enter skips the preset input. Press Enter to submit a line. For a key prompt, press the requested key directly. Switch to the 40 × 80 tab to see the screen. Shift+F5 stops the program even while it waits for input.",
            "bemenet kimenet billentyűzet képernyő leállítás 40x80 terminal output screen keyboard stop");

        yield return new HelpTopic("ide-debug", "Töréspontok és léptetés", "Breakpoints and stepping",
            "Állj a vizsgálandó utasításra. F9 beállítja vagy törli a töréspontot. Shift+F9 segítségével feltételt is adhatsz hozzá. Az első F5 az első utasításnál áll meg. Újabb F5 folytatja a futást.\n\n" +
            "Az F10 átlépi a hívást, az F11 belép az alprogramba, a Shift+F11 kilép belőle. Az F6 szüneteltet. Válassz egy szintet a hívási láncban, majd bontsd ki a változófát. A konstansok csak olvashatók.",
            "Place the cursor on a statement. F9 toggles a breakpoint and Shift+F9 lets you set a condition. The first F5 pauses at the first statement. Press F5 again to continue.\n\n" +
            "F10 steps over a call, F11 steps into it and Shift+F11 steps out. F6 pauses execution. Choose a frame in the call stack and expand the variable tree. Constants are read-only.",
            "hibakereső feltételes töréspont figyelőkifejezés debugger conditional breakpoint watch pause step");

        yield return new HelpTopic("ide-errors", "Hibák keresése és javítása", "Find and fix errors",
            "A Ctrl+F9 futtatás nélkül ellenőrzi a forrást. Kattints a hibára, vagy nyomj F8-at. A jobb oldali számpár a sort és az oszlopot jelöli. Ellenőrizd a kijelölt sorban és az előző sorban a zárójeleket, az idézőjeleket és a behúzást. Javítás után ellenőrizd újra a programot.\n\n" +
            "Ha a hiba csak futáskor jelentkezik, állj meg előtte törésponttal. Nézd meg, kapott-e már értéket a változó, és a tömbindex 1 és az adott dimenzió mérete közé esik-e.",
            "Ctrl+F9 checks the source without running it. Click a problem or press F8. The numbers on the right show the line and column. Check parentheses, quotes and indentation on that line and the previous line. After correcting the source, run the check again.\n\n" +
            "For a runtime error, set a breakpoint before the failing statement. Check whether each variable has a value and whether each array index is between 1 and the size of its dimension.",
            "szintaktikai ellenőrzés hibaüzenet tömbindex kezdőérték syntax check diagnostics runtime uninitialized bounds");

        yield return new HelpTopic("ide-settings", "Nyelv, téma és panelméretek", "Language, theme and panel sizes",
            "Állítsd le a futást, majd kattints a fogaskerékre. A Felület nyelve mezőben válassz nyelvet. A téma, a betűméret és a sortörés profilonként külön állítható. Az Alkalmaz után a nyitott források megmaradnak.\n\n" +
            "A Ctrl+B az oldalsávot, a Ctrl+J az alsó panelt nyitja és zárja. Húzd az oldalsáv vagy a kimenet szélén lévő fogantyút. Billentyűzettel a Tab segítségével lépj rá, majd használd a nyilakat. Dupla kattintás vagy a Home billentyű visszaállítja az alapméretet.",
            "Stop execution and click the gear. Choose the interface language. Each workspace profile has its own theme, font size and line wrapping. Apply keeps your open sources intact.\n\n" +
            "Ctrl+B toggles the sidebar and Ctrl+J toggles the bottom panel. Drag the handle beside the sidebar or above the output. For keyboard control, press Tab to focus the handle and use the arrow keys. Double-click or press Home to restore the default size.",
            "beállítások Ctrl+, magyar angol világos sötét átméretezés settings Hungarian English light dark resize splitter");
    }
}
