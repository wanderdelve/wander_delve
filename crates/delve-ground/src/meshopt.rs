//! Decodes meshoptimizer's vertex and index codecs, as cave bakes keep their meshes
//! (.agents/formats.md, client/src/v2/caveBakeFile.js). It follows the reference decoder
//! meshoptimizer ships (meshopt_decoder_reference.js, MIT, by Jasper St. Pierre and Arseny
//! Kapoulkine), as the Go server's internal/meshopt does, and checks every read, since the bytes
//! come from a world's own files.

use crate::{Error, Result, bail};

/// A codec's bytes, every read checked.
struct Reader<'a>(&'a [u8]);

fn short() -> Error {
    Error::new("meshopt: the data ends early")
}

impl Reader<'_> {
    fn at(&self, i: usize) -> Result<u8> {
        self.0.get(i).copied().ok_or_else(short)
    }

    fn span(&self, i: usize, n: usize) -> Result<&[u8]> {
        self.0
            .get(i..i.checked_add(n).ok_or_else(short)?)
            .ok_or_else(short)
    }
}

/// A zigzag number's value.
fn dezig(v: u32) -> u32 {
    (v >> 1) ^ (v & 1).wrapping_neg()
}

/// The bits a group's deltas take, by its 2-bit mode: version 0's, and version 1's when a byte's
/// control is 0 or 1.
const HEADER_MODES: [[u8; 4]; 3] = [[0, 2, 4, 8], [0, 1, 2, 4], [1, 2, 4, 8]];

/// Decodes `count` vertices of `stride` bytes each, a multiple of 4 up to 256, from the vertex
/// codec's bytes, version 0 or 1.
pub fn decode_vertex_buffer(count: usize, stride: usize, source: &[u8]) -> Result<Vec<u8>> {
    if stride == 0 || stride > 256 || !stride.is_multiple_of(4) {
        bail!("meshopt: a vertex of {stride} bytes");
    }
    let src = Reader(source);
    let head = src.at(0)?;
    if head != 0xa0 && head != 0xa1 {
        bail!("meshopt: not vertex data ({head:#x})");
    }
    let version = head & 0x0f;
    let mut out = vec![0u8; count * stride];
    let max_block = ((0x2000 / stride) & !0x0f).min(0x100);
    let mut deltas = vec![0u8; max_block * stride];
    let tail_size = if version == 1 { stride + stride / 4 } else { stride };
    let tail_offs = source.len().checked_sub(tail_size).ok_or_else(short)?;
    let mut temp = src.span(tail_offs, stride)?.to_vec();
    let channels = if version == 1 {
        src.span(tail_offs + stride, stride / 4)?
    } else {
        &[]
    };
    let mut offs = 1;
    let mut base = 0;
    while base < count {
        let n = (count - base).min(max_block);
        let groups = (n + 0x0f) >> 4;
        let header_bytes = (groups + 0x03) >> 2;
        let control_offs = offs;
        if version == 1 {
            offs += stride / 4;
        }
        deltas.fill(0);
        for b in 0..stride {
            let delta_base = b * n;
            let control = if version == 1 {
                (src.at(control_offs + (b >> 2))? >> ((b & 0x03) << 1)) & 0x03
            } else {
                0
            };
            if control == 2 {
                continue; // all 0
            }
            if control == 3 {
                deltas[delta_base..delta_base + n].copy_from_slice(src.span(offs, n)?);
                offs += n;
                continue;
            }
            let header_offs = offs;
            offs += header_bytes;
            let modes = HEADER_MODES[if version == 1 { control as usize + 1 } else { 0 }];
            for g in 0..groups {
                let mode = (src.at(header_offs + (g >> 2))? >> ((g & 0x03) << 1)) & 0x03;
                let at = delta_base + (g << 4);
                match modes[mode as usize] {
                    0 => {}
                    1 => {
                        let from = offs;
                        offs += 2;
                        for m in 0..16 {
                            let mut d = (src.at(from + (m >> 3))? >> (m & 0x07)) & 0x01;
                            if d == 1 {
                                d = src.at(offs)?;
                                offs += 1;
                            }
                            deltas[at + m] = d;
                        }
                    }
                    2 => {
                        let from = offs;
                        offs += 4;
                        for m in 0..16 {
                            let mut d = (src.at(from + (m >> 2))? >> (6 - ((m & 0x03) << 1))) & 0x03;
                            if d == 3 {
                                d = src.at(offs)?;
                                offs += 1;
                            }
                            deltas[at + m] = d;
                        }
                    }
                    4 => {
                        let from = offs;
                        offs += 8;
                        for m in 0..16 {
                            let mut d = (src.at(from + (m >> 1))? >> (4 - ((m & 0x01) << 2))) & 0x0f;
                            if d == 0x0f {
                                d = src.at(offs)?;
                                offs += 1;
                            }
                            deltas[at + m] = d;
                        }
                    }
                    _ => {
                        // a group's last may run past the block's end, into the next byte's deltas
                        let end = (at + 16).min(deltas.len());
                        deltas[at..end].copy_from_slice(&src.span(offs, 16)?[..end - at]);
                        offs += 16;
                    }
                }
            }
        }
        for e in 0..n {
            let dst = (base + e) * stride;
            let delta = |b: usize| deltas[b * n + e] as u32;
            for g in (0..stride).step_by(4) {
                let channel = if version == 1 { channels[g >> 2] } else { 0 };
                match channel & 0x03 {
                    0 => {
                        // a byte's change from the last
                        for b in g..g + 4 {
                            temp[b] = (temp[b] as u32).wrapping_add(dezig(delta(b))) as u8;
                            out[dst + b] = temp[b];
                        }
                    }
                    1 => {
                        // two bytes' change
                        for b in (g..g + 4).step_by(2) {
                            let mut v = temp[b] as u32 | (temp[b + 1] as u32) << 8;
                            v = v.wrapping_add(dezig(delta(b) | delta(b + 1) << 8)) & 0xffff;
                            temp[b] = v as u8;
                            temp[b + 1] = (v >> 8) as u8;
                            out[dst + b] = temp[b];
                            out[dst + b + 1] = temp[b + 1];
                        }
                    }
                    2 => {
                        // four bytes, xor the last, rotated
                        let d = delta(g) | delta(g + 1) << 8 | delta(g + 2) << 16 | delta(g + 3) << 24;
                        let mut v = u32::from_le_bytes([temp[g], temp[g + 1], temp[g + 2], temp[g + 3]]);
                        v ^= d.rotate_right((channel >> 4) as u32);
                        temp[g..g + 4].copy_from_slice(&v.to_le_bytes());
                        out[dst + g..dst + g + 4].copy_from_slice(&v.to_le_bytes());
                    }
                    _ => bail!("meshopt: an unknown channel"),
                }
            }
        }
        base += max_block;
    }
    let padded = if version == 0 {
        tail_size.max(32)
    } else {
        tail_size.max(24)
    };
    if source.len().checked_sub(padded) != Some(offs) {
        bail!("meshopt: vertex data of the wrong length");
    }
    Ok(out)
}

