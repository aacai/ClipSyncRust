use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::{Receiver, Sender, unbounded};

use clipsync_core::engine::{self, Config, Event, FileUpload, LinkFactory, Status};
use clipsync_core::files::MAX_FILE_BYTES;
use clipsync_core::lan::{LanConfig, LanIdentity, LanRuntime};
use clipsync_core::link::{LinkEvent, MqttLink};
use clipsync_core::protocol::{
    PROTOCOL_VERSION, clip_topic, presence_topic, room_filter, room_hash, sync_topic,
};
use clipsync_core::room::RoomCrypto;
use clipsync_core::{ClipEnvelope, ClipPayload, FilePayload, PresenceEnvelope, PresencePayload};

const ROOM: &str = "TESTROOM01";
const ME: &str = "dev-me";

#[derive(Default)]
struct Broker {
    published: Mutex<Vec<(String, String)>>,
    filters: Mutex<Vec<String>>,
    will: Mutex<Option<(String, String)>>,
    inject: Mutex<Option<Sender<LinkEvent>>>,
    links: AtomicUsize,
    refuse_connect: AtomicBool,
    down: AtomicBool,
}

impl Broker {
    fn published(&self) -> Vec<(String, String)> {
        self.published.lock().unwrap().clone()
    }

    fn filters(&self) -> Vec<String> {
        self.filters.lock().unwrap().clone()
    }

    fn will(&self) -> Option<(String, String)> {
        self.will.lock().unwrap().clone()
    }

    fn links(&self) -> usize {
        self.links.load(Ordering::SeqCst)
    }

    fn inject(&self, event: LinkEvent) {
        let sender = self
            .inject
            .lock()
            .unwrap()
            .clone()
            .expect("no link is open");
        sender.try_send(event).expect("link pump stopped");
    }
}

#[derive(Clone, Default)]
struct FakeLinks {
    broker: Arc<Broker>,
}

struct FakeLink {
    broker: Arc<Broker>,
    events: Receiver<LinkEvent>,
    inject: Sender<LinkEvent>,
    connected: Arc<AtomicBool>,
}

impl LinkFactory for FakeLinks {
    type Link = FakeLink;

