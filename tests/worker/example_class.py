"""The engine of `example_worker.py` again, now with the base class of the Python package."""
from conformance_core import Facts, MediaType, PremiseQuestion, ProfileToken, Worker


class Example(Worker):
    """The base class does the channel, so only the engine is left."""

    product = "example-class"
    version = "1.0.0"
    semantics = (ProfileToken("owl2-rdf-based-semantics"),)
    media_types = (MediaType("application/n-triples"),)

    def __init__(self) -> None:
        import example_worker

        print("this line is from the product and goes to stderr")
        self.engine = example_worker

    def closure(self, question: PremiseQuestion) -> Facts:
        """One method for three tasks: the runner finds the answer in the facts."""
        engine = self.engine
        facts = engine.closure(set().union(*(engine.read(d.path) for d in question.sources)))
        contradiction = any(
            (x, engine.TYPE, d) in facts
            for c, p, d in facts if p == engine.DISJOINT
            for x, q, c2 in facts if q == engine.TYPE and c2 == c
        )
        return Facts((f"{s} {p} {o} ." for s, p, o in sorted(facts)), contradiction)

    consistency = entailment = closure


if __name__ == "__main__":
    Example.main()
