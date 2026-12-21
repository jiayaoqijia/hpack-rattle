<p align="center">
  <img src="docs/logo.svg" width="112" alt="" />
</p>

<h1 align="center">hpack-rattle</h1>

<p align="center">
  <strong>HTTP/2 header compression, proved correct</strong>
  <br />
  The Rust crate <a href="https://github.com/bearcove/loona"><code>loona-hpack</code></a>, rewritten in <a
  href="https://github.com/anthropics/rattle">Rattle</a>
</p>

<p align="center">
  <a href="#formal-verification"><img src="https://img.shields.io/badge/proofs-machine--checked-brightgreen" alt="proofs: machine-checked" /></a>
  <img src="https://img.shields.io/badge/unsafe-none-brightgreen" alt="unsafe: none" />
  <img src="https://img.shields.io/badge/axioms-none-brightgreen" alt="axioms: none" />
  <a href="#tests"><img src="https://img.shields.io/badge/tested%20against%20loona--hpack%200.4.3-360%2C039%20cases-blue" alt="tested against loona-hpack 0.4.3: 360,039 cases" /></a>
  <a href="#security"><img src="https://img.shields.io/badge/status-research%2C%20unaudited-orange" alt="status: research, unaudited" /></a>
</p>

<p align="center">
  <a href="https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56"><img src="https://img.shields.io/badge/Rattle-3237c1496-blue?logo=anthropic&amp;logoColor=white" alt="Rattle: 3237c1496" /></a>
  <a href="https://github.com/bearcove/loona"><img src="https://img.shields.io/badge/port%20of-loona--hpack-dea584?logo=rust&amp;logoColor=white" alt="port of: loona-hpack" /></a>
  <img src="https://img.shields.io/badge/platform-x86--64%20Linux-555555?logo=linux&amp;logoColor=white" alt="platform: x86-64 Linux" />
  <a href="#use-it-with-an-ai-model"><img src="https://img.shields.io/badge/AI%20skill-included-d97757?logo=claude&amp;logoColor=white" alt="AI skill: included" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-a42e2b?logo=gnu&amp;logoColor=white" alt="license: GPL-3.0" /></a>
</p>

<p align="center">
  <a href="#quickstart">Quickstart</a> &middot;
  <a href="#formal-verification">Formal verification</a> &middot;
  <a href="#what-it-took">What it took</a> &middot;
  <a href="#design">Design</a> &middot;
  <a href="#api">API</a> &middot;
  <a href="#tests">Tests</a> &middot;
  <a href="#benchmarks">Benchmarks</a> &middot;
  <a href="#use-it-with-an-ai-model">AI skill</a> &middot;
  <a href="#faq">FAQ</a>
</p>

---

> [!WARNING]
> **This is a research project, and it isn't ready for production.** Rattle is itself a research preview, and
> nobody has audited this code for security. The interface may change without notice.

> [!IMPORTANT]
> **Tested, but not proved:** which error a damaged block gives, and which representation the encoder chooses, so that
> its octets are those of the Rust crate. It is proved that there is an error, and when, and that the decoder reads the
> octets back.
> **Missing:** this is HPACK alone. [There are no](#what-is-missing) HTTP/2 frames or streams, no QPACK (the header
> compression of HTTP/3), and no literals that are never indexed: the decoder reads them, but doesn't tell them apart.

