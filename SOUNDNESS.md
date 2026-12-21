# What the proofs show

Rattle checks a proof about each program that it builds. This page says what the proofs here claim, what they rest on
and what they leave open. Rattle's own [threat
model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
has the details.

## What is proved

**The decoder computes the function that RFC 7541 defines.** It gives `Ok` only with the header list that the function
gives, and an error only if the function has no value or if the list is larger than the limit that was set. In both
cases where the block is valid, the table is the one that the function gives. The contracts are in
[`hpack/src/decoder.rt`](hpack/src/decoder.rt), and the function is `decode` in
[`hpack/specs/Rfc7541.antt`](hpack/specs/Rfc7541.antt).

**The dynamic table stays within its limits.** Its entries fit in its maximum size, and that is at most what
`set_max_allowed_table_size` last allowed, or 4,096. This holds after every call, also after one that gave an error.

**The decoder reads back what the encoder writes.** The contract of `Encoder::encode` speaks of every decoder that
follows the encoder, which means that it has read all blocks so far, and whose limit is at least the encoder's table
size. It gives the same header list, and follows the encoder again. The condition is that each name and value has at
most 268,435,455 octets, since a longer one would need an integer that decoders may refuse.

**Integers and the Huffman code are exact.** Decoding gives back what was encoded. Integers above the limit, any other
padding than up to seven ones, and the code for the end of the string are refused.

**They never panic, and always end.**

**Every program that Bazel builds here has no undefined behaviour, whatever its input.** Those are the ones in
`example`, `tests/vector_test` and `bench`. None reads or writes out of bounds, or uses freed or uninitialised memory.

- The proof covers a program with every crate below it, and with Rattle's standard library.
- It reaches down to the x86-64 executable.
- No crate here has `unsafe` code, calls foreign code, sets `proved = False`, lists modules as `unproved` or adds an
  axiom.

A program of yours that uses the library needs its own build, and gets its own proof.

## What is not proved

| Question | What there is instead |
|:--|:--|
| Is it fast? | [Benchmarks](README.md#benchmarks), and nothing is proved |
| Are the encoder's octets, and so their number, those of the Rust crate? | They are in every test. The contracts say only that they can be read back |
| Does the encoder use the Huffman code only where that is shorter? | The code compares the lengths. No contract says so |
| Is it the right kind of error? | The tests compare it with that of the Rust crate. The contracts say only when there is one, and give the kind only for `HeaderListTooLarge` |
| Is an error's message right? | The tests compare it too. It has no contract |
| What does the table have after an error other than `HeaderListTooLarge`? | Nothing is said, except that it is within its limits. The connection has to end |
| Does the time depend on the data? | Yes, and so does the size of a block. Section 7.1 of the RFC says what an attacker can learn from that |
| Can a program run out of memory or stack? | The limits for the table and for the header list bound what one decoder keeps. If memory runs out anyway, that ends the program, and the theorem allows it |

## What the proofs rest on

- **The definition.** It is 177 lines, and 108 more for the RFC's two tables.
  [`hpack/proofs/Examples.antt`](hpack/proofs/Examples.antt) has all examples of the RFC's appendix C, which the proof
  checker computes from it. The limit of five octets for an integer is this library's choice, as in the Rust crate. The
  RFC asks for a limit and leaves its value open.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs. It is new.
- **Rattle's front end**, which turns the source into the form that the proofs are about. It isn't proved correct, and
  is known to compile some programs wrongly. Such a program still gets its proof, but of something other than what the
  source says. The tests run a program that was proved, so they would show a wrong result.
- **The definitions**: what that form means, the logic, and the contracts of the standard library.
- **The machine model**: an x86-64-v3 processor and Linux, as Rattle describes them.
- **The build**: Rattle's own executable, Bazel and its caches.

## Known problems

- Rattle is a research preview. Its authors list known holes, such as stale proof caches, and expect more.
- The proofs were checked with commit `3237c1496` of Rattle only, and on one kind of machine.
- The last check used Bazel's disk cache from earlier builds.

## Check it yourself

The [quickstart](README.md#quickstart) has the steps. Trust Bazel's exit status: `bazel build //...` ends with 0 only
if every proof was accepted. If any axiom was used, Rattle prints it and lists it in `NAME.verdict.axioms`. There
should be none.
