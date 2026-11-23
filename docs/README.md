# Probl documentation

Start with the [repository README](../README.md) to install and run Probl, or the [language overview](language-overview.md) for a guided tour. The [reference semantics](semantics.md) is authoritative when descriptions disagree.

## Using Probl

| Document | Read it for |
|---|---|
| [Language overview](language-overview.md) | Syntax, distributions, evidence, reports, built-ins and links to every example |
| [Reference semantics](semantics.md) | Types, identity, inference, approximation and resource contracts |
| [Reading data](data-input.md) | Typed CSV, JSON and line input; schemas, limits and host authority |
| [Rust library](library.md) | Compile/load/run, structured results, uncertainty and embedding |
| [Model tests](model-tests.md) | Isolated `test` blocks, boolean expectations, CLI discovery and structured results |
| [Inference](inference.md) | Supported conjugate updates, likelihood-weighting limitations and deferred methods |
| [Use cases and gaps](use-cases.md) | Decisions, queues, predictive checks, monitoring and correlated risks |

The [examples directory](../examples) contains runnable models with expected output. The roadmap example is illustrative, and the BB84 example is a classical probability model of a specified attack, not a quantum-amplitude engine.

## Working on Probl

- [Contributing](../CONTRIBUTING.md): bug reports, checks before a pull request, where tests go and commit messages.
- [Architecture and priorities](architecture.md): crate responsibilities, execution model, host boundaries and next work.
- [Agenda](agenda.md): the planned work in order, and what's been decided against.
- [Testing](testing.md): commands, regression contracts, independent checks and remaining coverage gaps.
- [Playground](playground.md): local development, browser tests and deployment.
- [Shared syntax highlighting](design/syntax-highlighting.md): shared Tree-sitter grammar, native editor integrations, validation and release gates.
- [Benchmarks](benchmarks.md): dated measurements and the optimizations they motivated; these are not current performance guarantees.
- [Package publication](library.md#packaging-and-publication): the published crates, internal version pins and how to release.

## Research and historical rationale

- [Extending enumeration](design/enumeration-support.md): what enumeration computes beyond explicit worlds and how, what's left with first estimates, and how each phase was checked.
- [Imports and model tests](design/imports-and-tests.md): static reusable definitions, acyclic dependencies, modules whose models run once in the program's worlds, isolated `.test.probl` files and explicit assertions over weighted populations.
- [Error handling](design/error-handling.md): a near-term proposal for specific local catches and total/partial failure modes (partial by default when sampling), with explicit failure accounting and partial-result reporting.
- [Static checking and explanations](design/static-checking.md): a proposal for errors before running, only for definite mistakes: kinds of values first, then types and effects; explanations for the world limit and lost conjugate updates; with a survey of which runtime errors are decidable.
- [Type annotations and unions](design/annotations-and-unions.md): a proposal for annotations that give a value its declared type, converting only between close numeric types; collection literals that take their kind from the declaration; and union types written `A or B`.
- [Literals](design/literals.md): implemented date and datetime literals in single quotes, explicit runtime parsing, nanosecond precision and UTC offset normalization.
- [Collection values](design/collection-values.md): how lists, maps and bags are stored, copied, compared and sorted, with measurements; proposes changing them in place instead of copying them on every `push` or `insert`.
- [Portals and external effects](design/portals-and-effects.md): a deferred proposal for an implicit prologue, read-only joint population views and midway host interaction; better reporting comes first.
- [Symbolic inference](design/symbolic-inference.md): assessment of the Dice paper and an evaluation plan; stage 1 is built as an experimental backend, off by default.
- [Estimates](design/estimates.md): `estimate90(lo, hi)` and `estimate(lo, hi, level)` instead of `a to b`, so an estimate can't be read as a range, with its level shown where it's written.
- [Complex values and quantum simulation](design/quantum-and-complex.md): the implemented scalar foundation and an unimplemented quantum-engine proposal.
- [Original project audit](design/project-audit.md): historical findings against a specific revision, with a [resolution map](architecture.md#original-audit-resolution-map). It is not a list of current vulnerabilities.

Superseded proposal reviews and the pre-redesign operator survey were removed during curation. Their settled contracts are in the reference and regression suites; their historical text remains in Git. Outstanding design questions are consolidated in the architecture, use-case and inference documents.