/// A ring of the last indices or edges met, read back from the newest.
struct Fifo<const N: usize> {
    items: [u32; N],
    offset: usize,
}

impl<const N: usize> Fifo<N> {
    fn new() -> Self {
        Fifo {
            items: [0; N],
            offset: 0,
        }
    }

    fn read(&self, n: usize) -> u32 {
        self.items[self.offset.wrapping_sub(1 + n) & (N - 1)]
    }

    fn push(&mut self, v: u32) {
        self.items[self.offset] = v;
        self.offset = (self.offset + 1) & (N - 1);
    }
}

/// Decodes `count` triangle indices, a multiple of 3, from the index codec's bytes.
pub fn decode_index_buffer(count: usize, source: &[u8]) -> Result<Vec<u32>> {
    let src = Reader(source);
    let head = src.at(0)?;
    if head != 0xe1 {
        bail!("meshopt: not index data ({head:#x})");
    }
    if !count.is_multiple_of(3) {
        bail!("meshopt: {count} indices aren't triangles");
    }
    let tris = count / 3;
    let mut code_offs = 1;
    let mut data_offs = code_offs + tris;
    let aux_offs = source.len().checked_sub(0x10).ok_or_else(short)?;
    let leb = |data_offs: &mut usize| -> Result<u32> {
        let mut n = 0u32;
        for shift in (0..35).step_by(7) {
            let b = src.at(*data_offs)?;
            *data_offs += 1;
            n |= ((b & 0x7f) as u32).wrapping_shl(shift);
            if b < 0x80 {
                return Ok(n);
            }
        }
        Err(short())
    };
    let (mut next, mut last) = (0u32, 0u32);
    let mut edges = Fifo::<32>::new();
    let mut vertices = Fifo::<16>::new();
    let mut out = Vec::with_capacity(count);
    for _ in 0..tris {
        let code = src.at(code_offs)?;
        code_offs += 1;
        let (b0, b1) = ((code >> 4) as usize, (code & 0x0f) as usize);
        let (a, b, c);
        if b0 < 0x0f {
            a = edges.read(b0 << 1);
            b = edges.read((b0 << 1) + 1);
            match b1 {
                0x00 => {
                    c = next;
                    next = next.wrapping_add(1);
                    vertices.push(c);
                }
                0x01..0x0d => c = vertices.read(b1),
                0x0d => {
                    last = last.wrapping_sub(1);
                    c = last;
                    vertices.push(c);
                }
                0x0e => {
                    last = last.wrapping_add(1);
                    c = last;
                    vertices.push(c);
                }
                _ => {
                    last = last.wrapping_add(dezig(leb(&mut data_offs)?));
                    c = last;
                    vertices.push(c);
                }
            }
            edges.push(b);
            edges.push(c);
            edges.push(c);
            edges.push(a);
        } else {
            let mut take = || {
                let v = next;
                next = next.wrapping_add(1);
                v
            };
            if b1 < 0x0e {
                let e = src.at(aux_offs + b1)?;
                let (z, w) = ((e >> 4) as usize, (e & 0x0f) as usize);
                a = take();
                b = if z == 0 { take() } else { vertices.read(z - 1) };
                c = if w == 0 { take() } else { vertices.read(w - 1) };
                vertices.push(a);
                if z == 0 {
                    vertices.push(b);
                }
                if w == 0 {
                    vertices.push(c);
                }
            } else {
                let e = src.at(data_offs)?;
                data_offs += 1;
                if e == 0 {
                    next = 0;
                }
                let (z, w) = ((e >> 4) as usize, (e & 0x0f) as usize);
                let mut index = |data_offs: &mut usize| -> Result<u32> {
                    last = last.wrapping_add(dezig(leb(data_offs)?));
                    Ok(last)
                };
                a = if b1 == 0x0e {
                    let v = next;
                    next = next.wrapping_add(1);
                    v
                } else {
                    index(&mut data_offs)?
                };
                b = match z {
                    0 => {
                        let v = next;
                        next = next.wrapping_add(1);
                        v
                    }
                    0x0f => index(&mut data_offs)?,
                    _ => vertices.read(z - 1),
                };
                c = match w {
                    0 => {
                        let v = next;
                        next = next.wrapping_add(1);
                        v
                    }
                    0x0f => index(&mut data_offs)?,
                    _ => vertices.read(w - 1),
                };
                vertices.push(a);
                if z == 0 || z == 0x0f {
                    vertices.push(b);
                }
                if w == 0 || w == 0x0f {
                    vertices.push(c);
                }
            }
            edges.push(a);
            edges.push(b);
            edges.push(b);
            edges.push(c);
            edges.push(c);
            edges.push(a);
        }
        out.extend([a, b, c]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct VertexCase {
        count: usize,
        stride: usize,
        version: u8,
        level: u8,
        encoded: String,
        decoded: String,
    }

    #[derive(Deserialize)]
    struct IndexCase {
        name: String,
        count: usize,
        encoded: String,
        decoded: Vec<u32>,
    }

    #[derive(Deserialize)]
    struct Fixture {
        vertices: Vec<VertexCase>,
        indices: Vec<IndexCase>,
    }

    /// The Go meshopt package's testdata/codec.json, which its codec.mjs writes with the client's
    /// encoder.
    fn fixture() -> Fixture {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/meshopt-codec.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn unbase(s: &str) -> Vec<u8> {
        STANDARD.decode(s).unwrap()
    }

    /// Vertices the client's encoder wrote, in either version and at each level, decode as they
    /// began.
    #[test]
    fn decodes_vertices_the_client_writes() {
        let f = fixture();
        assert!(f.vertices.len() >= 10, "only {} vertex cases", f.vertices.len());
        for c in &f.vertices {
            let got = decode_vertex_buffer(c.count, c.stride, &unbase(&c.encoded)).unwrap_or_else(|e| {
                panic!(
                    "{} of {}, version {} level {}: {e}",
                    c.count, c.stride, c.version, c.level
                )
            });
            assert!(
                got == unbase(&c.decoded),
                "{} of {}, version {} level {}",
                c.count,
                c.stride,
                c.version,
                c.level
            );
        }
    }

    /// Triangles the client's encoder wrote decode as they began, indices past 16 bits too.
    #[test]
    fn decodes_indices_the_client_writes() {
        for c in fixture().indices {
            assert_eq!(
                decode_index_buffer(c.count, &unbase(&c.encoded)).unwrap(),
                c.decoded,
                "{}",
                c.name
            );
        }
    }

    /// Cut short, or not the codec's, the bytes are refused with an error, never a panic.
    #[test]
    fn refuses_broken_data() {
        let f = fixture();
        let v = f.vertices.last().unwrap();
        let encoded = unbase(&v.encoded);
        for cut in [0, 1, 5, encoded.len() / 2, encoded.len() - 1] {
            assert!(
                decode_vertex_buffer(v.count, v.stride, &encoded[..cut]).is_err(),
                "cut to {cut}"
            );
        }
        assert!(decode_vertex_buffer(v.count, 6, &encoded).is_err());
        assert!(decode_vertex_buffer(v.count + 1, v.stride, &encoded).is_err());
        let i = f.indices.last().unwrap();
        let indices = unbase(&i.encoded);
        for cut in [0, 1, indices.len() / 2] {
            assert!(
                decode_index_buffer(i.count, &indices[..cut]).is_err(),
                "indices cut to {cut}"
            );
        }
        assert!(decode_index_buffer(i.count, &encoded).is_err());
        assert!(decode_index_buffer(4, &indices).is_err());
    }
}
