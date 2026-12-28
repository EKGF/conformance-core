"""A worker with the right answers for the results of the example suite.

It shows how a report, new facts and nodes are given back, and how a worker
says that shapes, rules or an expression can't be used. It is written with the
standard library only, and `docs/process-protocol.md` has the rules.

With the argument `without-input` it does not give its input back.
"""
import json
import os
import sys

SH = "http://www.w3.org/ns/shacl#"
RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
FALSE = '"false"^^<http://www.w3.org/2001/XMLSchema#boolean>'
TRUE = FALSE.replace("false", "true")
OWN_FIELDS = {
    "validation": {"data", "shapes", "disallowed_severities"},
    "derivation": {"data", "rules"},
    "evaluation": {"data", "expression", "focus", "scope"},
}
HELLO = {
    "protocol": 1, "product": "result-worker", "version": "1.0.0", "tasks": list(OWN_FIELDS),
    "semantics": [], "media_types": ["application/n-triples"],
}


def read(document):
    with open(document["path"], encoding="utf-8") as lines:
        return [tuple(line.rstrip("\n").removesuffix(" .").split(" ", 2)) for line in lines]


def subjects(facts, predicate, value):
    return [s for s, p, o in facts if (p, o) == (f"<{predicate}>", value)]


def values(facts, subject, predicate):
    return [o for s, p, o in facts if (s, p) == (subject, f"<{predicate}>")]


def validation(request, out):
    data, shapes = read(request["data"]), read(request["shapes"])
    if any('"one"' in fact for fact in shapes):
        return {"answer": "failure", "reason": "sh:minCount is no number"}
    people = subjects(data, RDF + "type", "<urn:example:Person>")
    nameless = [person for person in people if not values(data, person, "urn:example:name")]
    shape, = subjects(shapes, SH + "path", "<urn:example:name>")
    out += [f"_:report <{RDF}type> <{SH}ValidationReport>", f"_:report <{SH}conforms> {FALSE if nameless else TRUE}"]
    for number, person in enumerate(nameless):
        result = f"_:result{number}"
        out += [f"_:report <{SH}result> {result}", f"{result} <{SH}focusNode> {person}",
                f"{result} <{SH}resultPath> <urn:example:name>", f"{result} <{SH}resultSeverity> <{SH}Violation>",
                f"{result} <{SH}sourceConstraintComponent> <{SH}MinCountConstraintComponent>",
                f"{result} <{SH}sourceShape> {shape}"]
    if "without-input" not in sys.argv:
        out += [" ".join((*fact, "<urn:conformance:data>")) for fact in data]
        out += [" ".join((*fact, "<urn:conformance:shapes>")) for fact in shapes]
    missing = request["missing_imports"]
    assert missing == ["http://example.org/more-shapes"], missing
    return {"answer": "report"}


def derivation(request, out):
    data, rules = read(request["data"]), read(request["rules"])
    if not any(p == f"<{SH}subject>" for _, p, _ in rules):
        return {"answer": "failure", "reason": "a rule has no subject"}
    out += [f"{person} <{RDF}type> <urn:example:Agent>"
            for person in subjects(data, RDF + "type", "<urn:example:Person>")]
    return {"answer": "facts", "contradiction": False}


def follow(facts, pointer):
    node = f"<{pointer['start']}>"
    for predicate in pointer["path"]:
        node, = values(facts, node, predicate)
    return node


def evaluation(request, out):
    data = read(request["data"])
    expression = follow(data, request["expression"])
    if values(data, expression, SH + "unknown"):
        return {"answer": "failure", "reason": "unknown expression"}
    assert [follow(data, item["value"]) for item in request["scope"]] == ['"7"']
    names = values(data, follow(data, request["focus"]), "urn:example:name")
    out += [f"_:list <{RDF}_{place}> {name}" for place, name in enumerate(names, 1)]
    return {"answer": "nodes"}


def answer(request):
    own = OWN_FIELDS[request["task"]]
    assert own <= request.keys(), "a field is missing"
    out = []
    reply = {"validation": validation, "derivation": derivation, "evaluation": evaluation}[request["task"]](request, out)
    if reply["answer"] != "failure":
        with open(request["facts"], "w", encoding="utf-8", newline="\n") as file:
            file.writelines(f"{line} .\n" for line in out)
    return reply


def main():
    channel = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
    os.dup2(2, 1)
    print(json.dumps(HELLO), file=channel, flush=True)
    for line in sys.stdin:
        request = json.loads(line)
        try:
            reply = answer(request)
        except Exception as error:  # Something that the worker doesn't know is never a failure.
            reply = {"answer": "error", "error": "internal", "reason": repr(error)}
        print(json.dumps({"id": request["id"], **reply}), file=channel, flush=True)


if __name__ == "__main__":
    main()
