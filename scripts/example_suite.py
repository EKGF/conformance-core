"""Write the example suite of the tests, or compare it with this script.

    python3 scripts/example_suite.py           write it
    python3 scripts/example_suite.py --check   fail when a file differs

The documents are written here, so that their checksums are always right.
"""
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent / "tests/suites/example"
RL, RDF, DIRECT = ["owl2-rl"], ["owl2-rdf-based-semantics"], ["owl2-direct-semantics"]
TURTLE, TRIPLES, QUADS = "text/turtle", "application/n-triples", "application/n-quads"
QUERY, UPDATE, CSV = "application/sparql-query", "application/sparql-update", "text/csv"
SUB = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>"
RS = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#"
SH, XSD = "http://www.w3.org/ns/shacl#", "http://www.w3.org/2001/XMLSchema#"
RDF_NS = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
TYPE = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>"
files: dict[str, bytes] = {}
cases: list[dict] = []


def term(text: str) -> str:
    names = {"type": TYPE, "sub": SUB, "DATA": "<urn:conformance:data>", "SHAPES": "<urn:conformance:shapes>",
             "true": f'"true"^^<{XSD}boolean>', "false": f'"false"^^<{XSD}boolean>'}
    if text in names or text[0] in '_"':
        return names.get(text, text)
    prefix, colon, name = text.partition(":")
    return f"<{ {'sh': SH, 'rdf': RDF_NS, 'rs': RS}[prefix] }{name}>".replace(" ", "") if colon else f"<urn:example:{text}>"


def lines(text: str) -> str:
    """`a type B` on each line, with short names for IRIs."""
    out = []
    for line in filter(None, map(str.strip, text.splitlines())):
        terms = [term(t) for t in line.split()]
        out.append(" ".join(terms) + " .\n")
    return "".join(out)


def document(case: str, name: str, media_type: str, content: str, **more) -> dict:
    ending = {TURTLE: "ttl", TRIPLES: "nt", QUADS: "nq", QUERY: "rq", UPDATE: "ru", CSV: "csv"}[media_type]
    path = f"cases/{case}/{name}.{ending}"
    files[path] = content.encode()
    return {"name": name, "path": path, "media_type": media_type, "base": more.get("base"),
            "declared_encoding": None, "sha256": hashlib.sha256(files[path]).hexdigest(),
            "derived_from": more.get("derived_from")}


def case(id: str, title: str, documents: list[dict], checks: list[dict], imports=(), name=None) -> None:
    for check in checks:
        check["id"] = f"{id}/{check['id']}"
    cases.append({"id": id, "name": name or id, "iri": f"http://example.org/cases#{id}" if id < "m" else None,
                  "title": title, "origin": "own", "documents": documents,
                  "imports": list(imports), "checks": checks})


def check(kind: str, id=None, profiles=RL, semantics=(), datatypes=None, errata=(), corrected=None,
          **own) -> dict:
    for part in ("premise", "goal"):
        if part in own:
            own = {k: v for key, value in own.items() for k, v in
                   ([(key, value), (f"{part}_alternatives", own.get(f"{part}_alternatives", []))]
                    if key == part else [(key, value)])}
    return {"id": id or kind, "kind": kind, **own, "profiles": profiles,
            "semantics": list(semantics), "recognized_datatypes": datatypes, "errata": list(errata), "corrected": corrected}


def expected(part: str, document: str) -> dict:
    return {"document": document, "part": f"expected-{part}", "tool": "by hand", "version": "1"}


