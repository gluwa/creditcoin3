//! Edge cases which were detected with the help of property testing on the attestation stream.

mod fixtures;
mod macros;

pub(crate) mod mock;

use crate::prelude::*;
use fixtures::*;

/// Polling the attestation stream should yield available attestations.
#[rstest::rstest]
#[tokio::test]
async fn attestation_ready_simple(
    #[future]
    #[with(0, nonzero!(1), nonzero!(1))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1

    tip.send_ready(); // 0
    tip.send_ready(); // 1

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 1);
    assert!(attestation.continuity_proof.is_empty());
}

/// Catching up from an anchor off the interval grid produces targets off the grid too. They must
/// stay on the schedule peers use to decide which early votes to hold.
#[rstest::rstest]
#[tokio::test]
async fn catchup_from_off_grid_anchor_stays_on_schedule(
    #[future]
    #[with(5, nonzero!(10), nonzero!(20))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    // The tip is far ahead, so the catch-up bound (5 + 20) decides where production stops.
    for _ in 5..=40 {
        tip.send_ready();
    }
    assert!(poll!(stream_attestation).is_pending());
    for _ in 5..=25 {
        roots.send_ready();
    }

    for expected in [25, 15] {
        let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
            panic!("Failed to generate attestation");
        };

        assert_eq!(attestation.header_number(), expected);
        assert!(crate::on_schedule(expected, 5, 10));
    }
}

/// `note_attestation_finalization` should set `computed` to a valid range. Values like 1..0 are
/// invalid as the end of the range is used is assumed to be strictly greater than its start.
#[rstest::rstest]
#[tokio::test]
async fn attestation_finalization_sets_correct_range(
    #[future]
    #[with(0, nonzero!(1), nonzero!(1))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1
    roots.send_ready(); // 2

    assert!(poll!(stream_attestation).is_pending());

    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 1,
        ..Default::default()
    });

    assert_eq!(stream_attestation.computed, 1..=1); // not 1..=2!

    tip.send_ready(); // 0
    tip.send_ready(); // 1
    tip.send_ready(); // 2

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert!(attestation.continuity_proof.is_empty());

    assert_eq!(stream_attestation.computed, 1..=2);
}

#[rstest::rstest]
#[tokio::test]
async fn attestation_finalization_ignore_past_attestation(
    #[future]
    #[with(0, nonzero!(1), nonzero!(2))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    tip.send_ready(); // 0
    tip.send_ready(); // 1
    tip.send_ready(); // 2

    assert!(poll!(stream_attestation).is_pending());

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1
    roots.send_ready(); // 2

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert_eq!(attestation.continuity_proof.len(), 1);

    // Marks latest root height as finalized
    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 2,
        ..Default::default()
    });

    assert_eq!(stream_attestation.computed, 2..=2);

    // Past finalizations should not update the state of the stream
    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 1,
        ..Default::default()
    });

    assert_eq!(stream_attestation.computed, 2..=2);

    tip.send_ready(); // 3
    roots.send_ready(); // 3

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 3);
    assert!(attestation.continuity_proof.is_empty());
}

/// Attestations finalization should be allowed to override the previous finalized digest
#[rstest::rstest]
#[tokio::test]
async fn attestation_finalization_affect_genesis(
    #[future]
    #[with(0, nonzero!(1), nonzero!(3))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (_roots, _tip, mut stream_attestation) = attestations.await;

    let info = stream_util::AttestationInfo {
        height: 0,
        digest: attestor_primitives::Digest::from([1; 32]),
    };

    stream_attestation.note_attestation_finalization(info);

    assert_eq!(stream_attestation.attestation_prev, info);
}

/// Attestation stream cache size should grow up to `max_catchup` + 1 in order to allow the last
/// block in the cache to be a multiple of the `max_catchup`.
#[rstest::rstest]
#[tokio::test]
async fn max_cache_size(
    #[future]
    #[with(2, nonzero!(1), nonzero!(1))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, _tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 2 - skipped, start height is always ignored
    roots.send_ready(); // 3
    roots.send_ready(); // 4 - not polled, max cache size reached

    assert!(poll!(stream_attestation).is_pending());

    assert_eq!(
        stream_attestation.cache,
        vec![
            stream_util::RootInfo {
                height: 3,
                ..Default::default()
            },
            stream_util::RootInfo {
                height: 4,
                ..Default::default()
            }
        ]
    )
}

