//! A compact, forward-compatible binary encoding for saved and synced data.
//!
//! Plain values are written back to back (varints, length-prefixed strings). Structs that evolve
//! use **records**: a list of `(field tag, byte length, bytes)` entries. A reader skips tags it
//! doesn't know and defaults fields that are missing, so old saves load in new versions and new
//! saves degrade gracefully in old ones. Field tags are permanent: never reuse a removed tag.
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    UnexpectedEnd,
    InvalidUtf8,
    Overflow,
    Invalid(&'static str),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::UnexpectedEnd => f.write_str("unexpected end of data"),
            DecodeError::InvalidUtf8 => f.write_str("invalid UTF-8"),
            DecodeError::Overflow => f.write_str("number too large"),
            DecodeError::Invalid(what) => write!(f, "invalid {what}"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub type DecodeResult<T> = Result<T, DecodeError>;

/// Upper bound on any length prefix, so corrupt data can't make us allocate gigabytes.
const MAX_LEN: u64 = 16 << 20;

#[derive(Default, Debug, Clone)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn bool(&mut self, v: bool) {
        self.buf.push(v as u8);
    }
    pub fn varint(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.buf.push((v as u8) | 0x80);
            v >>= 7;
        }
        self.buf.push(v as u8);
    }
    pub fn varint_i(&mut self, v: i64) {
        self.varint(((v << 1) ^ (v >> 63)) as u64);
    }
    pub fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn bytes(&mut self, v: &[u8]) {
        self.varint(v.len() as u64);
        self.buf.extend_from_slice(v);
    }
    pub fn str(&mut self, v: &str) {
        self.bytes(v.as_bytes());
    }
    /// Writes one field of a record: tag, length, then whatever `body` writes.
    pub fn field(&mut self, tag: u32, body: impl FnOnce(&mut Writer)) {
        let mut inner = Writer::new();
        body(&mut inner);
        self.varint(tag as u64);
        self.bytes(&inner.buf);
    }
    /// Writes a value implementing [`Codec`].
    pub fn put<T: Codec + ?Sized>(&mut self, v: &T) {
        v.encode(self);
    }
}

#[derive(Debug, Clone)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.pos >= self.buf.len()
    }
    fn take(&mut self, n: usize) -> DecodeResult<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(DecodeError::Overflow)?;
        if end > self.buf.len() {
            return Err(DecodeError::UnexpectedEnd);
        }
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }
    pub fn u8(&mut self) -> DecodeResult<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn bool(&mut self) -> DecodeResult<bool> {
        Ok(self.u8()? != 0)
    }
    pub fn varint(&mut self) -> DecodeResult<u64> {
        let mut out = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.u8()?;
            out |= ((b & 0x7F) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(out);
            }
        }
        Err(DecodeError::Overflow)
    }
    pub fn varint_i(&mut self) -> DecodeResult<i64> {
        let v = self.varint()?;
        Ok(((v >> 1) as i64) ^ -((v & 1) as i64))
    }
    pub fn f32(&mut self) -> DecodeResult<f32> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn f64(&mut self) -> DecodeResult<f64> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(f64::from_le_bytes(a))
    }
    fn len(&mut self) -> DecodeResult<usize> {
        let n = self.varint()?;
        if n > MAX_LEN {
            return Err(DecodeError::Overflow);
        }
        Ok(n as usize)
    }
    pub fn bytes(&mut self) -> DecodeResult<&'a [u8]> {
        let n = self.len()?;
        self.take(n)
    }
    pub fn str(&mut self) -> DecodeResult<String> {
        let b = self.bytes()?;
        String::from_utf8(b.to_vec()).map_err(|_| DecodeError::InvalidUtf8)
    }
    /// Reads every field of a record, calling `on_field(tag, field_reader)`. Fields the callback
    /// doesn't consume fully are fine: each field is length-delimited.
    pub fn record(
        &mut self,
        mut on_field: impl FnMut(u32, &mut Reader<'a>) -> DecodeResult<()>,
    ) -> DecodeResult<()> {
        while !self.is_empty() {
            let tag = self.varint()?;
            let tag = u32::try_from(tag).map_err(|_| DecodeError::Overflow)?;
            let body = self.bytes()?;
            on_field(tag, &mut Reader::new(body))?;
        }
        Ok(())
    }
    /// Reads a value implementing [`Codec`].
    pub fn get<T: Codec>(&mut self) -> DecodeResult<T> {
        T::decode(self)
    }
}

/// A value that can be written and read back.
pub trait Codec: Sized {
    fn encode(&self, w: &mut Writer);
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self>;

    fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode(&mut w);
        w.into_bytes()
    }
    fn from_bytes(bytes: &[u8]) -> DecodeResult<Self> {
        Self::decode(&mut Reader::new(bytes))
    }
}

