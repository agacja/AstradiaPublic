//! Whether Apple signed something. What the App Store says about a purchase
//! arrives as a JWS: a header that carries the certificates vouching for the
//! signing key, a payload, and a signature. Anyone can write one, so nothing
//! in it is believed until the certificates lead to Apple's root, they are the
//! ones Apple signs purchases with, and the signature is that key's.
//!
//! These are the checks of Apple's App Store Server Library, without its
//! online step of asking Apple whether a certificate has since been
//! withdrawn: that is a request to Apple on every purchase, and a purchase
//! must not wait for it.
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use rustls_pki_types::{CertificateDer, SignatureVerificationAlgorithm, TrustAnchor, UnixTime};
use serde::Deserialize;

/// Apple Root CA - G3, which every App Store signature leads to, exported
/// from the trust store of macOS. The copy in Apple's App Store Server Library
/// is the same file, and a test holds it to its fingerprint.
const APPLE_ROOT_G3: &[u8] = include_bytes!("AppleRootCA-G3.cer");

/// The extension Apple puts in the certificate that signs App Store purchases
/// (object identifier 1.2.840.113635.100.6.11.1, as its DER contents)...
const SIGNS_PURCHASES: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x63, 0x64, 0x06, 0x0B, 0x01];
/// ...and the one in the intermediate certificate that issued it
/// (1.2.840.113635.100.6.2.1). Apple's root vouches for much besides the App
/// Store; these two say that a chain is the App Store's.
const ISSUES_FOR_DEVELOPERS: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x63, 0x64, 0x06, 0x02, 0x01];

/// The signatures a certificate in the chain may carry. Apple's are ECDSA with
/// a P-384 key; nothing else is offered a chance.
static CERTIFICATE_SIGNATURES: &[&dyn SignatureVerificationAlgorithm] = &[
    webpki::ring::ECDSA_P384_SHA384,
    webpki::ring::ECDSA_P256_SHA384,
    webpki::ring::ECDSA_P256_SHA256,
];

/// No signed message of Apple's comes near this length. A notice carries two
/// signed records inside it and stays under 20,000 characters.
const LONGEST: usize = 64 * 1024;
/// How far ahead of this server's clock Apple's may be.
const CLOCK_ALLOWANCE: chrono::Duration = chrono::Duration::minutes(5);

/// Why a message was not believed. For the log only: a caller is told that it
/// was refused, and no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// Not a JWS, or longer than Apple makes one.
    Malformed,
    /// Signed by a method other than the one Apple uses.
    Method,
    /// Says it was signed at a moment that has not come.
    Dated,
    /// The certificates do not lead to the root, or were not valid when the
    /// message was signed.
    Chain,
    /// The root's certificates, but not the ones that sign purchases.
    Purpose,
    /// The signature is not the certificate's key's.
    Signature,
}
impl Refused {
    /// A stable word for the log.
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Malformed => "apple_jws_malformed",
            Self::Method => "apple_jws_method",
            Self::Dated => "apple_jws_dated",
            Self::Chain => "apple_jws_chain",
            Self::Purpose => "apple_jws_purpose",
            Self::Signature => "apple_jws_signature",
        }
    }
}

