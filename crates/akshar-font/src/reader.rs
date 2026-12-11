//! Bounds-checked big-endian reader. Every read past the end is an error,
//! never a panic, so malformed fonts cannot crash the engine.

use crate::{Error, Tag};

#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self::at(data, 0)
    }

    pub fn at(data: &'a [u8], pos: usize) -> Self {
        Reader { data, pos }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).ok_or(Error::UnexpectedEnd)?;
        let bytes = self.data.get(self.pos..end).ok_or(Error::UnexpectedEnd)?;
        self.pos = end;
        Ok(bytes)
    }

    pub fn skip(&mut self, n: usize) -> Result<(), Error> {
        self.take(n).map(|_| ())
    }

    pub fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16(&mut self) -> Result<i16, Error> {
        let b = self.take(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32, Error> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn tag(&mut self) -> Result<Tag, Error> {
        let b = self.take(4)?;
        Ok([b[0], b[1], b[2], b[3]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_big_endian_values_in_order() {
        let data = [
            0x12, 0x34, 0xFF, 0xFE, 0, 0, 1, 0, b'c', b'm', b'a', b'p', 7,
        ];
        let mut r = Reader::new(&data);
        assert_eq!(r.u16(), Ok(0x1234));
        assert_eq!(r.i16(), Ok(-2));
        assert_eq!(r.u32(), Ok(0x100));
        assert_eq!(r.tag(), Ok(*b"cmap"));
        assert_eq!(r.u8(), Ok(7));
        assert_eq!(r.pos(), data.len());
    }

    #[test]
    fn reading_past_the_end_is_an_error() {
        let mut r = Reader::new(&[1]);
        assert_eq!(r.u16(), Err(Error::UnexpectedEnd));
        assert_eq!(Reader::at(&[1, 2], 5).u8(), Err(Error::UnexpectedEnd));
        assert_eq!(Reader::new(&[]).skip(usize::MAX), Err(Error::UnexpectedEnd));
    }
}
