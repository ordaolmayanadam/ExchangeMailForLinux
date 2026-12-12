//! Made-up directory photos (C# `DemoPhoto`): a light head-and-shoulders shape on a colour taken from the address.
//! Only some people have one, as in a real directory, so rows show both photos and initials.

const SIZE: usize = 64;

const COLORS: [(u8, u8, u8); 6] = [(0x5B, 0x6E, 0x8C), (0x7A, 0x5C, 0x4A), (0x4F, 0x7A, 0x5E), (0x8C, 0x5B, 0x76), (0x6B, 0x62, 0x8F), (0x4A, 0x72, 0x80)];

/// The person's photo as PNG, or none (a third of the directory has none).
pub fn photo_for(address: &str) -> Option<Vec<u8>> {
    let hash = hash(address);
    if hash.is_multiple_of(3) {
        return None;
    }
    let (r, g, b) = COLORS[(hash / 3 % COLORS.len() as u32) as usize];
    let lighter = |c: u8| (u32::from(c) + (255 - u32::from(c)) * 3 / 5) as u8;
    let mut raw = Vec::with_capacity(SIZE * (1 + SIZE * 3));
    for y in 0..SIZE as i32 {
        raw.push(0); // each row starts with filter type 0 (none)
        for x in 0..SIZE as i32 {
            let head = (x - 32).pow(2) + (y - 25).pow(2) < 12 * 12;
            let shoulders = y > 40 && f64::from((x - 32).pow(2)) / 520.0 + f64::from((y - 64).pow(2)) / 500.0 < 1.0;
            let light = head || shoulders;
            for c in [r, g, b] {
                raw.push(if light { lighter(c) } else { c });
            }
        }
    }
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&(SIZE as u32).to_be_bytes());
    header.extend_from_slice(&(SIZE as u32).to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits per channel, RGB
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &zlib_stored(&raw));
    chunk(&mut png, b"IEND", &[]);
    Some(png)
}

/// FNV-1a: the same photo for an address on every run, whatever its case.
fn hash(s: &str) -> u32 {
    let mut h = 2_166_136_261u32;
    for c in s.to_lowercase().encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16_777_619);
    }
    h
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let crc = crc32(&png[start..]);
    png.extend_from_slice(&crc.to_be_bytes());
}

/// zlib without compression (stored blocks): a few kilobytes per photo, no deflate needed.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = data.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        out.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_people_have_a_photo_the_same_on_every_run() {
        let addresses = ["elif.yildiz@kuzeylojistik.example", "mert.aydin@kuzeylojistik.example", "can.ozturk@kuzeylojistik.example",
            "ayse.demir@kuzeylojistik.example", "burak.sahin@kuzeylojistik.example", "selin.koc@kuzeylojistik.example"];
        let photos: Vec<_> = addresses.iter().map(|a| photo_for(a)).collect();
        assert!(photos.iter().any(Option::is_some));
        assert!(photos.iter().any(Option::is_none));
        let png = photos.iter().flatten().next().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        assert_eq!(photo_for(addresses[0]), photo_for(&addresses[0].to_uppercase()));
    }

    #[test]
    fn the_checksums_are_the_ones_png_asks_for() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
