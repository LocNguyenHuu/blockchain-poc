// crypto.rs — Ed25519 keypair generation, signing, and verification.
//
// Ed25519 is a modern elliptic-curve signature scheme. It is used here
// to let wallet owners cryptographically prove that they authorized a
// transaction. All keys and signatures are hex-encoded strings for easy
// JSON transport and display.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;

use crate::error::AppError;

/// Generates a new Ed25519 keypair.
///
/// Returns `(public_key_hex, private_key_hex)`. The private key must be
/// kept secret — it allows signing transactions on behalf of this wallet.
pub fn generate_keypair() -> (String, String) {
    let signing_key = SigningKey::generate(&mut OsRng);
    let verifying_key = signing_key.verifying_key();

    let public_hex = hex::encode(verifying_key.as_bytes());
    let private_hex = hex::encode(signing_key.as_bytes());

    (public_hex, private_hex)
}

/// Signs a message using a private key.
///
/// # Arguments
/// * `private_key_hex` - The signer's private key as a hex string
/// * `message` - The message to sign (arbitrary string, usually transaction content)
///
/// Returns the Ed25519 signature as a hex string.
pub fn sign(private_key_hex: &str, message: &str) -> Result<String, AppError> {
    let key_bytes = hex::decode(private_key_hex)
        .map_err(|e| AppError::CryptoError(format!("Invalid private key hex: {}", e)))?;

    let key_array: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| AppError::CryptoError("Private key must be 32 bytes".to_string()))?;

    let signing_key = SigningKey::from_bytes(&key_array);
    let signature: Signature = signing_key.sign(message.as_bytes());

    Ok(hex::encode(signature.to_bytes()))
}

/// Verifies an Ed25519 signature against a message and public key.
///
/// Returns true if the signature is valid for the given message and public key.
/// Returns false if invalid. Returns an error if the key or signature bytes
/// are malformed.
pub fn verify(public_key_hex: &str, message: &str, signature_hex: &str) -> Result<bool, AppError> {
    let key_bytes = hex::decode(public_key_hex)
        .map_err(|e| AppError::CryptoError(format!("Invalid public key hex: {}", e)))?;

    let sig_bytes = hex::decode(signature_hex)
        .map_err(|e| AppError::CryptoError(format!("Invalid signature hex: {}", e)))?;

    let key_array: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| AppError::CryptoError("Public key must be 32 bytes".to_string()))?;

    let sig_array: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| AppError::CryptoError("Signature must be 64 bytes".to_string()))?;

    let verifying_key = VerifyingKey::from_bytes(&key_array)
        .map_err(|e| AppError::CryptoError(format!("Invalid public key: {}", e)))?;

    let signature = Signature::from_bytes(&sig_array);

    Ok(verifying_key.verify(message.as_bytes(), &signature).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify_round_trip() {
        let (public_hex, private_hex) = generate_keypair();
        let message = "hello blockchain";
        let signature = sign(&private_hex, message).unwrap();
        let valid = verify(&public_hex, message, &signature).unwrap();
        assert!(valid, "Signature should verify correctly");
    }

    #[test]
    fn wrong_message_fails_verification() {
        let (public_hex, private_hex) = generate_keypair();
        let signature = sign(&private_hex, "original message").unwrap();
        let valid = verify(&public_hex, "different message", &signature).unwrap();
        assert!(!valid, "Signature should not verify for a different message");
    }
}
