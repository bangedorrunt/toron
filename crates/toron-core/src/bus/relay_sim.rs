// governed-by: ADR-0003
#![cfg(test)]

//! Seeded relay fault simulation (bd-gdg2.8, bd-34fc). The relay is the only
//! faulted component; `RelayBus` is exercised unchanged.

use std::collections::HashSet;
use std::time::Duration;

use proptest::prelude::*;

use crate::bus::mock_relay::{FaultPlan, MockRelay};
use crate::bus::{
    Bus, Filter, RelayBus, RelayBusConfig, RelayConfig, RelayRole, SubscriptionEvent,
};
use crate::nostr::{Event, Keys, Kind, Tag, Timestamp, gift_wrap};

const N: usize = 20;

async fn bus_for(url: &str, reconnect_interval: Option<Duration>) -> RelayBus {
    RelayBus::open(RelayBusConfig {
        relays: vec![RelayConfig {
            url: url.to_string(),
            role: RelayRole::ReadWrite,
        }],
        keys: Keys::generate(),
        federation_policy_enabled: true,
        reconnect_interval,
        ..Default::default()
    })
    .await
    .expect("open relay bus")
}

fn wrapped(i: usize) -> Event {
    let sender = Keys::generate();
    let recipient = Keys::generate();
    let rumor = gift_wrap::build_rumor(
        sender.public_key(),
        Timestamp::from(1_700_000_000 + i as u64),
        Kind::PrivateDirectMessage,
        vec![Tag::parse(["p", &recipient.public_key().to_hex()]).expect("p")],
        format!("relay-sim-{i}"),
    );
    gift_wrap::gift_wrap(&sender, &recipient.public_key(), rumor).expect("wrap")
}

async fn run_case(
    seed: u64,
    close_after: Option<usize>,
    reconnect_interval: Option<Duration>,
    reorder_window: usize,
) {
    let plan = FaultPlan {
        seed,
        drop_pct: 0,
        dup_pct: 40,
        reorder_window,
        eose_delay_ms: 0,
        close_after,
    };
    let relay = MockRelay::start_with_fault(plan).await;
    let url = relay.url().to_string();

    let subscriber = bus_for(&url, reconnect_interval).await;
    let publishers = [
        bus_for(&url, reconnect_interval).await,
        bus_for(&url, reconnect_interval).await,
    ];
    tokio::time::sleep(Duration::from_millis(200)).await;

    let mut sub = subscriber
        .subscribe(Filter::new().kinds([Kind::GiftWrap]))
        .await
        .expect("subscribe");

    let ready = tokio::time::timeout(Duration::from_millis(500), async {
        while let Some(ev) = sub.next().await {
            if matches!(ev, SubscriptionEvent::Eose) {
                return;
            }
        }
    })
    .await;
    assert!(
        ready.is_ok(),
        "subscription must reach EOSE before publishing"
    );
    // nostr-sdk resubscribes only when connected_at > subscribed_at, both in whole seconds.
    tokio::time::sleep(Duration::from_millis(1_100)).await;

    for i in 0..N {
        publishers[i % 2]
            .publish(wrapped(i))
            .await
            .expect("publish");
    }

    let mut ids = HashSet::new();
    let mut eose_count = 0usize;
    let mut closed = false;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(4_500);
    while tokio::time::Instant::now() < deadline {
        let next = tokio::time::timeout(Duration::from_millis(200), sub.next()).await;
        let ev = match next {
            Ok(Some(ev)) => ev,
            Ok(None) => break,
            Err(_) => continue,
        };
        match ev {
            SubscriptionEvent::Event(event) => {
                assert_eq!(event.kind.as_u16(), 1059, "R3: filter is enforced");
                assert!(ids.insert(event.id.to_hex()), "R1: no duplicate delivery");
            }
            SubscriptionEvent::Eose => eose_count += 1,
            SubscriptionEvent::Closed(_) => {
                closed = true;
                break;
            }
        }
        if ids.len() == N {
            break;
        }
    }

    if close_after.is_none() {
        assert!(eose_count <= 1, "R2: at most one EOSE per subscription");
        assert_eq!(
            ids.len(),
            N,
            "R5: every published event surfaces exactly once"
        );
    } else {
        assert!(
            !closed,
            "R4: a reconnecting subscription must not be Closed"
        );
        assert_eq!(ids.len(), N, "R4: replay heals with exactly-once delivery");
    }
    relay.shutdown();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4))]

    #[test]
    fn relay_bus_holds_its_invariants_under_faults(seed in any::<u64>()) {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        rt.block_on(run_case(seed, None, None, 3));
    }
}

#[tokio::test]
async fn relay_close_heals_by_reconnect_and_req_replay() {
    tokio::time::timeout(
        Duration::from_secs(5),
        run_case(7, Some(4), Some(Duration::from_millis(200)), 0),
    )
    .await
    .expect("R4: a closed relay must heal inside the bound");
}
