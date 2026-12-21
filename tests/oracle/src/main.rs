// Copyright 2026 The hpack-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

//! Writes test cases with the Rust crate `loona-hpack`, and reads what this library wrote with it.
//!
//!     oracle write FILE [STORIES]    writes cases to FILE. STORIES is a checkout of http2jp/hpack-test-case.
//!     oracle check FILE              reads the blocks that tests/vector_test wrote to FILE.
//!
//! A case is a line of words. Bytes are in hexadecimal, with `-` for none, and a header list is `name:value,…`, with `-`
//! for an empty one.
//!
//!     N                  a new decoder and a new encoder
//!     A size             `set_max_allowed_table_size` of the decoder
//!     T size             `set_max_table_size` of the decoder
//!     L size             `set_max_header_list_size` of the decoder
//!     D block ok LIST    the decoder gives this list for this block,
//!     D block err TEXT   or this error, whose words are joined by `_`
//!     P LIST             the decoder's dynamic table, as the indices from 62 on give it
//!     E LIST block       the encoder writes these bytes for this list, as the Rust crate does
//!     M size             `set_max_table_size` of the encoder
//!     U flag             `set_huffman` of the encoder
//!     W LIST             the encoder writes this list, the decoder reads it back, and `check` reads it with the crate
//!     H bytes ok BYTES   what these bytes are in the Huffman code,
//!     H bytes err TEXT   or the error
//!     G bytes            the Huffman code for these bytes, which `check` reads with the crate
//!     I value prefix flags BYTES    `encode_integer_into`
//!
//! The Rust crate differs from RFC 7541 in two ways that this library doesn't follow, so `Peer` corrects its answers:
//! it takes a size update after a header field, and refuses a block that has nothing but size updates.

use loona_hpack::huffman::HuffmanDecoder;
use loona_hpack::{Decoder, Encoder, encoder::encode_integer_into};
use std::fmt::Write as _;
use std::io::{BufWriter, Write};

// The code's own tables. The crate has to read what is written with them.
#[allow(dead_code)]
#[path = "../../../hpack/src/tables.rt"]
mod tables;

type List = Vec<(Vec<u8>, Vec<u8>)>;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 8
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").unwrap();
        out
    })
}

