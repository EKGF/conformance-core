# conformance-core

**Test a Python product with the conformance suites for graph standards, such as RDF, OWL, SHACL and SPARQL.**

A suite has small documents with questions. You write one class that passes the questions on to your product. The package asks,
judges the answers, and shows each question as a test in pytest.

- **One judge.** The command `conformance`, written in Rust, judges every answer. Products in Rust get the same judge.
- **Your product runs as a process of its own.** A crash or an endless loop is one failed check, and the run goes on.
- **No other packages.** It needs only Python 3.11 or newer. The plug-in needs pytest, and the classes for SHACL and SPARQL need the
  RDFLib that your product brings.

```sh
pip install "conformance-core[pytest]"
```

The package has no suites of its own. [Test a Python product](https://ekgf.org/conformance-core/python/) shows how to write the class, where
to get a suite, and how to run it.

## Licence

- **The code:** [MIT](https://github.com/EKGF/conformance-core/blob/main/LICENSE).
- **The texts: this page and the pages of the website:** [CC BY-SA 4.0](https://github.com/EKGF/conformance-core/blob/main/LICENSE-CC-BY-SA-4.0.txt). The examples of code in them are MIT too, so
  you can copy them into your product.
