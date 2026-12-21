// Copyright 2026 The hpack-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

#[path = "../../src/times.rs"]
mod times;

fn encode(encoder: &mut hpack::Encoder, headers: &[(&[u8], &[u8])]) -> Vec<u8> {
    encoder.encode(headers.iter().copied())
}

fn main() {
    times::all();
}
