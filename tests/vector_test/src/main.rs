// Copyright 2026 The hpack-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Replays the cases of the files named on the command line. The first lines of tests/oracle say how to read them. After
// `--out FILE`, it writes to that file what this library encoded, for the Rust crate to read.

use hpack::encoder::encode_integer_into;
use hpack::huffman::{self, HuffmanDecoder};
use hpack::{Decoder, Encoder};

// What a new decoder has as its limit for a list
const MAX_LIST: usize = 16 * 1024 * 1024;

type List = Vec<(Vec<u8>, Vec<u8>)>;

fn digit(c: u8) -> u8 {
    if c >= b'a' { c - b'a' + 10 } else { c - b'0' }
}

fn unhex(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < text.len() {
        out.push(digit(text[i]) * 16 + digit(text[i + 1]));
        i += 2;
    }
    out
}

fn hex(bytes: &[u8], out: &mut Vec<u8>) {
    if bytes.is_empty() {
        out.push(b'-');
    }
    for &b in bytes {
        out.push(b"0123456789abcdef"[(b / 16) as usize]);
        out.push(b"0123456789abcdef"[(b % 16) as usize]);
    }
}

fn list_text(list: &List) -> Vec<u8> {
    let mut out = Vec::new();
    if list.is_empty() {
        out.push(b'-');
    }
    for (i, header) in list.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        hex(header.0.as_slice(), &mut out);
        out.push(b':');
        hex(header.1.as_slice(), &mut out);
    }
    out
}

