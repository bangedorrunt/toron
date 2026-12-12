// governed-by: ADR-0003
#![forbid(unsafe_code)]

//! NIP-44 + NIP-59 gift-wrap primitives — the NIP-17 building blocks.
//!
//! Pure (no I/O). `gift_wrap` produces the wire-identical kind-1059 envelope
//! (seal → wrap) that a real relay stores; `unwrap` recovers the rumor for the
//! recipient. Per ADR-0003 G7, NIP-17 randomizes `created_at` on the seal AND
//! the wrap (up to 2 days back) — the envelope timestamp is NOT the mail
//! timeline; the rumor's `created_at` is.

use crate::nostr::UnsignedEvent;
use crate::nostr::{Event, Keys, Kind, PublicKey, SecretKey, Tag, Timestamp};
use ::nostr::error::Error as BuilderError;
use ::nostr::event::FinalizeEvent;
use ::nostr::nips::nip44;
use ::nostr::nips::nip59::GiftWrapBuilder;

/// Error returned by the gift-wrap/unwrap path.
#[derive(Debug, thiserror::Error)]
pub enum GiftWrapError {
    #[error("not a gift wrap event (kind must be 1059)")]
    NotGiftWrap,
    #[error("seal sender does not match rumor author")]
    SenderMismatch,
    #[error("nostr crypto/json failure: {0}")]
    Nostr(#[from] ::nostr::error::Error),
    #[error("event verification failure: {0}")]
    Verify(#[from] crate::nostr::event::VerifyError),
}

/// Unwrapped gift: the sender's pubkey (from the seal) + the unsigned rumor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnwrappedGift {
    /// Sender public key (seal signer).
    pub sender: PublicKey,
    /// The unsigned rumor (kind 14/15 etc.).
    pub rumor: UnsignedEvent,
}

/// NIP-44 encrypt between two keys.
pub fn encrypt(
    secret_key: &SecretKey,
    recipient: &PublicKey,
    content: impl AsRef<[u8]>,
) -> Result<String, ::nostr::error::Error> {
    nip44::encrypt(secret_key, recipient, content, nip44::Version::V2)
}

/// NIP-44 decrypt between two keys.
pub fn decrypt(
    secret_key: &SecretKey,
    sender: &PublicKey,
    payload: impl AsRef<[u8]>,
) -> Result<String, ::nostr::error::Error> {
    nip44::decrypt(secret_key, sender, payload)
}

/// Build an unsigned rumor (the mail timeline anchor; see G7).
pub fn build_rumor(
    author: PublicKey,
    created_at: Timestamp,
    kind: Kind,
    tags: impl IntoIterator<Item = Tag>,
    content: impl Into<String>,
) -> UnsignedEvent {
    UnsignedEvent::new(author, created_at, kind, tags, content)
}

/// Wrap a rumor for one recipient: kind-13 seal (sender-signed, content
/// NIP-44-encrypted to recipient) → kind-1059 gift wrap signed by a random
/// one-time key. Both seal and wrap get a randomized `created_at` (NIP-17).
///
/// rust-nostr 0.45 `GiftWrapBuilder` is synchronous (os-rng).
pub fn gift_wrap(
    sender: &Keys,
    recipient: &PublicKey,
    rumor: UnsignedEvent,
) -> Result<Event, BuilderError> {
    gift_wrap_with_urgency(sender, recipient, rumor, false)
}

/// Outer urgency bit (bd-d0a7): one metadata flag on the 1059 envelope,
/// outside the seal. `urgent=true` stamps an outer `["importance",
/// "urgent"]` tag; `false` stamps nothing (absent = normal). Sender,
/// recipient, subject, thread, and content stay sealed — a relay or watcher
/// learns urgency but never content (email-importance-flag precedent).
/// Read it back without any key via [`outer_urgency`].
pub fn gift_wrap_with_urgency(
    sender: &Keys,
    recipient: &PublicKey,
    rumor: UnsignedEvent,
    urgent: bool,
) -> Result<Event, BuilderError> {
    gift_wrap_with_urgency_and_mid(sender, recipient, rumor, urgent, None)
}

/// Like [`gift_wrap_with_urgency`], plus an outer `["mid", ..]` tag carrying
/// the mail's visible id in the clear (same exposure class as urgency: an
/// opaque id, never content). Readers without the recipient key — the
/// events dispatcher — use it to join a delivery to the doorbell's wake,
/// which keys on the mail id (bd-s3-fallback-no-ring-nelgv).
pub fn gift_wrap_with_urgency_and_mid(
    sender: &Keys,
    recipient: &PublicKey,
    rumor: UnsignedEvent,
    urgent: bool,
    mid: Option<&str>,
) -> Result<Event, BuilderError> {
    let builder = GiftWrapBuilder::new(*recipient, rumor);
    let mut tags: Vec<Tag> = Vec::new();
    if urgent {
        tags.push(Tag::parse(["importance", "urgent"]).expect("urgency tag"));
    }
    if let Some(mid) = mid.filter(|m| !m.is_empty()) {
        tags.push(Tag::parse(["mid", mid]).expect("mid tag"));
    }
    if tags.is_empty() {
        builder.finalize(sender)
    } else {
        builder.extra_tags(tags).finalize(sender)
    }
}

/// Read the outer mail id without decrypting (see [`gift_wrap_with_urgency_and_mid`]).
#[must_use]
pub fn outer_mid(wrap: &Event) -> Option<String> {
    if wrap.kind != Kind::GiftWrap {
        return None;
    }
    wrap.tags.iter().find_map(|t| {
        let v = t.as_slice();
        (v.len() == 2 && v[0] == "mid" && !v[1].is_empty()).then(|| v[1].to_string())
    })
}

/// Read the outer urgency bit without decrypting: true iff the 1059 event
/// carries the outer `["importance", "urgent"]` tag. Pure tag check —
/// no key needed, so `toron watch` surfaces urgency for 1059s it cannot open.
pub fn outer_urgency(wrap: &Event) -> bool {
    wrap.kind == Kind::GiftWrap
        && wrap.tags.iter().any(|t| {
            let v = t.as_slice();
            v.len() == 2 && v[0] == "importance" && v[1] == "urgent"
        })
}

/// Unwrap a gift wrap for the recipient key.
///
/// Mirrors `UnwrappedGift::from_gift_wrap` but synchronous (pure, no signer
/// trait indirection). Verifies the seal's event id + signature, decrypts the
/// rumor, and enforces seal-pubkey == rumor-pubkey (NIP-59 SenderMismatch).
pub fn unwrap(recipient: &Keys, gift_wrap: &Event) -> Result<UnwrappedGift, GiftWrapError> {
    if gift_wrap.kind != Kind::GiftWrap {
        return Err(GiftWrapError::NotGiftWrap);
    }
    crate::nostr::event::verify_event(gift_wrap)?;

    let seal_json = decrypt(
        recipient.secret_key(),
        &gift_wrap.pubkey,
        &gift_wrap.content,
    )?;
    let seal = Event::from_json(seal_json)?;
    crate::nostr::event::verify_event(&seal)?;
    if seal.kind != Kind::Seal {
        return Err(GiftWrapError::NotGiftWrap);
    }

    let rumor_json = decrypt(recipient.secret_key(), &seal.pubkey, &seal.content)?;
    let rumor = UnsignedEvent::from_json(rumor_json)?;

    if rumor.pubkey != seal.pubkey {
        return Err(GiftWrapError::SenderMismatch);
    }

    Ok(UnwrappedGift {
        sender: seal.pubkey,
        rumor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nostr::event::build_event;
    use crate::nostr::kinds::JOB_RESULT;

    fn sender_keys() -> Keys {
        Keys::parse("6b911fd37cdf5c81d4c0adb1ab7fa822ed253ab0ad9aa18d77257c88b29b718e")
            .expect("valid key")
    }

    fn recipient_keys() -> Keys {
        Keys::parse("7b911fd37cdf5c81d4c0adb1ab7fa822ed253ab0ad9aa18d77257c88b29b718e")
            .expect("valid key")
    }

    fn stranger_keys() -> Keys {
        Keys::parse("5b911fd37cdf5c81d4c0adb1ab7fa822ed253ab0ad9aa18d77257c88b29b718e")
            .expect("valid key")
    }

    fn sample_rumor(author: PublicKey) -> UnsignedEvent {
        build_rumor(
            author,
            Timestamp::from(1_700_000_000_u64),
            Kind::PrivateDirectMessage,
            [
                Tag::public_key(author),
                Tag::parse(["subject", "hello"]).expect("subject tag"),
            ],
            "secret payload",
        )
    }

    #[test]
    fn test_nip44_roundtrip() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let cipher =
            encrypt(sender.secret_key(), &recipient.public_key(), "top secret").expect("encrypt");
        assert_ne!(cipher, "top secret");
        let plain =
            decrypt(recipient.secret_key(), &sender.public_key(), &cipher).expect("decrypt");
        assert_eq!(plain, "top secret");
    }

    #[test]
    fn test_nip44_wrong_recipient_cannot_decrypt() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let stranger = stranger_keys();
        let cipher =
            encrypt(sender.secret_key(), &recipient.public_key(), "secret").expect("encrypt");
        assert!(decrypt(stranger.secret_key(), &sender.public_key(), &cipher).is_err());
    }

    #[test]
    fn test_gift_wrap_roundtrip_rumor_identical() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor.clone()).expect("wrap");

