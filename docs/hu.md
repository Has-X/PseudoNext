# PseudoNext

A PseudoNext magyar és angol pszeudokódot futtat. A két nyelv ugyanazt a Rust értelmezőt használja. A programfájlok Windows-1250 kódolásúak.

## Első indítás

A [fordítás](build.md) után Windowson húzz egy vagy több fájlt a `PseudoNext.bat` indítóra. Linuxon a projekt gyökeréből futtasd a `./pseudonext examples/debug_hu.txt` parancsot. A megnyitás után a Futtatás gombbal indíthatod a programot.

## Első hibakeresés

1. Nyisd meg az `examples/debug_hu.txt` fájlt.
2. Állj a `BONUS(SCORE)` sorra, és nyomd meg az F9-et.
3. Indítsd el a hibakeresést. Lépj be az eljárásba, majd figyeld meg az `N` paramétert.
4. Az eljárás 10-ről 15-re növeli a pontszámot. A főprogram még egyet hozzáad, így a kimenet `Összesen 16`.

A Szerkezet panelen szerkesztheted a változókat, a konstansokat és a saját típusokat. A Ctrl+A az aktuális programrészt jelöli ki. A Nézet menüben a teljes fájlra válthatsz. A hibakereső és a diagnosztika a teljes fájl sorszámait használja.

A Ctrl+B az oldalsávot, a Ctrl+J az alsó panelt kapcsolja. A Beállításokban munkaterületenként megadhatod, hogy mely fülek jelenjenek meg. Az F1 külön ablakban nyitja meg a kereshető súgót.
