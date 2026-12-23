"""Time aplint's LSP over stdio using Python 3.10+."""
import argparse
import json
import math
import platform
import subprocess
import tempfile
import threading
from collections import defaultdict
from contextlib import contextmanager
from pathlib import Path
from time import perf_counter_ns as now

REVISIONS = {
    "apex-recipes": "a37f4c18d50745de2aa9f67ea57f0f72bc764ae5",
    "fflib-apex-common": "785a4d23ec874c9f4a1cba8666c3a770d6f8600c",
    "NebulaLogger": "b792ac8d8b4eb31b14a164a24951c3cb4125a616",
    "NPSP": "f5072b44781e7f31cb396c6919cfa7d0ead0ec6a",
}
PROBE = "@istest class Probe {\n String s = '\U0001f680';  \n}"


class Client:
    def __init__(self, process):
        self.process = process
        self.sequence = 0

    def send(self, method, params, **fields):
        msg = dict(jsonrpc="2.0", method=method, params=params, **fields)
        body = json.dumps(msg, ensure_ascii=False).encode()
        self.process.stdin.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
        self.process.stdin.flush()

    def receive(self):
        stream = self.process.stdout
        header = stream.readline()
        if not header.startswith(b"Content-Length: ") or stream.readline() != b"\r\n":
            raise RuntimeError(f"Invalid or missing LSP frame: {header!r}")
        return json.loads(stream.read(int(header.split(b":")[1])))

    def request(self, method, params):
        self.sequence += 1
        self.send(method, params, id=self.sequence)
        reply = self.receive()
        if reply.get("id") != self.sequence or "result" not in reply:
            raise RuntimeError(f"{method}: {reply}")
        return reply["result"]

    def update(self, uri, text, version=1):
        doc = dict(uri=uri, version=version)
        if version == 1:
            doc.update(text=text, languageId="apex")
            self.send("textDocument/didOpen", dict(textDocument=doc))
        else:
            self.send("textDocument/didChange", dict(textDocument=doc, contentChanges=[dict(text=text)]))
        reply = self.receive()
        params = reply["params"]
        if (reply["method"] != "textDocument/publishDiagnostics"
                or params["uri"] != uri or params["version"] != version):
            raise RuntimeError(f"Unexpected diagnostics for {uri} v{version}: {reply}")
        return params["diagnostics"]

    def rss(self):
        if platform.system() == "Linux":
            for line in Path(f"/proc/{self.process.pid}/status").read_text().splitlines():
                if line.startswith("VmRSS:"):
                    return int(line.split()[1])


@contextmanager
def server(binary, root):
    init = dict(rootUri=root.as_uri(), capabilities={"workspace": {"workspaceEdit": {"documentChanges": True}}})
    start = now()
    with subprocess.Popen([binary, "server"], cwd=root, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as process:
        # Bound blocked pipe reads without a timer per message.
        watchdog = threading.Timer(120, process.kill)
        watchdog.start()
        try:
            client = Client(process)
            result = client.request("initialize", init)
            client.startup = now() - start
            client.version = result["serverInfo"]["version"]
            client.send("initialized", {})
            yield client
            client.request("shutdown", None)
            client.send("exit", None)
            if process.wait(timeout=5):
                raise RuntimeError("Server exited unsuccessfully")
        finally:
            watchdog.cancel()
            if process.poll() is None:
                process.kill()


def probe(binary, root, count, timings):
    uri = (root / "Probe.cls").as_uri()
    for i in range(count):
        severity = "error" if i % 2 else "warning"
        (root / "aplint.toml").write_text(f"select=['AL212','AL901']\n[rules.AL212]\nseverity='{severity}'\n")
        restart = now()
        with server(binary, root) as client:
            start = now()
            findings = client.update(uri, PROBE)
            end = now()
            timings["initialize"].append(client.startup)
            timings["first diagnostics"].append(end - start)
            timings["restart to diagnostics"].append(end - restart)
            case = next(d for d in findings if d["code"] == "AL212")
            if case["severity"] != (1 if i % 2 else 2):
                raise ValueError("Configuration change did not reach diagnostics")
            if i == count - 1:
                actions(client, uri, case, count, timings)
    return client.version


def actions(client, uri, case, count, timings):
    quick = PROBE.replace("@istest", "@IsTest")
    for kind, expected in [("quickfix", quick), ("source.fixAll.aplint", quick.replace(";  ", ";"))]:
        params = dict(textDocument=dict(uri=uri), range=case["range"],
                      context=dict(diagnostics=[case], only=[kind]))
        for i in range(count + 1):
            start = now()
            action = client.request("textDocument/codeAction", params)[0]
            elapsed = now() - start
            change = action["edit"]["documentChanges"][0]
            if (action["kind"] != kind or change["textDocument"] != dict(uri=uri, version=1)
                    or change["edits"][0]["newText"] != expected):
                raise ValueError(f"Invalid {kind}: {action}")
            if i:
                timings[kind].append(elapsed)


def projects(base):
    lines = Path(__file__).with_name("corpus.txt").read_text().splitlines()
    repos = dict(line.split() for line in lines if line.strip() and not line.startswith("#"))
    for name, sha in REVISIONS.items():
        root = base / name
        if not root.exists():
            subprocess.run(["git", "init", "-q", root], check=True)
            url = f"https://github.com/{repos[name]}.git"
            subprocess.run(["git", "fetch", "--depth=1", url, sha], cwd=root, check=True)
            subprocess.run(["git", "checkout", "-q", "--detach", sha], cwd=root, check=True)
        if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root).decode().strip() != sha:
            raise ValueError(f"Expected {root} at {sha}. Use a fresh corpus directory.")
        subprocess.run(["git", "diff", "--quiet", "HEAD", "--", "*.cls"], cwd=root, check=True)
        paths = subprocess.check_output(["git", "ls-files", "-z", "*.cls"], cwd=root)
        files = [root / p.decode() for p in paths.split(b"\0") if p]
        yield root, sorted(files, key=lambda p: (p.stat().st_size, p.as_posix()))