    fn create(&self, config: &Config, hash: &str, will_payload: &str) -> FakeLink {
        let (inject, events) = unbounded();
        *self.broker.inject.lock().unwrap() = Some(inject.clone());
        *self.broker.will.lock().unwrap() = Some((
            presence_topic(hash, &config.device_id),
            will_payload.to_string(),
        ));
        self.broker.links.fetch_add(1, Ordering::SeqCst);
        FakeLink {
            broker: Arc::clone(&self.broker),
            events,
            inject,
            connected: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl MqttLink for FakeLink {
    async fn connect(&self) -> Result<(), String> {
        if self.broker.refuse_connect.swap(false, Ordering::SeqCst) {
            return Err("refused".to_string());
        }
        self.connected.store(true, Ordering::SeqCst);
        let _ = self.inject.try_send(LinkEvent::Connected);
        Ok(())
    }

    async fn subscribe(&self, filter: &str) -> Result<(), String> {
        self.broker.filters.lock().unwrap().push(filter.to_string());
        Ok(())
    }

    async fn publish(&self, topic: &str, payload: &str) -> Result<(), String> {
        if self.broker.down.load(Ordering::SeqCst) || !self.connected.load(Ordering::SeqCst) {
            return Err("not connected".to_string());
        }
        self.broker
            .published
            .lock()
            .unwrap()
            .push((topic.to_string(), payload.to_string()));
        Ok(())
    }

    async fn next(&self) -> Option<LinkEvent> {
        self.events.recv().await.ok()
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    fn close(&self) {
        self.connected.store(false, Ordering::SeqCst);
    }
}

struct Harness {
    engine: engine::EngineHandle,
    broker: Arc<Broker>,
    hash: String,
    safety: String,
}

fn config() -> Config {
    Config {
        room_id: ROOM.to_string(),
        password: String::new(),
        room_key: None,
        device_id: ME.to_string(),
        device_name: "Me".to_string(),
        device_os: "rust".to_string(),
    }
}

fn crypto() -> RoomCrypto {
    RoomCrypto::open(ROOM, "").expect("room key")
}

impl Harness {
    async fn start() -> Self {
        let broker = Arc::new(Broker::default());
        let engine = engine::spawn(FakeLinks {
            broker: Arc::clone(&broker),
        });
        let safety = crypto().safety_number();
        let hash = room_hash(ROOM);
        let harness = Self {
            engine,
            broker,
            hash,
            safety,
        };
        harness.engine.join(config());
        harness
    }

    async fn next(&mut self) -> Event {
        tokio::time::timeout(std::time::Duration::from_secs(5), self.engine.events.recv())
            .await
            .expect("no event")
            .expect("engine stopped")
    }

    async fn online(&mut self) {
        loop {
            match self.next().await {
                Event::Status(Status::Online { safety }) => {
                    assert_eq!(safety, self.safety);
                    return;
                }
                Event::Status(Status::Connecting) => {}
                Event::Status(other) => panic!("unexpected status {other:?}"),
                _ => {}
            }
        }
    }

    async fn status(&mut self) -> Status {
        loop {
            if let Event::Status(status) = self.next().await {
                return status;
            }
        }
    }

    /// presence 整条进密文，AAD 是它落进的那条 topic。
    fn presence(&self, dev: &str, name: &str, online: bool, with: &RoomCrypto) -> (String, String) {
        self.presence_at(dev, name, online, 0, with)
    }

    fn presence_at(
        &self,
        dev: &str,
        name: &str,
        online: bool,
        ts_delta: i64,
        with: &RoomCrypto,
    ) -> (String, String) {
        let topic = presence_topic(&self.hash, dev);
        let wire = self.presence_wire(topic.clone(), dev, name, online, false, ts_delta, with);
        (topic, wire)
    }

    fn roll_call(&self, dev: &str, name: &str, with: &RoomCrypto) -> (String, String) {
        let topic = sync_topic(&self.hash);
        let wire = self.presence_wire(topic.clone(), dev, name, true, true, 0, with);
        (topic, wire)
    }

    #[allow(clippy::too_many_arguments)]
    fn presence_wire(
        &self,
        topic: String,
        dev: &str,
        name: &str,
        online: bool,
        answer: bool,
        ts_delta: i64,
        with: &RoomCrypto,
    ) -> String {
        let json = serde_json::to_string(&PresencePayload {
            dev: dev.to_string(),
            name: name.to_string(),
            os: "kotlin".to_string(),
            online,
            ts: clipsync_core::protocol::now_millis() + ts_delta,
            answer,
            lan: None,
        })
        .unwrap();
        let ct = with
            .encrypt(json.as_bytes(), topic.as_bytes())
            .expect("encrypt");
        serde_json::to_string(&PresenceEnvelope {
            v: PROTOCOL_VERSION,
            ct,
        })
        .unwrap()
    }

    fn open_presence(&self, topic: &str, wire: &str) -> PresencePayload {
        let envelope: PresenceEnvelope = serde_json::from_str(wire).unwrap();
        let plain = crypto()
            .decrypt(&envelope.ct, topic.as_bytes())
            .expect("decrypt");
        serde_json::from_str(&String::from_utf8(plain).unwrap()).unwrap()
    }

    fn clip(&self, dev: &str, name: &str, text: &str, with: &RoomCrypto) -> (String, String) {
        let topic = clip_topic(&self.hash);
        let payload = serde_json::to_string(&ClipPayload {
            text: text.to_string(),
            len: clipsync_core::protocol::utf16_len(text) as i32,
        })
        .unwrap();
        let ct = with
            .encrypt(payload.as_bytes(), topic.as_bytes())
            .expect("encrypt");
        let envelope = ClipEnvelope {
            v: PROTOCOL_VERSION,
            mid: "0123456789abcdef".to_string(),
            ts: clipsync_core::protocol::now_millis(),
            dev: dev.to_string(),
            name: name.to_string(),
            kind: "text".to_string(),
            ct,
        };
        (topic, serde_json::to_string(&envelope).unwrap())
    }

    fn file_clip(
        &self,
        dev: &str,
        name: &str,
        payload: &FilePayload,
        with: &RoomCrypto,
    ) -> (String, String) {
        let topic = clip_topic(&self.hash);
        let json = serde_json::to_string(payload).unwrap();
        let ct = with
            .encrypt(json.as_bytes(), topic.as_bytes())
            .expect("encrypt");
        let envelope = ClipEnvelope {
            v: PROTOCOL_VERSION,
            mid: "fedcba9876543210".to_string(),
            ts: clipsync_core::protocol::now_millis(),
            dev: dev.to_string(),
            name: name.to_string(),
            kind: "file".to_string(),
            ct,
        };
        (topic, serde_json::to_string(&envelope).unwrap())
    }
}

#[tokio::test(start_paused = true)]
async fn join_subscribes_then_announces_and_calls_roll() {
    let mut h = Harness::start().await;
    h.online().await;

    assert_eq!(h.broker.filters(), vec![room_filter(&h.hash)]);
    assert_eq!(h.broker.links(), 1);

    let published = h.broker.published();
    assert_eq!(published.len(), 2);
    assert_eq!(published[0].0, presence_topic(&h.hash, ME));
    let first = h.open_presence(&published[0].0, &published[0].1);
    assert!(first.online);
    assert_eq!(first.dev, ME);
    assert_eq!(first.name, "Me");
    assert_eq!(published[1].0, sync_topic(&h.hash));
    let roll = h.open_presence(&published[1].0, &published[1].1);
    assert!(roll.answer);
    assert_eq!(roll.dev, ME);
}

#[tokio::test(start_paused = true)]
async fn the_presence_will_is_handed_over_encrypted() {
    let mut h = Harness::start().await;
    h.online().await;

    let (topic, wire) = h.broker.will().expect("a link was opened");
    assert_eq!(topic, presence_topic(&h.hash, ME));
    let payload = h.open_presence(&topic, &wire);
    assert_eq!(payload.dev, ME);
    assert!(!payload.online);
}

#[tokio::test(start_paused = true)]
async fn own_clip_echo_is_dropped() {
    let mut h = Harness::start().await;
    h.online().await;
    let (topic, wire) = h.clip(ME, "Me", "echo", &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });

    let (other_topic, other_wire) = h.clip("peer", "Peer", "real", &crypto());
    h.broker.inject(LinkEvent::Message {
        topic: other_topic,
        payload: other_wire,
    });
    match h.next().await {
        Event::Clip(clip) => assert_eq!(clip.text, "real"),
        other => panic!("expected the peer clip, got {other:?}"),
    }
}

#[tokio::test]
async fn the_same_clip_uses_both_routes_and_lan_only_skips_mqtt() {
    let broker = Arc::new(Broker::default());
    let lan = LanConfig {
        port: 0,
        ..LanConfig::default()
    };
    let mut tx = engine::spawn_with_lan(
        FakeLinks {
            broker: broker.clone(),
        },
        Some(lan.clone()),
    );
    let room = format!("{ROOM}-{}", clipsync_core::protocol::random_mid());
    let hash = room_hash(&room);
    let (clips_tx, clips) = unbounded();
    let (peers, _peer_rx) = unbounded();
    let receiver = LanRuntime::start(
        lan,
        LanIdentity {
            id: "lan-peer".into(),
            name: "Peer".into(),
            os: "test".into(),
        },
        hash.clone(),
        clips_tx,
        peers,
    )
    .await
    .unwrap();
    let mut room_config = config();
    room_config.room_id = room.clone();
    tx.join(room_config);
    let crypto = RoomCrypto::open(&room, "").unwrap();
    let presence = presence_topic(&hash, "lan-peer");
    let mut info = receiver.info();
    info.addrs = vec!["127.0.0.1".into()];
    let plain = serde_json::to_vec(&PresencePayload {
        dev: "lan-peer".into(),
        name: "Peer".into(),
        os: "test".into(),
        online: true,
        ts: clipsync_core::protocol::now_millis(),
        answer: false,
        lan: Some(info),
    })
    .unwrap();
    let ct = crypto.encrypt(&plain, presence.as_bytes()).unwrap();
    let payload = serde_json::to_string(&PresenceEnvelope {
        v: PROTOCOL_VERSION,
        ct,
    })
    .unwrap();
    let ready = async {
        while let Some(event) = tx.events.recv().await {
            if matches!(event, Event::Status(Status::Online { .. })) {
                return;
            }
        }
        panic!("engine stopped");
    };
    tokio::time::timeout(Duration::from_secs(5), ready)
        .await
        .unwrap();
    broker.inject(LinkEvent::Message {
        topic: presence,
        payload,
    });
    let discovered = async {
        while let Some(event) = tx.events.recv().await {
            if matches!(event, Event::LanPeers(peers) if !peers.is_empty()) {
                return;
            }
        }
        panic!("engine stopped");
    };
    tokio::time::timeout(Duration::from_secs(5), discovered)
        .await
        .unwrap();

    tx.publish_text("both");
    let (topic, wire) = tokio::time::timeout(Duration::from_secs(5), clips.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(topic, clip_topic(&hash));
    tx.update_lan(false, true, Vec::new(), 0);
    tx.publish_text("lan only");
    let (lan_topic, lan_wire) = tokio::time::timeout(Duration::from_secs(5), clips.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(lan_topic, topic);
    let envelope: ClipEnvelope = serde_json::from_str(&lan_wire).unwrap();
    let plain = crypto.decrypt(&envelope.ct, topic.as_bytes()).unwrap();
    let clip: ClipPayload = serde_json::from_slice(&plain).unwrap();
    assert_eq!(clip.text, "lan only");
    let published: Vec<_> = broker
        .published()
        .into_iter()
        .filter(|(name, _)| name == &topic)
        .collect();
    assert_eq!(published, vec![(topic, wire)]);
}

#[tokio::test(start_paused = true)]
async fn a_replayed_clip_is_delivered_once() {
    let mut h = Harness::start().await;
    h.online().await;
    let (topic, payload) = h.clip("peer", "Peer", "received", &crypto());
    let event = LinkEvent::Message { topic, payload };
    h.broker.inject(event.clone());
    h.broker.inject(event);
    assert!(matches!(h.next().await, Event::Clip(clip) if clip.text == "received"));
    let duplicate = async {
        while let Some(event) = h.engine.events.recv().await {
            if matches!(event, Event::Clip(_)) {
                return;
            }
        }
        panic!("engine stopped");
    };
    assert!(
        tokio::time::timeout(Duration::from_millis(100), duplicate)
            .await
            .is_err()
    );
}

#[tokio::test(start_paused = true)]
async fn clip_from_another_room_key_is_dropped() {
    let mut h = Harness::start().await;
    h.online().await;
    let stranger = RoomCrypto::open("OTHERROOM", "").unwrap();
    let (topic, wire) = h.clip("peer", "Peer", "secret", &stranger);
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });

    let (topic, wire) = h.clip("peer2", "Peer2", "known", &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    match h.next().await {
        Event::Clip(clip) => assert_eq!(clip.text, "known"),
        other => panic!("expected only the readable clip, got {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn presence_builds_the_roster_and_flags_a_key_mismatch() {
    let mut h = Harness::start().await;
    h.online().await;

    let (topic, wire) = h.presence("p1", "Alice", true, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    match h.next().await {
        Event::Peers(peers) => {
            assert_eq!(peers.len(), 1);
            assert_eq!(peers[0].name, "Alice");
        }
        other => panic!("expected peers, got {other:?}"),
    }
    match h.next().await {
        Event::KeyMismatch(ids) => assert!(ids.is_empty()),
        other => panic!("expected no mismatch, got {other:?}"),
    }

    let stranger = RoomCrypto::open("OTHERROOM", "").unwrap();
    let (topic, wire) = h.presence("p2", "Bob", true, &stranger);
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });

    match h.next().await {
        Event::Peers(peers) => assert!(peers.iter().all(|peer| peer.name != "Bob")),
        other => panic!("expected peers, got {other:?}"),
    }
    match h.next().await {
        Event::KeyMismatch(ids) => assert_eq!(ids, vec!["p2".to_string()]),
        other => panic!("expected a mismatch, got {other:?}"),
    }

    // 那台设备改对了密码：能解开的那一条把警告撤掉。时间戳要比上一条新才认。
    let (topic, wire) = h.presence_at("p2", "Bob", true, 1_000, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_peers(&mut h, 2).await;
    match h.next().await {
        Event::KeyMismatch(ids) => assert!(ids.is_empty()),
        other => panic!("expected the mismatch to clear, got {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn the_mismatch_list_stops_growing_at_the_cap() {
    let mut h = Harness::start().await;
    h.online().await;
    let stranger = RoomCrypto::open("OTHERROOM", "").unwrap();

    for index in 0..12 {
        let (topic, wire) = h.presence(&peer_id(index), "Phone", true, &stranger);
        h.broker.inject(LinkEvent::Message {
            topic,
            payload: wire,
        });
    }

    // 每记下一条都发一对 Peers/KeyMismatch；到上限后剩下的那几条什么都不发
    let mut lists = Vec::new();
    for _ in 0..16 {
        if let Event::KeyMismatch(ids) = h.next().await {
            lists.push(ids);
        }
    }
    assert_eq!(lists.len(), 8);
    assert_eq!(lists[7].len(), 8);
    assert_eq!(lists[7], (0..8).map(peer_id).collect::<Vec<_>>());
}

/// 等「解不开」名单变成 expected 这一份；顺带盯住不该溜进来的正文。
async fn wait_mismatch(h: &mut Harness, expected: &[&str]) {
    let want: Vec<String> = expected.iter().map(|name| name.to_string()).collect();
    loop {
        match h.next().await {
            Event::KeyMismatch(ids) if ids == want => return,
            Event::Clip(clip) => panic!("a foreign-key clip slipped in: {clip:?}"),
            _ => {}
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_mismatch_is_named_from_the_clip_envelope() {
    let mut h = Harness::start().await;
    h.online().await;
    let stranger = RoomCrypto::open("OTHERROOM", "").unwrap();

    let (topic, wire) = h.presence("p2", "Bob", true, &stranger);
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_mismatch(&mut h, &["p2"]).await;

    // 密文照旧解不开，信封署名却是明文的：名单改口叫昵称
    let (topic, wire) = h.clip("p2", "Bob", "hello", &stranger);
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_mismatch(&mut h, &["Bob"]).await;
}

fn peer_id(index: usize) -> String {
    format!("peer-{index:02}")
}

#[tokio::test(start_paused = true)]
async fn goodbye_presence_removes_the_peer_and_a_foreign_roll_call_is_ignored() {
    let mut h = Harness::start().await;
    h.online().await;
    let stranger = RoomCrypto::open("OTHERROOM", "").unwrap();
    let (topic, wire) = h.presence("p1", "Alice", true, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_peers(&mut h, 1).await;
    let before = h.broker.published().len();

    // 解不开的点名帧不该换来一条自报
    let (topic, wire) = h.roll_call("p9", "Ghost", &stranger);
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    let (topic, wire) = h.presence("p1", "Alice", false, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_peers(&mut h, 0).await;
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert_eq!(h.broker.published().len(), before);
}

#[tokio::test(start_paused = true)]
async fn peers_expire_after_three_heartbeats() {
    let mut h = Harness::start().await;
    h.online().await;
    let (topic, wire) = h.presence("p1", "Alice", true, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_peers(&mut h, 1).await;

    tokio::time::advance(clipsync_core::engine::PRESENCE_TTL + std::time::Duration::from_millis(1))
        .await;
    wait_peers(&mut h, 0).await;
}

#[tokio::test(start_paused = true)]
async fn foreign_traffic_never_reaches_the_roster() {
    let mut h = Harness::start().await;
    h.online().await;

    h.broker.inject(LinkEvent::Message {
        topic: format!("cs/v1/{}/clip/extra", h.hash),
        payload: "{\"v\":1}".to_string(),
    });
    h.broker.inject(LinkEvent::Message {
        topic: presence_topic(&h.hash, "impostor"),
        payload:
            "{\"v\":1,\"dev\":\"ghost\",\"name\":\"Ghost\",\"online\":true,\"ts\":1,\"os\":\"x\"}"
                .to_string(),
    });
    h.broker.inject(LinkEvent::Message {
        topic: presence_topic(&h.hash, "p1"),
        payload: "not json".to_string(),
    });

    let (topic, wire) = h.presence("p1", "Alice", true, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    wait_peers_clean(&mut h, 1).await;
}

#[tokio::test(start_paused = true)]
async fn disconnect_hands_over_to_the_recovery_loop() {
    let mut h = Harness::start().await;
    h.online().await;

    h.broker.inject(LinkEvent::Disconnected);
    assert_eq!(h.status().await, Status::Offline { reason: None });

    tokio::time::advance(clipsync_core::engine::RECOVERY_BASE).await;
    h.online().await;
    assert_eq!(h.broker.links(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_failed_recovery_doubles_the_backoff() {
    let mut h = Harness::start().await;
    h.online().await;

    h.broker.refuse_connect.store(true, Ordering::SeqCst);
    h.broker.inject(LinkEvent::Disconnected);
    assert_eq!(h.status().await, Status::Offline { reason: None });

    tokio::time::advance(clipsync_core::engine::RECOVERY_BASE).await;
    assert_eq!(
        h.status().await,
        Status::Offline {
            reason: Some("refused".to_string())
        }
    );
    assert_eq!(h.broker.links(), 2);

    tokio::time::advance(clipsync_core::engine::RECOVERY_BASE).await;
    assert_eq!(h.broker.links(), 2);
    tokio::time::advance(std::time::Duration::from_millis(1)).await;
    h.online().await;
    assert_eq!(h.broker.links(), 3);
}

#[tokio::test(start_paused = true)]
async fn leave_announces_offline_before_closing() {
    let mut h = Harness::start().await;
    h.online().await;
    let before = h.broker.published().len();

    h.engine.leave();
    assert_eq!(h.status().await, Status::Idle);

    let published = h.broker.published();
    assert_eq!(published.len(), before + 1);
    let last = h.open_presence(&published[before].0, &published[before].1);
    assert!(!last.online);
    assert_eq!(last.dev, ME);
}

#[tokio::test(start_paused = true)]
async fn a_roll_call_gets_answered_but_is_never_a_peer() {
    let mut h = Harness::start().await;
    h.online().await;
    let before = h.broker.published().len();

    let (topic, wire) = h.roll_call("p9", "Ghost", &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }

    let published = h.broker.published();
    assert_eq!(published.len(), before + 1);
    assert_eq!(published[before].0, presence_topic(&h.hash, ME));
    assert_eq!(
        h.open_presence(&published[before].0, &published[before].1)
            .dev,
        ME
    );
    let mut roster = Vec::new();
    while let Ok(event) = h.engine.events.try_recv() {
        if let Event::Peers(peers) = event {
            roster = peers;
        }
    }
    assert!(roster.is_empty(), "a roll call is not a peer");
}

#[tokio::test(start_paused = true)]
async fn a_copy_is_recorded_even_when_the_wire_is_down() {
    let mut h = Harness::start().await;
    h.online().await;
    h.broker.down.store(true, Ordering::SeqCst);

    h.engine.publish_text("clipboard");
    match h.next().await {
        Event::Clip(clip) => {
            assert!(clip.mine);
            assert_eq!(clip.text, "clipboard");
        }
        other => panic!("expected the local clip, got {other:?}"),
    }
    assert_eq!(
        h.broker
            .published()
            .iter()
            .filter(|(topic, _)| topic == &clip_topic(&h.hash))
            .count(),
        0
    );
}

#[tokio::test(start_paused = true)]
async fn publish_file_sends_encrypted_metadata_and_announces_the_record() {
    let mut h = Harness::start().await;
    h.online().await;

    let bytes = b"hello";
    let sha = clipsync_core::crypto::sha256_hex(bytes);
    let upload = FileUpload {
        mid: "0f1e2d3c4b5a6978".into(),
        ts: 1_700_000_000_000,
        name: "report.pdf".into(),
        mime: "application/pdf".into(),
        size: bytes.len() as i64,
        sha256: sha.clone(),
        link: "https://litterbox.catbox.moe/cs-abc.bin".into(),
        expires_at: 1_700_259_200_000,
    };
    h.engine.publish_file(upload.clone(), true);

    match h.next().await {
        Event::Clip(clip) => {
            assert!(clip.mine);
            assert_eq!(clip.text, "report.pdf");
            let file = clip.file.expect("announced clip carries its file");
            assert_eq!(file.sha256, sha);
            assert_eq!(file.link, upload.link);
        }
        other => panic!("expected the local file clip, got {other:?}"),
    }

    let published = h.broker.published();
    let (topic, wire) = published
        .iter()
        .rev()
        .find(|(topic, _)| topic == &clip_topic(&h.hash))
        .expect("file envelope was published");
    let envelope: ClipEnvelope = serde_json::from_str(wire).unwrap();
    assert_eq!(envelope.kind, "file");
    assert_eq!(envelope.mid, upload.mid);
    assert_eq!(envelope.ts, upload.ts);
    let plain = crypto().decrypt(&envelope.ct, topic.as_bytes()).unwrap();
    let payload: FilePayload = serde_json::from_str(&String::from_utf8(plain).unwrap()).unwrap();
    assert_eq!(payload.name, "report.pdf");
    assert_eq!(payload.size, bytes.len() as i64);
    assert_eq!(payload.expires_at, upload.expires_at);
}

#[tokio::test(start_paused = true)]
async fn resend_publishes_without_adding_a_second_record() {
    let mut h = Harness::start().await;
    h.online().await;
    let upload = FileUpload {
        mid: "fedcba9876543210".into(),
        ts: 42,
        name: "queued.png".into(),
        mime: "image/png".into(),
        size: 3,
        sha256: "ab".into(),
        link: "https://litterbox.catbox.moe/cs-x.bin".into(),
        expires_at: 99,
    };
    h.engine.publish_file(upload, false);
    for _ in 0..100 {
        if h.broker
            .published()
            .iter()
            .any(|(topic, _)| topic == &clip_topic(&h.hash))
        {
            break;
        }
        tokio::task::yield_now().await;
    }
    let (topic, wire) = h
        .broker
        .published()
        .into_iter()
        .find(|(topic, _)| topic == &clip_topic(&h.hash))
        .expect("resent envelope was published");
    let envelope: ClipEnvelope = serde_json::from_str(&wire).unwrap();
    assert_eq!(envelope.kind, "file");
    assert_eq!(envelope.ts, 42);
    let _ = topic;

    h.broker.inject(LinkEvent::Message {
        topic: clip_topic(&h.hash),
        payload: "not json".to_string(),
    });
    let (topic, wire) = h.clip("peer", "Peer", "after", &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    match h.next().await {
        Event::Clip(clip) => assert_eq!(clip.text, "after"),
        other => panic!("resend should not emit a clip, got {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn incoming_file_metadata_becomes_a_file_clip() {
    let mut h = Harness::start().await;
    h.online().await;
    let payload = FilePayload {
        name: "../../etc/photo.png".into(),
        mime: "image/png".into(),
        size: 8,
        sha256: "abc".into(),
        link: "https://litterbox.catbox.moe/cs-y.bin".into(),
        expires_at: 123,
    };
    let (topic, wire) = h.file_clip("peer", "Pixel", &payload, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    match h.next().await {
        Event::Clip(clip) => {
            assert!(!clip.mine);
            assert_eq!(clip.text, "photo.png");
            assert_eq!(clip.mid, "fedcba9876543210");
            let file = clip.file.expect("file metadata is attached");
            assert_eq!(file.name, "../../etc/photo.png");
            assert_eq!(file.link, payload.link);
        }
        other => panic!("expected the incoming file, got {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn oversized_incoming_file_is_reported_and_dropped() {
    let mut h = Harness::start().await;
    h.online().await;
    let payload = FilePayload {
        name: "huge.iso".into(),
        mime: "application/octet-stream".into(),
        size: MAX_FILE_BYTES + 1,
        sha256: "abc".into(),
        link: "https://litterbox.catbox.moe/cs-z.bin".into(),
        expires_at: 123,
    };
    let (topic, wire) = h.file_clip("peer", "Pixel", &payload, &crypto());
    h.broker.inject(LinkEvent::Message {
        topic,
        payload: wire,
    });
    match h.next().await {
        Event::FileTooLarge(name) => assert_eq!(name, "huge.iso"),
        other => panic!("expected a too-large report, got {other:?}"),
    }
}

async fn wait_peers(h: &mut Harness, want: usize) {
    loop {
        if let Event::Peers(peers) = h.next().await {
            if peers.len() == want {
                return;
            }
        }
    }
}

/// 同一件事，但任何进「解不开」名单的帧都算 bug。
async fn wait_peers_clean(h: &mut Harness, want: usize) {
    loop {
        match h.next().await {
            Event::Peers(peers) if peers.len() == want => return,
            Event::KeyMismatch(ids) => assert!(ids.is_empty(), "junk reached the list: {ids:?}"),
            _ => {}
        }
    }
}
