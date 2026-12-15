"""Generate small projects whose flows call each other as subflows, often in
cycles, to compare CyclicSubflow with Flow Scanner.

usage: gen_subflow_cycles.py <out dir> [projects]

Each project is a `flows` folder of 2-6 flows. A flow's start leads to a
decision whose two branches are chains of 0-4 subflow elements, each calling
a random flow of the project (itself included), a lowercased name, or a
missing flow. Half the projects give flows an output variable and the
subflows input assignments, which decide whether Flow Scanner reuses an
earlier call. Seeded, so every run generates the same projects.
"""
import os
import random
import sys

out = sys.argv[1]
projects = int(sys.argv[2]) if len(sys.argv) > 2 else 140

HEAD = ('<?xml version="1.0" encoding="UTF-8"?>\n'
        '<Flow xmlns="http://soap.sforce.com/2006/04/metadata">\n'
        '    <apiVersion>62.0</apiVersion>\n'
        '    <label>F</label>\n'
        '    <processType>AutoLaunchedFlow</processType>\n')
INPUT = ('<inputAssignments><name>v</name><value><elementReference>v</elementReference>'
         '</value></inputAssignments>')
POS = '<locationX>0</locationX><locationY>0</locationY>'


def subflow(name, target, nxt, inputs):
    conn = f'<connector><targetReference>{nxt}</targetReference></connector>' if nxt else ''
    return (f'    <subflows><name>{name}</name><label>{name}</label>{POS}{conn}'
            f'<flowName>{target}</flowName>{inputs}</subflows>\n')


def connector(tag, target):
    return f'<{tag}><targetReference>{target}</targetReference></{tag}>' if target else ''


for p in range(projects):
    rnd = random.Random(p)
    dataflow = p % 2 == 1
    folder = os.path.join(out, f'p{p}', 'flows')
    os.makedirs(folder, exist_ok=True)
    names = [f'F{i}' for i in range(rnd.randint(2, 6))]
    for flow in names:
        body, heads = '', []
        for b in range(2):
            chain = [f'b{b}s{j}' for j in range(rnd.randint(0, 4))]
            for j, s in enumerate(chain):
                target = rnd.choice(names + ['Missing'])
                if rnd.random() < 0.2:
                    target = target.lower()
                inputs = INPUT if dataflow and rnd.random() < 0.4 else ''
                body += subflow(s, target, chain[j + 1] if j + 1 < len(chain) else None, inputs)
            heads.append(chain[0] if chain else None)
        decision = (f'    <decisions><name>D</name><label>D</label>{POS}'
                    f'{connector("defaultConnector", heads[1])}'
                    '<defaultConnectorLabel>x</defaultConnectorLabel>'
                    '<rules><name>R</name><conditionLogic>and</conditionLogic>'
                    '<conditions><leftValueReference>v</leftValueReference><operator>EqualTo</operator>'
                    '<rightValue><booleanValue>true</booleanValue></rightValue></conditions>'
                    f'{connector("connector", heads[0])}<label>R</label></rules></decisions>\n')
        start = f'    <start>{POS}{connector("connector", "D")}</start>\n'
        output = 'true' if dataflow and rnd.random() < 0.6 else 'false'
        variable = ('    <variables><name>v</name><dataType>Boolean</dataType>'
                    f'<isCollection>false</isCollection><isInput>{str(dataflow).lower()}</isInput>'
                    f'<isOutput>{output}</isOutput></variables>\n')
        with open(os.path.join(folder, f'{flow}.flow-meta.xml'), 'w', encoding='utf-8', newline='\n') as f:
            f.write(HEAD + decision + start + '    <status>Active</status>\n' + body + variable + '</Flow>\n')
