<p align="center"><img src="../windows/Assets/PszKod.png" width="116" alt=""></p>
<h1 align="center">PseudoNext</h1>
<p align="center"><a href="https://github.com/Has-X/PseudoNext/releases/tag/v0.1.0-preview.1">Előzetes kiadás letöltése</a> · <a href="../README.md">English</a> · <a href="installers.md">Telepítés</a> · <a href="build.md">Fordítás</a></p>

A PseudoNext magyar és angol pszeudokódot futtat. A két nyelv ugyanazt a Rust értelmezőt használja. A programfájlok Windows-1250 kódolásúak.

![A Qt hibakeresője a BONUS eljárásban, módosított pontszámmal](ide-hu.png)

## Első indítás

Windowson az aláíratlan `.exe` telepítő tartalmazza a futtatókörnyezetet. Linuxon csomagold ki az archívumot, majd futtasd a `sh PseudoNext/install.sh` parancsot. A telepítő a PySide6-ot külön tölti le, ha nincs a gyorsítótárban.

Ha forrásból dolgozol, a [fordítás](build.md) után Windowson húzz egy vagy több fájlt a `PseudoNext.bat` indítóra. Linuxon a projekt gyökeréből futtasd a `./pseudonext examples/debug_hu.txt` parancsot. A megnyitás után a Futtatás gombbal indíthatod a programot.

## Első hibakeresés

1. Nyisd meg az `examples/debug_hu.txt` fájlt.
2. Állj a `BONUS(SCORE)` sorra, és nyomd meg az F9-et.
3. Indítsd el a hibakeresést. Lépj be az eljárásba, majd figyeld meg az `N` paramétert.
4. Az eljárás 10-ről 15-re növeli a pontszámot. A főprogram még egyet hozzáad, így a kimenet `Összesen 16`.

A képen látható állapothoz a hívás előtt írd át a hibakeresőben a `SCORE` értékét 11-re. Így a program végén az `Összesen 17` jelenik meg.

## Szerkesztés

A Szerkezet panelen szerkesztheted a változókat, a konstansokat és a saját típusokat. A Ctrl+A az aktuális programrészt jelöli ki. A Nézet menüben a teljes fájlra válthatsz. A hibakereső és a diagnosztika a teljes fájl sorszámait használja.

A Ctrl+B az oldalsávot, a Ctrl+J az alsó panelt kapcsolja. A Beállításokban munkaterületenként megadhatod, hogy mely fülek jelenjenek meg. Az F1 külön ablakban nyitja meg a kereshető súgót.
