# Compatibility and provenance

PseudoNext implements a pseudocode language and its text project format. The Rust parser, interpreter, protocol services and desktop clients are maintained in this tree. The application does not invoke the historical IDE.

## Evidence and limits

Earlier work used functional notes about the historical program, including notes on its internal behavior, observed inputs and outputs, screenshots and user-supplied examples. We cannot establish that the people preparing those notes and the implementers were isolated. This repository does not certify a historical clean-room process. A new source snapshot cannot establish that separation retroactively.

The repository excludes the historical executable, decompiler output, compiled help, extracted resources, external sample collection, private projects and development logs. Optional tests load external fixtures only from a directory supplied by the tester. The repository contains expected outcomes and the names of those fixtures.

## Source review at `080e0bd`

The review covered 226 distinct Git file contents reachable from seven commits and compared them with 415 files in the local reference collection. No whole-file SHA-256 match was found. For text, a second comparison looked for six consecutive nonblank lines containing at least 110 characters after removing whitespace and folding case. The reference text set included HTML, C, assembly, scripts, Markdown, JSON and plain text. No such block matched.

The review also compared whole-file hashes from the extracted Linux archive and AppImage and the Windows packaging directory. The local distributions matched the GitHub asset digests. The Windows comparison used the build directory, not an independent extraction of the installer.

These checks do not detect all short excerpts, translations, rewritten code or resources embedded in other files. They cannot establish authorship or permission to redistribute third-party dependencies. Keep the reference collection outside Git.

## Observable behavior

| Area | Current contract |
| --- | --- |
| Source | Windows-1250 text, fixed-width declarations, Hungarian and English vocabulary |
| Algorithms | Branches, loops, reference parameters and frame-local recursive calls |
| Values | Signed 32-bit integers, double-precision numbers, strings, characters, sets, arrays and records |
| Editor | Local line numbers in routine views, file-relative locations in diagnostics and debugging |
| I/O | Console input, 40 × 80 display, in-memory files by default and optional CLI data directory |

An empty main algorithm may precede helper routines. No routine runs until called. The project does not implement exam controls. Random sequences, error wording and round trips of unusual legacy files should be checked case by case. Save a separate copy before editing archival material.

## Contribution process

1. Write a behavior specification using input, expected output and unresolved questions. Record the test environment.
2. Keep any reference analysis separate from implementation. Supply a reviewer with the specification and independently authored tests only.
3. Use small synthetic examples. Do not add disassembly, historical source, screenshots of the original application, proprietary documentation, private programs or extracted assets.
4. Record any overlap in roles or exposure to implementation details. Request a separate review when provenance is uncertain.
5. Verify the change through the CLI and both language variants. Compare results with any authorized fixtures locally. Never upload those fixtures as CI artifacts.
