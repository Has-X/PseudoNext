"""Read-only LSP demonstration for the bilingual parameter examples."""

import argparse
import json
import subprocess
from pathlib import Path


class Client:
    def __init__(self, process):
        self.process = process
        self.seq = 0

    def send(self, method, params, notification=False):
        request = dict(jsonrpc="2.0", method=method, params=params)
        if not notification:
            self.seq += 1
            request["id"] = self.seq
        data = json.dumps(request, ensure_ascii=False).encode()
        self.process.stdin.write(f"Content-Length: {len(data)}\r\n\r\n".encode() + data)
        self.process.stdin.flush()
        if notification:
            return
        while True:
            headers = {}
            while True:
                line = self.process.stdout.readline()
                if not line:
                    raise EOFError("LSP")
                if not line.strip():
                    break
                key, value = line.split(b":", 1)
                headers[key.lower()] = value.strip()
            packet = json.loads(self.process.stdout.read(int(headers[b"content-length"])))
            if packet.get("id") == self.seq:
                if "error" in packet:
                    raise ValueError(packet["error"]["message"])
                return packet["result"]


def demonstrate(client, lang):
    hu = lang == "hu"
    file = Path(__file__).resolve().with_name(f"parameters_{lang}.txt")
    doc = dict(uri=file.as_uri())
    # Only the unsaved buffer is changed to demonstrate spacing fixes.
    text = file.read_bytes().decode("cp1250").replace("TOTAL <- 10", "TOTAL<-10")
    client.send("initialize", dict(processId=None, rootUri=None, capabilities={}))
    client.send("initialized", {}, notification=True)
    client.send(
        "textDocument/didOpen",
        dict(textDocument=dict(**doc, version=1, languageId="pszkod", text=text)),
        notification=True,
    )

    def query(method, **params):
        return client.send("textDocument/" + method, dict(textDocument=doc, **params))

    call = dict(line=11, character=1)
    definition = query("definition", position=call)
    print("SCORE", "→", file.name, definition["range"]["start"]["line"] + 1)
    refs = query("references", position=call, context=dict(includeDeclaration=False))
    print("Hívások" if hu else "Calls", [r["range"]["start"]["line"] + 1 for r in refs])
    help_info = query("signatureHelp", position=dict(line=11, character=20))
    sig = help_info["signatures"][0]
    print(sig["label"])
    print("Aktív" if hu else "Active", sig["parameters"][help_info["activeParameter"]]["label"])
    edit = query("rename", position=call, newName="PONTOZ" if hu else "AWARD")
    print("Átnevezési előnézet" if hu else "Rename preview")
    for e in edit["changes"][doc["uri"]]:
        print(e["range"]["start"]["line"] + 1, e["newText"])
    print("Formázási előnézet" if hu else "Formatting preview")
    for e in query("formatting", options=dict(tabSize=2, insertSpaces=True)):
        print(e["range"]["start"]["line"] + 1, e["newText"])
    client.send("shutdown", None)
    client.send("exit", None, notification=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lang", choices=["hu", "en"], default="hu")
    parser.add_argument(
        "--server", type=Path, default=Path(__file__).resolve().parents[1] / "target/release/pszkod"
    )
    args = parser.parse_args()
    with subprocess.Popen(
        [str(args.server), "--lang", args.lang, "--lsp"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
    ) as proc:
        demonstrate(Client(proc), args.lang)
