//! Option-returning big-endian reads for the layout tables. A short or
//! malformed table makes a lookup fail to match; it never panics.

pub(crate) fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    let b = d.get(o..o.checked_add(2)?)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

pub(crate) fn i16_at(d: &[u8], o: usize) -> Option<i16> {
    u16_at(d, o).map(|v| v as i16)
}

pub(crate) fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    let b = d.get(o..o.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn tag_at(d: &[u8], o: usize) -> Option<[u8; 4]> {
    let b = d.get(o..o.checked_add(4)?)?;
    Some([b[0], b[1], b[2], b[3]])
}
