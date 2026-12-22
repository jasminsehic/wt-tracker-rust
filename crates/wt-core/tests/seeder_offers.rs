//! Seeder-originated offers are routed only to incomplete peers.

mod common;

use common::Recorder;
use wt_core::{AnnounceEvent, ConnId, NO_GROUPS, Request, Settings, Shard};

fn incomplete_peer_ids(shard: &Shard) -> Vec<String> {
    let mut ids: Vec<_> = shard
        .swarm_incomplete_peer_ids(b"swarm")
        .unwrap()
        .into_iter()
        .map(|id| String::from_utf8(id.as_bytes().to_vec()).unwrap())
        .collect();
    ids.sort();
    ids
}

fn announce(
    shard: &mut Shard,
    out: &mut Recorder,
    conn: u64,
    peer: &str,
    event: AnnounceEvent,
    left_zero: bool,
    offers: Option<&[u32]>,
) {
    shard
        .handle(
            0,
            ConnId(conn),
            Request::Announce {
                info_hash: b"swarm",
                peer_id: peer.as_bytes(),
                event,
                left_zero,
                numwant: Some(100),
                offers,
                groups: &NO_GROUPS,
            },
            out,
        )
        .unwrap();
}

#[test]
fn seeders_offer_only_to_leechers_and_partial_seeds() {
    let mut shard = Shard::new(Settings::default(), 11);
    let mut out = Recorder::default();

    announce(
        &mut shard,
        &mut out,
        1,
        "seed-a",
        AnnounceEvent::Completed,
        false,
        None,
    );
    announce(
        &mut shard,
        &mut out,
        2,
        "leecher",
        AnnounceEvent::Started,
        false,
        None,
    );
    // A BEP 21 partial seed is still incomplete, even if left is reported as zero.
    announce(
        &mut shard,
        &mut out,
        3,
        "partial",
        AnnounceEvent::Paused,
        true,
        None,
    );
    announce(
        &mut shard,
        &mut out,
        4,
        "seed-b",
        AnnounceEvent::Started,
        true,
        None,
    );
    announce(
        &mut shard,
        &mut out,
        1,
        "seed-a",
        AnnounceEvent::Paused,
        true,
        None,
    );
    assert_eq!(incomplete_peer_ids(&shard), ["leecher", "partial"]);

    out.take();
    announce(
        &mut shard,
        &mut out,
        4,
        "seed-b",
        AnnounceEvent::None,
        true,
        Some(&[10, 11]),
    );
    let mut recipients: Vec<_> = out.offers().into_iter().map(|(ConnId(c), _)| c).collect();
    recipients.sort_unstable();
    assert_eq!(recipients, [2, 3]);

    out.take();
    announce(
        &mut shard,
        &mut out,
        2,
        "leecher",
        AnnounceEvent::None,
        false,
        Some(&[20, 21, 22]),
    );
    let mut recipients: Vec<_> = out.offers().into_iter().map(|(ConnId(c), _)| c).collect();
    recipients.sort_unstable();
    assert_eq!(recipients, [1, 3, 4]);

    // A leecher that completes is no longer eligible for subsequent seeder offers.
    out.take();
    announce(
        &mut shard,
        &mut out,
        2,
        "leecher",
        AnnounceEvent::Completed,
        false,
        None,
    );
    assert_eq!(incomplete_peer_ids(&shard), ["partial"]);
    announce(
        &mut shard,
        &mut out,
        4,
        "seed-b",
        AnnounceEvent::None,
        true,
        Some(&[30, 31]),
    );
    let recipients: Vec<_> = out.offers().into_iter().map(|(ConnId(c), _)| c).collect();
    assert_eq!(recipients, [3]);

    shard.check_invariants().unwrap();
}
