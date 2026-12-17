//! Password hashes. Every hash written is Argon2id in the PHC string format,
//! with a random salt from the operating system's generator. A bcrypt hash
//! written before is still read, and replaced at the member's next sign-in.
//!
//! These run on a blocking thread under a hashing permit; nothing here logs.
use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{
        PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
        rand_core::{OsRng, RngCore},
    },
};

/// Argon2id with 19 MiB of memory, two passes and one lane: the first
/// configuration the OWASP Password Storage Cheat Sheet gives for Argon2id,
/// which it presents as equal in strength to its others. Hashing has two
/// slots (`HASHING_SLOTS`), so at most about 40 MiB is ever spent on it.
const MEMORY_KIB: u32 = 19 * 1024;
const PASSES: u32 = 2;
const LANES: u32 = 1;
/// Bytes of salt, the length the PHC format recommends.
const SALT_BYTES: usize = 16;
/// The bcrypt cost hashes were written with. A stored bcrypt hash is read up
/// to two steps above it (four times the work); anything costlier is no hash
/// this service wrote, and checking it could hold a hashing slot for minutes.
const BCRYPT_COST: u32 = 12;
/// What an unknown email is checked against, so that it takes as long as a
/// member's password: a hash, with today's parameters, of a random value that
/// was not kept.
const DUMMY: &str = "$argon2id$v=19$m=19456,t=2,p=1$fKAs/fqvmWPkv47m+YAFUA$pEJL1E65I+1g+gKtLh3xUrlQoHjp+/z/uGztPktua2w";

fn hasher() -> Option<Argon2<'static>> {
    let params = Params::new(MEMORY_KIB, PASSES, LANES, None).ok()?;
    Some(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// A new hash of `password`. `None` only if the operating system gives no
/// random bytes.
pub(super) fn hash(password: &[u8]) -> Option<String> {
    let mut salt = [0u8; SALT_BYTES];
    OsRng.try_fill_bytes(&mut salt).ok()?;
    let salt = SaltString::encode_b64(&salt).ok()?;
    let hash = hasher()?.hash_password(password, &salt).ok()?;
    Some(hash.to_string())
}

/// What a sign-in's password turned out to be.
#[derive(Debug, PartialEq)]
pub(super) enum Check {
    /// Right, and stored the way a new hash would be.
    Valid,
    /// Right, and stored some other way: this hash replaces it.
    Replace(String),
    /// Wrong, or there is nothing it could be right for.
    Invalid,
}

/// Checks `password` against the stored hash. With nothing stored (no such
/// account), or a stored value that is no hash this service writes, the same
/// work is done against `DUMMY` and the answer is `Invalid`.
pub(super) fn check(password: &[u8], stored: Option<&str>) -> Check {
    let Some(stored) = stored else {
        return refuse(password);
    };
    if let Some(argon2) = argon2id(stored) {
        if !verify(password, &argon2) {
            return Check::Invalid;
        }
        if current(&argon2) {
            return Check::Valid;
        }
        return hash(password).map_or(Check::Valid, Check::Replace);
    }
    if bcrypt_cost(stored).is_some_and(|cost| cost <= BCRYPT_COST + 2) {
        if !bcrypt::verify(password, stored).unwrap_or(false) {
            return Check::Invalid;
        }
        // bcrypt reads only the first 72 bytes. For a password that long the
        // one typed may differ from the one chosen after those bytes, and a
        // hash of what was typed would lock the member out of their own.
        if password.len() >= 72 {
            return Check::Valid;
        }
        return hash(password).map_or(Check::Valid, Check::Replace);
    }
    refuse(password)
}

/// The work of a check, for a sign-in that cannot succeed.
fn refuse(password: &[u8]) -> Check {
    if let Some(dummy) = argon2id(DUMMY) {
        verify(password, &dummy);
    }
    Check::Invalid
}

/// A stored Argon2id hash whose cost a sign-in can afford: at most four
/// times today's memory and four times today's work. Only this service
/// writes the column, so anything more is no hash it wrote, and checking it
/// could take the memory of the whole container.
fn argon2id(stored: &str) -> Option<PasswordHash<'_>> {
    let hash = PasswordHash::new(stored).ok()?;
    if hash.algorithm != Algorithm::Argon2id.ident() {
        return None;
    }
    let params = Params::try_from(&hash).ok()?;
    let work = u64::from(params.m_cost()) * u64::from(params.t_cost());
    (params.m_cost() <= 4 * MEMORY_KIB
        && work <= 4 * u64::from(MEMORY_KIB) * u64::from(PASSES)
        && params.p_cost() <= 4 * LANES)
        .then_some(hash)
}

fn verify(password: &[u8], hash: &PasswordHash<'_>) -> bool {
    hasher().is_some_and(|argon2| argon2.verify_password(password, hash).is_ok())
}

/// Whether a hash is what a new one would be: Argon2id with today's
/// parameters and version.
fn current(hash: &PasswordHash<'_>) -> bool {
    hash.version == Some(Version::V0x13.into())
        && Params::try_from(hash)
            .is_ok_and(|p| p.m_cost() == MEMORY_KIB && p.t_cost() == PASSES && p.p_cost() == LANES)
}

