use ed25519_dalek::{SigningKey, VerifyingKey};
use rand::RngCore;
use rand::rngs::OsRng;
use std::path::Path;

/// Генерирует новую пару ключей.
pub fn generate_keypair() -> SigningKey {
    let mut secret = [0u8; 32];
    OsRng.fill_bytes(&mut secret);
    SigningKey::from_bytes(&secret)
}

/// Сохраняет приватный ключ в файл.
pub fn save_key(key: &SigningKey, path: &Path) -> std::io::Result<()> {
    std::fs::write(path, key.to_bytes())
}

/// Загружает приватный ключ из файла.
pub fn load_key(path: &Path) -> std::io::Result<SigningKey> {
    let bytes = std::fs::read(path)?;

    if bytes.len() != 32 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid key length",
        ));
    }

    let mut key_bytes = [0u8; 32];
    key_bytes.copy_from_slice(&bytes);
    Ok(SigningKey::from_bytes(&key_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn keypair_roundtrip() {
        let key = generate_keypair();
        let pubkey = key.verifying_key();

        //let path = PathBuf::from("/tmp/test.key");
        let path = PathBuf::from("D:/Prog/funtix/test.key");

        save_key(&key, &path).unwrap();

        let loaded = load_key(&path).unwrap();
        assert_eq!(loaded.verifying_key(), pubkey);

        std::fs::remove_file(path).ok();
    }
}
