"""A worker with the right answers for the queries and updates of the example suite.

It shows how rows, yes or no, a graph, a dataset and a file with a result are given back. It knows no SPARQL: it looks for a word
in the query. It is written with the standard library only, and `docs/process-protocol.md` has the rules.

With the argument `tell` it gives the services and the features of a question back as a reason, instead of an answer.
With the argument `without-order` it gives the rows of the ordered query the wrong way round.
"""
import json
import os
import sys

RS = "http://www.w3.org/2001/sw/DataAccess/tests/result-set#"
RDF_TYPE = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>"
XSD = "http://www.w3.org/2001/XMLSchema#"
NAME = "<urn:example:name>"
STATEMENT = {"dataset", "services", "requires"}
OWN_FIELDS = {"querying": {"query"} | STATEMENT, "updating": {"update"} | STATEMENT, "result-writing": {"query"} | STATEMENT}
HELLO = {
    "protocol": 1, "product": "statement-worker", "version": "1.0.0", "tasks": list(OWN_FIELDS), "semantics": [],
    "media_types": ["application/n-triples", "application/sparql-query", "application/sparql-update"],
}


def text(document):
    with open(document["path"], encoding="utf-8") as file:
        return file.read()


def facts(document):
    return [tuple(line.removesuffix(" .").split(" ", 2)) for line in text(document).splitlines()]


def graph(request, name):
    return [fact for item in request["dataset"] if item["graph"] == name for fact in facts(item["document"])]


def rows(columns, solutions):
    """The facts for a result. Each row is a dictionary with the columns that have a value."""
    out = [f"_:result {RDF_TYPE} <{RS}ResultSet>"]
    out += [f"_:result <{RS}resultVariable> {json.dumps(column)}" for column in columns]
    for number, row in enumerate(solutions, 1):
        out += [f"_:result <{RS}solution> _:row{number}", f'_:row{number} <{RS}index> "{number}"^^<{XSD}integer>']
        for column, value in row.items():
            cell = f"_:row{number}-{column}"
            out += [f"_:row{number} <{RS}binding> {cell}", f"{cell} <{RS}variable> {json.dumps(column)}",
                    f"{cell} <{RS}value> {value}"]
    return out


def querying(request):
    if "tell" in sys.argv:
        services = [[s["endpoint"], [[g["graph"], text(g["document"])] for g in s["dataset"]]] for s in request["services"]]
        return {"answer": "unsupported", "reason": json.dumps([services, request["requires"]])}, None
    query, people = text(request["query"]), graph(request, None)
    # Blank nodes of two documents are never the same.
    friends = {s: "_:friend-" + o[2:] for s, _, o in graph(request, "urn:example:friends")}
    if "SERVICE" in query:
        assert request["services"] == [], "the suite has no endpoint"
        return {"answer": "failure", "reason": "nobody answers at the endpoint"}, []
    if "ASK" in query:
        return {"answer": "boolean", "value": any(p == "<urn:example:knows>" for _, p, _ in people)}, None
    if "CONSTRUCT" in query:
        found = [s for s, p, _ in people if p == RDF_TYPE]
        return {"answer": "facts", "contradiction": False}, [
            line for number, s in enumerate(found)
            for line in (f"{s} {RDF_TYPE} <urn:example:Agent>", f"{s} <urn:example:is> _:new{number}")]
    found = sorted(((o, s) for s, p, o in people if p == NAME), reverse="without-order" in sys.argv)
    solutions = []
    for name, person in found:
        friend = {"friend": friends[person]} if person in friends else {}
        solutions.append({"person": person, "name": name, "half": f'"0.5"^^<{XSD}decimal>', **friend})
    return {"answer": "solutions"}, rows(["person", "name", "friend", "half"], solutions)


def updating(request):
    if "CREATE" in text(request["update"]):
        return {"answer": "failure", "reason": "the graph is there already"}, []
    out = [" ".join(fact) for fact in graph(request, None)]
    friends = [" ".join((*fact, "<urn:example:friends>")) for fact in graph(request, "urn:example:friends")]
    out += [line.replace("_:", "_:friend-") for line in friends]
    out.append("<urn:example:Tom> <urn:example:knows> <urn:example:Tim> <urn:example:friends>")
    return {"answer": "facts", "contradiction": False}, out


def result_writing(request):
    names = [(s, json.loads(o)) for s, p, o in graph(request, None) if p == NAME]
    if request["write_as"] == "text/csv":
        lines = ["person,name", *(f"{person.strip('<>')},{name}" for person, name in names)]
        return {"answer": "result"}, "\r\n".join(lines) + "\r\n"
    if request["write_as"] != "application/sparql-results+json":
        return {"answer": "unsupported", "reason": "only CSV and JSON"}, None

    def node(person):
        return {"type": "bnode", "value": person[2:]} if person[0] == "_" else {"type": "uri", "value": person[1:-1]}
    bindings = [{"person": node(person), "name": {"type": "literal", "value": name}} for person, name in names]
    return {"answer": "result"}, json.dumps({"head": {"vars": ["person", "name"]}, "results": {"bindings": bindings}})


def answer(request):
    assert OWN_FIELDS[request["task"]] <= request.keys(), "a field is missing"
    ask = {"querying": querying, "updating": updating, "result-writing": result_writing}[request["task"]]
    reply, out = ask(request)
    if isinstance(out, list):
        out = "".join(f"{line} .\n" for line in out)
    if out is not None:
        with open(request["facts"], "w", encoding="utf-8", newline="") as file:
            file.write(out)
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
