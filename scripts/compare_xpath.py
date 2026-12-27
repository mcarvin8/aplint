"""Compare Apex call selectors with PMD 7.23.0 using a temporary ruleset."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET

SOURCE = """public class Calls {
    void run() {
        System.debug('a');
        SYSTEM . DeBuG('b');
        debug('c');
        a.b.debug('x');
        obj?.debug('x');
        make().debug('x');
        System.debug(System.debug('y'));
        /* caf? */ System.debug('z');
        this.debug('d');
        this.obj.debug('t');
        items[0].debug('a');
        EventBus.publish(events);
        System.enqueueJob(job);
        System.schedule('job', cron, job);
        Type.forName('Example');
        Account.SObjectType.getDescribe().getRecordTypeInfosByName();
        // System.debug('ignore');
    }
}
"""

RULES = {
    "EveryCall": "//MethodCallExpression",
    "Exact": "//MethodCallExpression[@FullMethodName = 'System.debug']",
    "Bare": "//MethodCallExpression[@FullMethodName = 'debug']",
    "RecordTypes": "//MethodCallExpression[lower-case(@MethodName) = 'getrecordtypeinfosbyname']",
    "Named": "//MethodCallExpression[@MethodName = 'debug']",
    "Folded": "//MethodCallExpression[lower-case(@MethodName) = 'debug']",
    "Fields": "//MethodCallExpression[@FullMethodName = 'a.b.debug']",
    "ObjectCall": "//MethodCallExpression[@FullMethodName = 'obj.debug']",
    **{
        f"Policy{i}": f"//MethodCallExpression[lower-case(@FullMethodName) = '{call}']"
        for i, call in enumerate(("eventbus.publish", "system.enqueuejob", "system.schedule",
                                  "type.forname", "system.debug"))
    },
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--aplint", default="aplint")
    parser.add_argument("--pmd", default="pmd")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        source = root / "Calls.cls"
        source.write_text(SOURCE, encoding="utf8")
        rules = ET.Element("ruleset", name="Calls", xmlns="http://pmd.sourceforge.net/ruleset/2.0.0")
        ET.SubElement(rules, "description").text = "Apex calls"
        config = ['select = ["xpath"]']
        for name, expr in RULES.items():
            rule = ET.SubElement(rules, "rule", name=name, language="apex", message="call",
                                 attrib={"class": "net.sourceforge.pmd.lang.rule.xpath.XPathRule"})
            ET.SubElement(rule, "description").text = name
            ET.SubElement(rule, "priority").text = "3"
            prop = ET.SubElement(ET.SubElement(rule, "properties"), "property", name="xpath")
            ET.SubElement(prop, "value").text = expr
            config.extend(["[[xpath]]", f'name = "{name}"', 'message = "call"',
                           f"expression = {json.dumps(expr)}"])
        xml, toml, report = root / "rules.xml", root / "aplint.toml", root / "pmd.json"
        ET.ElementTree(rules).write(xml, encoding="utf8")
        toml.write_text("\n".join(config), encoding="utf8")
        subprocess.run([args.pmd, "check", "-d", source, "-R", xml, "-f", "json", "-r", report,
                        "--no-cache", "--no-progress", "--no-fail-on-violation", "-e", "UTF-8"],
                       check=True)
        data = json.loads(report.read_text(encoding="utf8"))
        if data["processingErrors"] or data["configurationErrors"]:
            raise SystemExit(data)
        expected = Counter((v["rule"], v["beginline"], v["begincolumn"])
                           for file in data["files"] for v in file["violations"])
        rows = json.loads(subprocess.check_output([args.aplint, "check", source, "--config", toml,
                                                   "--format", "json", "--exit-zero"]))
        actual = Counter((v["rule"], v["line"], v["column"]) for v in rows)
        if {k[0] for k in expected} != set(RULES):
            raise SystemExit("PMD did not exercise every rule")
        if actual != expected:
            raise SystemExit(f"PMD only {expected - actual}, aplint only {actual - expected}")
        print(f"Matched {sum(actual.values())} findings across {len(RULES)} rules")


if __name__ == "__main__":
    main()
