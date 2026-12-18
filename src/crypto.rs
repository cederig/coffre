//! Chiffrement du coffre : Argon2id (dérivation de clé) + XChaCha20-Poly1305 (AEAD).
//!
//! Format du fichier (tout l'en-tête est authentifié en tant qu'AAD) :
//!
//! ```text
//! magic      8 octets  "COFFRE\0\x01"
//! m_cost     u32 LE    mémoire Argon2 en KiB
//! t_cost     u32 LE    nombre d'itérations
//! p_cost     u32 LE    parallélisme
//! salt       16 octets
//! nonce      24 octets
//! ciphertext reste du fichier (JSON chiffré + tag Poly1305)
//! ```

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::Rng;
use rand::rand_core::UnwrapErr;
use rand::rngs::SysRng;
use zeroize::{Zeroize, ZeroizeOnDrop};

const MAGIC: &[u8; 8] = b"COFFRE\0\x01";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const HEADER_LEN: usize = MAGIC.len() + 12 + SALT_LEN + NONCE_LEN;

/// Paramètres Argon2id par défaut : 64 MiB, 3 passes, 1 voie.
const DEFAULT_M_COST: u32 = 64 * 1024;
const DEFAULT_T_COST: u32 = 3;
const DEFAULT_P_COST: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    InvalidFormat,
    WrongPassword,
    Kdf,
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CryptoError::InvalidFormat => write!(f, "Ce fichier n'est pas un coffre valide"),
            CryptoError::WrongPassword => write!(f, "Mot de passe incorrect"),
            CryptoError::Kdf => write!(f, "Erreur lors de la dérivation de la clé"),
        }
    }
}

/// Clé dérivée du mot de passe maître, effacée de la mémoire à la destruction.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey {
    key: [u8; 32],
    #[zeroize(skip)]
    params: KdfParams,
}

#[derive(Debug, Clone, Copy)]
struct KdfParams {
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
    salt: [u8; SALT_LEN],
}

impl std::fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MasterKey(***)")
    }
}

impl MasterKey {
    /// Dérive une nouvelle clé avec un sel aléatoire (création ou changement de mot de passe).
    pub fn create(password: &str) -> Result<Self, CryptoError> {
        let mut salt = [0u8; SALT_LEN];
        UnwrapErr(SysRng).fill_bytes(&mut salt);

        Self::derive(
            password,
            KdfParams {
                m_cost: DEFAULT_M_COST,
                t_cost: DEFAULT_T_COST,
                p_cost: DEFAULT_P_COST,
                salt,
            },
        )
    }

    fn derive(password: &str, params: KdfParams) -> Result<Self, CryptoError> {
        let argon_params = Params::new(params.m_cost, params.t_cost, params.p_cost, Some(32))
            .map_err(|_| CryptoError::InvalidFormat)?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);

        let mut key = [0u8; 32];
        argon
            .hash_password_into(password.as_bytes(), &params.salt, &mut key)
            .map_err(|_| CryptoError::Kdf)?;

        Ok(Self { key, params })
    }

    /// Chiffre `plaintext` et renvoie le contenu complet du fichier.
    pub fn seal(&self, plaintext: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; NONCE_LEN];
        UnwrapErr(SysRng).fill_bytes(&mut nonce);

        let mut out = Vec::with_capacity(HEADER_LEN + plaintext.len() + 16);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.params.m_cost.to_le_bytes());
        out.extend_from_slice(&self.params.t_cost.to_le_bytes());
        out.extend_from_slice(&self.params.p_cost.to_le_bytes());
        out.extend_from_slice(&self.params.salt);
        out.extend_from_slice(&nonce);

        let cipher = XChaCha20Poly1305::new(as_array::<Key>(&self.key));
        let ciphertext = cipher
            .encrypt(
                as_array::<XNonce>(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &out,
                },
            )
            .expect("le chiffrement XChaCha20-Poly1305 ne peut pas échouer");

        out.extend_from_slice(&ciphertext);
        out
    }
}

/// Vue d'une tranche d'octets comme clé ou nonce, sans copie (la clé n'est pas dupliquée en mémoire).
/// Les tailles sont fixées par le format : une erreur ici serait un bug.
fn as_array<'a, T>(bytes: &'a [u8]) -> &'a T
where
    &'a T: TryFrom<&'a [u8]>,
{
    bytes.try_into().ok().expect("taille de clé ou de nonce invalide")
}

/// Vérifie rapidement que des données ressemblent à un fichier de coffre.
pub fn looks_like_vault(data: &[u8]) -> bool {
    data.len() >= HEADER_LEN + 16 && &data[..MAGIC.len()] == MAGIC
}

/// Déchiffre un fichier de coffre et renvoie la clé (pour les sauvegardes suivantes)
/// ainsi que le contenu en clair.
pub fn open(password: &str, data: &[u8]) -> Result<(MasterKey, Vec<u8>), CryptoError> {
    if !looks_like_vault(data) {
        return Err(CryptoError::InvalidFormat);
    }

    let read_u32 = |offset: usize| {
        u32::from_le_bytes(data[offset..offset + 4].try_into().expect("4 octets"))
    };
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&data[20..20 + SALT_LEN]);

    let params = KdfParams {
        m_cost: read_u32(8),
        t_cost: read_u32(12),
        p_cost: read_u32(16),
        salt,
    };

    // Garde-fou contre un fichier forgé demandant une quantité de mémoire absurde.
    if params.m_cost > 2 * 1024 * 1024 || params.t_cost > 100 || params.p_cost > 16 {
        return Err(CryptoError::InvalidFormat);
    }

    let key = MasterKey::derive(password, params)?;
    let (header, ciphertext) = data.split_at(HEADER_LEN);
    let nonce = &header[HEADER_LEN - NONCE_LEN..];

    let cipher = XChaCha20Poly1305::new(as_array::<Key>(&key.key));
    let plaintext = cipher
        .decrypt(
            as_array::<XNonce>(nonce),
            Payload {
                msg: ciphertext,
                aad: header,
            },
        )
        .map_err(|_| CryptoError::WrongPassword)?;

    Ok((key, plaintext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let key = MasterKey::create("correct horse").unwrap();
        let sealed = key.seal(b"secret");
        let (_, plain) = open("correct horse", &sealed).unwrap();
        assert_eq!(plain, b"secret");
    }

    #[test]
    fn wrong_password() {
        let key = MasterKey::create("correct horse").unwrap();
        let sealed = key.seal(b"secret");
        assert_eq!(
            open("battery staple", &sealed).unwrap_err(),
            CryptoError::WrongPassword
        );
    }

    /// Coffre créé avec argon2 0.5 et chacha20poly1305 0.10 (décembre 2026) : il doit
    /// toujours s'ouvrir, quelles que soient les versions des bibliothèques de chiffrement.
    #[test]
    fn opens_reference_vault() {
        let data = include_bytes!("testdata/reference-v1.coffre");
        let (_, plain) = open("référence-coffre-2026", data).unwrap();
        assert_eq!(
            String::from_utf8(plain).unwrap(),
            r#"{"titre":"Coffre de référence","entrées":["é","€","🔑"]}"#
        );
        assert_eq!(
            open("mauvais mot de passe", data).unwrap_err(),
            CryptoError::WrongPassword
        );
    }

    #[test]
    fn tampered_header_is_rejected() {
        let key = MasterKey::create("pw").unwrap();
        let mut sealed = key.seal(b"secret");
        sealed[25] ^= 1; // un octet du sel
        assert!(open("pw", &sealed).is_err());
    }
}

