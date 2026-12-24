<p align="center"><img src="../windows/Assets/PszKod.png" width="116" alt=""></p>
<h1 align="center">PseudoNext</h1>
<p align="center"><a href="https://github.com/Has-X/PseudoNext/releases">Letöltés</a> · <a href="../README.md">English</a> · <a href="installers.md">Telepítés</a> · <a href="language.md">Nyelvi útmutató</a> · <a href="build.md">Fordítás</a></p>

A PseudoNext magyar és angol pszeudokódot futtat. A két nyelv ugyanazt a Rust értelmezőt használja. A programfájlok Windows-1250 kódolásúak.

![Ugyanaz a pontverseny Windows és Linux alatt](desktop-hu-light.png#gh-light-mode-only)
![Ugyanaz a pontverseny Windows és Linux alatt](desktop-hu-dark.png#gh-dark-mode-only)

[Világos téma](desktop-hu-light.png) · [Sötét téma](desktop-hu-dark.png)

<details>
<summary>Rekordtömbök, alprogramok és hibakeresés</summary>

![Pontverseny két csapattal, egymásba ágyazott ciklusokkal és élő eredménytáblával](structures-hu.png)

A [készletkezelő](../examples/stock_hu.txt) a rekordtömb elemeiből számolja ki az egyes tételek értékét. Az eljárás minden tételnél frissíti a referenciaként átadott végösszeget.

![Készletkezelő világos témával](stock-hu.png)

![A Qt hibakeresője a BONUS eljárásban, módosított pontszámmal](ide-hu.png)

</details>

## Első indítás

- **Windows x64** · Indítsd el az `.exe` telepítőt. Kérhetsz asztali parancsikont, „Megnyitás PseudoNexttel” menüpontot a `.txt` fájlokhoz és `pszkod` parancsot az új terminálokhoz. Az alapértelmezett szövegszerkesztőd megmarad.
- **Linux x86-64** · Mentsd az AppImage-et végleges helyére, a fájl tulajdonságainál engedélyezd a futtatást, majd kattints rá duplán. A **Nézet → Megjelenítés az alkalmazásmenüben** kapcsolóval indítóikont adhatsz hozzá.

Ha forrásból dolgozol, a [fordítás](build.md) után Windowson húzz egy vagy több fájlt a `PseudoNext.bat` indítóra. Linuxon a projekt gyökeréből futtasd a `./pseudonext examples/debug_hu.txt` parancsot. A megnyitás után a Futtatás gombbal indíthatod a programot.

## Első hibakeresés

1. Nyisd meg az `examples/debug_hu.txt` fájlt.
2. Állj a `BONUS(SCORE)` sorra, és nyomd meg az F9-et.
3. Indítsd el a hibakeresést. Lépj be az eljárásba, majd figyeld meg az `N` paramétert.
4. Az eljárás 10-ről 15-re növeli a pontszámot. A főprogram még egyet hozzáad, így a kimenet `Összesen 16`.

A hibakeresőről készült képen látható állapothoz a hívás előtt írd át a hibakeresőben a `SCORE` értékét 11-re. Így a program végén az `Összesen 17` jelenik meg.

## Szerkesztés

A Szerkezet panelen szerkesztheted a változókat, a konstansokat és a saját típusokat. A Ctrl+A az aktuális programrészt jelöli ki. A Nézet menüben a teljes fájlra válthatsz. A hibakereső és a diagnosztika a teljes fájl sorszámait használja.

A Ctrl+B az oldalsávot, a Ctrl+J az alsó panelt kapcsolja. A Beállításokban munkaterületenként megadhatod, hogy mely fülek jelenjenek meg. Az F1 külön ablakban nyitja meg a kereshető súgót.

## Példák

A [pontverseny](../examples/structures_hu.txt) kétdimenziós tömbben tárolja az eredményeket. A [célbadobás](../examples/parameters_hu.txt) halmazokkal ellenőrzi a találatot. Próbáld ki 5 és 6 ponttal, majd figyeld meg, melyik feltétel változik.

A projekt licence a [GNU AGPL 3. vagy későbbi verziója](../NOTICE).