def results() -> None:
    """The cases whose right answer is a report, facts or nodes."""
    core, rules, nodes = ["shacl12-core"], ["shacl12-inference-rules"], ["shacl12-node-expr"]
    data = "Tom type Person\nAnn type Person\nAnn name \"Ann\""
    shapes = """
        PersonShape type sh:NodeShape
        PersonShape sh:targetClass Person
        PersonShape sh:property _:name
        _:name sh:path name
        _:name sh:minCount "1"^^<http://www.w3.org/2001/XMLSchema#integer>
        PersonShape sh:property _:friend
        _:friend sh:path friend
        _:friend sh:maxCount "1"^^<http://www.w3.org/2001/XMLSchema#integer>"""
    graphs = "".join(f"\n{line} {graph}" for text, graph in ((data, "DATA"), (shapes, "SHAPES"))
                     for line in text.splitlines() if line.strip())
    report = """
        _:report type sh:ValidationReport
        _:report sh:conforms false
        _:report sh:result _:result
        _:result type sh:ValidationResult
        _:result sh:focusNode Tom
        _:result sh:resultPath name
        _:result sh:resultSeverity sh:Violation
        _:result sh:sourceConstraintComponent sh:MinCountConstraintComponent
        _:result sh:sourceShape _:name""" + graphs
    good = "_:report type sh:ValidationReport\n_:report sh:conforms true"
    case("report-1", "A person has a name", [
        document("report-1", "data", TRIPLES, lines(data)),
        document("report-1", "good-data", TRIPLES, lines(data + "\nTom name \"Tom\"")),
        document("report-1", "shapes", TRIPLES, lines(shapes)),
        document("report-1", "bad-shapes", TRIPLES, lines(shapes + "\n_:name sh:minCount \"one\"")),
        document("report-1", "report", QUADS, lines(report), derived_from=expected("report", "shapes")),
        document("report-1", "good-report", QUADS, lines(good), derived_from=expected("report", "shapes")),
    ], [
        check("violates", profiles=core, data="data", shapes="shapes", disallowed_severities=None, report="report"),
        check("conforms", profiles=core, data="good-data", shapes="shapes", disallowed_severities=[SH + "Violation"],
              report="good-report"),
        check("validate-fails", profiles=core, data="data", shapes="bad-shapes", disallowed_severities=None),
    ], [{"iri": "http://example.org/more-shapes", "document": None, "reason": "Nobody may copy it."}])
    rule = "PersonShape type sh:NodeShape\nPersonShape sh:targetClass Person\nPersonShape sh:rule _:rule\n_:rule sh:object "
    case("rules-1", "A person is an agent", [
        document("rules-1", "data", TRIPLES, lines(data)),
        document("rules-1", "rules", TRIPLES, lines(rule + "Agent\n_:rule sh:predicate type\n_:rule sh:subject sh:this")),
        document("rules-1", "bad-rules", TRIPLES, lines(rule + "Agent")),
        document("rules-1", "facts", TRIPLES, lines("Tom type Agent\nAnn type Agent"),
                 derived_from=expected("facts", "rules")),
    ], [check("derive", profiles=rules, data="data", rules="rules", facts="facts"),
        check("derive-fails", profiles=rules, data="data", rules="bad-rules")])
    test = "test expression _:all\n_:all sh:union _:l1\n_:l1 rdf:first _:this\n_:l1 rdf:rest rdf:nil\n_:this sh:path name\n" \
           "test bad _:bad\n_:bad sh:unknown Tom\ntest focus Ann\ntest number \"7\"\nAnn name \"Ann\"\nAnn name \"Anna\""
    def to(name):
        return {"start": "urn:example:test", "path": [f"urn:example:{name}"]}
    scope = {"scope": [{"name": "number", "value": to("number")}]}
    case("nodes-1", "The names of a person", [
        document("nodes-1", "test", TRIPLES, lines(test)),
        document("nodes-1", "nodes", TRIPLES, lines("_:l rdf:_1 \"Ann\"\n_:l rdf:_2 \"Anna\""),
                 derived_from=expected("nodes", "test")),
    ], [check("evaluate", profiles=nodes, data="test", expression=to("expression"), focus=to("focus"), **scope,
              ordered=False, nodes="nodes"),
        check("evaluate-fails", profiles=nodes, data="test", expression=to("bad"), focus=None, scope=[])])


def rows(columns: str, *cells: str) -> str:
    """The facts of a result: a text for each row, with `column value` pairs."""
    out = ["_:result type rs:ResultSet"] + [f'_:result rs:resultVariable "{name}"' for name in columns.split()]
    for number, row in enumerate(cells, 1):
        out += [f"_:result rs:solution _:row{number}", f'_:row{number} rs:index "{number}"^^<{XSD}integer>']
        for name, value in zip(row.split()[::2], row.split()[1::2]):
            cell = f"_:row{number}{name}"
            out += [f"_:row{number} rs:binding {cell}", f'{cell} rs:variable "{name}"', f"{cell} rs:value {value}"]
    return lines("\n".join(out))


