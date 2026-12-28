"""A worker that never looks at a question. Its argument is the answer that it always gives."""

import json
import sys

HELLO = {
    "protocol": 1, "product": "always", "version": "1",
    "tasks": [
        "consistency", "entailment", "closure", "reading", "writing", "sameness", "membership",
        "validation", "derivation", "evaluation",
    ],
    "semantics": [], "media_types": ["text/turtle", "application/rdf+xml", "application/n-triples"],
}
MORE = {
    "facts": {"contradiction": False}, "different": {"reason": "always"}, "failure": {"reason": "always"},
}


def main():
    name = sys.argv[1]
    print(json.dumps(HELLO), flush=True)
    for line in sys.stdin:
        request = json.loads(line)
        if name in ("facts", "report", "nodes"):
            with open(request["facts"], "w", encoding="utf-8"):
                pass
        answer = {"id": request["id"], "answer": name, **MORE.get(name, {})}
        print(json.dumps(answer), flush=True)


if __name__ == "__main__":
    main()
