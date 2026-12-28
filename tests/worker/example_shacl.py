"""A tiny engine for the results of the example suite, on graphs of RDFLib."""
from __future__ import annotations

from collections.abc import Iterable, Mapping

from rdflib import RDF, SH, BNode, Graph, Literal, Namespace, URIRef
from rdflib.term import Node

from conformance_core import DerivationQuestion, EvaluationQuestion, ValidationQuestion
from conformance_core.shacl import ShaclWorker

EX = Namespace("urn:example:")


class BadShapes(Exception):
    """The shapes, the rules or the expression can't be used."""


class ExampleShacl(ShaclWorker):
    """The base class reads and writes, so only the engine is left."""

    product = "example-shacl"
    version = "1.0.0"
    failures = (BadShapes,)

    def validate(
        self, data: Graph, shapes: Graph, question: ValidationQuestion
    ) -> Graph | Exception:
        if any(not isinstance(count.toPython(), int)
               for count in shapes.objects(None, SH.minCount) if isinstance(count, Literal)):
            return BadShapes("sh:minCount is no number")
        report, node = Graph(), BNode()
        shape = next(shapes.subjects(SH.path, EX.name))
        nameless = [person for person in data.subjects(RDF.type, EX.Person)
                    if (person, EX.name, None) not in data]
        report.add((node, RDF.type, SH.ValidationReport))
        report.add((node, SH.conforms, Literal(not nameless)))
        for person in nameless:
            result = BNode()
            report.add((node, SH.result, result))
            for word, value in ((SH.focusNode, person), (SH.resultPath, EX.name),
                                (SH.resultSeverity, SH.Violation), (SH.sourceShape, shape),
                                (SH.sourceConstraintComponent, SH.MinCountConstraintComponent)):
                report.add((result, word, value))
        # A product may change its input. What goes back is what was read.
        data.remove((None, None, None))
        shapes.remove((None, None, None))
        return report

    def infer(self, data: Graph, rules: Graph, question: DerivationQuestion) -> Graph:
        if (None, SH.subject, None) not in rules:
            raise BadShapes("a rule has no subject")
        for person in list(data.subjects(RDF.type, EX.Person)):
            data.add((person, RDF.type, EX.Agent))
        return data

    def evaluate(
        self,
        data: Graph,
        expression: Node,
        focus: Node | None,
        scope: Mapping[str, Node],
        question: EvaluationQuestion,
    ) -> Iterable[Node]:
        if (expression, URIRef(f"{SH}unknown"), None) in data:
            raise BadShapes("unknown expression")
        assert scope == {"number": Literal("7")}
        assert isinstance(focus, URIRef)
        yield from sorted(data.objects(focus, EX.name))


if __name__ == "__main__":
    ExampleShacl.main()