def statements() -> None:
    """The cases with a query or an update."""
    data = "Tom type Person\nTom name \"Tom\"\n_:x type Person\n_:x name \"Ann\""
    start = "PREFIX : <urn:example:>\n"
    about = {"dataset": [{"graph": None, "document": "people"}, {"graph": "urn:example:friends", "document": "friends"}],
             "services": [], "requires": []}
    form = {"form": "solutions", "ordered": False, "reduced": False, "calculated": []}
    half = f'half "0.5"^^<{XSD}decimal>'
    query = start + """SELECT ?person ?name ?friend (1 / 2 AS ?half) WHERE {
  ?person a :Person ; :name ?name .
  OPTIONAL { GRAPH :friends { ?person :knows ?friend } }
} ORDER BY ?name
"""
    case("query-1", "People and their friends", [
        document("query-1", "people", TRIPLES, lines(data)),
        document("query-1", "friends", TRIPLES, lines("Tom knows _:x")),
        document("query-1", "rows", QUERY, query),
        document("query-1", "ask", QUERY, start + "ASK { :Tom :knows ?friend }\n"),
        document("query-1", "graph", QUERY, start + "CONSTRUCT { ?p a :Agent ; :is [] } WHERE { ?p a :Person }\n"),
        document("query-1", "service", QUERY,
                 start + "SELECT * WHERE { SERVICE <urn:example:nobody> { ?s ?p ?o } }\n"),
        document("query-1", "names", QUERY, start + "SELECT ?name ?person WHERE { ?person :name ?name }\n"),
        document("query-1", "rows-result", TRIPLES,
                 rows("person name friend half", f'person _:p name "Ann" {half}',
                      f'person Tom name "Tom" friend _:f {half}'),
                 derived_from=expected("solutions", "rows")),
        document("query-1", "ask-result", TRIPLES, lines("_:result type rs:ResultSet\n_:result rs:boolean false"),
                 derived_from=expected("solutions", "ask")),
        document("query-1", "graph-result", TRIPLES, lines("Tom type Agent\nTom is _:a\n_:b type Agent\n_:b is _:c"),
                 derived_from=expected("facts", "graph")),
        document("query-1", "names-result", CSV, "name,person\r\nTom,urn:example:Tom\r\nAnn,_:a\r\n",
                 derived_from=expected("solutions", "names")),
        document("query-1", "names-rows", TRIPLES, rows("name person", 'name "Tom" person Tom', 'name "Ann" person _:a'),
                 derived_from=expected("solutions", "names")),
    ], [
        check("query", id="rows", profiles=["sparql11-query"], query="rows", **about,
              **{**form, "ordered": True, "calculated": ["half"]}, result="rows-result"),
        check("query", id="ask", profiles=["sparql11-query"], query="ask", **about, **{**form, "form": "boolean"},
              result="ask-result"),
        check("query", id="graph", profiles=["sparql11-query"], query="graph", **about, **{**form, "form": "graph"},
              result="graph-result"),
        check("query-fails", profiles=["sparql11-query"], query="service", **about),
        check("write-result", id="csv", profiles=["sparql11-query"], query="names", **about, **form,
              result="names-result", write_as=CSV),
        check("write-result", id="json", profiles=["sparql11-query"], query="names", **about, **form,
              result="names-rows", write_as="application/sparql-results+json"),
    ])
    case("update-1", "Tom gets a friend", [
        document("update-1", "people", TRIPLES, lines(data)),
        document("update-1", "friends", TRIPLES, lines("Tom knows _:x")),
        document("update-1", "insert", UPDATE, start + "INSERT DATA { GRAPH :friends { :Tom :knows :Tim } }\n"),
        document("update-1", "create", UPDATE, start + "CREATE GRAPH :friends\n"),
        document("update-1", "new-people", TRIPLES, lines(data), derived_from=expected("facts", "insert")),
        document("update-1", "new-friends", TRIPLES, lines("Tom knows _:x\nTom knows Tim"),
                 derived_from=expected("facts", "insert")),
    ], [
        check("update", profiles=["sparql11-update"], update="insert", **about,
              result=[{"graph": None, "document": "new-people"},
                      {"graph": "urn:example:friends", "document": "new-friends"}]),
        check("update-fails", profiles=["sparql11-update"], update="create", **about),
    ])


