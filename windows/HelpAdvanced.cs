namespace PszKod;

internal static partial class HelpCatalog
{
    internal static IEnumerable<HelpTopic> Advanced()
    {
        yield return new HelpTopic(
            "structures", "Tömbök és rekordok", "Arrays and records",
            "A P tömb első indexe a csapat, a második a forduló. Mindkettő 1-től indul. A belső ciklus a T tömbben összesíti a pontokat, majd az S rekord RED és BLUE mezője kapja meg az állást. A második forduló után mindkét csapatnak 4 pontja van. A Szerkezet panel Típusok lapján nézd meg a ROUNDS méreteit.",
            "The first index of P selects a team, the second a round. Both start at 1. The inner loop accumulates points in T, then copies the totals into the RED and BLUE fields of record S. Both teams have 4 points after round two. Inspect the dimensions of ROUNDS under Types in the Structure pane.",
            "tömb mátrix kétdimenziós rekord mező index forduló ciklus array matrix dimensions record field while do else",
            Sample("structures", "hu"), Sample("structures", "en"),
            "1 3 2\nPiros vezet\n2 4 4\nDöntetlen\n3 6 8\nKék vezet",
            "1 3 2\nRed leads\n2 4 4\nTie\n3 6 8\nBlue leads");

        yield return new HelpTopic(
            "parameters", "Érték vagy referencia?", "By value or by reference?",
            "A SCORE eljárás P paramétere másolatot kap (I). A lenullázása után is 5 marad a hívó POINTS változója. A T (I,O) és az M (O) viszont közvetlenül a TOTAL és a MARK értékét módosítja. Próbáld ki 6-tal is. Ez az érték nincs a megengedett pontok halmazában, így az összeg 10 marad.",
            "SCORE receives P by value (I). Setting P to zero leaves the caller’s POINTS at 5. T (I,O) and M (O) refer directly to TOTAL and MARK, so their changes reach the caller. Try 6 as input. It falls outside the set of valid scores, so the total stays at 10.",
            "paraméterátadás érték szerint referencia szerint eljárás hívás halmaz bemenet parameters arguments procedure call sets input",
            Sample("parameters", "hu"), Sample("parameters", "en"),
            "B + 15\nX - 15\nEredeti pontérték 5", "B + 15\nX - 15\nOriginal point value 5", "5");

        yield return new HelpTopic(
            "stock", "Függvények és eljárások", "Functions and procedures",
            "A COST függvény megszorozza a darabszámot az egységárral. Az ADDITEM eljárás a két tétel értékét a SUM változóban összesíti. A szerkesztőben állj a QTY mezőre, és nyomj F2-t. Az előnézetben ellenőrizd a deklarációt, a két tömbelemet és a függvényt. Átnevezés után az összeg továbbra is 520.",
            "The COST function multiplies quantity by unit price. The ADDITEM procedure accumulates both item values in SUM. In the editor, place the cursor on QTY and press F2. Check the declaration, the two array entries and the function in the preview. The total should still be 520 after the rename.",
            "készletérték rekordtömb alprogram függvény eljárás visszatérés átnevezés hivatkozás stock routine function procedure return refactor rename references F2",
            Sample("stock", "hu"), Sample("stock", "en"),
            "Füzet 360\nToll 160\nÖsszesen 520", "Notebook 360\nPen 160\nTotal 520");

        yield return new HelpTopic(
            "files", "Szöveges és típusos fájlok", "Text and typed files",
            "A program egy 3 × 4-es téglalap átlóját számítja ki. Az F szövegfájlba a felirat és az eredmény kerül, a G típusos fájlba három egész szám. Írás után zárd le a fájlokat, majd nyisd meg őket olvasásra. A változók közben nullázódnak, így a végén a visszaolvasott adatokat látod. A példa fájljai csak a futás idejére léteznek a memóriában.",
            "The program finds the diagonal of a 3 × 4 rectangle. Text file F stores a label and the result. Typed file G stores three integers. Close the files after writing, then reopen them for reading. The program clears the numbers in between, so the final output shows the values read back. These example files exist in memory only during the run.",
            "fájlkezelés szövegfájl típusos fájl olvasás írás nyitás lezárás NYIT ZAR OPEN CLOSE Read Write textfile typed file",
            Sample("files", "hu"), Sample("files", "en"),
            "Átló 5\n3 4 5", "Diagonal 5\n3 4 5");

        yield return new HelpTopic(
            "screen", "Képernyő és billentyűzet", "Screen and keyboard",
            "A képernyő 80 oszlopból és 40 sorból áll. A csillag a jobb alsó sarokba kerül. A példa előre megkapja a Szóköz, A és F1 billentyűket. A Ctrl+Enterrel indított futásnál te adod meg a billentyűket. Próbáld ki a Szóköz, B, q sorozatot is. A képet a 40 × 80 fülön, a választ a Kimenet fülön találod.",
            "The screen has 80 columns and 40 rows. The star lands in the bottom right corner. The example supplies Space, A and F1 automatically. Press Ctrl+Enter to supply the keys yourself. Try Space, B, q as well. Look under 40 × 80 for the screen and Output for the response.",
            "képernyő 40x80 billentyűzet karakter szín terminál billentyű keyboard screen color terminal SPACE F1 READCHAR READKEY JELBE BILLBE PRINTXY",
            Sample("screen", "hu"), Sample("screen", "en"),
            "A F1", "A F1", "SPACE A F1");

        yield return new HelpTopic(
            "debug", "Töréspont és léptetés", "Breakpoints and stepping",
            "A szerkesztőben állj a BONUS hívására a 6. sorban. F9-cel tegyél rá töréspontot. F5-tel indítsd el a hibakeresést, majd újra F5-tel folytasd a töréspontig. F11-gyel lépj be az eljárásba, Shift+F11-gyel térj vissza. A SCORE ekkor 15. F10 után már 16, ezt írja ki a program.",
            "In the editor, place the cursor on the BONUS call on line 6. Press F9 to set a breakpoint. Press F5 to start debugging and F5 again to continue to the breakpoint. Use F11 to step into the procedure and Shift+F11 to step out. SCORE is now 15. Step over the next line with F10 to reach 16, the value printed by the program.",
            "hibakeresés hibakereső töréspont léptetés belépés kilépés debugger debugging breakpoint step into over out F5 F9 F10 F11 Shift+F11",
            Sample("debug", "hu"), Sample("debug", "en"),
            "Összesen 16", "Total 16");

        yield return new HelpTopic(
            "inspect", "Változók és konstansok", "Variables and constants",
            "A példa 3-at olvas be a 201. rekord Y mezőjébe. A SCALE mátrix első sorának második eleme 2, így 42-höz 6 adódik. Nyisd meg a szerkesztőben, indítsd F5-tel, majd lépj egyet F10-zel. A ROWS tömb 201–205 ágában állítsd a 201. rekord X mezőjét 43-ra. F5 után ugyanazzal a bemenettel 49 lesz az eredmény. A konstansok csak olvashatók.",
            "The example reads 3 into the Y field of record 201. The second entry in the first row of SCALE is 2, so the program adds 6 to 42. Open it in the editor, press F5, then F10. In the 201–205 branch of ROWS, change X in record 201 to 43. Press F5 to continue. With the same input the result becomes 49. Constants are read-only.",
            "változófa konstansfa hibakereső figyelőkifejezés mátrix lapozás értékmódosítás inspect debugger watch variable tree constant matrix paging F5 F10",
            Sample("inspect", "hu"), Sample("inspect", "en"),
            "Adj meg egy számot!\n48", "Enter a number\n48", "3");
    }
}
