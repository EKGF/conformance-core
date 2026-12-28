"""A small rules engine as a process, written with the standard library only.

It shows how a worker looks: `docs/process-protocol.md` has the rules. The
engine knows two rules about rdfs:subClassOf and one about owl:disjointWith.
"""
import json
import os
import sys

SUB = "<http://www.w3.org/2000/01/rdf-schema#subClassOf>"
TYPE = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>"
DISJOINT = "<urn:example:disjointWith>"

HELLO = {
    "protocol": 1,
    "product": "example-worker",
    "version": "1.0.0",
    "tasks": ["consistency", "entailment", "closure"],
    "semantics": ["owl2-rdf-based-semantics"],
    "media_types": ["application/n-triples"],
}


def open_channel():
    """Take stdout for the protocol, and send all other output to stderr."""
    channel = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
    os.dup2(2, 1)
    return channel


def read(path):
    with open(path, encoding="utf-8") as lines:
        return {tuple(line.rstrip(" .\n").split(" ", 2)) for line in lines if line.strip()}


def closure(facts):
    """Apply the rules until nothing new comes."""
    while True:
        new = {(s, p, d) for s, p, c in facts if p in (TYPE, SUB)
               for c2, q, d in facts if q == SUB and c == c2} - facts
        if not new:
            return facts
        facts |= new


def answer(request):
    documents = [request["premise"]] + [item["document"] for item in request["imports"]]
    # Labels of blank nodes in two documents would clash; the examples have none.
    facts = closure(set().union(*(read(document["path"]) for document in documents)))
    contradiction = any((x, TYPE, d) in facts for c, p, d in facts if p == DISJOINT
                        for x, q, c2 in facts if q == TYPE and c2 == c)
    with open(request["facts"], "w", encoding="utf-8", newline="\n") as out:
        out.writelines(f"{s} {p} {o} .\n" for s, p, o in sorted(facts))
    return {"id": request["id"], "answer": "facts", "contradiction": contradiction}


def main():
    channel = open_channel()
    print("this line is from the product and goes to stderr")
    print(json.dumps(HELLO), file=channel, flush=True)
    for line in sys.stdin:
        request = json.loads(line)
        try:
            reply = answer(request)
        except Exception as error:  # A worker answers, whatever the product does.
            reply = {"id": request["id"], "answer": "error", "error": "internal", "reason": repr(error)}
        print(json.dumps(reply), file=channel, flush=True)


if __name__ == "__main__":
    main()