macro_rules! unsigned_codec {
    ($($t:ty),*) => {$(
        impl Codec for $t {
            fn encode(&self, w: &mut Writer) { w.varint(*self as u64) }
            fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
                <$t>::try_from(r.varint()?).map_err(|_| DecodeError::Overflow)
            }
        }
    )*};
}
macro_rules! signed_codec {
    ($($t:ty),*) => {$(
        impl Codec for $t {
            fn encode(&self, w: &mut Writer) { w.varint_i(*self as i64) }
            fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
                <$t>::try_from(r.varint_i()?).map_err(|_| DecodeError::Overflow)
            }
        }
    )*};
}
unsigned_codec!(u16, u32, u64, usize);
signed_codec!(i16, i32, i64);

impl Codec for u8 {
    fn encode(&self, w: &mut Writer) {
        w.u8(*self)
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        r.u8()
    }
}
impl Codec for bool {
    fn encode(&self, w: &mut Writer) {
        w.bool(*self)
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        r.bool()
    }
}
impl Codec for f32 {
    fn encode(&self, w: &mut Writer) {
        w.f32(*self)
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        r.f32()
    }
}
impl Codec for f64 {
    fn encode(&self, w: &mut Writer) {
        w.f64(*self)
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        r.f64()
    }
}
impl Codec for String {
    fn encode(&self, w: &mut Writer) {
        w.str(self)
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        r.str()
    }
}
impl<T: Codec> Codec for Option<T> {
    fn encode(&self, w: &mut Writer) {
        match self {
            None => w.u8(0),
            Some(v) => {
                w.u8(1);
                v.encode(w);
            }
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        match r.u8()? {
            0 => Ok(None),
            1 => Ok(Some(T::decode(r)?)),
            _ => Err(DecodeError::Invalid("option tag")),
        }
    }
}
impl<T: Codec> Codec for Vec<T> {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.len() as u64);
        for v in self {
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let n = r.len()?;
        // Don't trust `n` for the allocation: each element takes at least one byte.
        let mut out = Vec::with_capacity(n.min(r.buf.len().saturating_sub(r.pos)));
        for _ in 0..n {
            out.push(T::decode(r)?);
        }
        Ok(out)
    }
}
impl<K: Codec + Ord, V: Codec> Codec for BTreeMap<K, V> {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.len() as u64);
        for (k, v) in self {
            k.encode(w);
            v.encode(w);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let n = r.len()?;
        let mut out = BTreeMap::new();
        for _ in 0..n {
            let k = K::decode(r)?;
            let v = V::decode(r)?;
            out.insert(k, v);
        }
        Ok(out)
    }
}
impl<A: Codec, B: Codec> Codec for (A, B) {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
        self.1.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok((A::decode(r)?, B::decode(r)?))
    }
}
impl<A: Codec, B: Codec, C: Codec> Codec for (A, B, C) {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
        self.1.encode(w);
        self.2.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok((A::decode(r)?, B::decode(r)?, C::decode(r)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T: Codec + PartialEq + std::fmt::Debug>(v: T) {
        let bytes = v.to_bytes();
        assert_eq!(T::from_bytes(&bytes).unwrap(), v);
    }

    #[test]
    fn primitives() {
        roundtrip(0u64);
        roundtrip(u64::MAX);
        roundtrip(i64::MIN);
        roundtrip(-1i32);
        roundtrip(300u16);
        roundtrip(true);
        roundtrip(1.5f32);
        roundtrip(-2.25f64);
        roundtrip(String::from("héllo ⚔"));
        roundtrip(Some(5u32));
        roundtrip(None::<u32>);
        roundtrip(vec![1u32, 2, 3]);
        roundtrip((7u8, String::from("x"), -3i64));
        let mut m = BTreeMap::new();
        m.insert(String::from("mining"), (3u32, 40u64));
        roundtrip(m);
    }

    #[test]
    fn small_varints_are_small() {
        assert_eq!(5u32.to_bytes().len(), 1);
        assert_eq!((-1i32).to_bytes().len(), 1);
        assert_eq!(300u32.to_bytes().len(), 2);
    }

    #[test]
    fn truncated_data_errors() {
        let bytes = String::from("hello").to_bytes();
        assert_eq!(String::from_bytes(&bytes[..3]), Err(DecodeError::UnexpectedEnd));
        assert!(Vec::<u64>::from_bytes(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).is_err());
    }

    #[test]
    fn records_skip_unknown_fields() {
        let mut w = Writer::new();
        w.field(1, |w| w.str("kept"));
        w.field(99, |w| w.varint(123_456)); // a field from a newer version
        w.field(2, |w| w.varint(7));
        let bytes = w.into_bytes();

        let mut name = String::new();
        let mut count = 0u64;
        Reader::new(&bytes)
            .record(|tag, r| {
                match tag {
                    1 => name = r.str()?,
                    2 => count = r.varint()?,
                    _ => {}
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(name, "kept");
        assert_eq!(count, 7);
    }
}
