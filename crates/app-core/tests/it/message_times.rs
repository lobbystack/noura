//! What the model reads about time: each message of yours starts with when
//! you sent it, in your time zone, and a later request repeats the earlier
//! ones byte for byte, so a provider's cache of the chat still counts. The
//! chat's files keep each message as you wrote it.

use crate::support;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use local_core::{
    AiContentPart, AiProviderEventStream, AiStreamer, AiTransportMessage, ResolvedAiStreamRequest,
};
use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, Reply, Scripted},
};

/// A provider that keeps each request's messages as they were sent.
struct Recording {
    inner: Arc<Scripted>,
    sent: Mutex<Vec<Vec<AiTransportMessage>>>,
}

impl AiStreamer for Recording {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = local_core::Result<AiProviderEventStream>> + Send + '_>> {
        let messages = request
            .messages
            .iter()
            .filter(|message| message.role != "system")
            .cloned()
            .collect();
        self.sent.lock().unwrap().push(messages);
        self.inner.stream(request)
    }
}

/// The text of a message of yours, split after its first line.
fn yours(message: &AiTransportMessage) -> (&str, &str) {
    assert_eq!(message.role, "user");
    let AiContentPart::Text { text } = &message.content[0] else {
        panic!("{message:?}");
    };
    text.split_once('\n')
        .unwrap_or_else(|| panic!("no time before {text:?}"))
}

#[test]
fn each_message_says_when_you_sent_it_and_never_changes() {
    let files = orbs::meetings(&["read"], &[], "2026-11-01T10:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let provider = Arc::new(Recording {
        inner: Scripted::new(|_| Reply::Text("Noted.".to_owned())),
        sent: Mutex::default(),
    });
    let mut app = fixture.app_with(system.clone());
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();

    app.send_to_orb(MEETINGS, "Remind me in two hours.")
        .unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    // Hours later, the first message still says when you sent it.
    system.set_clock("2026-11-16T19:30:00Z", "America/Toronto");
    app.send_to_orb(MEETINGS, "And now?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);

    let sent = provider.sent.lock().unwrap();
    assert_eq!(sent.len(), 2, "{sent:?}");
    let (time, said) = yours(&sent[0][0]);
    assert!(time.starts_with("[Sent "), "{time}");
    assert!(time.ends_with(" America/Toronto]"), "{time}");
    assert_eq!(said, "Remind me in two hours.");
    assert_eq!(sent[1][..sent[0].len()], sent[0][..]);
    assert_eq!(yours(sent[1].last().unwrap()).1, "And now?");

    for (path, bytes) in fixture.snapshot() {
        let text = String::from_utf8_lossy(bytes.as_deref().unwrap_or_default());
        assert!(!text.contains("[Sent "), "{path:?}: {text}");
    }
}
