pub fn write_u32(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

pub fn write_u64(buf: &mut Vec<u8>, value: u64) {
    buf.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_u32_little_endian() {
        let mut buf = Vec::new();
        write_u32(&mut buf, 1);
        assert_eq!(buf, vec![1, 0, 0, 0]);
    }
}
