//! verify امضای Ed25519 کانفیگ‌های منتشرشده (فاز ۱، کار 1.2 / F-02)
//!
//! دقیقاً همان قراردادی که اندروید در `lib/services/config_signing.dart`
//! اجرا می‌کند (SIGNING.md در مخزن بک‌اند):
//! - امضا روی بایت‌های خام پاسخ، **قبل از parse**؛ هر بازسازی JSON
//!   امضا را می‌شکند و کانفیگ رد می‌شود.
//! - پیام امضاشده: `b"veloce-xray-config-v1\n" + exact bytes`.
//! - کلید عمومی با `key_id` از روی نقشهٔ پین‌شده انتخاب می‌شود؛
//!   `key_id` ناشناس = رد.
//! - سقف اندازه payload و envelope، مطابق اندروید.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};

/// جداکنندهٔ دامنهٔ امضا — باید با signing.py بک‌اند یکی بماند
pub const SIGNATURE_DOMAIN: &[u8] = b"veloce-xray-config-v1\n";

/// کلیدهای عمومی پین‌شده. هنگام چرخش کلید (فاز ۴)، کلید تازه اینجا
/// اضافه می‌شود **قبل از** اینکه بک‌اند شروع به امضا با آن کند.
pub const PINNED_PUBLIC_KEYS: &[(&str, &str)] = &[
    ("v1", "zlWYw6pzW1l4jg/RcWHTbXuhloq0CdF+R4JLhBbH7tU="),
];

pub const MAX_PAYLOAD_BYTES: usize = 2_000_000;
pub const MAX_ENVELOPE_BYTES: usize = 4_096;
const ED25519_PUBLIC_KEY_BYTES: usize = 32;
const ED25519_SIGNATURE_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureError {
    InvalidPayloadSize,
    InvalidEnvelopeSize,
    MalformedEnvelope,
    UnsupportedVersion,
    UnknownKeyId,
    InvalidHash,
    HashMismatch,
    InvalidSignature,
    SignatureMismatch,
    InvalidPinnedKey,
}

impl std::fmt::Display for SignatureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            SignatureError::InvalidPayloadSize => "invalid_payload_size",
            SignatureError::InvalidEnvelopeSize => "invalid_signature_size",
            SignatureError::MalformedEnvelope => "malformed_envelope",
            SignatureError::UnsupportedVersion => "unsupported_version",
            SignatureError::UnknownKeyId => "unknown_key_id",
            SignatureError::InvalidHash => "invalid_hash",
            SignatureError::HashMismatch => "hash_mismatch",
            SignatureError::InvalidSignature => "invalid_signature",
            SignatureError::SignatureMismatch => "signature_mismatch",
            SignatureError::InvalidPinnedKey => "invalid_public_key",
        };
        f.write_str(name)
    }
}

fn decode_base64(value: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    // STANDARD با پدینگ — همان خروجی signing.py بک‌اند
    base64::engine::general_purpose::STANDARD.decode(value).ok()
}

/// پاکت امضا را روی بایت‌های خام payload بررسی می‌کند.
/// هر عدم تطابق = خطا؛ هیچ مسیری بدون verify به parse نمی‌رسد.
pub fn verify_config_signature(payload: &[u8], envelope: &[u8]) -> Result<(), SignatureError> {
    verify_with_keys(payload, envelope, PINNED_PUBLIC_KEYS)
}

