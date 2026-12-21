// Copyright 2026 The hpack-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

mod times;

fn encode(encoder: &mut hpack::Encoder, headers: &[(&[u8], &[u8])]) -> Vec<u8> {
    encoder.encode(headers)
}

fn main() {
    times::all();
}
