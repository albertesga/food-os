//! Imagen de una comida como data URL (`data:image/…;base64,…`). Validación y base64 sin dependencias.
use crate::error::{AppError, AppResult};

pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MIMES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for k in 0..4 {
            if k <= c.len() {
                out.push(ALPHABET[((n >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn decode(s: &str) -> Option<Vec<u8>> {
    let s = s.as_bytes();
    if !s.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| ALPHABET.iter().position(|&a| a == c).map(|p| p as u32);
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for (i, q) in s.chunks(4).enumerate() {
        let last = i == s.len() / 4 - 1;
        let pad = q.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &q[..4 - pad] {
            n = (n << 6) | val(c)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

/// Comprueba la firma del formato (no se confía en el MIME declarado).
fn sniff(mime: &str, d: &[u8]) -> bool {
    match mime {
        "image/jpeg" => d.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => d.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/webp" => d.len() >= 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP",
        _ => false,
    }
}

/// Valida un data URL y devuelve (mime, bytes).
pub fn parse_data_url(url: &str) -> AppResult<(String, Vec<u8>)> {
    let err = |m: &str| AppError::validation("image", m.to_string());
    if url.len() > MAX_IMAGE_BYTES * 4 / 3 + 64 {
        return Err(err("La imagen supera 2 MB."));
    }
    let rest = url
        .strip_prefix("data:")
        .ok_or_else(|| err("Formato de imagen no válido."))?;
    let (mime, b64) = rest
        .split_once(";base64,")
        .ok_or_else(|| err("Formato de imagen no válido."))?;
    if !MIMES.contains(&mime) {
        return Err(err("Solo se admiten imágenes JPEG, PNG o WebP."));
    }
    let data = decode(b64).ok_or_else(|| err("La imagen no está bien codificada."))?;
    if data.len() > MAX_IMAGE_BYTES {
        return Err(err("La imagen supera 2 MB."));
    }
    if !sniff(mime, &data) {
        return Err(err(
            "El contenido no corresponde a una imagen JPEG, PNG o WebP.",
        ));
    }
    Ok((mime.to_string(), data))
}

pub fn to_data_url(mime: &str, data: &[u8]) -> String {
    format!("data:{mime};base64,{}", encode(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        for s in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
            assert_eq!(decode(&encode(s)).unwrap(), s);
        }
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert!(decode("Zm8").is_none());
        assert!(decode("Zm=8").is_none());
    }

    #[test]
    fn valida_data_url() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        let url = to_data_url("image/png", &png);
        assert_eq!(
            parse_data_url(&url).unwrap(),
            ("image/png".into(), png.to_vec())
        );
        assert!(parse_data_url(&to_data_url("image/gif", b"GIF89a")).is_err());
        assert!(parse_data_url(&to_data_url("image/jpeg", &png)).is_err());
        assert!(parse_data_url("http://x/y.png").is_err());
        let big = vec![0xFFu8; MAX_IMAGE_BYTES + 3];
        assert!(parse_data_url(&to_data_url("image/jpeg", &big)).is_err());
    }
}
