namespace PszKod;

internal static partial class HelpCatalog
{
    internal static IEnumerable<HelpTopic> Basics()
    {
        // The engine derives column boundaries from the physical header positions.
        // Keep these as spaces even when the editor uses a different font size.
        static string Program(bool hu, string body,
            params (string Caption, string Id, string Type, string Role)[] fields)
        {
            var lines = new List<string>
            {
                hu ? "Funkció         Azonosító       Típus           Jelleg"
                   : "Description     Identifier      Type            Nature",
                new string('_', 56)
            };
            foreach (var (caption, id, type, role) in fields)
                lines.Add($"{caption,-16}{id,-16}{type,-16}{role}");
            lines.Add("");
            lines.Add(body);
            return string.Join("\n", lines);
        }

        yield return new HelpTopic("hello", "Első program", "First program",
            "A Ki utasítás kiírja az idézőjelek közötti szöveget. Próbáld ki, majd írd át a köszöntést! A táblázat fejléce akkor is kell, ha nincs változó.",
            "Write prints the text between the quotation marks. Try it, then edit the greeting. Keep the table header even when there are no variables.",
            "Ki Write hello világ kimenet output print",
            Program(true, "Ki: \"Szia, világ!\""),
            Program(false, "Write: \"Hello, world!\""),
            "Szia, világ!", "Hello, world!");

        yield return new HelpTopic("input", "Beolvasás és kiírás", "Reading and writing",
            "A Be a következő bemeneti értéket az N változóba olvassa. A példa megduplázza a kapott számot. Mennyi lesz a kimenet, ha 7 helyett 12-t adsz meg?",
            "Read stores the next input value in N. The program doubles that number. What will it print if you replace 7 with 12?",
            "Be Ki Read Write input output bemenet egész integer",
            Program(true, "Be: N\nKi: 2 * N", ("Szám", "N", "Egész", "I")),
            Program(false, "Read: N\nWrite: 2 * N", ("Number", "N", "Integer", "I")),
            "14", "14", "7");

        yield return new HelpTopic("declarations", "Konstansok és változók", "Constants and variables",
            "A konstans értéke rögzített. A változó nevét és típusát a fejléc megfelelő oszlopa alá írd. A balra mutató nyíl a jobb oldali eredményt a bal oldali változóban tárolja.",
            "A constant keeps its value. Align each variable name and type with the corresponding heading. The left arrow stores the result on its right in the variable on its left.",
            "Konstans Constant deklaráció Funkció Azonosító Típus Jelleg Description Identifier Type Nature értékadás assignment <-",
            "Konstans\nPRICE = 80\n\n" + Program(true, "TOTAL <- 3 * PRICE\nKi: TOTAL", ("Összeg", "TOTAL", "Egész", "O")),
            "Constant\nPRICE = 80\n\n" + Program(false, "TOTAL <- 3 * PRICE\nWrite: TOTAL", ("Total", "TOTAL", "Integer", "O")),
            "240", "240");

        yield return new HelpTopic("math", "Egész osztás és maradék", "Integer division and remainder",
            "Hány teljes órából és hány további percből áll 135 perc? A DIV az egész hányadost adja, a MOD a maradékot. A Ki szóközzel választja el a két eredményt.",
            "How many whole hours and extra minutes are there in 135 minutes? DIV gives the integer quotient and MOD gives the remainder. Write separates the results with a space.",
            "DIV MOD osztás aritmetika arithmetic hányados quotient",
            Program(true, "N <- 135\nKi: N DIV 60, N MOD 60", ("Perc", "N", "Egész", "M")),
            Program(false, "N <- 135\nWrite: N DIV 60, N MOD 60", ("Minutes", "N", "Integer", "M")),
            "2 15", "2 15");

        yield return new HelpTopic("if", "Elágazás", "Choosing a branch",
            "Ha az osztási maradék nulla, az első ág fut le, különben az else ága. A behúzás jelöli, melyik utasítás melyik ághoz tartozik. Próbáld ki páros számmal is!",
            "When the remainder is zero, the first branch runs. Otherwise the else branch runs. Indentation groups the instructions in each branch. Try an even number too.",
            "if else feltétel condition döntés páros páratlan odd even MOD",
            Program(true, "N <- 9\nif N MOD 2 = 0\n  Ki: \"páros\"\nelse\n  Ki: \"páratlan\"", ("Szám", "N", "Egész", "M")),
            Program(false, "N <- 9\nif N MOD 2 = 0\n  Write: \"even\"\nelse\n  Write: \"odd\"", ("Number", "N", "Integer", "M")),
            "páratlan", "odd");

        yield return new HelpTopic("logic", "Logikai feltételek", "Logical conditions",
            "Az AND mindkét feltétel teljesülését kéri. A példa az 1 és 10 közötti számokat fogadja el a határokkal együtt. Mindkét oldal kiértékelődik, ezért veszélyes osztás előtt külön elágazással ellenőrizd az osztót.",
            "AND requires both conditions to hold. This example accepts values from 1 to 10 inclusive. Both sides are evaluated, so check the divisor in a separate branch before dividing.",
            "AND OR NOT igaz hamis true false logikai logical boolean tartomány range",
            Program(true, "N <- 10\nOK <- (N >= 1) AND (N <= 10)\nif OK\n  Ki: \"jó\"", ("Szám", "N", "Egész", "M"), ("Érvényes", "OK", "Logikai", "M")),
            Program(false, "N <- 10\nOK <- (N >= 1) AND (N <= 10)\nif OK\n  Write: \"valid\"", ("Number", "N", "Integer", "M"), ("In range", "OK", "Logical", "M")),
            "jó", "valid");

        yield return new HelpTopic("for", "Számlálós ciklus", "Counting with for",
            "Az I sorra felveszi az 1, 2, 3 és 4 értéket. A ciklus minden lépésben hozzáadja I-t az összeghez. A kiírás már a cikluson kívül van, ezért csak a végösszeg jelenik meg.",
            "I takes the values 1, 2, 3 and 4 in turn. Each step adds I to the running total. Write is outside the loop, so only the final sum appears.",
            "for ciklus ismétlés loop számláló összegzés sum",
            Program(true, "SUM <- 0\nfor I <- 1, 4\n  SUM <- SUM + I\nKi: SUM", ("Számláló", "I", "Egész", "M"), ("Összeg", "SUM", "Egész", "O")),
            Program(false, "SUM <- 0\nfor I <- 1, 4\n  SUM <- SUM + I\nWrite: SUM", ("Counter", "I", "Integer", "M"), ("Sum", "SUM", "Integer", "O")),
            "10", "10");

        yield return new HelpTopic("while", "Elöltesztelő ciklus", "Testing before the loop",
            "A while a törzs előtt vizsgálja a feltételt. A számláló minden körben csökken. Ha kezdetben nulla, a program egyetlen számot sem ír ki.",
            "The while loop checks its condition before entering the body. The counter decreases on each pass. Start it at zero and the program prints nothing.",
            "while ciklus visszaszámlálás loop countdown feltétel",
            Program(true, "N <- 3\nwhile N > 0\n  Ki: N\n  N <- N - 1", ("Számláló", "N", "Egész", "M")),
            Program(false, "N <- 3\nwhile N > 0\n  Write: N\n  N <- N - 1", ("Counter", "N", "Integer", "M")),
            "3\n2\n1", "3\n2\n1");

        yield return new HelpTopic("repeat", "Ismétlés kilépési feltétellel", "Stopping with repeat and until",
            "A repeat törzse legalább egyszer lefut. Az until után a kilépés feltétele áll. A példa addig duplázza a számot, amíg az eléri vagy meghaladja a tízet.",
            "The repeat body runs at least once. The condition after until tells the loop when to stop. Here the number doubles until it reaches or exceeds ten.",
            "repeat until hátultesztelő ciklus loop kilépés exit",
            Program(true, "N <- 1\nrepeat\n  N <- N * 2\nuntil N >= 10\nKi: N", ("Érték", "N", "Egész", "M")),
            Program(false, "N <- 1\nrepeat\n  N <- N * 2\nuntil N >= 10\nWrite: N", ("Value", "N", "Integer", "M")),
            "16", "16");

        yield return new HelpTopic("do-while", "Ismétlés folytatási feltétellel", "Continuing with do and while",
            "A do törzse az első vizsgálat előtt lefut. A záró while igaz feltétel esetén újabb kört indít. A példában a 3 még megjelenik, majd a ciklus véget ér.",
            "The do body runs before the first test. The closing while starts another pass when its condition is true. This example prints 3 before it stops.",
            "do while hátultesztelő ciklus loop folytatás",
            Program(true, "N <- 0\ndo\n  N <- N + 1\n  Ki: N\nwhile N < 3", ("Számláló", "N", "Egész", "M")),
            Program(false, "N <- 0\ndo\n  N <- N + 1\n  Write: N\nwhile N < 3", ("Counter", "N", "Integer", "M")),
            "1\n2\n3", "1\n2\n3");

        yield return new HelpTopic("strings", "Szövegrész kivágása", "Extracting a substring",
            "A LENGTH a szöveg hosszát adja. A COPY második argumentuma a kezdőhely, a harmadik a kért karakterek száma. Az első karakter sorszáma 1.",
            "LENGTH gives the length of the string. The second argument of COPY is the starting position and the third is the number of characters. Position 1 is the first character.",
            "Sztring String LENGTH COPY szöveg hossz karakterek substring",
            Program(true, "S <- \"Budapest\"\nKi: LENGTH(S), COPY(S, 5, 4)", ("Város", "S", "Sztring", "M")),
            Program(false, "S <- \"Budapest\"\nWrite: LENGTH(S), COPY(S, 5, 4)", ("City", "S", "String", "M")),
            "8 pest", "8 pest");

        yield return new HelpTopic("characters", "Karakter és kódja", "Character codes",
            "Az aposztrófok közé egy karakter kerül. Az ASC megadja a kódját, a CHR pedig kódból képez karaktert. Az A utáni kód a B betűé.",
            "Single quotes enclose one character. ASC returns its code and CHR converts a code into a character. The code after A represents B.",
            "Karakter Character ASC CHR Windows-1250 betű",
            Program(true, "C <- 'A'\nKi: ASC(C), CHR(ASC(C) + 1)", ("Betű", "C", "Karakter", "M")),
            Program(false, "C <- 'A'\nWrite: ASC(C), CHR(ASC(C) + 1)", ("Letter", "C", "Character", "M")),
            "65 B", "65 B");

        yield return new HelpTopic("sets", "Halmaz és tagság", "Set membership",
            "A szögletes zárójelben egy tartomány és egy külön elem szerepel. Az IN ellenőrzi a tagságot. Az 1 és a 3 is része a tartománynak. Próbáld ki 4-gyel is!",
            "The square brackets contain a range and one extra element. IN tests membership. Both 1 and 3 belong to the range. Try testing 4 as well.",
            "halmaz Egészhalmaz Integer set IN tartomány range tagság",
            Program(true, "S <- [1..3, 5]\nif 3 IN S\n  Ki: \"tag\"\nelse\n  Ki: \"kívül\"", ("Halmaz", "S", "Egészhalmaz", "M")),
            Program(false, "S <- [1..3, 5]\nif 3 IN S\n  Write: \"member\"\nelse\n  Write: \"outside\"", ("Set", "S", "Integer set", "M")),
            "tag", "member");
    }
}
