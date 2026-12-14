//! Live updates over the panel's own WebSocket connections, served by the app on the same port as
//! every page, so no broadcasting service runs beside it.
//!
//! A [`Topic`] fans one source out to everyone watching it: a server's console, state, and stats
//! today. Its journal numbers each entry (console lines) so a reconnecting viewer resumes right
//! after the last one it saw, and it remembers the latest message of each remembered kind (the
//! state) so a new viewer starts from the present. Topics live in this process only: the source
//! runs while someone watches and stops a while after the last viewer leaves.
//!
//! Frames are JSON objects `{"type": .., "seq": .., "data": ..}`; `seq` is set on journal entries.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket};
use laravel::container::singleton;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::{Notify, broadcast, watch};

/// Journal entries a topic keeps for viewers that reconnect.
const JOURNAL: usize = 500;
/// Frames a slow viewer may fall behind before it's disconnected to catch up from the journal.
const BUFFER: usize = 1024;
const PING: Duration = Duration::from_secs(25);
/// Tells the browser it fell behind and should reconnect, resuming from the journal.
const LAGGED: u16 = 4000;

/// Every topic with someone watching.
#[derive(Default)]
pub struct Hub {
    topics: Mutex<HashMap<String, Arc<Topic>>>,
}

#[singleton]
async fn hub() -> laravel::Result<Hub> {
    Ok(Hub::default())
}

impl Hub {
    /// Joins a topic. When nobody was watching it, the topic is created and handed to `start`,
    /// which starts its source.
    pub fn join(&self, key: &str, start: impl FnOnce(Arc<Topic>)) -> Viewer {
        let mut topics = self.topics.lock().expect("hub lock");
        let existing = topics.get(key).cloned();
        let created = existing.is_none();
        let topic = existing.unwrap_or_else(|| {
            let topic = Arc::new(Topic::new(key));
            topics.insert(key.to_owned(), Arc::clone(&topic));
            topic
        });
        topic.viewers.send_modify(|count| *count += 1);
        drop(topics);

        if created {
            start(Arc::clone(&topic));
        }

        Viewer { topic }
    }

    /// The topic, while someone watches it or its grace period runs.
    pub fn topic(&self, key: &str) -> Option<Arc<Topic>> {
        self.topics.lock().expect("hub lock").get(key).cloned()
    }

    /// Resolves once the topic has had no viewers for `grace`, removing it. A topic's source runs
    /// until this resolves.
    pub async fn abandoned(&self, topic: &Topic, grace: Duration) {
        let mut viewers = topic.viewers.subscribe();

        loop {
            if viewers.wait_for(|count| *count == 0).await.is_err() {
                return;
            }

            tokio::select! {
                () = tokio::time::sleep(grace) => {
                    let mut topics = self.topics.lock().expect("hub lock");
                    if *topic.viewers.borrow() == 0 {
                        if topics.get(&topic.key).is_some_and(|current| std::ptr::eq(&**current, topic)) {
                            topics.remove(&topic.key);
                        }
                        return;
                    }
                }
                _ = viewers.wait_for(|count| *count > 0) => {}
            }
        }
    }
}

/// One thing viewers watch, such as a server.
pub struct Topic {
    key: String,
    /// New for every topic, so a viewer resuming from an older one starts over.
    epoch: String,
    sender: broadcast::Sender<Utf8Bytes>,
    log: Mutex<Log>,
    viewers: watch::Sender<usize>,
    poked: Notify,
}

#[derive(Default)]
struct Log {
    next: u64,
    journal: VecDeque<(u64, Utf8Bytes)>,
    remembered: Vec<(&'static str, Utf8Bytes)>,
}

/// Where a reconnecting viewer left off.
#[derive(Clone, Debug)]
pub struct Resume {
    pub epoch: String,
    pub after: u64,
}

impl Topic {
    fn new(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            epoch: laravel::str::uuid().simple().to_string()[..12].to_owned(),
            sender: broadcast::channel(BUFFER).0,
            log: Mutex::default(),
            viewers: watch::Sender::new(0),
            poked: Notify::new(),
        }
    }

    pub fn viewers(&self) -> usize {
        *self.viewers.borrow()
    }

    /// Sends a numbered entry that reconnecting viewers catch up on.
    pub fn append(&self, kind: &'static str, data: impl Serialize) {
        let mut log = self.log.lock().expect("topic lock");
        let seq = log.next;
        log.next += 1;

        let frame = frame(kind, Some(seq), data);
        log.journal.push_back((seq, frame.clone()));
        if log.journal.len() > JOURNAL {
            log.journal.pop_front();
        }

        self.sender.send(frame).ok();
    }

