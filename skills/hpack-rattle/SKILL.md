---
name: hpack-rattle
description: "Use hpack-rattle, proved HPACK header compression (RFC 7541) for Rattle. Use when Rattle code (.rt files) reads or writes HTTP/2 header blocks, when porting Rust code that uses the `hpack`, `fluke-hpack` or `loona-hpack` crate, or when a proof has to say what a header block stands for."
license: GPL-3.0-only
---

# hpack-rattle

The header compression of HTTP/2. The contracts are proved, so your own proofs can build on them.

## Set up

Rattle builds on x86-64 Linux only. On another system, work in a Linux machine that has a built checkout of
[Rattle](https://github.com/anthropics/rattle). This library is proved with Rattle's commit `3237c1496`.

1. Look for a checkout of `hpack-rattle`. If there is none, clone `https://github.com/jiayaoqijia/hpack-rattle.git`
   beside the project.
2. Add this to the project's `MODULE.bazel`, with the real paths. Every module has to use the same `rattle`.

   ```starlark
   bazel_dep(name = "rattle")
   local_path_override(module_name = "rattle", path = "../rattle/rattle")

   bazel_dep(name = "hpack_rattle")
   local_path_override(module_name = "hpack_rattle", path = "../hpack-rattle")
   ```

3. Add `"@hpack_rattle//hpack"` to the `deps` of the target in `BUILD.bazel`, beside `"@rattle//library/std"`.

[`example`](../../example) is a whole program with a contract and its proof. Copy from it, since every build of the
library checks it.

## Call it

```rattle
use hpack::decoder::DecoderError;
use hpack::{Decoder, Encoder};

let mut encoder = Encoder::new();                           // one for each connection and direction
let block = encoder.encode(&[(b":method", b"GET"), (b"x-request-id", b"7f3a")]);

let mut decoder = Decoder::new();
decoder.set_max_header_list_size(65536);
let headers = decoder.decode(block.as_slice());             // Ok, with a Vec of (Vec<u8>, Vec<u8>)
```

- **One `Encoder` and one `Decoder` for each connection and direction**, for its whole life. Each block changes the
  table that the next one needs, so decode every block, in order, also of requests that you refuse.
- **A block has to be complete.** Collect a HEADERS frame and its CONTINUATION frames first, and limit their size.
- **Set a limit** with `set_max_header_list_size`. One octet can stand for 4,096, and a new decoder allows 16 MiB.
- **After `HeaderListTooLarge` the connection can go on.** After any other error it has to end, with
  `COMPRESSION_ERROR` in HTTP/2.
- **`SETTINGS_HEADER_TABLE_SIZE`**: when the other side has acknowledged your value, call the decoder's
  `set_max_allowed_table_size`. When you get the other side's value, call the encoder's `set_max_table_size` with it or
  with less. The next block says so by itself, unlike in the Rust crate.
- **The Huffman code** is off in a new encoder, as in the Rust crate. `encoder.set_huffman(true)` turns it on.
- **There is nothing for literals that are never indexed**, so don't use the library in a proxy that has to keep them.

## Prove with it

`Rattle.hpack.specs` has the definitions, on lists of octets. A header is a pair of such lists:

| Word | Meaning |
|:--|:--|
| `decode limit context octets` | `Some (headers, context)`: the header list of a block, and the table for the next one, or `None` |
| `Context` | `max` and `table`, the newest entry first |
| `Decoding`, `Encoding` | What a contract sees of a `Decoder` (`context`, `limit`, `max_list`) and an `Encoder` (`context`, `pending`, `huffman`) |
| `Follows encoder context` | A decoder with this context has read all blocks of the encoder |
| `plain headers` | The header list of a slice of references |
| `AllShort headers` | Names and values have at most 268,435,455 octets |
| `table_size headers` | The size of a table or a list: 32 for each header, and the lengths |

| After | The fact is |
|:--|:--|
| `decoder.decode(block)` | `known.decode.ensures.decodes headers is : (decode limit context block.now ≡ Some (headers, new context)) × (table_size headers ≤ max_list)`, for `is : result ≡ Ok headers` |
| | `known.decode.ensures.refuses e is`, for `is : result ≡ Err e`: either `decode … ≡ None`, or the list is larger than `max_list` and `e` is `HeaderListTooLarge` |
| | `known.decode.ensures.keeps` and `.bounded`: the limits stay, and the table is within them |
| `encoder.encode(headers)` | `known.encode.ensures.reads_back limit context follows fits short : decode limit context result ≡ Some (plain headers.now, new context)` |
| | `known.encode.ensures.keeps`: nothing is pending, so `Follows` holds again for that context |
| `encoder.set_max_table_size(size)` | `known.set_max_table_size.ensures.follows`: a decoder that followed still does |

[`example/src/main.rt`](../../example/src/main.rt) puts the two together: what `send` encodes arrives, and the decoder
follows again. The default tactic finds that proof by itself.

`Rattle.hpack.specs.Lemmas` has laws, among them `Writing.integer_read`, `Huffman.huffman_reads`,
`Huffman.huffman_only`, `Eviction.evicted_fits` and `Eviction.evicted_longest`.

The definitions are `unfoldable`. A proof that has to look inside needs a line such as `unfolding block representation`
under its signature, and most don't.

## Check your work

- `bazel run //PACKAGE:NAME.dev` lists open goals in seconds to minutes, but gives no verdict. Only `bazel build` with
  exit status 0 does.
- The first build also checks Rattle's standard library, which takes about half an hour on 8 cores.
- If a goal stays open, strengthen an invariant or add a lemma. Don't weaken a contract, and don't use `unproved`,
  `proved = False` or an axiom, because then the proof says nothing.
- Rattle's own `rattle` and `antt` skills explain contracts, invariants and tactics.

## License

The library is under GPL-3.0. Tell the user if their project isn't under a compatible license, because a program that
contains the library can then not be distributed.
