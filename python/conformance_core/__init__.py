"""Test a product written in Python with the conformance suites for graph standards.

Write one class that extends `Worker`, with a method for each task that the product can do.
The command `conformance` or the pytest plug-in then asks the questions and judges the answers.
"""
from .answers import Answer, AnyAnswer, Different, ErrorKind, Facts, ProductError, Unsupported
from .questions import (
    ClosureQuestion,
    ConsistencyQuestion,
    Document,
    EntailmentQuestion,
    Import,
    Iri,
    MediaType,
    MembershipQuestion,
    PremiseQuestion,
    ProfileToken,
    Question,
    ReadingQuestion,
    SamenessQuestion,
    WritingQuestion,
)
from .worker import Worker

__all__ = [
    "Answer",
    "AnyAnswer",
    "ClosureQuestion",
    "ConsistencyQuestion",
    "Different",
    "Document",
    "EntailmentQuestion",
    "ErrorKind",
    "Facts",
    "Import",
    "Iri",
    "MediaType",
    "MembershipQuestion",
    "PremiseQuestion",
    "ProductError",
    "ProfileToken",
    "Question",
    "ReadingQuestion",
    "SamenessQuestion",
    "Unsupported",
    "Worker",
    "WritingQuestion",
]
