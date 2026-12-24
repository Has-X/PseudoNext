pub fn hu(message: &str) -> &str {
    match message {
        "Condition belongs to a different location" => {
            "A feltétel másik programhoz vagy sorhoz tartozik"
        }
        "Invalid debug frame" => "Érvénytelen hívási keret",
        "Line is not executable" => "Ezen a soron nincs végrehajtható utasítás",
        "Call not allowed in debug expression" => "Ez a hívás nem engedélyezett hibakeresés közben",
        "Invalid screen color" => "A színkód 0 és 14 közötti egész legyen",
        "Invalid screen position" => "A képernyő oszlopa 1–80, sora 1–40 közé essen",
        "Invalid screen cursor offset" => "A kurzoreltolás 0 és a szöveg hossza közé essen",
        "Screen text truncated" => "A képernyő szélén túlnyúló szöveg vége lemaradt",
        "Input cancelled" => "A bevitelt megszakították",
        "Terminal error" => "Terminálhiba",
        "Assignment targets must have the same type" => {
            "A többszörös értékadás célváltozóinak típusa eltér"
        }
        "Invalid numeric string" => "Érvénytelen számformátum",
        "Invalid decimal precision" => "A tizedesjegyek száma 0 és 16 közé essen",
        "Logarithm requires a positive number" => "A logaritmus argumentuma csak pozitív lehet",
        "Square root requires a nonnegative number" => "Negatív számnak nincs valós négyzetgyöke",
        "Empty set has no type" => "Az üres halmaznak nincs meghatározott típusa",
        "Invalid type description" => "Érvénytelen típusleírás",
        "Typed record too large" => "A fájlrekord túl nagy",
        "Invalid typed record" => "Hibás vagy hiányos fájlrekord",
        "Invalid typed file element" => "Érvénytelen típusos fájlelem",
        "End of file" => "A fájl végére értünk",
        "Expected character set" => "Karakterhalmazt vártam",
        "Expected file variable" => "Fájlváltozót vártam",
        "Expected typed file" => "Típusos fájlt vártam",
        "Expected positive random bound" => "A véletlenszám felső határa pozitív egész legyen",
        "File I/O error" => "Fájlkezelési hiba",
        "File already open" => "A fájl már nyitva van",
        "File not found" => "A fájl nem található",
        "File not open" => "A fájl nincs megnyitva",
        "File not readable" => "A fájl nincs olvasásra megnyitva",
        "File not writable" => "A fájl nincs írásra megnyitva",
        "Invalid data filename" => "Érvénytelen adatfájlnév",
        "Invalid file mode" => "Érvénytelen fájlmegnyitási mód",
        "Invalid file position" => "Érvénytelen fájlpozíció",
        "Invalid text file value" => "Szövegfájlhoz nem használható adattípus",
        "Not allowed in constant" => "Konstansban nem használható",
        "Trailing comma in typed file" => "Típusos fájlnál nem lehet a lista végén vessző",
        "Cannot read set" => "Halmaz nem olvasható be közvetlenül",
        "Expected variable reference" => "A kimenő paraméterhez változóhivatkozás szükséges",
        "Reference type mismatch" => {
            "A hivatkozott változó típusa nem egyezik a paraméter típusával"
        }
        "Set element out of range" => "Az egész halmazelem 0 és 255 közé essen",
        "Invalid set range" => "A halmazintervallum alsó határa nagyobb a felsőnél",
        "Set element type mismatch" => "A halmazelemek típusa nem egyezik",
        "Unclosed character literal" => "Lezáratlan karakterliterál",
        "Expected set element" => "Hiányzó halmazelem",
        "Unexpected else" => "Az else ághoz nem tartozik megfelelő if",
        "Missing indented loop body" => "A ciklus után behúzott utasításblokk szükséges",
        "Expected while after do" => "A do ciklust azonos behúzású while feltétellel kell lezárni",
        "Invalid type declaration" => "Érvénytelen típusdeklaráció",
        "Duplicate type" => "Már foglalt típusnév",
        "Invalid array dimensions" => "Hibás dimenziószám a tömb deklarációjában",
        "Invalid array bound" => "A tömb mérete pozitív egész szám legyen",
        "Invalid record field" => "Hibás rekordmező-deklaráció",
        "Duplicate record field" => "Többször megadott rekordmező",
        "Empty record" => "A rekordnak legalább egy mezőre van szüksége",
        "Expected field name" => "Mezőnevet vártam",
        "Expected integer index" => "A tömbindexnek egész számnak kell lennie",
        "Wrong index count" => "Hibás számú index (megadott / várt)",
        "Array index out of bounds" => "A tömbindex kívül esik az érvényes tartományon",
        "Unknown record field" => "Ismeretlen rekordmező",
        "Expected array" => "Tömböt vártam",
        "Expected record" => "Rekordot vártam",
        "Uninitialized member" => "A mező vagy tömbelem még nem kapott értéket",
        "Expected scalar value" => "Egyetlen egyszerű értéket vártam",
        "Declared string length exceeded" => "A sztring hosszabb a deklarált méretnél",
        "Inconsistent matrix width" => "A mátrix sorai eltérő hosszúságúak",
        "Unclosed comment" => "Lezáratlan megjegyzés",
        "Invalid real power" => "Negatív szám nem egész kitevőjű hatványa nem valós szám",
        "Invalid padding width" => "A kitöltési szélesség 0 és 4096 közé essen",
        "Unknown variable" => "Ismeretlen változó",
        "Unknown procedure" => "Ismeretlen eljárás",
        "Unknown function" => "Ismeretlen függvény",
        "Missing input" => "Hiányzó bemenet",
        "Invalid integer input" => "Érvénytelen egész szám",
        "Invalid float input" => "Érvénytelen valós szám",
        "Integer overflow!" => "Egész szám túlcsordulása!",
        "Float number overflow!" => "Valós szám túlcsordulása!",
        "Division by zero!" => "Nullával való osztás!",
        "Expected number" => "Számot vártam",
        "Type mismatch" => "Nem egyeznek a típusok",
        "Invalid logical operator" => "Érvénytelen logikai művelet",
        "Invalid operands" => "Érvénytelen operandusok",
        "Invalid unary operand" => "Érvénytelen operandus az egyoperandusú műveletben",
        "The step is 0!" => "A lépésköz nulla!",
        "Uninitialized variable" => "A változó még nem kapott értéket",
        "Missing table" => "Hiányzik a változótábla",
        "Expected variable table" => "Változótáblát vártam",
        "Missing separator" => "Hiányzik az elválasztó sor",
        "Expected underscores" => "Az elválasztó sor csak aláhúzásjeleket tartalmazhat",
        "Unsupported type" => "Nem támogatott típus",
        "Duplicate variable" => "Többször deklarált változó",
        "Missing algorithm" => "Hiányzik az algoritmus",
        "String too long" => "A sztring legfeljebb 255 karakteres lehet",
        "String index out of bounds" => "A sztringindex kívül esik az érvényes tartományon",
        "Expected string and integer index" => "Sztringet és egész indexet vártam",
        "Expected logical condition" => "Logikai feltételt vártam",
        "Call depth exceeded" => "A hívási mélység túllépte a megengedett határt",
        "Wrong argument count" => "Hibás paraméterszám",
        "Step limit exceeded" => "A program elérte a lépésszámkorlátot",
        "Output limit exceeded" => "A kimenet elérte a méretkorlátot",
        "Unexpected token" => "Váratlan nyelvi elem",
        "Unexpected end of line" => "Váratlan sorvég",
        "Missing punctuation or operator" => "Hiányzó írásjel vagy műveleti jel",
        "Unclosed string" => "Lezáratlan sztring",
        "Invalid Windows-1250" => "Érvénytelen Windows-1250 kódolás",
        "Invalid or duplicate constant" => "Érvénytelen vagy ismétlődő konstans",
        "Expected literal constant" => "Literális konstansértéket vártam",
        "Tab in table" => "A táblázatban tabulátor helyett szóköz kell",
        "Variable shadows constant" => "A változó neve már foglalt konstansként",
        "Unexpected tab" => "Váratlan tabulátor",
        "Invalid or duplicate routine" => "Érvénytelen vagy ismétlődő alprogramnév",
        "Duplicate parameter" => "Ismétlődő paraméter",
        "Missing procedure body" => "Hiányzik az eljárás törzse",
        "Invalid indentation or nesting" => "Hibás behúzás vagy túl mély beágyazás",
        "Missing repeat body" => "Hiányzik a repeat ciklus törzse",
        "Missing until" => "Hiányzik az until feltétel",
        "Expected until" => "Az until kulcsszót vártam",
        "Missing indented if body" => "Az if után behúzott utasításblokk szükséges",
        "Return must be the final statement of a function" => {
            "A return csak függvény utolsó utasítása lehet"
        }
        "Missing loop body" => "Hiányzik a ciklus törzse",
        "Statement too complex" => "Túl összetett utasítás",
        "Invalid float" => "Érvénytelen valós szám",
        "Procedure has no return value" => "Az eljárásnak nincs visszatérési értéke",
        "Function requires an expression" => "A függvényt kifejezésben kell meghívni",
        "Missing return value" => "Hiányzik a visszatérési érték",
        "String input unsupported" => "A sztring beolvasása még nem támogatott",
        "Cannot read logical value" => "Logikai érték nem olvasható be",
        "Expected integer character code" => "Egész karakterkódot vártam",
        "Character code out of range" => "A karakterkód 0 és 255 közé essen",
        "Expected string" => "Sztringet vártam",
        "Expected single character" => "Egyetlen karaktert vártam",
        "Invalid string width" => "A szélesség 0 és 255 közé essen",
        _ => message,
    }
}
pub fn detail(key: &str, text: &str) -> String {
    match key {
        "Wrong argument count" => text
            .replace(" expects ", " várt paraméterszáma: ")
            .replace(", got ", ", kapott: "),
        "Call depth exceeded" => text.replace("maximum", "legfeljebb"),
        "Expected logical condition" => text.replace("if received", "az if feltétele ezt kapta:"),
        "Missing input" => text
            .replace("(Char)", "(karakter)")
            .replace("(Int)", "(egész)")
            .replace("(Real)", "(valós)")
            .replace(", argument ", ", bemenet sorszáma: "),
        "Invalid integer input" => {
            text.replace(" expects i32", " előjeles 32 bites egész számot vár")
        }
        "Invalid float input" => text.replace(" expects f64", " valós számot vár"),
        "Missing punctuation or operator" => text
            .replace("expected ", "várt jel: ")
            .replace(", found ", ", kapott jel: "),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translation() {
        assert_eq!(hu("Division by zero!"), "Nullával való osztás!");
        assert_eq!(
            hu("Character code out of range"),
            "A karakterkód 0 és 255 közé essen"
        )
    }
}