/// If the attestor lags behind, it is possible to finalize an attestation beyond its local view of
/// the chain. Outdated data returned by the root stream needs to be skipped if this is the case.
#[rstest::rstest]
#[tokio::test]
async fn skip_behind_finality(
    #[future]
    #[with(0, nonzero!(1), nonzero!(2))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1

    assert!(poll!(stream_attestation).is_pending());

    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 2,
        ..Default::default()
    });

    tip.send_ready(); // 0
    tip.send_ready(); // 1
    tip.send_ready(); // 2
    tip.send_ready(); // 3

    roots.send_ready(); // 2 - skipped, behind finality
    roots.send_ready(); // 3

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 3);
    assert!(attestation.continuity_proof.is_empty());
}

/// If several attestations are produced ahead of finality, the size of their continuity proof
/// should keep growing to encompass new blocks.
#[rstest::rstest]
#[tokio::test]
async fn continuity_proofs_should_grow(
    #[future]
    #[with(0, nonzero!(1), nonzero!(1))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1

    tip.send_ready(); // 0
    tip.send_ready(); // 1

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 1);
    assert!(attestation.continuity_proof.is_empty());

    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 1,
        ..Default::default()
    });

    roots.send_ready(); // 2
    tip.send_ready(); // 2

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert!(attestation.continuity_proof.is_empty());

    tip.send_ready(); // 3

    assert!(poll!(stream_attestation).is_pending());

    roots.send_ready(); // 3

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 3);
    assert_eq!(attestation.continuity_proof.len(), 1);
}

// If a past attestation finalizes, future attestations have to be regenerated as the prev digest
// has changed.
#[rstest::rstest]
#[tokio::test]
async fn regenerate_attestations(
    #[future]
    #[with(0, nonzero!(1), nonzero!(2))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1
    tip.send_ready(); // 0
    tip.send_ready(); // 1

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 1);
    assert!(attestation.continuity_proof.is_empty());

    tip.send_ready(); // 2
    roots.send_ready(); // 2

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert_eq!(attestation.continuity_proof.len(), 1);

    tip.send_ready(); // 3
    roots.send_ready(); // 3

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 3);
    assert_eq!(attestation.continuity_proof.len(), 2);

    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 1,
        ..Default::default()
    });

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    // Attestation 3 is re-generated. Notice that the continuity proof is shorter, as it now
    // attests from block 1 instead of block 0.
    assert_eq!(attestation.header_number(), 3);
    assert_eq!(attestation.continuity_proof.len(), 1);

    // Attestation 2 is regenerated as well
    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert!(attestation.continuity_proof.is_empty());

    // Attestation 1 is not regenerated as it has already finalized
    assert!(poll!(stream_attestation).is_pending());
}

/// Changes to the attestation interval should be properly handled even if the previous finalized
/// attestation was not a multiple of the new interval.
#[rstest::rstest]
#[tokio::test]
async fn attestation_interval_change(
    #[future]
    #[with(0, nonzero!(1), nonzero!(3))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1

    tip.send_ready(); // 0
    tip.send_ready(); // 1

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 1);
    assert!(attestation.continuity_proof.is_empty());

    stream_attestation.note_attestation_finalization(stream_util::AttestationInfo {
        height: 1,
        ..Default::default()
    });

    // Applies the interval change and resets the stream
    stream_attestation
        .note_attestation_interval_change(nonzero!(3))
        .await;

    for _ in 2..=6 {
        roots.send_ready(); // 2..=6
        tip.send_ready(); // 2..=6
    }

    // Catch-up stops at height 4, an interval past height 1.
    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 4);
    assert_eq!(attestation.continuity_proof.len(), 2);

    // Height 3 is on the new interval but less than an interval past height 1, which the
    // runtime rejects, so it is not generated.
    assert!(poll!(stream_attestation).is_pending());
}