fn unhex(text: &str) -> Vec<u8> {
    if text == "-" {
        return Vec::new();
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn list_text(list: &List) -> String {
    if list.is_empty() {
        return "-".into();
    }
    list.iter().map(|(n, v)| format!("{}:{}", hex(n), hex(v))).collect::<Vec<_>>().join(",")
}

fn list_of(text: &str) -> List {
    if text == "-" {
        return Vec::new();
    }
    text.split(',').map(|it| it.split_once(':').unwrap()).map(|(n, v)| (unhex(n), unhex(v))).collect()
}

fn outcome<T, E: std::fmt::Display>(result: Result<T, E>, text: impl Fn(T) -> String) -> String {
    match result {
        Ok(it) => format!("ok {}", text(it)),
        Err(e) => format!("err {}", e.to_string().replace(' ', "_")),
    }
}

fn borrowed(list: &List) -> impl Iterator<Item = (&[u8], &[u8])> {
    list.iter().map(|(n, v)| (&n[..], &v[..]))
}

/// An integer, and what comes after it
fn integer(buf: &[u8], bits: u32) -> Option<(usize, &[u8])> {
    let full = (1usize << bits) - 1;
    let mut value = *buf.first()? as usize & full;
    if value < full {
        return Some((value, &buf[1..]));
    }
    for i in 1..5 {
        let octet = *buf.get(i)? as usize;
        value += (octet & 127) << (7 * (i - 1));
        if octet < 128 {
            return Some((value, &buf[i + 1..]));
        }
    }
    None
}

fn after_string(buf: &[u8]) -> Option<&[u8]> {
    let (len, rest) = integer(buf, 7)?;
    rest.get(len..)
}

/// The size updates of a block, and where one comes after a header field
fn size_updates(block: &[u8]) -> (Vec<usize>, Option<usize>) {
    let mut sizes = Vec::new();
    let mut rest = block;
    let mut fields = 0;
    while let Some(&first) = rest.first() {
        let next = if first >= 128 {
            fields += 1;
            integer(rest, 7).map(|it| it.1)
        } else if (32..64).contains(&first) {
            if fields > 0 {
                return (sizes, Some(block.len() - rest.len()));
            }
            integer(rest, 5).map(|(size, after)| {
                sizes.push(size);
                after
            })
        } else {
            fields += 1;
            integer(rest, if first >= 64 { 6 } else { 4 }).and_then(|(index, after)| {
                let after = if index == 0 { after_string(after)? } else { after };
                after_string(after)
            })
        };
        match next {
            Some(it) => rest = it,
            None => break,
        }
    }
    (sizes, None)
}

/// The crate's decoder, with the limits of this library, and answers as RFC 7541 wants them
struct Peer {
    decoder: Decoder<'static>,
    max: usize,
    limit: usize,
    max_list: usize,
}

impl Peer {
    fn new() -> Peer {
        let mut decoder = Decoder::new();
        decoder.set_max_allowed_table_size(4096);
        Peer { decoder, max: 4096, limit: 4096, max_list: 16 << 20 }
    }

    fn set_limit(&mut self, limit: usize) {
        self.max = self.max.min(limit);
        self.decoder.set_max_table_size(self.max.min(self.limit));
        self.limit = limit;
        self.decoder.set_max_allowed_table_size(limit);
    }

    fn set_max(&mut self, max: usize) {
        self.max = max.min(self.limit);
        self.decoder.set_max_table_size(self.max);
    }

    fn decode(&mut self, block: &[u8]) -> Result<List, String> {
        let (sizes, late) = size_updates(block);
        let mut list = List::new();
        let result = self
            .decoder
            .decode_with_cb(&block[..late.unwrap_or(block.len())], |n, v| list.push((n.to_vec(), v.to_vec())));
        if let Some(&size) = sizes.last() {
            self.max = size;
        }
        match result {
            Err(loona_hpack::decoder::DecoderError::SizeUpdateAtEnd) if list.is_empty() => {}
            Err(e) => return Err(e.to_string()),
            Ok(()) => {}
        }
        if late.is_some() {
            return Err("Dynamic table size update after a header field".into());
        }
        if list.iter().map(|(n, v)| n.len() + v.len() + 32).sum::<usize>() > self.max_list {
            return Err("Header list exceeds the maximum size".into());
        }
        Ok(list)
    }

    /// The dynamic table
    fn table(&mut self) -> List {
        let mut entries = List::new();
        loop {
            let mut block = Vec::new();
            encode_integer_into(62 + entries.len(), 7, 0x80, &mut block).unwrap();
            match self.decoder.decode(&block) {
                Ok(list) => entries.extend(list),
                Err(_) => return entries,
            }
        }
    }
}

struct Cases<W: Write> {
    out: W,
    count: usize,
}

impl<W: Write> Cases<W> {
    fn line(&mut self, text: String) {
        self.count += 1;
        writeln!(self.out, "{text}").unwrap();
    }

    /// Whether the connection can go on
    fn decode(&mut self, peer: &mut Peer, block: &[u8]) -> bool {
        let result = peer.decode(block);
        let goes_on = match &result {
            Ok(_) => true,
            Err(e) => e.starts_with("Header list"),
        };
        self.line(format!("D {} {}", hex(block), outcome(result, |list| list_text(&list))));
        goes_on
    }

    fn table(&mut self, peer: &mut Peer) {
        let table = peer.table();
        self.line(format!("P {}", list_text(&table)));
    }
}

const WORDS: [&str; 16] = [
    ":method", ":path", ":status", "accept", "cookie", "user-agent", "x-request-id", "x-a", "GET", "PUT", "/", "/index.html",
    "gzip, deflate", "200", "text/html; charset=utf-8", "",
];

fn text(random: &mut Random) -> Vec<u8> {
    match random.below(8) {
        0..=3 => WORDS[random.below(16)].into(),
        4 => {
            let len = random.below(12);
            (0..len).map(|_| b"abcdefghijklmnopqrstuvwxyz0123456789-=/ %"[random.below(41)]).collect()
        }
        5 => vec![b'a' + random.below(4) as u8; random.below(3)],
        6 => {
            let len = if random.one_in(20) { random.below(5000) } else { random.below(300) };
            (0..len).map(|_| 32 + random.below(95) as u8).collect()
        }
        _ => {
            let len = random.below(40);
            random.bytes(len)
        }
    }
}

fn list(random: &mut Random, most: usize) -> List {
    let count = random.below(most + 1);
    (0..count).map(|_| (text(random), text(random))).collect()
}

/// The codes of these symbols, and then `ones` ones and `zeros` zeros, cut or filled with ones to whole octets
fn codes(symbols: &[usize], ones: usize, zeros: usize) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    for &symbol in symbols {
        let (code, length) =
            if symbol == 256 { (0x3fff_ffff, 30) } else { (tables::CODES[symbol], tables::LENGTHS[symbol]) };
        bits.extend((0..length).rev().map(|i| code >> i & 1 == 1));
    }
    bits.resize(bits.len() + ones, true);
    bits.resize(bits.len() + zeros, false);
    bits.resize(bits.len().div_ceil(8) * 8, true);
    bits.chunks(8).map(|it| it.iter().fold(0, |octet, &bit| octet * 2 + bit as u8)).collect()
}

/// A block that uses all representations, with a random choice for each header field
struct Writer {
    table: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Writer {
    fn string(random: &mut Random, text: &[u8], out: &mut Vec<u8>) {
        let coded = codes(&text.iter().map(|&b| b as usize).collect::<Vec<_>>(), 0, 0);
        if random.one_in(2) {
            encode_integer_into(coded.len(), 7, 0x80, out).unwrap();
            out.extend(coded);
        } else {
            encode_integer_into(text.len(), 7, 0, out).unwrap();
            out.extend(text);
        }
    }

    /// The indices of the entries that have this name, or this name and value. `table` is what the decoder has.
    fn index(&self, random: &mut Random, name: &[u8], value: Option<&[u8]>) -> Option<usize> {
        let fixed = tables::STATIC_TABLE.iter().copied();
        let all = fixed.chain(self.table.iter().map(|(n, v)| (&n[..], &v[..])));
        let found: Vec<usize> = all
            .enumerate()
            .filter(|(_, it)| it.0 == name && value.is_none_or(|value| it.1 == value))
            .map(|(i, _)| i + 1)
            .collect();
        if found.is_empty() { None } else { Some(found[random.below(found.len())]) }
    }

    fn field(&self, random: &mut Random, name: &[u8], value: &[u8], out: &mut Vec<u8>) {
        if !random.one_in(4) {
            if let Some(index) = self.index(random, name, Some(value)) {
                encode_integer_into(index, 7, 0x80, out).unwrap();
                return;
            }
        }
        let (bits, flags) = [(6, 0x40), (6, 0x40), (4, 0), (4, 0x10)][random.below(4)];
        let index = if random.one_in(4) { None } else { self.index(random, name, None) };
        encode_integer_into(index.unwrap_or(0), bits, flags, out).unwrap();
        if index.is_none() {
            Writer::string(random, name, out);
        }
        Writer::string(random, value, out);
    }
}

/// A random block for a decoder whose table is that of `peer`, with at most `most` header fields
fn block(random: &mut Random, peer: &mut Peer, most: usize) -> Vec<u8> {
    let mut out = Vec::new();
    if random.one_in(6) {
        for _ in 0..1 + random.below(2) {
            let size = if random.one_in(3) { random.below(200) } else { random.below(peer.limit + 1) };
            encode_integer_into(size, 5, 0x20, &mut out).unwrap();
        }
        // The table changes, so what comes next may not name its entries.
        for (name, value) in list(random, most) {
            Writer { table: Vec::new() }.field(random, &name, &value, &mut out);
        }
        return out;
    }
    let mut writer = Writer { table: peer.table() };
    for _ in 0..random.below(most + 1) {
        let (name, value) = (text(random), text(random));
        if !writer.table.is_empty() && random.one_in(3) {
            encode_integer_into(62 + random.below(writer.table.len()), 7, 0x80, &mut out).unwrap();
        } else {
            let start = out.len();
            writer.field(random, &name, &value, &mut out);
            // What was added is at the front now, and the others may be gone.
            if (0x40..0x80).contains(&out[start]) {
                writer.table.clear();
            }
        }
    }
    out
}

fn stories<W: Write>(cases: &mut Cases<W>, folder: &str) -> usize {
    let mut count = 0;
    let mut encoders: Vec<_> = std::fs::read_dir(folder).unwrap().map(|it| it.unwrap().path()).collect();
    encoders.sort();
    for encoder in encoders {
        if !encoder.is_dir() || encoder.file_name().unwrap().to_string_lossy().starts_with('.') {
            continue;
        }
        let mut files: Vec<_> = std::fs::read_dir(&encoder).unwrap().map(|it| it.unwrap().path()).collect();
        files.sort();
        for file in files {
            if file.extension().is_none_or(|it| it != "json") {
                continue;
            }
            let story: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            cases.line("N".into());
            for case in story["cases"].as_array().unwrap() {
                let headers: List = case["headers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|it| it.as_object().unwrap())
                    .map(|(n, v)| (n.clone().into_bytes(), v.as_str().unwrap().into()))
                    .collect();
                // `raw-data` has header lists and no blocks.
                let Some(wire) = case["wire"].as_str() else {
                    cases.line(format!("W {}", list_text(&headers)));
                    count += 1;
                    continue;
                };
                if let Some(size) = case["header_table_size"].as_u64() {
                    cases.line(format!("A {size}"));
                }
                cases.line(format!("D {} ok {}", hex(&unhex(wire)), list_text(&headers)));
                count += 1;
            }
        }
    }
    count
}

fn write(path: &str, folder: Option<&str>) {
    let out = BufWriter::new(std::fs::File::create(path).unwrap());
    let mut cases = Cases { out, count: 0 };
    let random = &mut Random(0x9e37_79b9_7f4a_7c15);

    // Integers, around each change of their length
    for prefix in 1..=8u8 {
        let full = (1usize << prefix) - 1;
        let mut values: Vec<usize> = (0..300).collect();
        for digits in 1..=9 {
            for near in 0..6 {
                values.push((1usize << (7 * digits)) + full + near - 3);
            }
        }
        values.extend([usize::MAX, usize::MAX - 1]);
        for value in values {
            let flags = random.next() as u8;
            let mut bytes = Vec::new();
            encode_integer_into(value, prefix, flags, &mut bytes).unwrap();
            cases.line(format!("I {value} {prefix} {flags} {}", hex(&bytes)));
        }
    }

    // The Huffman code: each symbol and each pair, then all kinds of padding, and random bytes
    let mut coded: Vec<Vec<u8>> = vec![Vec::new()];
    for a in 0..257 {
        coded.push(codes(&[a], 0, 0));
        coded.push(codes(&[a], 8, 0));
        for b in 0..257 {
            if (a % 16 == 0 || b % 16 == 0) && (a, b) != (0, 0) {
                coded.push(codes(&[a, b], 0, 0));
            }
        }
    }
    for _ in 0..30_000 {
        let some: Vec<usize> = (0..random.below(6))
            .map(|_| if random.one_in(12) { 256 } else if random.one_in(2) { 97 + random.below(26) } else { random.below(256) })
            .collect();
        let (ones, zeros) = (random.below(34), if random.one_in(3) { random.below(3) } else { 0 });
        coded.push(codes(&some, if random.one_in(2) { 0 } else { ones }, zeros));
        let len = random.below(12);
        coded.push(random.bytes(len));
    }
    for bytes in coded {
        let result = HuffmanDecoder::new().decode(&bytes);
        cases.line(format!("H {} {}", hex(&bytes), outcome(result, |text| hex(&text))));
    }
    for a in 0..256 {
        cases.line(format!("G {:02x}", a));
    }
    for _ in 0..5_000 {
        let some = if random.one_in(2) { text(random) } else { let len = random.below(70); random.bytes(len) };
        cases.line(format!("G {}", hex(&some)));
    }

    // Many requests on one connection: the crate writes and this library reads, and both write the same bytes.
    for _ in 0..300 {
        cases.line("N".into());
        let (mut peer, mut encoder) = (Peer::new(), Encoder::new());
        for _ in 0..40 {
            let list = list(random, 8);
            let bytes = encoder.encode(borrowed(&list));
            cases.line(format!("E {} {}", list_text(&list), hex(&bytes)));
            assert!(cases.decode(&mut peer, &bytes));
            if random.one_in(3) {
                cases.table(&mut peer);
            }
        }
    }

    // The same, with a size that changes. The crate's encoder doesn't write size updates, so they are written here.
    for _ in 0..300 {
        cases.line("N".into());
        let (mut peer, mut encoder) = (Peer::new(), Encoder::new());
        for _ in 0..30 {
            let mut bytes = Vec::new();
            let list = list(random, 8);
            if random.one_in(3) {
                let limit = if random.one_in(2) { random.below(300) } else { random.below(20_000) };
                cases.line(format!("A {limit}"));
                peer.set_limit(limit);
                encoder.set_max_table_size(limit);
                encode_integer_into(limit, 5, 0x20, &mut bytes).unwrap();
            }
            bytes.extend(encoder.encode(borrowed(&list)));
            assert!(cases.decode(&mut peer, &bytes));
            if random.one_in(3) {
                cases.table(&mut peer);
            }
        }
    }

    // Blocks with all representations, and limits for the size of a list. One in three connections gets damaged blocks.
    for round in 0..6_000 {
        cases.line("N".into());
        let mut peer = Peer::new();
        for _ in 0..12 {
            match random.below(16) {
                0 => {
                    let limit = random.below(10_000);
                    cases.line(format!("A {limit}"));
                    peer.set_limit(limit);
                }
                1 => {
                    let max = random.below(6_000);
                    cases.line(format!("T {max}"));
                    peer.set_max(max);
                }
                2 => {
                    peer.max_list = random.below(1_500);
                    cases.line(format!("L {}", peer.max_list));
                }
                _ => {}
            }
            let mut bytes = block(random, &mut peer, 6);
            if round % 3 == 0 && !bytes.is_empty() {
                match random.below(4) {
                    0 => bytes.truncate(random.below(bytes.len())),
                    1 => {
                        let at = random.below(bytes.len());
                        bytes[at] ^= 1 << random.below(8);
                    }
                    2 => {
                        let more = block(random, &mut peer, 3);
                        bytes.extend(more);
                    }
                    _ => {}
                }
            }
            if !cases.decode(&mut peer, &bytes) {
                break;
            }
            if random.one_in(2) {
                cases.table(&mut peer);
            }
        }
    }

    // One block, cut at each place, and with each bit changed
    for _ in 0..60 {
        let mut peer = Peer::new();
        let first = block(random, &mut peer, 4);
        peer.decode(&first).unwrap();
        let mut second = block(random, &mut peer, 4);
        while second.is_empty() || second.len() > 120 {
            second = block(random, &mut peer, 4);
        }
        let mut damaged: Vec<Vec<u8>> = (0..second.len()).map(|len| second[..len].to_vec()).collect();
        for bit in 0..8 * second.len() {
            let mut bytes = second.clone();
            bytes[bit / 8] ^= 1 << (bit % 8);
            damaged.push(bytes);
        }
        for bytes in damaged {
            cases.line("N".into());
            let mut peer = Peer::new();
            cases.decode(&mut peer, &first);
            cases.decode(&mut peer, &bytes);
        }
    }

    // Random bytes, and each block of one octet and of two
    for i in 0..60_000usize {
        cases.line("N".into());
        let bytes = if i < 256 {
            vec![i as u8]
        } else if i < 40_000 {
            vec![random.next() as u8, random.next() as u8]
        } else {
            let len = random.below(20);
            random.bytes(len)
        };
        cases.decode(&mut Peer::new(), &bytes);
    }

    // This library writes, with and without the Huffman code, and with sizes that change
    for _ in 0..600 {
        cases.line("N".into());
        cases.line(format!("U {}", random.below(2)));
        for _ in 0..25 {
            for _ in 0..if random.one_in(4) { 1 + random.below(3) } else { 0 } {
                let max = if random.one_in(2) { random.below(300) } else { random.below(4097) };
                cases.line(format!("M {max}"));
            }
            let mut list = list(random, 8);
            if list.is_empty() {
                list.push((text(random), text(random)));
            }
            cases.line(format!("W {}", list_text(&list)));
        }
    }

    // It uses the Huffman code exactly where that is shorter. The name is the first entry of the static table.
    for _ in 0..2_000 {
        let value = text(random);
        let symbols: Vec<usize> = value.iter().map(|&it| it as usize).collect();
        let coded = codes(&symbols, 0, 0);
        let mut block = vec![1];
        if coded.len() < value.len() {
            encode_integer_into(coded.len(), 7, 0x80, &mut block).unwrap();
            block.extend(coded);
        } else {
            encode_integer_into(value.len(), 7, 0, &mut block).unwrap();
            block.extend(&value);
        }
        let list = vec![(b":authority".to_vec(), value)];
        // The static table has this name with an empty value.
        if !list[0].1.is_empty() {
            cases.line("N".into());
            cases.line("U 1".into());
            cases.line(format!("E {} {}", list_text(&list), hex(&block)));
        }
    }

    if let Some(folder) = folder {
        println!("{} header blocks and lists of hpack-test-case", stories(&mut cases, folder));
    }
    println!("{} lines written", cases.count);
}

/// What tests/vector_test wrote: `N` for a new connection, `W block LIST` and `G code bytes`.
fn check(path: &str) {
    let (mut passed, mut failed) = (0, 0);
    let mut decoder = Decoder::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let same = match words[0] {
            "N" => {
                decoder = Decoder::new();
                decoder.set_max_allowed_table_size(4096);
                continue;
            }
            "W" => decoder.decode(&unhex(words[1])) == Ok(list_of(words[2])),
            _ => HuffmanDecoder::new().decode(&unhex(words[1])) == Ok(unhex(words[2])),
        };
        if same {
            passed += 1;
        } else {
            failed += 1;
            println!("failed: {line}");
        }
    }
    println!("{passed} passed, {failed} failed");
    std::process::exit((failed > 0 || passed == 0) as i32);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("write") => write(&args[2], args.get(3).map(String::as_str)),
        Some("check") => check(&args[2]),
        _ => println!("oracle write FILE [STORIES], or oracle check FILE"),
    }
}