fn split(text: &[u8], at: u8) -> Vec<&[u8]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        if text[i] == at {
            parts.push(&text[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    parts.push(&text[start..]);
    parts
}

fn list_of(text: &[u8]) -> List {
    let mut list = Vec::new();
    if text == b"-" {
        return list;
    }
    for header in split(text, b',') {
        let parts = split(header, b':');
        list.push((unhex(parts[0]), unhex(parts[1])));
    }
    list
}

fn number(text: &[u8]) -> usize {
    let mut value: usize = 0;
    for &c in text {
        value = value * 10 + (c - b'0') as usize;
    }
    value
}

fn failure(text: String) -> Vec<u8> {
    let mut out = b"err ".to_vec();
    for &c in text.as_bytes() {
        out.push(if c == b' ' { b'_' } else { c });
    }
    out
}

fn found(bytes: Vec<u8>) -> Vec<u8> {
    let mut out = b"ok ".to_vec();
    out.extend_from_slice(bytes.as_slice());
    out
}

fn decoded(decoder: &mut Decoder, block: &[u8]) -> Vec<u8> {
    match decoder.decode(block) {
        Ok(list) => found(list_text(&list)),
        Err(e) => failure(format!("{}", e)),
    }
}

// The dynamic table, one entry after another. `max_list` is the limit that the decoder has for a list.
fn table(decoder: &mut Decoder, max_list: usize) -> List {
    decoder.set_max_header_list_size(usize::MAX);
    let entries = entries(decoder);
    decoder.set_max_header_list_size(max_list);
    entries
}

fn entries(decoder: &mut Decoder) -> List {
    let mut entries = Vec::new();
    loop {
        let mut block = Vec::new();
        encode_integer_into(62 + entries.len(), 7, 0x80, &mut block);
        match decoder.decode(block.as_slice()) {
            Ok(mut list) => match list.pop() {
                Some(entry) => entries.push(entry),
                None => return entries,
            },
            Err(_) => return entries,
        }
    }
}

fn encoded(encoder: &mut Encoder, list: &List) -> Vec<u8> {
    let mut headers: Vec<(&[u8], &[u8])> = Vec::new();
    for header in list {
        headers.push((header.0.as_slice(), header.1.as_slice()));
    }
    encoder.encode(headers.as_slice())
}

fn hexed(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    hex(bytes, &mut out);
    out
}

fn main() {
    let mut passed = 0;
    let mut failed = 0;
    let mut paths: Vec<String> = Vec::new();
    let mut out_path: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--out" {
            out_path = args.next();
        } else {
            paths.push(arg);
        }
    }
    let mut out: Vec<u8> = Vec::new();
    for path in &paths {
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(_) => {
                println!("cannot read {}", path);
                std::process::exit(2);
            }
        };
        let mut decoder = Decoder::new();
        let mut max_list = MAX_LIST;
        let mut encoder = Encoder::new();
        // The other side of `encoder`
        let mut reader = Decoder::new();
        let mut line_number = 0;
        for line in split(data.as_slice(), b'\n') {
            line_number += 1;
            if line.is_empty() || line[0] == b'#' {
                continue;
            }
            let words = split(line, b' ');
            let same = match line[0] {
                b'N' => {
                    decoder = Decoder::new();
                    max_list = MAX_LIST;
                    encoder = Encoder::new();
                    reader = Decoder::new();
                    out.extend_from_slice(b"N\n");
                    continue;
                }
                b'A' => {
                    decoder.set_max_allowed_table_size(number(words[1]));
                    continue;
                }
                b'T' => {
                    decoder.set_max_table_size(number(words[1]));
                    continue;
                }
                b'L' => {
                    max_list = number(words[1]);
                    decoder.set_max_header_list_size(max_list);
                    continue;
                }
                b'M' => {
                    encoder.set_max_table_size(number(words[1]));
                    continue;
                }
                b'U' => {
                    encoder.set_huffman(words[1] == b"1");
                    continue;
                }
                b'D' => {
                    let mut expected = words[2].to_vec();
                    expected.push(b' ');
                    expected.extend_from_slice(words[3]);
                    decoded(&mut decoder, unhex(words[1]).as_slice()) == expected
                }
                b'P' => {
                    let entries = table(&mut decoder, max_list);
                    list_text(&entries).as_slice() == words[1]
                }
                b'E' => hexed(encoded(&mut encoder, &list_of(words[1])).as_slice()).as_slice() == words[2],
                b'W' => {
                    let block = encoded(&mut encoder, &list_of(words[1]));
                    out.extend_from_slice(b"W ");
                    hex(block.as_slice(), &mut out);
                    out.push(b' ');
                    out.extend_from_slice(words[1]);
                    out.push(b'\n');
                    match reader.decode(block.as_slice()) {
                        Ok(list) => list_text(&list).as_slice() == words[1],
                        Err(_) => false,
                    }
                }
                b'H' => {
                    let mut expected = words[2].to_vec();
                    expected.push(b' ');
                    expected.extend_from_slice(words[3]);
                    let answer = match HuffmanDecoder::new().decode(unhex(words[1]).as_slice()) {
                        Ok(text) => found(hexed(text.as_slice())),
                        Err(e) => failure(format!("{}", e)),
                    };
                    answer == expected
                }
                b'G' => {
                    let code = huffman::encode(unhex(words[1]).as_slice());
                    out.extend_from_slice(b"G ");
                    hex(code.as_slice(), &mut out);
                    out.push(b' ');
                    out.extend_from_slice(words[1]);
                    out.push(b'\n');
                    match HuffmanDecoder::new().decode(code.as_slice()) {
                        Ok(text) => hexed(text.as_slice()).as_slice() == words[1],
                        Err(_) => false,
                    }
                }
                b'I' => {
                    let mut bytes = Vec::new();
                    let (prefix, flags) = (number(words[2]) as u8, number(words[3]) as u8);
                    encode_integer_into(number(words[1]), prefix, flags, &mut bytes);
                    hexed(bytes.as_slice()).as_slice() == words[4]
                }
                _ => false,
            };
            if same {
                passed += 1;
            } else {
                failed += 1;
                if failed < 20 {
                    println!("wrong: line {} of {}", line_number, path);
                }
            }
        }
    }
    if let Some(path) = out_path {
        if std::fs::write(&path, out.as_slice()).is_err() {
            println!("cannot write {}", path);
            std::process::exit(2);
        }
    }
    println!("vector_test: {} passed, {} failed", passed, failed);
    if failed != 0 || passed == 0 {
        std::process::exit(1);
    }
}