/// The root whose signatures are believed.
pub(super) struct Trust {
    root: [TrustAnchor<'static>; 1],
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    x5c: Vec<String>,
}
/// StoreKit transactions and server notices date their signatures this way.
#[derive(Deserialize)]
struct Dated {
    #[serde(rename = "signedDate")]
    signed_date: i64,
}

/// What these certificates may be used for is said by Apple's two extensions,
/// which `Trust::signer` requires, and not by an extended key usage: they
/// carry none.
struct AnyPurpose;
impl webpki::ExtendedKeyUsageValidator for AnyPurpose {
    fn validate(&self, _: webpki::KeyPurposeIdIter<'_, '_>) -> Result<(), webpki::Error> {
        Ok(())
    }
}

impl Trust {
    /// Apple's root, and no other.
    pub(super) fn apple() -> Self {
        #[expect(
            clippy::expect_used,
            reason = "the root is a file of this build, which a test reads and holds to its fingerprint"
        )]
        Self::rooted_in(APPLE_ROOT_G3).expect("Apple's root certificate is well formed")
    }
    /// `None` when `root` is not a certificate.
    pub(super) fn rooted_in(root: &[u8]) -> Option<Self> {
        let root = CertificateDer::from(root);
        let anchor = webpki::anchor_from_trusted_cert(&root).ok()?;
        Some(Self {
            root: [anchor.to_owned()],
        })
    }

    /// The payload of a JWS, once the root's certificates and the signature
    /// have vouched for it.
    ///
    /// A certificate has to have been valid when the message says it was
    /// signed, not now: a purchase is handed in again long after it was
    /// made, by a restore or a retry, and Apple replaces the signing
    /// certificate every two years. The signed moment is under the signature
    /// like everything else, and one that has not come is refused.
    pub(super) fn open(&self, jws: &str, now: DateTime<Utc>) -> Result<Vec<u8>, Refused> {
        self.verify(jws, now, |bytes| {
            serde_json::from_slice::<Dated>(bytes)
                .ok()
                .map(|d| d.signed_date)
        })
    }

    /// AppTransaction has a different date and environment field from a
    /// signed purchase. App proof can authorize a test wallet lookup only;
    /// it is never accepted for delivery of a paid transaction.
    pub(super) fn sandbox_app(&self, jws: &str, now: DateTime<Utc>) -> bool {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct App {
            bundle_id: String,
            receipt_type: String,
            receipt_creation_date: i64,
        }
        self.verify(jws, now, |bytes| {
            let app: App = serde_json::from_slice(bytes).ok()?;
            (app.bundle_id == super::APP && app.receipt_type == "Sandbox")
                .then_some(app.receipt_creation_date)
        })
        .is_ok()
    }

    fn verify(
        &self,
        jws: &str,
        now: DateTime<Utc>,
        signed_millis: impl FnOnce(&[u8]) -> Option<i64>,
    ) -> Result<Vec<u8>, Refused> {
        if jws.len() > LONGEST {
            return Err(Refused::Malformed);
        }
        let mut parts = jws.split('.');
        let (Some(header), Some(payload), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Refused::Malformed);
        };
        // The signature covers the first two parts exactly as they were sent.
        let signed = &jws.as_bytes()[..header.len() + 1 + payload.len()];
        let decoded = |part: &str| URL_SAFE_NO_PAD.decode(part).map_err(|_| Refused::Malformed);
        let header: Header =
            serde_json::from_slice(&decoded(header)?).map_err(|_| Refused::Malformed)?;
        if header.alg != "ES256" {
            return Err(Refused::Method);
        }
        let payload = decoded(payload)?;
        let signature = decoded(signature)?;
        let timestamp = signed_millis(&payload).ok_or(Refused::Malformed)?;
        let signed_at = DateTime::from_timestamp_millis(timestamp)
            .filter(|at| *at <= now + CLOCK_ALLOWANCE)
            .ok_or(Refused::Dated)?;
        let chain = header
            .x5c
            .iter()
            .map(|certificate| STANDARD.decode(certificate).map(CertificateDer::from))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| Refused::Malformed)?;
        // Apple sends the signer, its issuer and the root. The root sent is
        // not read: the one believed is ours.
        let [signer, issuer, ..] = chain.as_slice() else {
            return Err(Refused::Chain);
        };
        self.signer(signer, issuer, signed_at)?
            .verify_signature(
                webpki::ring::ECDSA_P256_SHA256,
                signed,
                &asn1_signature(&signature).ok_or(Refused::Signature)?,
            )
            .map_err(|_| Refused::Signature)?;
        Ok(payload)
    }

    /// The certificate whose key signs purchases, if `signer` is one: issued
    /// by `issuer`, that by the root, both valid at `at`, and each carrying
    /// Apple's extension for its part.
    fn signer<'a>(
        &'a self,
        signer: &'a CertificateDer<'a>,
        issuer: &'a CertificateDer<'a>,
        at: DateTime<Utc>,
    ) -> Result<webpki::EndEntityCert<'a>, Refused> {
        let certificate = webpki::EndEntityCert::try_from(signer).map_err(|_| Refused::Chain)?;
        let seconds = u64::try_from(at.timestamp()).map_err(|_| Refused::Dated)?;
        let path = certificate
            .verify_for_usage(
                CERTIFICATE_SIGNATURES,
                &self.root,
                std::slice::from_ref(issuer),
                UnixTime::since_unix_epoch(std::time::Duration::from_secs(seconds)),
                AnyPurpose,
                None,
                None,
            )
            .map_err(|_| Refused::Chain)?;
        // A signer the root issued itself would leave `issuer` out of the
        // path, and its extension would then say nothing about the signer.
        if path.intermediate_certificates().count() != 1 {
            return Err(Refused::Chain);
        }
        if !has_extension(signer, SIGNS_PURCHASES) || !has_extension(issuer, ISSUES_FOR_DEVELOPERS)
        {
            return Err(Refused::Purpose);
        }
        Ok(certificate)
    }
}