def benchmark_project(binary, root, files, count, timings):
    result = {"revision": REVISIONS[root.name], "classes": len(files), "documents": {}}
    for percentile in (10, 50, 95):
        path = files[(len(files) - 1) * percentile // 100]
        text = path.read_bytes().decode("utf-8-sig")
        uri = path.as_uri()
        label = f"{root.name} p{percentile}"
        with server(binary, root) as client:
            findings = client.update(uri, text)
            result["documents"][label] = dict(path=path.relative_to(root).as_posix(),
                                              bytes=len(text.encode()), findings=len(findings))
            for version in range(2, count + 3):
                buffer = text if version % 2 else text + "\n// unsaved"
                start = now()
                client.update(uri, buffer, version)
                elapsed = now() - start
                if version > 2:
                    timings[label].append(elapsed)
    if platform.system() == "Linux":
        with server(binary, root) as client:
            result["idle_kib"] = client.rss()
            n = min(100, len(files))
            for i in range(n):
                path = files[i * len(files) // n]
                client.update(path.as_uri(), path.read_bytes().decode("utf-8-sig"))
            result.update(open_documents=n, open_kib=client.rss())
    return result


def stats(samples):
    ordered = sorted(samples)
    return {f"p{p}_ms": ordered[math.ceil(len(samples) * p / 100) - 1] / 1e6 for p in (50, 95)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--corpus", type=Path, help="Fetch pinned projects here and measure warm edits and RSS")
    parser.add_argument("--samples", type=int, default=30)
    parser.add_argument("--output", type=Path, default=Path("lsp-results.json"))
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")
    binary = args.binary.resolve(strict=True)
    timings = defaultdict(list)
    with tempfile.TemporaryDirectory() as directory:
        version = probe(binary, Path(directory).resolve(), args.samples, timings)
    data = {}
    if args.corpus:
        for root, files in projects(args.corpus.resolve()):
            data[root.name] = benchmark_project(binary, root, files, args.samples, timings)
    metrics = {name: stats(values) for name, values in timings.items()}
    report = dict(version=version, platform=platform.platform(), samples=args.samples,
                  metrics=metrics, projects=data)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"## aplint {version} LSP ({args.samples} samples each)\n")
    print("| Operation or warm edit by class size | p50 ms | p95 ms |\n|---|---:|---:|")
    for name, metric in metrics.items():
        print(f"| {name} | {metric['p50_ms']:.3f} | {metric['p95_ms']:.3f} |")
    if data and platform.system() == "Linux":
        print("\n| Project | Idle KiB | Open files | Loaded KiB |\n|---|---:|---:|---:|")
        for name, row in data.items():
            print(f"| {name} | {row['idle_kib']} | {row['open_documents']} | {row['open_kib']} |")


if __name__ == "__main__":
    main()