[HPACK](https://www.rfc-editor.org/rfc/rfc7541) is how HTTP/2 writes header fields. Both ends keep a table of recent
ones, and an index into it stands for a whole field. So a server decodes what strangers send it, and each block changes
the table that the next one is read with. Here it is proved that the decoder gives exactly the header list and the
table that RFC 7541 defines, that it refuses exactly what the RFC gives no meaning, and that it reads back whatever the
encoder writes.

```rust
use hpack::decoder::DecoderError;
use hpack::{Decoder, Encoder};

let mut encoder = Encoder::new();
let mut decoder = Decoder::new();
let request: [(&[u8], &[u8]); 3] = [(b":method", b"GET"), (b":path", b"/"), (b"x-request-id", b"7f3a")];

// The first block spells out the new name. The second one is three indices.
let first = encoder.encode(&request);
let second = encoder.encode(&request);
assert!(first.len() == 21 && second.as_slice() == [0x82, 0x84, 0xbe]);

let headers = decoder.decode(first.as_slice()).unwrap();
assert!(headers.len() == 3 && headers[2].1.as_slice() == b"7f3a");
assert!(decoder.decode(second.as_slice()).unwrap() == headers);

// The index 63 stands for nothing: the table has one entry.
assert!(decoder.decode(&[0xbf]) == Err(DecoderError::HeaderIndexOutOfBounds));
```

| Claim | Basis |
|:--|:--|
| The decoder gives the header list and the table that RFC 7541 defines, and an error exactly where that has no value or the list is larger than its limit | **Proved**, for every input |
| The dynamic table never exceeds its maximum size, and that never exceeds the limit of the protocol | **Proved**, for every input |
| A decoder that has read all blocks of an encoder so far reads the next one as the same header list | **Proved**, for names and values of up to 268,435,455 octets |
| It gives the results of the Rust crate, except [where that departs from the RFC](#differences-from-the-crate), and those of the RFC's examples, in 360,039 cases | **Tested** |
| This port takes about half as long as the crate to decode, and 1.4 times as long to encode | **Measured**, on one machine |

**Related work.** These have HPACK in Rattle too:

- [benelog/keratine](https://github.com/benelog/keratine/tree/6ace08d324d02dc644394bfe65d4f0fe0aeb84fc/kera-hpack), a
  web framework, has a decoder and an encoder. It proves that its decoder never panics and always ends, that it reads
  integers and strings as defined, and that a header list stays below its limit. Its encoder has no contracts.
- [PraxisGrove/rattle-http2](https://github.com/PraxisGrove/rattle-http2/tree/2b7160262cd498d49a5b965d33944448ddf27463)
  has HPACK together with HTTP/2's frames and flow control. It is built with `proved = False`.
- [mikolalysenko/ratgnix](https://github.com/mikolalysenko/ratgnix/blob/174e10f0c1b44198c7ccabfff7a44dff4fb0f53b/crates/h2/src/hpack.rt),
  a server, has a decoder in Rattle's Rust dialect, without contracts.
- [hatoo/rthb](https://github.com/hatoo/rthb/blob/f1eab9a5f6c36397ab011905a875196609ddc1da/src/hpack.rt), a load
  generator, writes the header block of its requests and reads the status of a response, with proofs about the latter.

This one has contracts for what a whole block stands for, for the table after it, and for the way back.

## Features

- **Proved from the RFC's definition**, for blocks of every length and any number of them on a connection.
- **Safe on hostile input**: a wrong index, length, padding or table size gives an error.
- **A limit for the header list**, since a small block can stand for a large one. It is 16 MiB unless you change it.
- **Compression that can be undone**, with a table that both ends change in the same way, also when its size changes.
- **The Huffman code** in both directions. The Rust crate's encoder doesn't write it.
- **The Rust crate's interface and errors**, and the same octets in every test.

## Quickstart

You need x86-64 Linux with AVX2, gcc, Python 3 and [Bazelisk](https://bazel.build/install/bazelisk), installed as
`bazel`. Rattle has no package manager and no binary release, so build its compiler from source first. That takes four
to six hours, needs [rustup](https://rustup.rs) and 32 GiB of memory, and has to be done once. Rattle's
[README](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source)
says more.

```bash
# Rattle, at the commit that this repository is proved with
git clone https://github.com/anthropics/rattle.git
git -C rattle checkout 3237c1496
(cd rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd rattle/rattle && ./bootstrap.sh)
```

Then get this repository beside it, check every proof, and run the tests:

```bash
git clone https://github.com/jiayaoqijia/hpack-rattle.git
cd hpack-rattle
bazel build //...
bazel run //example

# Write the test cases with the Rust crate. This needs only Rust, and downloads the hpack-test-case collection.
mkdir -p tests/vectors
git clone https://github.com/http2jp/hpack-test-case.git tests/vectors/hpack-test-case
git -C tests/vectors/hpack-test-case checkout 8a1406e7d14bfcb6c046021f13cc15cfb162726d
(cd tests/oracle && cargo run --release -- write ../vectors/hpack.txt ../vectors/hpack-test-case)

# Replay them with the proved program, and read with the Rust crate what that has written
bazel run //tests/vector_test -- $PWD/tests/appendix_c.txt $PWD/tests/vectors/hpack.txt --out $PWD/tests/vectors/back.txt
(cd tests/oracle && cargo run --release -- check ../vectors/back.txt)
```

The first build also checks the proofs of Rattle's standard library, which took about half an hour on 8 cores. This
library's own proofs take about a minute more.

### In your own project

Add both modules to your `MODULE.bazel`, with the paths of your checkouts:

```starlark
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = "../rattle/rattle")

bazel_dep(name = "hpack_rattle")
local_path_override(module_name = "hpack_rattle", path = "../hpack-rattle")
```

and depend on the library in your `BUILD.bazel`:

```starlark
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "app",
    deps = [
        "@rattle//library/std",
        "@hpack_rattle//hpack",
    ],
)
```

## Formal verification

`bazel build` checks the proof of every contract, and makes no executable if one fails. The contracts rest on a
definition in [`hpack/specs/Rfc7541.antt`](hpack/specs/Rfc7541.antt), which follows the RFC section by section and
knows nothing of the code. Octets are lists of numbers there. This is its core, where `limit` is the largest table size
that the protocol allows:

```
-- 4.3: what is left of a table, the newest entry first, after entries were evicted from its end until its size is at
-- most `max`. Those that stay are the newest ones that fit together.
evicted _ [] = []
evicted max (header ∷ rest) =
    cond (leb (entry_size header) max) (header ∷ evicted (max - entry_size header) rest) []

-- One representation, by the first bits of its first octet
representation _ _ _ [] = None
representation limit at_start context (first ∷ rest) =
    cond (leb 128 first) (indexed context (first ∷ rest))
    (cond (leb 64 first) (literal 6 true context (first ∷ rest))
    (cond (leb 32 first) (cond at_start (size_update limit context (first ∷ rest)) None)
    (literal 4 false context (first ∷ rest))))

-- 3.2: all representations of a block, one after another. `headers` are the fields so far.
block _ _ context [] headers = Some (headers, context)
block zero _ _ (_ ∷ _) _ = None
block (suc most) limit context (first ∷ rest) headers =
    elim (representation limit (is_nil headers) context (first ∷ rest)) [
      None ↦ None
    | Some it ↦ block most limit it.1 it.2 (headers ++ it.0)
    ]

decode limit context octets = block (length octets) limit context octets []
```

```mermaid
flowchart LR
    src["<b>hpack/src</b><br/>code with contracts"] --> rattle["<b>rattle</b><br/>the compiler"]
    specs["<b>hpack/specs</b><br/>what a header block stands for"] --> rattle
    rattle --> goals["proof goals"]
    goals --> antt{"<b>AnTT</b><br/>the proof checker"}
    proofs["<b>hpack/proofs</b><br/>answers to the goals"] --> antt
    antt -- "each goal is proved" --> exe["x86-64 executable"]
    antt -- "a goal is open" --> stop["no executable"]
    classDef good fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef bad fill:#ffe3e3,stroke:#c92a2a,color:#1b1b1b
    class exe good
    class stop bad
```

### What is proved

| Function | Promise |
|:--|:--|
| `Decoder::decode` | `Ok` only with the header list that `decode` defines, and only if its size is within the limit. An error only if the block stands for nothing, or if its list is too large, which is then `HeaderListTooLarge`. After both `Ok` and `HeaderListTooLarge`, the table is the one that the definition gives |
| | After every call, the table's entries fit in its maximum size, and that is at most the limit |
| `Decoder::set_max_table_size`, `set_max_allowed_table_size` | The new sizes, and which entries stay |
| `Encoder::encode` | A decoder that has read all blocks so far, and allows the encoder's table size, reads this one as the given header list. Then it has the encoder's table. This holds with the Huffman code and without, and also after the size has changed, any number of times |
| `encode_integer_into`, `encode_integer` | The octets of section 5.1 |
| `HuffmanDecoder::decode` | `Ok` only with the text that these octets stand for, and an error only if they stand for none |
| `huffman::encode` | The octets are the codes of the text and then ones up to the end of the last octet, and decode to the text |

Nothing panics or overflows, and every call ends. [`hpack/specs/Lemmas`](hpack/specs/Lemmas) has laws of the
definition, for callers and as a check on it:

| Lemma | Says |
|:--|:--|
| `Writing.integer_read` | An integer that is written is read back, if it is less than 128⁴ above what the prefix holds |
| `Writing.integer_refused` | Any larger one is refused |
| `Huffman.huffman_reads` | The codes of a text decode to it, with a padding of up to seven ones |
| `Huffman.huffman_only` | Nothing else decodes: any other padding, or the code for the end of the string, is refused |
| `Eviction.evicted_fits` | A table after eviction is within the size |
| `Eviction.evicted_longest` | No more entries could have stayed |

[`example`](example) has a function that sends a header list from an encoder to a decoder, and proves that it arrives
and that the next one will too.

### What the proofs rest on

> [!NOTE]
> Formal verification is never absolute. It moves the trust from the code to a smaller set of things.

- **The definition and the contracts.** A proof shows that the code does what they say, not that they say what you
  want. They are the part to review: the contracts in [`hpack/src`](hpack/src), and the definition above with
  [the RFC's two tables](hpack/specs/Tables.antt). The proof checker computes
  [every example of the RFC's appendix C](hpack/proofs/Examples.antt) from it.
- **Rattle.** The proof is as good as AnTT's checker, the front end that reads the source, the contracts of the standard
  library, and the model of the processor and of Linux. Rattle's [threat
  model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
  lists these, with the holes that are known.
- **The whole program.** Rattle gives its guarantee to an executable, and the contracts of a library hold in one that
  it has verified. [`tests/vector_test`](tests/vector_test) is such a program.

The proofs say nothing about how small a block is, or about how long a call takes and what can be learnt from its
timing. A program can still end because it has no stack or heap left.

[SOUNDNESS.md](SOUNDNESS.md) has the whole list.

## What it took

Lines, without comments and blank ones:

| Code | Contracts and specification | Proofs |
|--:|--:|--:|
| 683 | 475 | 3,972 |

Of the code, 138 lines are tables, and of the specification 108. The proof checker compares the two kinds of
table, which are laid out differently. Most of the proofs are about the Huffman code, where the code looks at 30 bits at
a time and the definition at one number for the whole string, and about eviction, where the code removes entries from
one end and the definition keeps them from the other.

## Design

**Decoding.** The first bits of an octet say which representation comes next:

```mermaid
flowchart LR
    first{"first bits"} -- "1" --> idx["<b>indexed</b><br/>a field of a table"]
    first -- "01" --> add["<b>literal</b><br/>becomes an entry"]
    first -- "0000, 0001" --> lit["<b>literal</b><br/>only for the list"]
    first -- "001" --> upd["<b>size update</b><br/>may evict entries"]
    idx --> list["header list"]
    add --> list
    add --> table["dynamic table"]
    upd --> table
    lit --> list
    table -. "next block" .-> idx
    classDef step fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    classDef done fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    class idx,add,lit,upd step
    class list,table done
```

If the list gets larger than its limit, the decoder drops what comes after, but still changes the table. So the
connection can go on after `HeaderListTooLarge`. After any other error it can't.

**The Huffman code.** The codes in appendix B are ordered, so that those of one length are consecutive numbers. The
decoder compares the next 30 bits with 20 boundaries to find the length, and then a subtraction gives the place of the
symbol.

**Encoding.** A header field that is in a table becomes its index. If only its name is there, that is written as an
index and the value as a string, and the table stays as it is. If the name is new, both are strings, and the field is
added to the table. These are the choices of the Rust crate. After the maximum size of the table has changed, the next
block starts with a size update, or with two if the size was smaller in between.

## API

| Part | Available |
|:--|:--|
| `Decoder` | `new`, `decode`, `set_max_table_size`, `set_max_allowed_table_size`, and `set_max_header_list_size`, which the crate doesn't have |
| `Encoder` | `new`, `encode`, `set_max_table_size`, and `set_huffman`, which the crate doesn't have |
| `encoder` | `encode_integer_into`, `encode_integer` |
| `huffman` | `HuffmanDecoder` with `new` and `decode`, `HuffmanDecoderError`, and `encode`, which the crate doesn't have |
| `decoder` | `DecoderError`, `IntegerDecodingError`, `StringDecodingError`, with the kinds of the crate and two more |

The port follows `loona-hpack`, a maintained fork of [`hpack`](https://crates.io/crates/hpack) with the same interface.
In December 2026, crates.io counted more recent downloads for it than for `hpack` or for another fork, `fluke-hpack`.
The advisories [RUSTSEC-2023-0084](https://rustsec.org/advisories/RUSTSEC-2023-0084.html) and
[RUSTSEC-2023-0085](https://rustsec.org/advisories/RUSTSEC-2023-0085.html) say that `hpack` is unmaintained and can
panic on input from outside. [`h2`](https://crates.io/crates/h2) is downloaded far more often and has an HPACK of its
own, but as a private module.

### Memory

A small block can stand for a large header list, because one octet can stand for an entry of the table. With the usual
4,096 octets for the table, [`example`](example) decodes a block of 8,164 octets into a list of 16 MiB, where each field
counts with its name, its value and 32 octets, as in the RFC. That is the limit that a new decoder has, which is also
where `h2` starts. `set_max_header_list_size` changes it. A server should set a much smaller one.

The list takes somewhat more memory than this count, since each field has two `Vec`s.

### What is missing

- QPACK, the header compression of HTTP/3, and everything else of HTTP/2: frames, streams, settings.
- Literals that are never indexed (section 6.2.3). The decoder reads them, but doesn't say which fields came that way. A
  proxy has to know that to pass them on in the same form, so this library isn't enough for one. The encoder can't
  write them. Neither can the Rust crate.
- `Decoder::decode_with_cb`, `Encoder::encode_into` and `encode_header_into`, and iterators as the argument of `encode`,
  which takes a slice.
- A block has to be complete. HTTP/2 can spread it over several frames, so collect these first.
- After the limit for the table was lowered, HTTP/2 wants the other side to start its next block with a size update.
  The decoder doesn't insist on that. It lowers the size by itself.

### Differences from the crate

`loona-hpack` 0.4.3 departs from the RFC in some ways, and this library doesn't follow it there:

| | `loona-hpack` | Here |
|:--|:--|:--|
| Size update after a header field (4.2) | Taken | Refused |
| Block with nothing but size updates | Refused | Taken |
| Size update by the encoder, after its `set_max_table_size` (4.2) | Not written | Written |

A new decoder here allows 4,096 octets for the table and 16 MiB for a header list, and `Decoder::set_max_table_size`
takes the limit if it is given more.

An integer has at most five octets in both. The RFC lets each implementation choose that limit.

## Use it with an AI model

[`skills/hpack-rattle`](skills/hpack-rattle/SKILL.md) is a skill for Claude Code and other tools that read [Agent
Skills](https://agentskills.io). It tells the model how to add the library to a project, what each function promises,
and how to use that in a proof. In Claude Code:

```
/plugin marketplace add jiayaoqijia/hpack-rattle
/plugin install hpack-rattle@hpack-rattle
```

Or copy the folder into your tool's folder of skills:

```bash
cp -r skills/hpack-rattle ~/.claude/skills/
```

Then ask for what you need, for example:

> Read the header block of each request with a limit of 64 KiB, and prove that a request is refused only if its block is
> invalid or too large.

Rattle's own [two skills](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/skills)
help with the language and its proofs, so install them too.

## Layout

| Folder | Contents |
|:--|:--|
| [`hpack/src`](hpack/src) | The code, with its contracts |
| [`hpack/specs`](hpack/specs) | The definition from the RFC, its tables, and laws for callers |
| [`hpack/proofs`](hpack/proofs) | The proofs |
| [`example`](example) | A small program with a contract and its proof, to start from |
| [`skills`](skills) | The [skill for AI models](#use-it-with-an-ai-model) |
| [`tests/appendix_c.txt`](tests/appendix_c.txt) | The examples of the RFC |
| [`tests/oracle`](tests/oracle) | A Rust program that writes test cases with the Rust crate, and reads what this library wrote |
| [`tests/vector_test`](tests/vector_test) | The proved program that replays them |
| [`bench`](bench) | The benchmarks, here and in Rust |

## Tests

The proved program replays 360,039 cases. It compares most of them with what the Rust crate 0.4.3 gave: the header list,
the octets, or the error with its text, and also the dynamic table. Where the crate [departs from the
RFC](#differences-from-the-crate), its answer is corrected first. The examples of the RFC are compared with the RFC, and
what this library writes itself is decoded again. Among the cases are

- all examples of the RFC's appendix C, with the table after each step;
- 50,526 header blocks and lists of the collection [hpack-test-case](https://github.com/http2jp/hpack-test-case), which
  has the output of several HPACK encoders;
- random header lists over many requests on one connection, in both directions, with sizes of the table that change;
- random blocks with all representations, and limits for the header list;
- blocks that are cut at each place, that have one bit changed, or that are random octets;
- integers around each change of their length, each symbol of the Huffman code and many pairs, and all kinds of padding.

What this library writes, with the Huffman code and without, the Rust crate then reads back in 23,640 checks. The
[quickstart](#quickstart) has the commands.

<details>
<summary><b>Forty-three planted bugs, and the build refused each of them</b></summary>

A contract can be proved and still say too little. As a check on that, these bugs were planted one at a time.

In integers and strings:

- a sixth octet of an integer is ignored
- the value of a full prefix isn't added
- a full prefix is taken as the whole integer
- the highest of the seven bits of an octet is dropped
- a written octet lacks the mark that more follow
- 128 is written in one octet
- a string may be one octet longer than the block
- a string doesn't count its octets
- the Huffman bit isn't written
- a Huffman string goes on to the end of the block

In the Huffman code:

- padding of eight bits or more is taken
- padding that isn't all ones is taken
- the last bit of the padding is written as 0
- the code for the end of the string ends it, instead of being refused
- a code has a wrong bit
- two symbols are swapped
- a boundary between two lengths is off by one

In the tables:

- the static table has a wrong value
- the index 0 is taken
- an index into the dynamic table is off by one
- an entry counts with 31 octets on top instead of 32
- eviction leaves one octet too few free
- after an entry that is too large, the size of the empty table is 1
- an entry has name and value the wrong way round
- a smaller maximum size evicts nothing

In the decoder:

- a size update of one above the limit is taken
- a size update after a header field is taken
- a literal with incremental indexing has a prefix of five bits
- a literal without indexing has a prefix of five bits
- the value is looked for before the end of a new name
- a header field counts without the 32 octets in the limit for the list
- a header list that is too large is given in part
- a lowered limit doesn't lower the size of the table
- a new decoder allows 65,536 octets for the table

In the encoder:

- an index is written with a prefix of six bits
- a header field with the same name counts as the same field
- its table gets name and value the wrong way round
- new names are written without indexing, but added to the table
- known names are written with indexing, but not added
- the smallest size since the last block isn't sent
- a changed size isn't sent
- the largest size since the last block is sent instead of the smallest
- sizes above 268,435,455 are taken

Some proofs name the steps of the code, so a build also refuses a change there that does no harm. Each bug was
therefore read against its contract too, and breaks it. Ten more were refused only because a step had another name.
They aren't counted.

The build accepts these four, because no contract speaks of them, and the test against the Rust crate finds each: another
kind of error for an integer that is too long, another for padding that is too long, another text for an error, and a
wrong estimate of the length in the Huffman code, so that the encoder doesn't use it.

</details>

## Benchmarks

One call, and the lower the better. `Rust` is `loona-hpack` 0.4.3, compiled by rustc 1.97 with LTO. Rattle always assumes
a processor with AVX2, and the last column lets rustc assume it too. The header list is a browser's request with 14
fields. On a later request, the table has the ones with a new name.

| Call | Data | This crate | Rust | Rust with AVX2 |
|:--|:--|--:|--:|--:|
| `Encoder::encode` | first request | 2.36 µs | **1.72 µs** | 1.73 µs |
| | later request | 2.16 µs | 1.56 µs | **1.55 µs** |
| `Decoder::decode` | first request | **929 ns** | 1.82 µs | 1.84 µs |
| | later request | **708 ns** | 1.34 µs | 1.41 µs |
| | first request, in the Huffman code | **3.86 µs** | 498 µs | 492 µs |
| `HuffmanDecoder::decode` | 1,024 characters | **4.23 µs** | 192 µs | 188 µs |

These are the best of 108 runs on a shared cloud machine (Intel Xeon at 2.2 GHz) that others were using at the time, so
small differences mean little. The Rust crate encodes faster. Both search the tables from the start for each header
field. The Rust crate decodes the Huffman code so slowly because it builds a hash map of all codes for every string.
`bazel run //bench` and `cargo run --release` in `bench/rust` time the same source.

## FAQ

### Can I decode header blocks from strangers?

The proofs cover it: no input makes the decoder panic, run forever, or let its table grow beyond the limit. Set a limit
for the header list with `set_max_header_list_size`, since 16 MiB for each request is a lot. The next answer still
holds.

### Is it ready for production?

No. Rattle is a research preview, and this code has had no security audit and has no users yet.

### Can I use it from Rust or C?

No. Rattle looks like Rust, but it's a language of its own, and there is no C interface.

### Does it protect secrets in headers?

No. If an attacker can add header fields to a connection and see how long its blocks are, they can test guesses for
other fields. Section 7.1 of the RFC explains that. This encoder adds a field to the table if its name is new, also a
secret one, and can't mark it as never indexed.

### Do I have to read the proofs?

No. Each build checks them, and refuses a proof with a hole or with an axiom that the build file doesn't list. None
is listed here. Read the contracts in `src` and the definitions in `specs`.

### What happens if I change the code?

The build fails until the proofs fit again. `bazel run //hpack:hpack.dev` is faster than a build and lists the goals
that are open, but it gives no verdict.

### Why is there no CI badge?

There is no CI. Checking the proofs needs a large machine, so each version is built and tested on a Linux machine
before it is pushed.

## Security

Nobody has audited this code. If you think that you have found a security bug, please report it
[privately](https://github.com/jiayaoqijia/hpack-rattle/security/advisories/new), and not in a public issue.
[SECURITY.md](SECURITY.md) says what counts as one. A contract that is proved but says the wrong thing does.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says what a change needs.

## License and credits

hpack-rattle is free software under the [GNU General Public License, version 3](LICENSE). You may use, study, change and
share it. If you distribute a program that contains it, that program has to be under a compatible license, with its
source.

The interface, the errors and the encoder's choices follow [`loona-hpack`](https://github.com/bearcove/loona), a fork of
[`hpack`](https://github.com/mlalic/hpack-rs), copyright 2015 Marko Lalic, which is under the [MIT
license](licenses/loona-hpack/LICENSE). Their authors have no part in this port. [THIRD_PARTY.md](THIRD_PARTY.md) says
what comes from where.

The layout of this page follows [mlkem-native](https://github.com/pq-code-package/mlkem-native) and
[ETH2030](https://github.com/alt-research/eth2030).