/// The cost of a bcrypt hash (`$2a$`, `$2b$`, `$2x$` or `$2y$`).
fn bcrypt_cost(stored: &str) -> Option<u32> {
    let rest = ["$2a$", "$2b$", "$2x$", "$2y$"]
        .iter()
        .find_map(|prefix| stored.strip_prefix(prefix))?;
    let (cost, _) = rest.split_once('$')?;
    (cost.len() == 2).then(|| cost.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_hash_is_argon2id_with_todays_parameters_and_its_own_salt() {
        let first = hash(b"correct horse battery staple").unwrap();
        let second = hash(b"correct horse battery staple").unwrap();
        assert!(
            first.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{first}"
        );
        assert_ne!(first, second);
        let parsed = PasswordHash::new(&first).unwrap();
        assert_eq!(parsed.salt.unwrap().as_str().len(), 22);
        assert!(current(&parsed));
        assert_eq!(
            check(b"correct horse battery staple", Some(&first)),
            Check::Valid
        );
        assert_eq!(
            check(b"correct horse battery stapl", Some(&first)),
            Check::Invalid
        );
    }

    #[test]
    fn the_dummy_costs_what_a_members_hash_costs() {
        let dummy = PasswordHash::new(DUMMY).unwrap();
        assert!(current(&dummy), "regenerate DUMMY with today's parameters");
        assert!(argon2id(DUMMY).is_some());
        assert_eq!(check(b"anything", None), Check::Invalid);
    }

    #[test]
    fn a_bcrypt_hash_is_read_and_replaced() {
        let old = bcrypt::hash("previous-password", 4).unwrap();
        let Check::Replace(new) = check(b"previous-password", Some(&old)) else {
            panic!("a right password on bcrypt is replaced");
        };
        assert_eq!(check(b"previous-password", Some(&new)), Check::Valid);
        assert_eq!(check(b"wrong-password", Some(&old)), Check::Invalid);
        // Every prefix bcrypt has written is read.
        for prefix in ["$2a$", "$2y$"] {
            let other = old.replacen("$2b$", prefix, 1);
            assert!(matches!(
                check(b"previous-password", Some(&other)),
                Check::Replace(_)
            ));
        }
        // Past 72 bytes bcrypt cannot tell what was typed from what was chosen.
        let long = "p".repeat(72);
        let stored = bcrypt::hash(&long, 4).unwrap();
        let typed = format!("{long}-and-more");
        assert_eq!(check(typed.as_bytes(), Some(&stored)), Check::Valid);
        assert_eq!(check(long.as_bytes(), Some(&stored)), Check::Valid);
    }

    #[test]
    fn older_argon2_parameters_are_replaced_and_costly_ones_not_read() {
        let older = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(12 * 1024, 3, 1, None).unwrap(),
        );
        let salt = SaltString::encode_b64(&[7; SALT_BYTES]).unwrap();
        let stored = older
            .hash_password(b"pw-123456", &salt)
            .unwrap()
            .to_string();
        assert!(matches!(
            check(b"pw-123456", Some(&stored)),
            Check::Replace(_)
        ));
        assert_eq!(check(b"pw-12345", Some(&stored)), Check::Invalid);
        // Parameters no hash of this service has: refused, not computed.
        for (memory, passes, lanes) in [
            (4 * MEMORY_KIB + 1, 1, 1),
            (MEMORY_KIB, 9, 1),
            (MEMORY_KIB, 1, 5),
        ] {
            let costly = format!(
                "$argon2id$v=19$m={memory},t={passes},p={lanes}$fKAs/fqvmWPkv47m+YAFUA$pEJL1E65I+1g+gKtLh3xUrlQoHjp+/z/uGztPktua2w"
            );
            assert!(argon2id(&costly).is_none(), "{costly}");
            assert_eq!(check(b"anything", Some(&costly)), Check::Invalid);
        }
    }

    #[test]
    fn a_stored_value_that_is_no_hash_signs_nobody_in() {
        for stored in [
            "",
            "x",
            "hash",
            "generated-hash",
            "$argon2id$",
            "$argon2id$v=19$m=19456,t=2,p=1$bm90LWJhc2U2NA$",
            "$argon2i$v=19$m=19456,t=2,p=1$fKAs/fqvmWPkv47m+YAFUA$pEJL1E65I+1g+gKtLh3xUrlQoHjp+/z/uGztPktua2w",
            "$argon2d$v=19$m=19456,t=2,p=1$fKAs/fqvmWPkv47m+YAFUA$pEJL1E65I+1g+gKtLh3xUrlQoHjp+/z/uGztPktua2w",
            "$2b$12$short",
            "$2b$31$W9hvWY.AzADjiOxOnDiKGeGI60UxXmpvyRXqng9VbDSNFaqFDhs4O",
            "$2b$1$W9hvWY.AzADjiOxOnDiKGeGI60UxXmpvyRXqng9VbDSNFaqFDhs4O",
            "$scrypt$ln=15,r=8,p=1$c2FsdA$aGFzaA",
            "plain-text-password",
        ] {
            assert_eq!(
                check(b"plain-text-password", Some(stored)),
                Check::Invalid,
                "{stored}"
            );
        }
    }
}