        assert_eq!(wrapped.kind, Kind::GiftWrap);
        assert_eq!(wrapped.kind.as_u16(), 1059);

        let unwrapped = unwrap(&recipient, &wrapped).expect("unwrap");
        assert_eq!(unwrapped.sender, sender.public_key());
        assert_eq!(unwrapped.rumor.pubkey, rumor.pubkey);
        assert_eq!(unwrapped.rumor.kind, Kind::PrivateDirectMessage);
        assert_eq!(unwrapped.rumor.content, "secret payload");
        assert_eq!(unwrapped.rumor.tags, rumor.tags);
    }

    #[test]
    fn test_wrong_recipient_cannot_unwrap() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let stranger = stranger_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap");

        assert!(unwrap(&stranger, &wrapped).is_err());
    }

    #[test]
    fn test_non_recipient_cannot_read_seal() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let stranger = stranger_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap");

        let seal_json = decrypt(stranger.secret_key(), &wrapped.pubkey, &wrapped.content);
        assert!(seal_json.is_err());
    }

    #[test]
    fn test_sender_mismatch_rejected() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let impersonated = stranger_keys();
        let rumor = sample_rumor(impersonated.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap");

        match unwrap(&recipient, &wrapped) {
            Err(GiftWrapError::SenderMismatch) => {}
            other => panic!("expected SenderMismatch, got {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn test_non_gift_wrap_rejected() {
        let sender = sender_keys();
        let not_a_wrap = build_event(
            &sender,
            Kind::TextNote,
            "plain note",
            Vec::<Tag>::new(),
            Timestamp::now(),
        )
        .expect("build");
        match unwrap(&recipient_keys(), &not_a_wrap) {
            Err(GiftWrapError::NotGiftWrap) => {}
            other => panic!("expected NotGiftWrap, got {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn test_wrap_randomizes_created_at() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap");

        assert_ne!(wrapped.created_at.as_secs(), 1_700_000_000_u64);
        let now = Timestamp::now().as_secs();
        assert!(wrapped.created_at.as_secs() <= now);
        assert!(wrapped.created_at.as_secs() + 172_800 >= now);
    }

    #[test]
    fn test_wrap_uses_fresh_one_time_key_per_wrap() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());
        let w1 = gift_wrap(&sender, &recipient.public_key(), rumor.clone()).expect("wrap1");
        let w2 = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap2");

        assert_ne!(
            w1.pubkey,
            sender.public_key(),
            "wrap pubkey must not leak the sender identity"
        );
        assert_ne!(
            w2.pubkey,
            sender.public_key(),
            "wrap pubkey must not leak the sender identity"
        );
        assert_ne!(
            w1.pubkey, w2.pubkey,
            "each wrap uses a FRESH one-time key (unlinkable wraps)"
        );
        let u = unwrap(&recipient, &w1).expect("unwrap");
        assert_eq!(u.sender, sender.public_key());
    }

    #[test]
    fn test_tampered_wrap_envelope_rejected_before_decrypt() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap");

        let mut sig_bytes = wrapped.sig.to_bytes();
        sig_bytes[0] ^= 0xFF;
        let bad_sig = crate::nostr::Signature::from_slice(&sig_bytes).expect("sig parse");
        let forged = Event::new(
            wrapped.id,
            wrapped.pubkey,
            wrapped.created_at,
            wrapped.kind,
            wrapped.tags,
            wrapped.content,
            bad_sig,
        );
        match unwrap(&recipient, &forged) {
            Err(GiftWrapError::Verify(_)) => {}
            other => panic!(
                "forged wrap sig must fail verify before decrypt, got {:?}",
                other.map(|_| ())
            ),
        }
    }

    #[test]
    fn test_tampered_seal_rejected() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());

        let seal = ::nostr::nips::nip59::GiftWrapSealBuilder::new(rumor, recipient.public_key())
            .finalize(&sender)
            .expect("seal");
        let tampered = Event::new(
            seal.id,
            seal.pubkey,
            seal.created_at,
            seal.kind,
            seal.tags.clone(),
            "TAMPERED",
            seal.sig,
        );
        let ephemeral = Keys::generate();
        let content = encrypt(
            ephemeral.secret_key(),
            &recipient.public_key(),
            tampered.as_json(),
        )
        .expect("encrypt tampered seal");
        let wrapped = crate::nostr::EventBuilder::new(Kind::GiftWrap, content)
            .tag(Tag::public_key(recipient.public_key()))
            .finalize(&ephemeral)
            .expect("wrap tampered seal");
        match unwrap(&recipient, &wrapped) {
            Err(GiftWrapError::Verify(_)) => {}
            other => panic!(
                "tampered seal must fail verify, got {:?}",
                other.map(|_| ())
            ),
        }
    }

    #[test]
    fn test_outer_mid_tag() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap_with_urgency_and_mid(
            &sender,
            &recipient.public_key(),
            rumor.clone(),
            false,
            Some("mid-visible-1"),
        )
        .expect("gift wrap");
        assert_eq!(outer_mid(&wrapped).as_deref(), Some("mid-visible-1"));
        let plain = gift_wrap_with_urgency(&sender, &recipient.public_key(), rumor, false)
            .expect("gift wrap");
        assert_eq!(outer_mid(&plain), None);
    }

    #[test]
    fn test_outer_urgency_tag() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let stranger = stranger_keys();
        let rumor = sample_rumor(sender.public_key());

        let urgent = gift_wrap_with_urgency(&sender, &recipient.public_key(), rumor.clone(), true)
            .expect("urgent wrap");
        assert!(outer_urgency(&urgent), "urgent wrap carries outer tag");

        let normal = gift_wrap_with_urgency(&sender, &recipient.public_key(), rumor, false)
            .expect("normal wrap");
        assert!(!outer_urgency(&normal), "normal wrap carries no outer tag");

        for wrapped in [&urgent, &normal] {
            assert!(decrypt(stranger.secret_key(), &wrapped.pubkey, &wrapped.content).is_err());
            assert!(!wrapped.content.contains("secret payload"));
        }
        let unwrapped = unwrap(&recipient, &urgent).expect("unwrap urgent");
        assert_eq!(unwrapped.rumor.content, "secret payload");
    }

    #[test]
    fn test_rumor_content_not_visible_in_wrap() {
        let sender = sender_keys();
        let recipient = recipient_keys();
        let rumor = sample_rumor(sender.public_key());
        let wrapped = gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap");
        assert!(!wrapped.content.contains("secret payload"));
        let job_rumor = build_rumor(
            sender.public_key(),
            Timestamp::from(1_700_000_000_u64),
            crate::nostr::kinds::toron_kind(JOB_RESULT),
            Vec::<Tag>::new(),
            "job done",
        );
        let wrapped_job = gift_wrap(&sender, &recipient.public_key(), job_rumor).expect("wrap job");
        let unwrapped = unwrap(&recipient, &wrapped_job).expect("unwrap job");
        assert_eq!(unwrapped.rumor.kind.as_u16(), JOB_RESULT);
    }
}