/// Attestation chain reversion should reset attestation production to a previous height
#[rstest::rstest]
#[tokio::test]
async fn attestation_chain_reversion(
    #[future]
    #[with(0, nonzero!(1), nonzero!(2))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1
    roots.send_ready(); // 2

    tip.send_ready(); // 0
    tip.send_ready(); // 1
    tip.send_ready(); // 2

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 1);
    assert!(attestation.continuity_proof.is_empty());

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert_eq!(attestation.continuity_proof.len(), 1);

    // Reset the chain at height 1
    stream_attestation
        .note_attestation_chain_reversion(stream_util::AttestationInfo {
            height: 1,
            ..Default::default()
        })
        .await;

    roots.send_ready(); // 1 - skipped, start height is always ignored
    roots.send_ready(); // 2

    tip.send_ready(); // 1
    tip.send_ready(); // 2

    // Attestation at height 1 is re-generated since the chain has been reverted to height 0
    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    // Continuity proof is now empty as we are attesting from height 1
    assert_eq!(attestation.header_number(), 2);
    assert!(attestation.continuity_proof.is_empty());
}

/// If the attestation interval is shrunk to a lower value, this can cause the max catchup to be
/// shrunk too as a result of alignment. The root cache needs to be updated accordingly to avoid
/// exceeding the max allowed size.
#[rstest::rstest]
#[tokio::test]
async fn root_cache_must_shrink_with_attestation_interval(
    #[future]
    #[with(0, nonzero!(1), nonzero!(1))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;

    roots.send_ready(); // 0 - skipped, start height is always ignored
    roots.send_ready(); // 1
    roots.send_ready(); // 2
    let _ = poll!(stream_attestation);

    // root cache contains 2 blocks, must grow to accommodate up to 3 blocks
    stream_attestation
        .note_attestation_interval_change(nonzero!(3))
        .await;

    roots.send_ready(); // 1
    roots.send_ready(); // 2
    roots.send_ready(); // 3
    let _ = poll!(stream_attestation);

    // root cache contains 3 blocks, must shrink to accommodate at most 2 blocks
    stream_attestation
        .note_attestation_interval_change(nonzero!(2))
        .await;

    roots.send_ready(); // 1
    roots.send_ready(); // 2
    roots.send_ready(); // 3 - never received by the stream, as the max catchup is now 2
    let _ = poll!(stream_attestation);

    tip.send_ready(); // 1
    tip.send_ready(); // 2

    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };

    assert_eq!(attestation.header_number(), 2);
    assert_eq!(attestation.continuity_proof.len(), 1);
}

/// Resetting to the last finalized attestation drops every cached root, and the stream fetches
/// them again. Recovering from a source reorg relies on it.
#[rstest::rstest]
#[tokio::test]
async fn reversion_to_the_finalized_attestation_drops_the_cached_roots(
    #[future]
    #[with(0, nonzero!(2), nonzero!(2))]
    attestations: (mock::RootSender, mock::TipSender, crate::StreamAttestation),
) {
    let (mut roots, mut tip, mut stream_attestation) = attestations.await;
    assert_eq!(stream_attestation.newest_cached(), None);

    for _ in 0..=2 {
        roots.send_ready();
        tip.send_ready();
    }
    assert!(poll!(stream_attestation).is_ready());
    assert_eq!(
        stream_attestation.newest_cached().map(|(height, _)| height),
        Some(2)
    );

    let finalized = stream_attestation.attestation_prev;
    stream_attestation
        .note_attestation_chain_reversion(finalized)
        .await;
    assert_eq!(stream_attestation.newest_cached(), None);

    for _ in 0..=2 {
        roots.send_ready();
        tip.send_ready();
    }
    let std::task::Poll::Ready(Some(attestation)) = poll!(stream_attestation) else {
        panic!("Failed to generate attestation");
    };
    assert_eq!(attestation.header_number(), 2);
}
