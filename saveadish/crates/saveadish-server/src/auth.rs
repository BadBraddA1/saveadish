use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::Sha256;
use subtle_eq::constant_time_eq;

const ITERATIONS: u32 = 210_000;

pub fn hash_password(password: &str) -> String {
    let mut salt_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt_bytes);
    let salt = hex::encode(salt_bytes);
    let digest = pbkdf2_digest(password, &salt);
    format!("pbkdf2${salt}${digest}")
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    let mut parts = stored.splitn(3, '$');
    let scheme = parts.next().unwrap_or("");
    let salt = parts.next().unwrap_or("");
    let digest = parts.next().unwrap_or("");
    if scheme != "pbkdf2" || salt.is_empty() || digest.is_empty() {
        return false;
    }
    let check = pbkdf2_digest(password, salt);
    constant_time_eq(check.as_bytes(), digest.as_bytes())
}

fn pbkdf2_digest(password: &str, salt: &str) -> String {
    let mut buf = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt.as_bytes(), ITERATIONS, &mut buf);
    hex::encode(buf)
}

pub fn random_token(nbytes: usize) -> String {
    let mut bytes = vec![0u8; nbytes];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn session_token() -> String {
    random_token(32)
}

pub fn invite_token() -> String {
    random_token(18)
}

pub fn import_id() -> String {
    random_token(12)
}

pub fn photo_name() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("{}.jpg", hex::encode(bytes))
}

mod subtle_eq {
    pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
        if left.len() != right.len() {
            return false;
        }
        let mut diff = 0u8;
        for (a, b) in left.iter().zip(right.iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }
}