/// A JWS carries an ECDSA signature as its two numbers side by side, 32 bytes
/// each; the verifier reads the ASN.1 form certificates use. `None` when the
/// signature is not 64 bytes.
fn asn1_signature(raw: &[u8]) -> Option<Vec<u8>> {
    fn integer(out: &mut Vec<u8>, number: &[u8]) {
        let zeros = number.iter().take_while(|digit| **digit == 0).count();
        // The digits without leading zeros, keeping one for the number zero.
        let digits = &number[zeros.min(number.len() - 1)..];
        // A first digit with its top bit set would read as a negative number,
        // so a zero goes before it.
        let padded = digits[0] >= 0x80;
        out.push(0x02);
        out.push(length(digits.len() + usize::from(padded)));
        if padded {
            out.push(0);
        }
        out.extend_from_slice(digits);
    }
    /// Two numbers of at most 33 bytes each: every length here is under 128
    /// and is written as one byte.
    fn length(of: usize) -> u8 {
        u8::try_from(of).unwrap_or(u8::MAX)
    }
    if raw.len() != 64 {
        return None;
    }
    let (r, s) = raw.split_at(32);
    let mut numbers = Vec::with_capacity(70);
    integer(&mut numbers, r);
    integer(&mut numbers, s);
    let mut out = Vec::with_capacity(numbers.len() + 2);
    out.push(0x30);
    out.push(length(numbers.len()));
    out.extend_from_slice(&numbers);
    Some(out)
}

