# Third-party sources

What is new here is under the [GNU General Public License, version 3](LICENSE). This page lists what comes from
elsewhere, and whose terms still hold for it.

## The Rust crate `loona-hpack`

Copyright 2015 Marko Lalic, under the [MIT license](licenses/loona-hpack/LICENSE).

| Files | Follow |
|:--|:--|
| `hpack/src/decoder.rt` | `src/decoder.rs` of version 0.4.3: the interface, the kinds of errors and their text, and the order in which errors are looked for |
| `hpack/src/encoder.rt` | `src/encoder.rs`: the interface, and which representation a header field gets, so that the octets are the same |
| `hpack/src/huffman.rt` | `src/huffman.rs`: the interface and the kinds of errors. The way to decode is another one |
| `hpack/src/table.rt` | `src/lib.rs`: which entry is found for a header field |

`tests/oracle` and `bench/rust` depend on the crate, and `cargo` downloads it. No copy of it is in this repository.

## RFC 7541

`hpack/specs/Tables.antt` and `hpack/src/tables.rt` have the static table and the Huffman code of appendices A and B of
[RFC 7541](https://www.rfc-editor.org/rfc/rfc7541), copyright 2015 IETF Trust and the persons identified as the document
authors. `tests/appendix_c.txt` and `hpack/proofs/Examples.antt` have the octets, header lists and tables of the
examples in appendix C. The definition in `hpack/specs/Rfc7541.antt` copies no text from there.

## hpack-test-case

The [quickstart](README.md#quickstart) downloads the collection
[hpack-test-case](https://github.com/http2jp/hpack-test-case), copyright 2013 HTTP/2 Japan Community, which is under the
MIT license. No copy of it is in this repository.

## Needed to build

[Rattle](https://github.com/anthropics/rattle) and its standard library are under the Apache License 2.0. They aren't
part of this repository, but a program that you build contains parts of them.
