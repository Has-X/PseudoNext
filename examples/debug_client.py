"""Small line-oriented client for the PszKod DAP adapter. Python 3, stdlib only."""

import argparse
import json
import subprocess
import sys
from pathlib import Path


class Adapter:
    def __init__(self, process):
        self.process = process
        self.seq = 0

    def receive(self):
        headers = {}
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise EOFError("DAP")
            if not line.strip():
                break
            key, value = line.split(b":", 1)
            headers[key.lower()] = value.strip()
        return json.loads(self.process.stdout.read(int(headers[b"content-length"])))

    def request(self, command, **arguments):
        self.seq += 1
        data = json.dumps(
            dict(type="request", seq=self.seq, command=command, arguments=arguments)
        ).encode()
        self.process.stdin.write(f"Content-Length: {len(data)}\r\n\r\n".encode() + data)
        self.process.stdin.flush()
        while True:
            packet = self.receive()
            if packet.get("request_seq") == self.seq:
                if not packet["success"]:
                    raise ValueError(packet["message"])
                return packet.get("body", {})

    def wait(self):
        code = 0
        while True:
            packet = self.receive()
            event, body = packet["event"], packet.get("body", {})
            if event == "stopped":
                return body.get("description", body["reason"]), None
            if event == "output":
                stream = sys.stdout if body.get("category") == "stdout" else sys.stderr
                if body.get("category") == "console":
                    print(f"[{body['line']}] ", end="", file=stream)
                print(body["output"], end="", file=stream, flush=True)
            if event == "exited":
                code = body["exitCode"]
            if event == "terminated":
                return None, code


def debug(dap, args):
    source = args.program.resolve()
    lines = source.read_text(encoding="cp1250", errors="replace").splitlines()
    hu = args.lang == "hu"
    dap.request("initialize", adapterID="pszkod", pathFormat="path")
    dap.request("launch", program=str(source), args=args.inputs, stopOnEntry=True)
    dap.request("configurationDone")
    moves = {"s": "stepIn", "n": "next", "o": "stepOut", "c": "continue"}
    breaks, watches = {}, {}
    print(
        "s belépés | n átlépés | o kilépés a hívásból | c folytatás | b SOR [FELTÉTEL] | h SOR TALÁLAT | l SOR ÜZENET | w KIFEJEZÉS | p KIFEJEZÉS | set CÉL <- ÉRTÉK | v változók | t verem | q vége"
        if hu
        else "s step in | n next | o step out | c continue | b LINE [CONDITION] | h LINE COUNT | l LINE MESSAGE | w EXPR | p EXPR | set TARGET <- VALUE | v variables | t stack | q quit"
    )
    while True:
        reason, code = dap.wait()
        if code is not None:
            return code
        stack = dap.request("stackTrace", threadId=1)["stackFrames"]
        frame, line = stack[0]["id"], stack[0]["line"]
        print(f"\n{source.name}:{line} [{reason}] {lines[line - 1].strip()}")

        def display(name, once=False):
            depth, routine = (len(stack), stack[0]["name"]) if once else watches[name]
            if depth > len(stack) or stack[-depth]["name"] != routine:
                return
            try:
                result = dap.request(
                    "evaluate", frameId=stack[-depth]["id"], expression=name, context="watch"
                )
                print(name, "=", result["result"])
            except ValueError as error:
                print(name, "?", error)

        for name in watches:
            display(name)
        while True:
            command, _, arg = input("> ").strip().partition(" ")
            arg = arg.strip()
            if command in moves:
                dap.request(moves[command], threadId=1)
                break
            if command == "q":
                return 0
            if command == "t":
                for item in stack:
                    print(item["name"], item["line"])
            elif command == "v":
                for scope in dap.request("scopes", frameId=frame)["scopes"]:
                    ref = scope["variablesReference"]
                    for item in dap.request("variables", variablesReference=ref)["variables"]:
                        print(item["name"], "=", item["value"], f"({item['type']})")
            elif command == "w" and arg:
                if arg in watches:
                    del watches[arg]
                    print("-", arg)
                else:
                    watches[arg] = (len(stack), stack[0]["name"])
                    display(arg)
            elif command == "p" and arg:
                display(arg, once=True)
            elif command == "set":
                target, sep, value = arg.partition("<-")
                if not sep or not target.strip() or not value.strip():
                    print("set SCORE <- SCORE + 1")
                    continue
                try:
                    reply = dap.request(
                        "setExpression",
                        frameId=frame,
                        expression=target.strip(),
                        value=value.strip(),
                    )
                except ValueError as error:
                    print(error)
                    continue
                print(target.strip(), "=", reply["value"])
                for name in watches:
                    display(name)
            elif command in ("b", "h", "l"):
                number, _, text = arg.partition(" ")
                if not number.isdecimal() or len(number) > 9:
                    print("b 31 J = 2 | h 31 % 2 | l 31 J={J}")
                    continue
                number = int(number)
                text = text.strip()
                # A line can have both a log and a stopping breakpoint.
                key = (number, command == "l")
                proposed = breaks.copy()
                point = proposed.get(key, {"line": number}).copy()
                field = {"b": "condition", "h": "hitCondition", "l": "logMessage"}[command]
                if command == "h" and not text:
                    point.pop(field, None)
                    if key not in proposed:
                        continue
                    proposed[key] = point
                elif command != "h" and key in proposed and (not text or text == point.get(field)):
                    del proposed[key]
                elif command == "l" and not text:
                    print("l 31 J={J}")
                    continue
                else:
                    if text:
                        point[field] = text
                    proposed[key] = point
                reply = dap.request(
                    "setBreakpoints",
                    source={"path": str(source)},
                    breakpoints=list(proposed.values()),
                )
                breaks = {}
                for key, result in zip(proposed, reply["breakpoints"]):
                    if result["verified"]:
                        breaks[key] = proposed[key]
                    else:
                        print(result["message"])
                for point in breaks.values():
                    if "logMessage" in point:
                        print("l", point["line"], point["logMessage"])
                    else:
                        print("b", point["line"], point.get("condition", ""))
                        if "hitCondition" in point:
                            print("h", point["line"], point["hitCondition"])
            else:
                print("s n o c b h l w p set v t q")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lang", choices=["hu", "en"], default="hu")
    parser.add_argument(
        "--adapter",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "target/release/pszkod",
    )
    parser.add_argument("program", type=Path)
    parser.add_argument("inputs", nargs="*")
    args = parser.parse_args()
    with subprocess.Popen(
        [str(args.adapter), "--lang", args.lang, "--dap"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
    ) as proc:
        dap = Adapter(proc)
        try:
            code = debug(dap, args)
        except (KeyboardInterrupt, EOFError):
            return 0
        except (ValueError, OSError) as exc:
            print(exc, file=sys.stderr)
            return 1
        dap.request("disconnect")
        return code


if __name__ == "__main__":
    sys.exit(main())