/// One DER element: its tag, its contents, and what follows it.
fn element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        // The length is written in the next one to four bytes. A certificate
        // has no indefinite length and no element of four gigabytes.
        let count = usize::from(first & 0x7F);
        if count == 0 || count > 4 {
            return None;
        }
        let (digits, rest) = rest.split_at_checked(count)?;
        let length = digits
            .iter()
            .fold(0usize, |length, digit| (length << 8) | usize::from(*digit));
        (length, rest)
    };
    let (contents, rest) = rest.split_at_checked(length)?;
    Some((tag, contents, rest))
}
/// Whether a certificate carries the extension named by `oid`, the DER
/// contents of its object identifier. The certificate library has parsed the
/// same bytes strictly by now; it does not give out the extensions it does
/// not itself use, so they are walked here.
fn has_extension(certificate: &[u8], oid: &[u8]) -> bool {
    const SEQUENCE: u8 = 0x30;
    const OBJECT_IDENTIFIER: u8 = 0x06;
    /// The extensions are the field of the certificate tagged `[3]`.
    const EXTENSIONS: u8 = 0xA3;
    let extensions = || {
        let (SEQUENCE, certificate, _) = element(certificate)? else {
            return None;
        };
        let (SEQUENCE, mut fields, _) = element(certificate)? else {
            return None;
        };
        loop {
            let (tag, contents, rest) = element(fields)?;
            if tag == EXTENSIONS {
                let (SEQUENCE, list, _) = element(contents)? else {
                    return None;
                };
                return Some(list);
            }
            fields = rest;
        }
    };
    let Some(mut list) = extensions() else {
        return false;
    };
    while let Some((SEQUENCE, extension, rest)) = element(list) {
        if let Some((OBJECT_IDENTIFIER, named, _)) = element(extension)
            && named == oid
        {
            return true;
        }
        list = rest;
    }
    false
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    // A chain made for these tests with `openssl`, valid from 2020 for a
    // hundred years and shaped like Apple's: a P-384 root and intermediate,
    // a P-256 signer, and Apple's two extensions. Its keys sign nothing else;
    // only the signer's is kept.
    const ROOT: &[u8] = include_bytes!("fixtures/test-root.der");
    const ISSUER: &[u8] = include_bytes!("fixtures/test-intermediate.der");
    const SIGNER: &[u8] = include_bytes!("fixtures/test-signer.der");
    const SIGNER_KEY: &[u8] = include_bytes!("fixtures/test-signer-key.pk8");
    // The same signer key, certified without the extension...
    const SIGNER_UNMARKED: &[u8] = include_bytes!("fixtures/test-signer-unmarked.der");
    // ...and certified by an intermediate that lacks its own.
    const ISSUER_UNMARKED: &[u8] = include_bytes!("fixtures/test-intermediate-unmarked.der");
    const SIGNER_UNDER_UNMARKED: &[u8] = include_bytes!("fixtures/test-signer-under-unmarked.der");
    // Apple's own: the intermediate from the keychain of macOS and the
    // certificate that signs App Store purchases from September 2025 to
    // October 2027, as Apple's App Store Server Library carries them.
    const APPLE_ISSUER: &[u8] = include_bytes!("fixtures/apple-wwdr-g6.der");
    const APPLE_SIGNER: &[u8] = include_bytes!("fixtures/apple-receipt-signing.der");

    fn at(moment: &str) -> DateTime<Utc> {
        moment.parse().unwrap()
    }
    /// The trust of these tests: the test root in Apple's place.
    pub(in crate::platform::apple) fn trust() -> Trust {
        Trust::rooted_in(ROOT).unwrap()
    }
    /// A JWS as Apple writes one, signed with the test signer's key.
    pub(in crate::platform::apple) fn signed(payload: &serde_json::Value) -> String {
        jws("ES256", &[SIGNER, ISSUER, ROOT], payload, SIGNER_KEY)
    }
    fn jws(method: &str, chain: &[&[u8]], payload: &serde_json::Value, key: &[u8]) -> String {
        use p256::ecdsa::signature::Signer as _;
        use p256::pkcs8::DecodePrivateKey as _;
        let x5c: Vec<String> = chain.iter().map(|c| STANDARD.encode(c)).collect();
        let header = serde_json::json!({"alg": method, "x5c": x5c});
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(payload.to_string())
        );
        let key = p256::ecdsa::SigningKey::from_pkcs8_der(key).unwrap();
        let signature: p256::ecdsa::Signature = key.sign(signed.as_bytes());
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }
    fn payload() -> serde_json::Value {
        serde_json::json!({"signedDate": at("2027-03-01T12:00:00Z").timestamp_millis(), "said": "by Apple"})
    }

    #[test]
    fn the_root_is_apples() {
        // The SHA-256 fingerprint of Apple Root CA - G3.
        assert_eq!(
            hex::encode(Sha256::digest(APPLE_ROOT_G3)),
            "63343abfb89a6a03ebb57e9b3f5fa7be7c4f5c756f3017b3a8c488c3653e9179"
        );
        // Building the trust does not panic.
        let _ = Trust::apple();
    }
    /// The certificates Apple really signs with pass every check, and no
    /// other root or moment makes them pass.
    #[test]
    fn apples_own_certificates_are_believed() {
        let (signer, issuer) = (
            CertificateDer::from(APPLE_SIGNER),
            CertificateDer::from(APPLE_ISSUER),
        );
        let apple = Trust::apple();
        assert!(
            apple
                .signer(&signer, &issuer, at("2026-11-27T00:00:00Z"))
                .is_ok()
        );
        // Before the signing certificate began and after it ends.
        for moment in ["2025-09-01T00:00:00Z", "2027-11-01T00:00:00Z"] {
            assert_eq!(
                apple.signer(&signer, &issuer, at(moment)).err(),
                Some(Refused::Chain),
                "{moment}"
            );
        }
        // Another root does not vouch for them, nor Apple's for another's.
        assert_eq!(
            trust()
                .signer(&signer, &issuer, at("2026-11-27T00:00:00Z"))
                .err(),
            Some(Refused::Chain)
        );
        let (ours, ours_issuer) = (CertificateDer::from(SIGNER), CertificateDer::from(ISSUER));
        assert_eq!(
            apple
                .signer(&ours, &ours_issuer, at("2027-03-01T00:00:00Z"))
                .err(),
            Some(Refused::Chain)
        );
        // Apple's extensions are where they belong, and only there.
        assert!(has_extension(APPLE_SIGNER, SIGNS_PURCHASES));
        assert!(has_extension(APPLE_ISSUER, ISSUES_FOR_DEVELOPERS));
        assert!(!has_extension(APPLE_SIGNER, ISSUES_FOR_DEVELOPERS));
        assert!(!has_extension(APPLE_ISSUER, SIGNS_PURCHASES));
        assert!(!has_extension(APPLE_ROOT_G3, ISSUES_FOR_DEVELOPERS));
    }
    #[test]
    fn a_signed_message_is_opened_and_anything_else_is_refused() {
        let trust = trust();
        let now = at("2027-03-01T12:00:10Z");
        let good = signed(&payload());
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&trust.open(&good, now).unwrap()).unwrap(),
            payload()
        );
        // The same message, under Apple's root, is nobody's.
        assert_eq!(Trust::apple().open(&good, now), Err(Refused::Chain));

        // One character of the payload changed.
        let (head, rest) = good.split_once('.').unwrap();
        let (body, signature) = rest.split_once('.').unwrap();
        let mut said = payload();
        said["said"] = "by someone else".into();
        let forged = format!(
            "{head}.{}.{signature}",
            URL_SAFE_NO_PAD.encode(said.to_string())
        );
        assert_eq!(trust.open(&forged, now), Err(Refused::Signature));
        // A signature of the wrong length, and none.
        assert_eq!(
            trust.open(&format!("{head}.{body}.AAAA"), now),
            Err(Refused::Signature)
        );
        assert_eq!(
            trust.open(&format!("{head}.{body}."), now),
            Err(Refused::Signature)
        );
        // Signed by a key the certificate does not name.
        use p256::pkcs8::EncodePrivateKey as _;
        let other = p256::ecdsa::SigningKey::from_slice(&[9; 32]).unwrap();
        let other = other.to_pkcs8_der().unwrap();
        let chain: [&[u8]; 3] = [SIGNER, ISSUER, ROOT];
        assert_eq!(
            trust.open(&jws("ES256", &chain, &payload(), other.as_bytes()), now),
            Err(Refused::Signature)
        );
        // Unsigned, or signed by another method.
        for method in ["none", "HS256", "ES384"] {
            assert_eq!(
                trust.open(&jws(method, &chain, &payload(), SIGNER_KEY), now),
                Err(Refused::Method),
                "{method}"
            );
        }
        // Without Apple's extension on the signer, or on its issuer.
        for chain in [
            [SIGNER_UNMARKED, ISSUER, ROOT],
            [SIGNER_UNDER_UNMARKED, ISSUER_UNMARKED, ROOT],
        ] {
            assert_eq!(
                trust.open(&jws("ES256", &chain, &payload(), SIGNER_KEY), now),
                Err(Refused::Purpose)
            );
        }
        // The certificates in another order, the signer alone, and none.
        for chain in [&[ISSUER, SIGNER, ROOT][..], &[SIGNER][..], &[][..]] {
            assert_eq!(
                trust.open(&jws("ES256", chain, &payload(), SIGNER_KEY), now),
                Err(Refused::Chain)
            );
        }
        // The root as Apple sends it is not what is believed: without it the
        // message opens the same, and another in its place changes nothing.
        for chain in [&[SIGNER, ISSUER][..], &[SIGNER, ISSUER, APPLE_ROOT_G3][..]] {
            assert!(
                trust
                    .open(&jws("ES256", chain, &payload(), SIGNER_KEY), now)
                    .is_ok()
            );
        }
    }
    #[test]
    fn the_signed_moment_decides_which_certificates_count() {
        let trust = trust();
        let message = |moment: &str| {
            signed(&serde_json::json!({"signedDate": at(moment).timestamp_millis()}))
        };
        // Signed long ago and handed in now: the certificates were valid then.
        let old = message("2027-03-01T12:00:00Z");
        assert!(trust.open(&old, at("2031-01-01T00:00:00Z")).is_ok());
        // Signed before the certificates existed.
        assert_eq!(
            trust.open(&message("2019-06-01T00:00:00Z"), at("2027-03-01T00:00:00Z")),
            Err(Refused::Chain)
        );
        // Signed at a moment that has not come: a few minutes are a clock's
        // difference, more is not.
        let now = at("2027-03-01T12:00:00Z");
        assert!(trust.open(&message("2027-03-01T12:04:00Z"), now).is_ok());
        assert_eq!(
            trust.open(&message("2027-03-01T12:06:00Z"), now),
            Err(Refused::Dated)
        );
        // No moment at all, or one that is not a number.
        for payload in [
            serde_json::json!({}),
            serde_json::json!({"signedDate": "2027-03-01"}),
        ] {
            assert_eq!(trust.open(&signed(&payload), now), Err(Refused::Malformed));
        }
    }
    #[test]
    fn what_is_not_a_jws_is_refused_before_any_certificate_is_read() {
        let trust = trust();
        let now = at("2027-03-01T12:00:10Z");
        let good = signed(&payload());
        for malformed in [
            String::new(),
            "..".into(),
            "a.b".into(),
            format!("{good}.more"),
            good.replace('.', " "),
            // Not base64url, and base64url of something that is not JSON.
            format!("!!.{}", good.split_once('.').unwrap().1),
            format!("e30.{}", good.split_once('.').unwrap().1),
            "x".repeat(LONGEST + 1),
        ] {
            assert_eq!(trust.open(&malformed, now), Err(Refused::Malformed));
        }
        // A certificate that is not base64, and one that is not a certificate.
        let header = |x5c: serde_json::Value| {
            URL_SAFE_NO_PAD.encode(serde_json::json!({"alg":"ES256","x5c":x5c}).to_string())
        };
        let rest = good.split_once('.').unwrap().1;
        assert_eq!(
            trust.open(
                &format!("{}.{rest}", header(serde_json::json!(["*", "*"]))),
                now
            ),
            Err(Refused::Malformed)
        );
        assert_eq!(
            trust.open(
                &format!("{}.{rest}", header(serde_json::json!(["AAAA", "AAAA"]))),
                now
            ),
            Err(Refused::Chain)
        );
    }
    #[test]
    fn a_signature_is_rewritten_as_two_positive_numbers() {
        // Leading zeros go, and a number whose first bit is set gets one back.
        let mut raw = [0u8; 64];
        raw[31] = 0x7F;
        raw[32] = 0x80;
        let mut expected = vec![0x30, 0x26, 0x02, 0x01, 0x7F, 0x02, 0x21, 0x00, 0x80];
        expected.extend_from_slice(&[0; 31]);
        assert_eq!(asn1_signature(&raw).unwrap(), expected);
        // Zero keeps one digit.
        assert_eq!(
            asn1_signature(&[0; 64]).unwrap(),
            [0x30, 0x06, 0x02, 0x01, 0x00, 0x02, 0x01, 0x00]
        );
        // The longest: both numbers with their first bit set.
        assert_eq!(asn1_signature(&[0xFF; 64]).unwrap().len(), 72);
        assert!(asn1_signature(&[0; 63]).is_none());
        assert!(asn1_signature(&[0; 65]).is_none());
    }
    #[test]
    fn a_damaged_certificate_has_no_extensions() {
        assert!(has_extension(SIGNER, SIGNS_PURCHASES));
        assert!(!has_extension(SIGNER_UNMARKED, SIGNS_PURCHASES));
        assert!(!has_extension(ISSUER_UNMARKED, ISSUES_FOR_DEVELOPERS));
        // Cut short anywhere, it is read to its end and no further.
        for cut in 0..SIGNER.len() {
            let _ = has_extension(&SIGNER[..cut], SIGNS_PURCHASES);
        }
        assert!(!has_extension(&SIGNER[..SIGNER.len() / 2], SIGNS_PURCHASES));
        // A length that claims more than there is, and an indefinite one.
        assert!(element(&[0x30, 0x05, 0x00]).is_none());
        assert!(element(&[0x30, 0x80, 0x00, 0x00]).is_none());
        assert!(element(&[0x30, 0x85, 1, 1, 1, 1, 1]).is_none());
        assert_eq!(
            element(&[0x04, 0x81, 0x01, 0xAB, 0xCD]),
            Some((0x04, &[0xAB][..], &[0xCD][..]))
        );
    }
}
