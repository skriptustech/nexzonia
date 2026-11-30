//! The server's decisions that need no Cloudflare: tested natively with `cargo test -p nex-server`.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// How far a Stripe signature's timestamp may be from now, in seconds.
const STRIPE_TOLERANCE: u64 = 300;

/// Checks a `Stripe-Signature` header (`t=...,v1=...`) against the raw request body.
pub fn stripe_signature_ok(payload: &str, header: &str, secret: &str, now: u64) -> bool {
    let mut timestamp = None;
    let mut signatures = vec![];
    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", v)) => timestamp = v.parse::<u64>().ok(),
            Some(("v1", v)) => signatures.push(v),
            _ => {}
        }
    }
    let Some(t) = timestamp else { return false };
    if now.abs_diff(t) > STRIPE_TOLERANCE {
        return false;
    }
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else { return false };
    mac.update(format!("{t}.{payload}").as_bytes());
    signatures.iter().filter_map(|s| from_hex(s)).any(|sig| mac.clone().verify_slice(&sig).is_ok())
}

/// The best stars per level from two saves, e.g. "3,0,1" and "1,2" give "3,2,1".
/// Anything that isn't a star count from 0 to 3 counts as 0.
pub fn merge_stars(a: &str, b: &str) -> String {
    let parse = |s: &str| -> Vec<u8> {
        s.split(',').filter(|x| !x.is_empty()).map(|x| x.trim().parse::<u8>().ok().filter(|&n| n <= 3).unwrap_or(0)).collect()
    };
    let (a, b) = (parse(a), parse(b));
    (0..a.len().max(b.len()))
        .map(|i| a.get(i).copied().unwrap_or(0).max(b.get(i).copied().unwrap_or(0)).to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// The value of one cookie from a `Cookie` header.
pub fn cookie<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header.split(';').filter_map(|c| c.trim().split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v)
}

/// Subscription statuses that unlock Pro. Past due keeps Pro while Stripe retries the card.
pub fn is_pro(status: Option<&str>) -> bool {
    matches!(status, Some("active" | "trialing" | "past_due"))
}

pub fn sha256_hex(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(payload: &str, secret: &str, t: u64) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{t}.{payload}").as_bytes());
        format!("t={t},v1={}", hex(&mac.finalize().into_bytes()))
    }

    #[test]
    fn stripe_signatures() {
        let body = r#"{"type":"customer.subscription.updated"}"#;
        let header = sign(body, "whsec_test", 1_700_000_000);
        assert!(stripe_signature_ok(body, &header, "whsec_test", 1_700_000_100));
        assert!(!stripe_signature_ok(body, &header, "whsec_other", 1_700_000_100), "wrong secret");
        assert!(!stripe_signature_ok("{}", &header, "whsec_test", 1_700_000_100), "tampered body");
        assert!(!stripe_signature_ok(body, &header, "whsec_test", 1_700_001_000), "too old");
        assert!(!stripe_signature_ok(body, "v1=abcd", "whsec_test", 1_700_000_000), "no timestamp");
        let with_old_key = format!("{header},v1=00ff");
        assert!(stripe_signature_ok(body, &with_old_key, "whsec_test", 1_700_000_000), "any v1 may match");
    }

    #[test]
    fn stars_merge_to_the_best_of_both() {
        assert_eq!(merge_stars("3,0,1", "1,2"), "3,2,1");
        assert_eq!(merge_stars("", "2,1"), "2,1");
        assert_eq!(merge_stars("9,x,2", "0"), "0,0,2");
    }

    #[test]
    fn cookies() {
        assert_eq!(cookie("a=1; nex_session=abc; b=2", "nex_session"), Some("abc"));
        assert_eq!(cookie("nex_sessionx=1", "nex_session"), None);
    }

    #[test]
    fn pro_statuses() {
        assert!(is_pro(Some("active")) && is_pro(Some("past_due")));
        assert!(!is_pro(Some("canceled")) && !is_pro(Some("incomplete")) && !is_pro(None));
    }
}
