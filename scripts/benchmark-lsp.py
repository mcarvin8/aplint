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
            doc.update(text=text, languageId="xml" if uri.endswith(".xml") else "apex")
            self.send("textDocument/didOpen", dict(textDocument=doc))
        else:
            self.send("textDocument/didChange", dict(textDocument=doc, contentChanges=[dict(text=text)]))
        return self.diagnostics(uri, version)

    def diagnostics(self, uri, version):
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
def server(binary, root, project):
    init = dict(rootUri=root.as_uri(), capabilities={"workspace": {"workspaceEdit": {"documentChanges": True}}})
    command = [binary, "server"]
    if project:
        command.append("--project")
    start = now()
    with subprocess.Popen(command, cwd=root, stdin=subprocess.PIPE,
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


def probe(binary, root, count, timings, project):
    uri = (root / "Probe.cls").as_uri()
    for i in range(count):
        severity = "error" if i % 2 else "warning"
        (root / "aplint.toml").write_text(f"select=['AL212','AL901']\n[rules.AL212]\nseverity='{severity}'\n")
        restart = now()
        with server(binary, root, project) as client:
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
        if subprocess.check_output(["git", "status", "--porcelain"], cwd=root):
            raise ValueError(f"Expected a clean checkout at {root}. Use a fresh corpus directory.")
        paths = subprocess.check_output(["git", "ls-files", "-z", "*.cls"], cwd=root)
        files = [root / p.decode() for p in paths.split(b"\0") if p]
        yield root, sorted(files, key=lambda p: (p.stat().st_size, p.as_posix()))


def edits(client, uri, variants, count, timings, label, *, first=2, peer=None,
          check_peer=None, check_direct=None):
    """Alternate full-text replacements, dropping the first round trip."""
    for i in range(count + 1):
        side = i % 2
        start = now()
        direct = client.update(uri, variants[side], first + i)
        end = now()
        if peer:
            dependent = client.diagnostics(*peer)
            refreshed = now()
            check_peer(dependent, side)
        if check_direct:
            check_direct(direct, side)
        if i:
            timings[label].append(end - start)
            if peer:
                timings[f"{label} through dependent"].append(refreshed - start)
    return first + count + 1


def apex_edits(client, directory, project, count, timings, name):
    # Virtual siblings in a real package. Neither file is written to the checkout.
    caller = (directory / "AplintBenchCaller.cls").as_uri()
    service = (directory / "AplintBenchService.cls").as_uri()
    source = "class AplintBenchCaller { void callIt() { AplintBenchService.run(); } }"
    client.update(caller, source)
    initial = client.update(service, "class AplintBenchService { public static void run() {} "
                                     "public static void other() {} }")

    def check(findings, side):
        unused = [d["message"] for d in findings if d["code"] == "AL310"]
        expected = "run" if side == 0 else "other"
        if len(unused) != 1 or f"'{expected}'" not in unused[0]:
            raise ValueError(f"Expected AL310 on {expected}: {unused}")

    if project:
        check(initial, 1)
    signature = source.replace("callIt()", "callIt(Integer value)")
    version = edits(client, caller, (signature, source), count, timings, f"{name} signature")
    # Keep the final signature fixed while toggling only the referenced method.
    current = signature if count % 2 == 0 else source
    edits(client, caller, (current.replace(".run()", ".other()"), current), count, timings,
          f"{name} reference", first=version, peer=(service, 1) if project else None, check_peer=check)


def metadata_edits(binary, root, count, timings):
    """Measure project initialization and changes to an imported Apex method."""
    (root / "aplint.toml").write_text("select=['metadata']\n[metadata]\ncomplete-apex-classes=true\n")
    (root / "sfdx-project.json").write_text('{"packageDirectories":[{"path":"src"}]}')
    caller = root / "src/lwc/card/card.js"
    caller.parent.mkdir(parents=True)
    caller.write_text("import load from '@salesforce/apex/Service.load';")
    target = root / "src/Service.cls"
    variants = ("public class Service {}",
                "public class Service { @AuraEnabled public static void load() {} }")
    expected = []
    for source in variants:
        target.write_text(source)
        report = subprocess.check_output([binary, "check", "src", "--format", "json", "--exit-zero"], cwd=root)
        expected.append([d["code"] for d in json.loads(report)])
    if expected != [["MD007"], []]:
        raise ValueError(f"Unexpected metadata control results: {expected}")

    def check(findings, side):
        if [d["code"] for d in findings] != expected[side]:
            raise ValueError(f"Editor and fresh metadata scans disagree: {findings}")

    for _ in range(count - 1):
        with server(binary, root, True) as client:
            timings["Metadata initialize"].append(client.startup)
    with server(binary, root, True) as client:
        timings["Metadata initialize"].append(client.startup)
        check(client.update(caller.as_uri(), caller.read_text()), 1)
        edits(client, target.as_uri(), variants, count, timings, "Metadata Apex method",
              first=1, peer=(caller.as_uri(), 1), check_peer=check)


def flow_edits(binary, root, project, count, timings):
    fixtures = Path(__file__).resolve().parents[1] / "tests/fixtures/rules"
    caller = "AL701.flow-meta.xml"
    callee = "AL701_callee.flow-meta.xml"
    uri = (root / caller).as_uri()
    target = (root / callee).as_uri()
    cycle = (fixtures / callee).read_text(encoding="utf8")
    broken = cycle.replace("<flowName>al701</flowName>", "<flowName>Missing</flowName>")

    def check(findings, side):
        if any(d["code"] == "AL701" for d in findings) != (project and side == 1):
            raise ValueError(f"Unexpected subflow cycle diagnostics: {findings}")

    with server(binary, root, project) as client:
        check(client.update(uri, (fixtures / caller).read_text(encoding="utf8")), 0)
        check(client.update(target, cycle), 1)
        if project:
            check(client.diagnostics(uri, 1), 1)
        edits(client, target, (broken, cycle), count, timings, "Flow cycle",
              peer=(uri, 1) if project else None, check_peer=check, check_direct=check)


def benchmark_project(binary, root, files, count, timings, project):
    result = {"revision": REVISIONS[root.name], "classes": len(files), "documents": {}}
    median = files[(len(files) - 1) // 2]
    source = median.read_bytes().decode("utf-8-sig")
    uri = median.as_uri()
    for _ in range(count):
        with server(binary, root, project) as client:
            timings[f"{root.name} initialize"].append(client.startup)
            start = now()
            client.update(uri, source)
            timings[f"{root.name} first diagnostics"].append(now() - start)
    with server(binary, root, project) as client:
        apex_edits(client, median.parent, project, count, timings, root.name)
    for percentile in (10, 50, 95):
        path = files[(len(files) - 1) * percentile // 100]
        text = path.read_bytes().decode("utf-8-sig")
        uri = path.as_uri()
        label = f"{root.name} p{percentile}"
        with server(binary, root, project) as client:
            findings = client.update(uri, text)
            result["documents"][label] = dict(path=path.relative_to(root).as_posix(),
                                              bytes=len(text.encode()), findings=len(findings))
            edits(client, uri, (text + "\n// unsaved", text), count, timings, label)
    if platform.system() == "Linux":
        with server(binary, root, project) as client:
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


def measure(binary, corpus, count, project):
    timings = defaultdict(list)
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory).resolve()
        version = probe(binary, root, count, timings, project)
        (root / "aplint.toml").write_text("select=['AL701']")
        flow_edits(binary, root, project, count, timings)
        if not corpus:
            (root / "aplint.toml").write_text("select=['AL310']")
            with server(binary, root, project) as client:
                apex_edits(client, root, project, count, timings, "Apex")
        if project:
            metadata_edits(binary, root, count, timings)
    data = {}
    for root, files in corpus:
        data[root.name] = benchmark_project(binary, root, files, count, timings, project)
    metrics = {name: stats(values) for name, values in timings.items()}
    return dict(version=version, metrics=metrics, projects=data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--corpus", type=Path, help="Compare both modes on pinned projects fetched here")
    parser.add_argument("--samples", type=int, default=30)
    parser.add_argument("--output", type=Path, default=Path("lsp-results.json"))
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")
    binary = args.binary.resolve(strict=True)
    corpus = list(projects(args.corpus.resolve())) if args.corpus else []
    report = measure(binary, corpus, args.samples, False)
    project = measure(binary, corpus, args.samples, True)
    report.update(platform=platform.platform(), samples=args.samples, project_mode=project)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"## aplint {report['version']} LSP ({args.samples} samples each)\n")
    print("Latency in milliseconds. Dependent rows include the original edit. "
          "p10/p50/p95 in operation names indicate class size for comment edits.\n")
    print("| Operation | Single p50 | Single p95 | Project p50 | Project p95 |\n|---|---:|---:|---:|---:|")
    for name, metric in project["metrics"].items():
        local = report["metrics"].get(name)
        cells = f"{local['p50_ms']:.3f} | {local['p95_ms']:.3f}" if local else "N/A | N/A"
        print(f"| {name} | {cells} | {metric['p50_ms']:.3f} | {metric['p95_ms']:.3f} |")
    if corpus and platform.system() == "Linux":
        print("\nResident memory in MiB\n")
        print("| Project | Files | Single idle | Single loaded | Project idle | Project loaded |")
        print("|---|---:|---:|---:|---:|---:|")
        for name, row in project["projects"].items():
            local = report["projects"][name]
            print(f"| {name} | {row['open_documents']} | {local['idle_kib']/1024:.1f} "
                  f"| {local['open_kib']/1024:.1f} | {row['idle_kib']/1024:.1f} | {row['open_kib']/1024:.1f} |")


if __name__ == "__main__":
    main()