/// همان verify با نقشهٔ کلید تزریقی — برای تست‌ها (کلید آزمایشی) و
/// در آینده برای دورهٔ گذار چرخش کلید.
pub fn verify_with_keys(
    payload: &[u8],
    envelope: &[u8],
    keys: &[(&str, &str)],
) -> Result<(), SignatureError> {
    if payload.is_empty() || payload.len() > MAX_PAYLOAD_BYTES {
        return Err(SignatureError::InvalidPayloadSize);
    }
    if envelope.is_empty() || envelope.len() > MAX_ENVELOPE_BYTES {
        return Err(SignatureError::InvalidEnvelopeSize);
    }

    let decoded: serde_json::Value = serde_json::from_slice(envelope)
        .map_err(|_| SignatureError::MalformedEnvelope)?;
    let obj = decoded.as_object().ok_or(SignatureError::MalformedEnvelope)?;

    if obj.get("version").and_then(|v| v.as_u64()) != Some(1)
        || obj.get("algorithm").and_then(|v| v.as_str()) != Some("ed25519")
    {
        return Err(SignatureError::UnsupportedVersion);
    }

    let key_id = obj
        .get("key_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(SignatureError::UnknownKeyId)?;
    let pinned = keys
        .iter()
        .find(|(id, _)| *id == key_id)
        .map(|(_, key)| *key)
        .ok_or(SignatureError::UnknownKeyId)?;

    let hash_hex = obj
        .get("sha256")
        .and_then(|v| v.as_str())
        .ok_or(SignatureError::InvalidHash)?;
    if hash_hex.len() != 64 || !hash_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(SignatureError::InvalidHash);
    }

    let sig_b64 = obj
        .get("signature")
        .and_then(|v| v.as_str())
        .ok_or(SignatureError::InvalidSignature)?;

    let public_key_bytes = decode_base64(pinned).ok_or(SignatureError::InvalidPinnedKey)?;
    if public_key_bytes.len() != ED25519_PUBLIC_KEY_BYTES {
        return Err(SignatureError::InvalidPinnedKey);
    }
    let signature_bytes = decode_base64(sig_b64).ok_or(SignatureError::InvalidSignature)?;
    if signature_bytes.len() != ED25519_SIGNATURE_BYTES {
        return Err(SignatureError::InvalidSignature);
    }

    // هش روی همان بایت‌های خامی که دانلود شده‌اند محاسبه می‌شود
    let digest: [u8; 32] = Sha256::digest(payload).into();
    let expected = decode_hex(hash_hex).ok_or(SignatureError::InvalidHash)?;
    if !constant_time_eq(&digest, &expected) {
        return Err(SignatureError::HashMismatch);
    }

    let verifying_key = VerifyingKey::from_bytes(
        public_key_bytes.as_slice().try_into().unwrap(),
    )
    .map_err(|_| SignatureError::InvalidPinnedKey)?;
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|_| SignatureError::InvalidSignature)?;

    let mut message = Vec::with_capacity(SIGNATURE_DOMAIN.len() + payload.len());
    message.extend_from_slice(SIGNATURE_DOMAIN);
    message.extend_from_slice(payload);

    verifying_key
        .verify(&message, &signature)
        .map_err(|_| SignatureError::SignatureMismatch)
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if value.len() % 2 != 0 {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).ok())
        .collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    /// کلید آزمایشی با seed ثابت — نقشهٔ کلید تست به همین پین می‌شود.
    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[42u8; 32])
    }

    fn test_key_map() -> Vec<(&'static str, String)> {
        use base64::Engine as _;
        vec![(
            "v1",
            base64::engine::general_purpose::STANDARD
                .encode(test_key().verifying_key().as_bytes()),
        )]
    }

    fn hex_encode(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn b64_encode(bytes: &[u8]) -> String {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    fn envelope_for(payload: &[u8]) -> Vec<u8> {
        let signature = test_key().sign(&[SIGNATURE_DOMAIN, payload].concat());
        serde_json::json!({
            "version": 1,
            "algorithm": "ed25519",
            "key_id": "v1",
            "sha256": hex_encode(&Sha256::digest(payload)),
            "signature": b64_encode(&signature.to_bytes()),
        })
        .to_string()
        .into_bytes()
    }

    fn verify_with_test_key(payload: &[u8], envelope: &[u8]) -> Result<(), SignatureError> {
        let map = test_key_map();
        let refs: Vec<(&str, &str)> = map.iter().map(|(k, v)| (*k, v.as_str())).collect();
        verify_with_keys(payload, envelope, &refs)
    }

    #[test]
    fn valid_signature_verifies() {
        let payload = br#"{"status":"success","xray_config":{}}"#;
        assert!(verify_with_test_key(payload, &envelope_for(payload)).is_ok());
    }

    #[test]
    fn re_serialized_json_breaks_the_signature() {
        // نکتهٔ کلیدی قرارداد: امضا روی بایت‌های خام است. بایت‌های سرور
        // اینجا فاصله دارند؛ اگر کلاینت JSON را بازسازی/فشرده کند،
        // بایت‌ها عوض می‌شوند و امضا باید رد شود.
        let payload = br#"{ "status": "success", "xray_config": {} }"#;
        let envelope = envelope_for(payload);
        let re_serialized: serde_json::Value = serde_json::from_slice(payload).unwrap();
        let compact = re_serialized.to_string();
        assert_ne!(compact.as_bytes(), payload);
        assert!(verify_with_test_key(compact.as_bytes(), &envelope).is_err());
    }

    #[test]
    fn tampered_payload_rejected() {
        let payload = br#"{"status":"success","xray_config":{}}"#;
        let mut tampered = payload.to_vec();
        tampered[0] = b' ';
        assert!(verify_with_test_key(&tampered, &envelope_for(payload)).is_err());
    }

    #[test]
    fn wrong_domain_rejected() {
        let payload = b"hello";
        let signature = test_key().sign(b"veloce-other-domain\nhello");
        let envelope = serde_json::json!({
            "version": 1,
            "algorithm": "ed25519",
            "key_id": "v1",
            "sha256": hex_encode(&Sha256::digest(payload)),
            "signature": b64_encode(&signature.to_bytes()),
        })
        .to_string()
        .into_bytes();
        assert!(verify_with_test_key(payload, &envelope).is_err());
    }

    #[test]
    fn envelope_size_cap() {
        let big = vec![b'a'; MAX_ENVELOPE_BYTES + 1];
        assert_eq!(
            verify_config_signature(b"{}", &big),
            Err(SignatureError::InvalidEnvelopeSize)
        );
    }

    #[test]
    fn payload_size_cap() {
        let big = vec![b'a'; MAX_PAYLOAD_BYTES + 1];
        assert_eq!(
            verify_config_signature(&big, b"{}"),
            Err(SignatureError::InvalidPayloadSize)
        );
    }

    #[test]
    fn malformed_envelope_rejected() {
        assert_eq!(
            verify_config_signature(b"{}", b"not json"),
            Err(SignatureError::MalformedEnvelope)
        );
        assert_eq!(
            verify_config_signature(b"{}", b"[1,2]"),
            Err(SignatureError::MalformedEnvelope)
        );
    }

    #[test]
    fn unsupported_version_rejected() {
        let env = serde_json::json!({"version":2,"algorithm":"ed25519","key_id":"v1","sha256":"","signature":""});
        assert_eq!(
            verify_with_test_key(b"{}", env.to_string().as_bytes()),
            Err(SignatureError::UnsupportedVersion)
        );
        let env = serde_json::json!({"version":1,"algorithm":"rsa","key_id":"v1","sha256":"","signature":""});
        assert_eq!(
            verify_with_test_key(b"{}", env.to_string().as_bytes()),
            Err(SignatureError::UnsupportedVersion)
        );
    }

    #[test]
    fn unknown_key_id_rejected() {
        let env = serde_json::json!({"version":1,"algorithm":"ed25519","key_id":"evil","sha256":"","signature":""});
        assert_eq!(
            verify_with_test_key(b"{}", env.to_string().as_bytes()),
            Err(SignatureError::UnknownKeyId)
        );
        // key_id خالی یا ناموجود
        let env = serde_json::json!({"version":1,"algorithm":"ed25519","sha256":"","signature":""});
        assert_eq!(
            verify_with_test_key(b"{}", env.to_string().as_bytes()),
            Err(SignatureError::UnknownKeyId)
        );
    }

    #[test]
    fn invalid_hash_rejected() {
        let payload = b"data";
        let signature = test_key().sign(&[SIGNATURE_DOMAIN, payload].concat());
        let base = |hash: &str| {
            serde_json::json!({
                "version": 1,
                "algorithm": "ed25519",
                "key_id": "v1",
                "sha256": hash,
                "signature": b64_encode(&signature.to_bytes()),
            })
            .to_string()
            .into_bytes()
        };
        // هش غیر hex / طول غلط
        assert_eq!(
            verify_with_test_key(payload, &base("zz")),
            Err(SignatureError::InvalidHash)
        );
        // هش درست‌فرمت اما نادرست
        let wrong = "0".repeat(64);
        assert_eq!(
            verify_with_test_key(payload, &base(&wrong)),
            Err(SignatureError::HashMismatch)
        );
    }

    #[test]
    fn invalid_signature_rejected() {
        let payload = b"data";
        let wrong_sig = [7u8; 64];
        let env = serde_json::json!({
            "version": 1,
            "algorithm": "ed25519",
            "key_id": "v1",
            "sha256": hex_encode(&Sha256::digest(payload)),
            "signature": b64_encode(&wrong_sig),
        })
        .to_string()
        .into_bytes();
        let err = verify_with_test_key(payload, &env).unwrap_err();
        assert!(matches!(
            err,
            SignatureError::InvalidSignature | SignatureError::SignatureMismatch
        ));
    }

    #[test]
    fn pinned_v1_key_matches_backend_contract() {
        let (id, key) = PINNED_PUBLIC_KEYS[0];
        assert_eq!(id, "v1");
        let bytes = decode_base64(key).unwrap();
        assert_eq!(bytes.len(), 32);
        // کلید پین‌شده باید با SIGNING.md بک‌اند یکی بماند
        assert_eq!(key, "zlWYw6pzW1l4jg/RcWHTbXuhloq0CdF+R4JLhBbH7tU=");
    }

    #[test]
    fn unsigned_or_empty_input_rejected() {
        assert_eq!(
            verify_config_signature(b"", b"{}"),
            Err(SignatureError::InvalidPayloadSize)
        );
        assert_eq!(
            verify_config_signature(b"{}", b""),
            Err(SignatureError::InvalidEnvelopeSize)
        );
    }
}