def build() -> None:
    both = DIRECT + RDF
    chain = "Cat sub Animal\nTom type Cat"
    case("chain-1", "A cat is an animal", [
        document("chain-1", "premise", TURTLE, "# written by hand\n" + lines(chain)),
        document("chain-1", "premise-nt", TRIPLES, lines(chain)),
        document("chain-1", "conclusion", TRIPLES, lines("Tom type Animal")),
        document("chain-1", "non-conclusion", TRIPLES, lines("Tom type Dog")),
    ], [
        check("consistent", semantics=both, premise="premise", premise_alternatives=["premise-nt"]),
        check("entails", semantics=both, premise="premise", premise_alternatives=["premise-nt"], goal="conclusion"),
        check("not-entails", semantics=both, premise="premise", premise_alternatives=["premise-nt"], goal="non-conclusion"),
    ])
    clash = "Cat <disjoint> Dog\nTom type Cat\nTom type Dog".replace("<disjoint>", "disjointWith")
    case("clash-1", "Nothing is a cat and a dog", [document("clash-1", "premise", TRIPLES, lines(clash))],
         [check("inconsistent", semantics=both, premise="premise")])
    case("closure-1", "The exact facts, with blank nodes", [
        document("closure-1", "premise", TRIPLES, lines("Cat sub Animal\n_:x type Cat")),
        document("closure-1", "result", QUADS, lines("Cat sub Animal\n_:a type Cat\n_:a type Animal")),
    ], [check("closure", semantics=RDF, premise="premise", goal="result")])
    case("erratum-1", "An official label that is wrong", [
        document("erratum-1", "premise", TRIPLES, lines("Tom likes Fish")),
        document("erratum-1", "conclusion", TRIPLES, lines("Fish likes Tom")),
    ], [check("entails", semantics=both, premise="premise", goal="conclusion",
              errata=["not-symmetric"], corrected="not-entails")])
    case("import-1", "A part of the facts is imported", [
        document("import-1", "premise", TRIPLES, lines("Tom type Cat"), base="http://example.org/tom"),
        document("import-1", "cats", TRIPLES, lines("Cat sub Animal"), base="http://example.org/cats"),
        document("import-1", "conclusion", TRIPLES, lines("Tom type Animal")),
    ], [check("entails", semantics=both, premise="premise", goal="conclusion")],
         [{"iri": "http://example.org/cats", "document": "cats", "reason": None}], name="Import 1: cats")
    integer = "http://www.w3.org/2001/XMLSchema#integer"
    one = f'Tom age "%s"^^<{integer}>'
    rdfs = {"profiles": ["rdfs11"], "semantics": ["rdfs11"], "premise": "premise", "goal": "conclusion"}
    case("number-1", "Two ways to write a number", [
        document("number-1", "premise", TRIPLES, lines(one % "01")),
        document("number-1", "conclusion", TRIPLES, lines(one % "1")),
    ], [check("entails", datatypes=[integer], **rdfs), check("not-entails", datatypes=[], **rdfs)])
    case("profile-1", "In a profile, or not", [
        document("profile-1", "plain", TRIPLES, lines("Cat sub Animal")),
        document("profile-1", "odd", TRIPLES, lines("type type type")),
    ], [check("member", profiles=["owl2-dl"], documents=["plain"], profile="owl2-dl"),
        check("not-member", profiles=["owl2-dl"], documents=["plain", "odd"], profile="owl2-dl")])
    case("something-1", "A blank node in the goal means that there is something", [
        document("something-1", "premise", TRIPLES, lines("Tom likes Fish\nFish type Food")),
        document("something-1", "conclusion", TRIPLES, lines("Tom likes _:x\n_:x type Food")),
        document("something-1", "non-conclusion", TRIPLES, lines("Tom likes _:x\n_:x type Animal\nCat sub _:y")),
    ], [check("entails", semantics=both, premise="premise", goal="conclusion"),
        check("not-entails", semantics=RDF, premise="premise", goal="non-conclusion")])
    good = "@prefix : <urn:example:> .\n:Tom :likes :Fish , :Milk .\n"
    case("syntax-1", "Turtle that is right", [
        document("syntax-1", "good", TURTLE, good),
        document("syntax-1", "good-nt", TRIPLES, lines("Tom likes Fish\nTom likes Milk"),
                 derived_from={"document": "good", "part": None, "tool": "by hand", "version": "1"}),
    ], [check("read", profiles=["rdf11-turtle"], document="good"),
        check("same", profiles=["rdf11-turtle"], documents=["good", "good-nt"]),
        check("write", profiles=["rdf11-turtle"], document="good", write_as=TRIPLES)])
    case("syntax-2", "Turtle that is wrong",
         [document("syntax-2", "bad", TURTLE, "@prefix : <urn:example:> .\n:Tom :likes .\n")],
         [check("refuse", profiles=["rdf11-turtle"], document="bad")])
    results()
    statements()
    index = {
        "format": 1,
        "suite": {"id": "example", "title": "Example suite of conformance-core",
                  "source": "https://github.com/EKGF/conformance-core", "retrieved": None,
                  "licence": "https://spdx.org/licenses/MIT", "archive": None},
        "cases": sorted(cases, key=lambda c: c["id"]),
        "errata": [{"id": "not-symmetric", "class": "wrong-label",
                    "reason": "Nothing says that likes is symmetric.",
                    "reference": "https://www.w3.org/TR/rdf11-mt/"}],
    }
    files["index.json"] = (json.dumps(index, indent=2, ensure_ascii=False) + "\n").encode()


def main() -> int:
    build()
    if "--check" not in sys.argv:
        for path, content in files.items():
            (ROOT / path).parent.mkdir(parents=True, exist_ok=True)
            (ROOT / path).write_bytes(content)
    there = {p.relative_to(ROOT).as_posix(): p.read_bytes() for p in ROOT.rglob("*") if p.is_file()}
    differ = sorted(p for p in files.keys() | there.keys() if files.get(p) != there.get(p))
    for path in differ:
        print(f"differs from the script: {path}", file=sys.stderr)
    print(f"{len(files)} files, {len(cases)} cases, {len(differ)} differences")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
