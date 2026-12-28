"""Compare Apex XPath selectors with PMD 7.23.0 using a temporary ruleset."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET

SOURCE = """@isTest
public with sharing class Calls {
    public static String Value {
        get { return load(); }
        private set { save(); }
    }
    static { seed(); }
    Calls() { construct(); }
    @testSetup static void setup() { prepare(); }
    @isTest static void testCall() { System.debug('test'); }
    static testMethod void legacy() { oldCall(); }
    @AuraEnabled public static void serve() { doWork(); }
    private class Inner {
        void nested() { System.debug('nested'); }
    }
    Integer choose(Boolean condition) {
        if (condition) return 1;
        final Integer result = 2;
        return result;
    }
    @SuppressWarnings('OtherRule')
    void queries() {
        List<Account> rows = [select Id, (select Id from Contacts) from Account
            where Name = 'query text' AND Id = :lookup('bound') WITH USER_MODE];
        List<Account> checked = [SELECT Id FROM Account WITH SECURITY_ENFORCED];
        System.debug(('wrapped'));
        System.debug('abc' + 'def');
        System.debug('a\\\\nb');
        System.debug('');
    }
    void run() {
        System.debug('a');
        SYSTEM . DeBuG('b');
        debug('c');
        a.b.debug('x');
        obj?.debug('x');
        make().debug('x');
        System.debug(System.debug('y'));
        /* caf\u00e9 */ System.debug('z');
        this.debug('d');
        this.obj.debug('t');
        items[0].debug('a');
        EventBus.publish(events);
        System.enqueueJob(job);
        System.schedule('job', cron, job);
        Type.forName('Example');
        Account.SObjectType.getDescribe().getRecordTypeInfosByName();
        System.assertEquals(1, 2);
        System.assert(true);
        System.debug(/* level */ LoggingLevel.INFO, 'message');
        service.bypassSharing();
        FeatureManagement.checkPermission('test');
        Schema.getGlobalDescribe();
        Cache.Org.get('key');
        Crypto.generateAesKey(128);
        // System.debug('ignore');
    }
}
"""

RULES = {
    "Queries": "//SoqlExpression[ancestor::Method[@Image='queries']]",
    "QueryText": "//SoqlExpression[starts-with(@Query,'select')][contains(@Query,':lookup')]",
    "SecurityMode": r"//SoqlExpression[matches(@Query,'WITH\s+SECURITY_ENFORCED','i')]",
    "Strings": "//LiteralExpression[@String=true()]",
    "MethodStrings": "//LiteralExpression[@String=true()][ancestor::Method[@Image='queries']]",
    "StringArgs": "//MethodCallExpression[LiteralExpression[@String=true()]]",
    "Wrapped": "//MethodCallExpression[LiteralExpression[@String=true()][@Image='wrapped']]",

    "TriggerNames": "//UserTrigger[matches(@SimpleName, '^local$', 'i')]",
    "RawAnnotations": "//ModifierNode/Annotation[matches(@RawName, '^[a-z]')]",
    "Annotations": "//Annotation",
    "ClassAnnotations": "//UserClass[descendant::ModifierNode/Annotation[@Image='IsTest']]",
    "MethodRegex": r"//MethodCallExpression[matches(@FullMethodName, '^System\.(debug|assert)$')]",
    "BoundPattern": "//UserClass[matches(@Image,concat('^',$prefix,'lls$'))]",
    "BoundJoin": "//MethodCallExpression[matches(@MethodName,concat('^(',string-join($names,'|'),')$'))]",
    "BoundCalls": "//MethodCallExpression[$enabled and @MethodName=$names and @InputParametersSize>=$minimum]",
    "BoundClasses": "//UserClass[@Nested!=$enabled and starts-with(@Image,$prefix)]",
    "TriggerMethods": "//UserTrigger/Method[@RealLoc=true()]",
    "BeforeInvoke": "//Method[following-sibling::Method[1][@Image='invoke']]",
    "AfterLocal": "//Method[preceding-sibling::Method[@Image='localMethod']]",
    "Methods": "//Method",
    "TestNames": "//Method[starts-with(lower-case(@Image), 'test') and descendant::ModifierNode/Annotation[@Image='IsTest']]",
    "Returns": "//Method[count(.//ReturnStatement)>1]",
    "AfterSetup": "//Method[preceding-sibling::Method[1][@Image='setup']]",
    "BeforeRun": "//Method[following-sibling::Method[@Image='run']]",
    "Variables": "//VariableDeclarationStatements[following-sibling::ReturnStatement]",
    "Results": "//ReturnStatement[preceding-sibling::VariableDeclarationStatements]",
    "ReferenceArgs": "//MethodCallExpression[count(./ReferenceExpression/following-sibling::*)>0]",
    "Getter": "//MethodCallExpression[ancestor::Method[@Image='__sfdc_Value'][ModifierNode[@Public=true()]]]",
    "Setter": "//MethodCallExpression[ancestor::Method[@Image='__sfdc_Value'][ModifierNode[@Private=true()]]]",
    "Classes": "//UserClass",
    "InnerClass": "//UserClass[@Nested=true()][ancestor::UserClass[@Image='Calls']]",
    "TestClass": "//UserClass[ModifierNode/Annotation[@Image='IsTest']][not(ends-with(@Image,'_Test'))]",
    "HasTests": "//UserClass[Method[ModifierNode[@Test=true()]]]",
    "HasEndpoint": "//UserClass[Method/ModifierNode/Annotation[lower-case(@Name)='auraenabled']]",
    "Sharing": "//UserClass[ModifierNode[@WithSharing=true() and @Public=true()]]",
    "ImplicitSharing": "//UserClass[ModifierNode[@WithoutSharing=false() and @WithSharing=false()]]",
    "MethodImage": "//MethodCallExpression[ancestor::Method[@Image='run']]",
    "Endpoint": "//MethodCallExpression[ancestor::Method/ModifierNode/Annotation[@Name='AuraEnabled']]",
    "AnnoSpelling": "//MethodCallExpression[ancestor::Method[ModifierNode/Annotation[@RawName='isTest']]]",
    "TestMethods": "//MethodCallExpression[ancestor::Method[ModifierNode[@Test=true()]]]",
    "Setup": "//MethodCallExpression[ancestor::Method/ModifierNode[@TestOrTestSetup=true() and @Test=false()]]",
    "OldStyle": "//MethodCallExpression[ancestor::Method/ModifierNode[@DeprecatedTestMethod=true()]]",
    "StaticMethods": "//MethodCallExpression[ancestor::Method[ModifierNode[@Static=true()]]]",
    "Constructors": "//MethodCallExpression[ancestor::Method[@Constructor=true()]]",
    "Initializer": "//MethodCallExpression[ancestor::Method[@StaticInitializer=true()]]",
    "Outer": "//MethodCallExpression[ancestor::UserClass[@SimpleName='Calls']]",
    "Nearest": "//MethodCallExpression[ancestor::UserClass[1][@SimpleName='Inner']]",
    "NestedCall": "//MethodCallExpression[ancestor::UserClass[@Nested=true()]]",
    "LegacyAsserts": "//MethodCallExpression[starts-with(lower-case(@FullMethodName), 'system.assert')]",
    "Suffix": "//MethodCallExpression[ends-with(lower-case(@MethodName), 'debug')]",
    "Contains": "//MethodCallExpression[contains(@FullMethodName, 'stem.de')]",
    "Negated": "//MethodCallExpression[not(contains(@MethodName, 'ebug'))]",
    "Different": "//MethodCallExpression[@MethodName != 'debug']",
    "Sequence": "//MethodCallExpression[lower-case(@FullMethodName) = ('system.debug', 'eventbus.publish')]",
    "Inputs": "//MethodCallExpression[@InputParametersSize = 0]",
    "OneInput": "//MethodCallExpression[@FullMethodName='System.debug'][count(*)=2]",
    "Multiple": "//MethodCallExpression[@InputParametersSize >= 2 and count(*) > 2]",
    "Range": "//MethodCallExpression[count(*) <= 2 and @InputParametersSize < 2 and count(*) != 1]",
    "Precedence": "//MethodCallExpression[@MethodName='debug' or @MethodName='assert' and count(*)=3]",
    "Grouped": "//MethodCallExpression[(@MethodName='debug' or @MethodName='assert') and count(*)=3]",
    "Bypass": "//MethodCallExpression[@MethodName='withSystemMode' or @MethodName='bypassSharing' or @MethodName='bypassRule']",
    "Permissions": "//MethodCallExpression[lower-case(@FullMethodName)='featuremanagement.checkpermission' or lower-case(@FullMethodName)='featuremanagement.checkpackagebooleanvalue']",
    "SchemaCall": "//MethodCallExpression[lower-case(@FullMethodName)='schema.getglobaldescribe' or lower-case(@FullMethodName)='schema.describetabs']",
    "CacheCall": "//MethodCallExpression[starts-with(lower-case(@FullMethodName), 'cache.org.') or starts-with(lower-case(@FullMethodName), 'cache.session.')]",
    "CryptoCall": "//MethodCallExpression[starts-with(lower-case(@FullMethodName), 'crypto.')]",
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
        for index, (name, expr) in enumerate(RULES.items()):
            message = "Check ''{0}''"
            if name.startswith("Bound"):
                message += " ${prefix} ${names} ${minimum} ${enabled}"
            rule = ET.SubElement(rules, "rule", name=name, language="apex", message=message,
                                 attrib={"class": "net.sourceforge.pmd.lang.rule.xpath.XPathRule"})
            ET.SubElement(rule, "description").text = name
            priority = index % 6
            if priority:
                ET.SubElement(rule, "priority").text = str(priority)
            properties = ET.SubElement(rule, "properties")
            if name.startswith("Bound"):
                for key, kind, value in [("enabled", "Boolean", "true"), ("minimum", "Integer", "1"),
                                         ("names", "List[String]", "debug, assertEquals"),
                                         ("prefix", "String", "Ca")]:
                    ET.SubElement(properties, "property", name=key, type=kind,
                                  value=value, description=key)
            prop = ET.SubElement(properties, "property", name="xpath")
            ET.SubElement(prop, "value").text = expr
        (root / "Local.trigger").write_text(
            "trigger Local on Account(before insert){void localMethod(String s){return;} localMethod(null);}",
            encoding="utf8")
        xml, toml, report = root / "rules.xml", root / "aplint.toml", root / "pmd.json"
        ET.ElementTree(rules).write(xml, encoding="utf8")
        migration = subprocess.run([args.aplint, "migrate", xml, "--output", toml],
                                   check=True, capture_output=True, text=True)
        if migration.stderr:
            raise SystemExit(migration.stderr)
        subprocess.run([args.pmd, "check", "-d", root, "-R", xml, "-f", "json", "-r", report,
                        "--no-cache", "--no-progress", "--no-fail-on-violation", "-e", "UTF-8"],
                       check=True)
        data = json.loads(report.read_text(encoding="utf8"))
        if data["processingErrors"] or data["configurationErrors"]:
            raise SystemExit(data)
        levels = {1: "error", 2: "error", 3: "warning", 4: "info", 5: "info"}
        expected = Counter((v["rule"], Path(file["filename"]).name, v["beginline"], v["begincolumn"], levels[v["priority"]], v["description"])
                           for file in data["files"] for v in file["violations"])
        rows = json.loads(subprocess.check_output([args.aplint, "check", root, "--config", toml,
                                                   "--format", "json", "--exit-zero"]))
        actual = Counter((v["rule"], Path(v["path"]).name, v["line"], v["column"], v["severity"], v["message"]) for v in rows)
        if {k[0] for k in expected} != set(RULES):
            raise SystemExit(f"PMD did not exercise {set(RULES) - {k[0] for k in expected}}")
        if actual != expected:
            raise SystemExit(f"PMD only {expected - actual}, aplint only {actual - expected}")
        print(f"Matched {sum(actual.values())} findings across {len(RULES)} rules")


if __name__ == "__main__":
    main()
