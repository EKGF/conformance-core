"""A worker that goes wrong in the way of its first argument.

It behaves at every question except those about a document with "disjointWith".
So the tests see whether the run goes on after the trouble. The second
argument is a file where it writes the ids of its processes.
"""
import json
import os
import subprocess
import sys
import time

HELLO = {
    "protocol": 1, "product": "trouble", "version": "1", "tasks": ["consistency", "entailment"],
    "semantics": [], "media_types": ["application/n-triples"],
}


def write(text):
    sys.stdout.write(text)
    sys.stdout.flush()


def hello(way):
    if way == "other-protocol":
        write('{"protocol": 9, "something": "new"}\n')
    elif way == "bad-hello":
        write("Welcome!\n")
    elif way == "silent":
        time.sleep(600)
    elif way == "no-start":
        sys.exit("no license")
    else:
        write(json.dumps(HELLO) + "\n")


def trouble(way, request, log):
    reply = {"id": request["id"], "answer": "none-found"}
    if way == "wrong-json":
        write("{nonsense\n")
    elif way == "stdout":
        write("Loading rules...\n" + json.dumps(reply) + "\n")
    elif way == "wrong-id":
        write(json.dumps(reply | {"id": 999}) + "\n")
    elif way == "unknown-field":
        write(json.dumps(reply | {"mood": "good"}) + "\n")
    elif way == "unknown-answer":
        write(json.dumps(reply | {"answer": "perhaps"}) + "\n")
    elif way == "missing-field":
        write(json.dumps(reply | {"answer": "facts"}) + "\n")
    elif way == "two-answers":
        write(json.dumps(reply) + "\n" + json.dumps(reply) + "\n")
    elif way == "late-line":
        write(json.dumps(reply) + "\n")
        time.sleep(0.1)
        write("one more thing\n")
    elif way == "crash":
        sys.stderr.write("the engine is broken\n")
        sys.stderr.flush()
        os.kill(os.getpid(), 9)
    elif way == "exit":
        sys.exit(3)
    elif way == "hang":
        child = subprocess.Popen([sys.executable, "-I", "-c", "import time; time.sleep(600)"])
        with open(log, "a", encoding="utf-8") as out:
            out.write(f"{os.getpid()}\n{child.pid}\n")
        time.sleep(600)
    elif way == "long-line":
        while True:
            write("x" * 65536)
    elif way == "loud":
        for _ in range(100):
            sys.stderr.write("noise " * 20000)
        write(json.dumps(reply) + "\n")
    elif way == "no-facts":
        write(json.dumps(reply | {"answer": "facts", "contradiction": False}) + "\n")
    elif way == "bad-facts":
        with open(request["facts"], "w", encoding="utf-8") as out:
            out.write("these are no facts\n")
        write(json.dumps(reply | {"answer": "facts", "contradiction": False}) + "\n")
    elif way == "too-many-facts":
        with open(request["facts"], "w", encoding="utf-8") as out:
            while True:
                out.write("<urn:a> <urn:b> <urn:c> .\n" * 1000)
    elif way == "error":
        write(json.dumps({"id": request["id"], "answer": "error", "error": "limit", "reason": "full"}) + "\n")
    else:
        sys.exit(f"unknown way {way}")


def main():
    way, log = sys.argv[1], sys.argv[2]
    hello(way)
    for line in sys.stdin:
        request = json.loads(line)
        with open(request["premise"]["path"], encoding="utf-8") as premise:
            asked_for_trouble = "disjointWith" in premise.read()
        if asked_for_trouble:
            trouble(way, request, log)
        else:
            nothing = {"consistency": "none-found", "entailment": "not-derived"}[request["task"]]
            write(json.dumps({"id": request["id"], "answer": nothing}) + "\n")


if __name__ == "__main__":
    main()