    /// Sends a message and keeps it as the latest of its kind, which new viewers receive first.
    pub fn remember(&self, kind: &'static str, data: impl Serialize) {
        let mut log = self.log.lock().expect("topic lock");
        let frame = frame(kind, None, data);

        match log.remembered.iter_mut().find(|(remembered, _)| *remembered == kind) {
            Some((_, latest)) => *latest = frame.clone(),
            None => log.remembered.push((kind, frame.clone())),
        }

        self.sender.send(frame).ok();
    }

    /// Sends a message to whoever watches right now.
    pub fn publish(&self, kind: &'static str, data: impl Serialize) {
        self.sender.send(frame(kind, None, data)).ok();
    }

    /// Asks the source to look again now, such as right after a power action.
    pub fn poke(&self) {
        self.poked.notify_one();
    }

    pub async fn poked(&self) {
        self.poked.notified().await;
    }

    /// What a viewer receives on joining, and the receiver for everything after. Both are taken
    /// under the log's lock, so no entry is missed or sent twice.
    pub fn subscribe(&self, resume: Option<&Resume>) -> (Vec<Utf8Bytes>, broadcast::Receiver<Utf8Bytes>) {
        let log = self.log.lock().expect("topic lock");
        let receiver = self.sender.subscribe();
        let now = laravel::now().timestamp().as_millisecond();
        let mut frames = vec![frame("hello", None, json!({ "epoch": self.epoch, "now": now }))];

        let first = log.journal.front().map_or(log.next, |(seq, _)| *seq);
        let resumes =
            resume.filter(|resume| resume.epoch == self.epoch && resume.after < log.next && resume.after + 1 >= first);

        match resumes {
            Some(resume) => frames.extend(
                log.journal
                    .iter()
                    .filter(|(seq, _)| *seq > resume.after)
                    .map(|(_, frame)| frame.clone()),
            ),
            None => {
                frames.push(frame("reset", None, Value::Null));
                frames.extend(log.journal.iter().map(|(_, frame)| frame.clone()));
            }
        }

        frames.extend(log.remembered.iter().map(|(_, frame)| frame.clone()));

        (frames, receiver)
    }
}

/// A place in a topic's audience, given up when dropped.
pub struct Viewer {
    topic: Arc<Topic>,
}

impl Viewer {
    pub fn topic(&self) -> &Arc<Topic> {
        &self.topic
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.topic.viewers.send_modify(|count| *count = count.saturating_sub(1));
    }
}

/// Relays a topic to one browser until either side closes: first what it needs to catch up
/// (`resume`), then `extra` (such as a history only this viewer needs), then every new frame. Each
/// message the browser sends goes to `respond`, whose answer goes back to this browser alone.
pub async fn relay<F, Fut>(
    mut socket: WebSocket,
    viewer: Viewer,
    resume: Option<Resume>,
    extra: Vec<Utf8Bytes>,
    mut respond: F,
) where
    F: FnMut(Value) -> Fut,
    Fut: Future<Output = Option<Utf8Bytes>>,
{
    let (frames, mut receiver) = viewer.topic.subscribe(resume.as_ref());

    for frame in frames.into_iter().chain(extra) {
        if socket.send(Message::Text(frame)).await.is_err() {
            return;
        }
    }

    let mut ping = tokio::time::interval(PING);
    ping.reset();

    loop {
        tokio::select! {
            frame = receiver.recv() => match frame {
                Ok(frame) => {
                    if socket.send(Message::Text(frame)).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let close = CloseFrame { code: LAGGED, reason: "Catching up".into() };
                    socket.send(Message::Close(Some(close))).await.ok();
                    break;
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    let answer = match serde_json::from_str::<Value>(&text) {
                        Ok(message) => respond(message).await,
                        Err(_) => Some(error("That message isn't valid JSON.")),
                    };
                    if let Some(answer) = answer
                        && socket.send(Message::Text(answer)).await.is_err()
                    {
                        break;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            _ = ping.tick() => {
                if socket.send(Message::Ping(Default::default())).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// A frame of `kind` carrying `data`.
pub fn frame(kind: &str, seq: Option<u64>, data: impl Serialize) -> Utf8Bytes {
    let mut frame = json!({ "type": kind, "data": data });
    if let Some(seq) = seq {
        frame["seq"] = json!(seq);
    }

    frame.to_string().into()
}

/// An `error` frame with a message for the person watching.
pub fn error(message: impl std::fmt::Display) -> Utf8Bytes {
    frame("error", None, json!({ "message": message.to_string() }))
}
