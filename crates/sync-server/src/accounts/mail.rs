//! Sending sign-in mail: SMTP through lettre, or Resend's HTTPS API, as
//! configuration picks. A transport reports only the kind of a failure:
//! providers' error texts often repeat the recipient, and the server's logs
//! hold no identifying data (§29).

use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// One message to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mail {
    /// The sender.
    pub from: String,
    /// The recipient.
    pub to: String,
    /// The subject.
    pub subject: String,
    /// The plain-text body.
    pub text: String,
    /// Names this message on every try to send it, so a mail service that
    /// took an earlier try sends it only once.
    pub key: String,
}

/// The kind of a failed send, which the server logs without the
/// provider's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MailError {
    /// The server has no mail transport.
    #[error("no mail transport is configured")]
    NotConfigured,
    /// The SMTP URL doesn't parse.
    #[error("the SMTP URL doesn't parse")]
    Configuration,
    /// The sender or the recipient isn't an address the transport takes.
    #[error("an address doesn't parse")]
    Address,
    /// The transport couldn't reach the mail server, or lost it.
    #[error("the mail server can't be reached")]
    Unreachable,
    /// The SMTP server refused the message for good.
    #[error("the mail server refused the message")]
    Refused,
    /// The SMTP server can't take the message now.
    #[error("the mail server put the message off")]
    PutOff,
    /// The mail service sends no more messages until its day ends.
    #[error("the mail service's daily quota is used up")]
    DailyQuota,
    /// The mail service sends no more messages until its month ends.
    #[error("the mail service's monthly quota is used up")]
    MonthlyQuota,
    /// Resend answered with this HTTP status.
    #[error("the mail service answered with status {status}")]
    Status {
        /// The status.
        status: u16,
        /// How long the service asked to wait before another try.
        retry_after: Option<Duration>,
    },
}

impl MailError {
    /// How long the mail service asked to wait before another try, zero
    /// when it didn't say, or none when another try can't help. Resend
    /// answers 409 while an earlier try with the same key is in progress.
    pub fn wait(&self) -> Option<Duration> {
        match self {
            MailError::Unreachable | MailError::PutOff => Some(Duration::ZERO),
            MailError::Status {
                status: 409 | 429 | 500..=599,
                retry_after,
            } => Some(retry_after.unwrap_or_default()),
            _ => None,
        }
    }

    /// Whether the failure would stop mail to any address, rather than only
    /// to the one it was sent to.
    fn stops_all_mail(&self) -> bool {
        !matches!(
            self,
            MailError::Address
                | MailError::Refused
                | MailError::Status {
                    status: 400 | 422,
                    ..
                }
        )
    }
}

/// How long the account pages say that mail is down after the last failed
/// send. A message that goes out ends it at once.
const DOWN_FOR: Duration = Duration::from_secs(15 * 60);

/// Whether this instance could send its last messages. It's in memory, so a
/// restart forgets it.
#[derive(Debug, Default)]
pub(crate) struct Health(Mutex<Option<Instant>>);

impl Health {
    /// Notes how a message ended, at `now`.
    pub(crate) fn note(&self, sent: Result<(), MailError>, now: Instant) {
        let mut failed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match sent {
            Ok(()) => *failed = None,
            Err(error) if error.stops_all_mail() => *failed = Some(now),
            Err(_) => {}
        }
    }

    /// Whether mail is down for everyone at `now`.
    pub(crate) fn is_down(&self, now: Instant) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|failed| now.duration_since(failed) < DOWN_FOR)
    }
}

/// A boxed send future.
pub type SendFuture<'a> = Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + 'a>>;

/// A way to send mail.
pub trait MailTransport: Send + Sync {
    /// Sends one message.
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a>;
}

/// SMTP through lettre, configured by a URL such as
/// `smtps://user:password@smtp.example.com` or
/// `smtp://smtp.example.com:587?tls=required`.
pub struct Smtp {
    transport: lettre::AsyncSmtpTransport<lettre::Tokio1Executor>,
}

impl Smtp {
    /// A transport for `url`.
    pub fn from_url(url: &str) -> Result<Self, MailError> {
        let transport = lettre::AsyncSmtpTransport::<lettre::Tokio1Executor>::from_url(url)
            .map_err(|_| MailError::Configuration)?
            .build();
        Ok(Self { transport })
    }
}

impl MailTransport for Smtp {
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a> {
        Box::pin(async move {
            use lettre::AsyncTransport;
            let from: lettre::message::Mailbox =
                mail.from.parse().map_err(|_| MailError::Address)?;
            // SMTP has no idempotency key. A Message-ID that stays the same
            // lets the recipient's mail service drop a second copy.
            let id = format!("<{}@{}>", mail.key, from.email.domain());
            let message = lettre::Message::builder()
                .message_id(Some(id))
                .from(from)
                .to(mail.to.parse().map_err(|_| MailError::Address)?)
                .subject(&mail.subject)
                .header(lettre::message::header::ContentType::TEXT_PLAIN)
                .body(mail.text.clone())
                .map_err(|_| MailError::Address)?;
            self.transport.send(message).await.map(|_| ()).map_err(|e| {
                if e.is_permanent() {
                    MailError::Refused
                } else if e.is_transient() {
                    MailError::PutOff
                } else {
                    MailError::Unreachable
                }
            })
        })
    }
}

/// Resend's HTTPS API, for hosts that block SMTP's ports.
pub struct Resend {
    http: reqwest::Client,
    api_key: String,
    endpoint: String,
}

/// How long one request to Resend may take.
const RESEND_TIMEOUT: Duration = Duration::from_secs(20);

/// Resend's endpoint for sending one message.
pub const RESEND_ENDPOINT: &str = "https://api.resend.com/emails";

impl Resend {
    /// A transport with `api_key`, posting to `endpoint`.
    pub fn new(api_key: String, endpoint: Option<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key,
            endpoint: endpoint.unwrap_or_else(|| RESEND_ENDPOINT.to_owned()),
        }
    }
}

impl MailTransport for Resend {
    fn send<'a>(&'a self, mail: &'a Mail) -> SendFuture<'a> {
        Box::pin(async move {
            let body = serde_json::json!({
                "from": mail.from,
                "to": [mail.to],
                "subject": mail.subject,
                "text": mail.text,
            });
            let response = self
                .http
                .post(&self.endpoint)
                .bearer_auth(&self.api_key)
                .header("content-type", "application/json")
                .header("idempotency-key", &mail.key)
                .timeout(RESEND_TIMEOUT)
                .body(body.to_string())
                .send()
                .await
                .map_err(|_| MailError::Unreachable)?;
            if response.status().is_success() {
                return Ok(());
            }
            let status = response.status().as_u16();
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|seconds| seconds.to_str().ok()?.trim().parse().ok())
                .map(Duration::from_secs);
            if status == 429 {
                // Only the error's name tells a used-up quota from a burst.
                let error: serde_json::Value = response.json().await.unwrap_or_default();
                match error["name"].as_str() {
                    Some("daily_quota_exceeded") => return Err(MailError::DailyQuota),
                    Some("monthly_quota_exceeded") => return Err(MailError::MonthlyQuota),
                    _ => {}
                }
            }
            Err(MailError::Status {
                status,
                retry_after,
            })
        })
    }
}

/// No transport: every send fails, so sign-up and email sign-in can't
/// work until the operator configures mail.
pub struct NoMail;

impl MailTransport for NoMail {
    fn send<'a>(&'a self, _mail: &'a Mail) -> SendFuture<'a> {
        Box::pin(async { Err(MailError::NotConfigured) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_is_down_until_a_message_goes_out_or_time_passes() {
        let health = Health::default();
        let start = Instant::now();
        assert!(!health.is_down(start));

        // A refusal of one address says nothing about the others.
        for error in [
            MailError::Address,
            MailError::Refused,
            MailError::Status {
                status: 422,
                retry_after: None,
            },
        ] {
            health.note(Err(error), start);
            assert!(!health.is_down(start), "{error}");
        }

        health.note(Err(MailError::DailyQuota), start);
        assert!(health.is_down(start));
        health.note(Err(MailError::Refused), start);
        assert!(health.is_down(start));
        health.note(Ok(()), start);
        assert!(!health.is_down(start));

        health.note(Err(MailError::Unreachable), start);
        assert!(health.is_down(start + DOWN_FOR / 2));
        assert!(!health.is_down(start + DOWN_FOR));
    }

    #[test]
    fn only_passing_failures_are_worth_another_try() {
        let status = |status, seconds: Option<u64>| MailError::Status {
            status,
            retry_after: seconds.map(Duration::from_secs),
        };
        assert_eq!(MailError::Unreachable.wait(), Some(Duration::ZERO));
        assert_eq!(status(500, None).wait(), Some(Duration::ZERO));
        assert_eq!(status(409, None).wait(), Some(Duration::ZERO));
        assert_eq!(status(429, Some(7)).wait(), Some(Duration::from_secs(7)));
        for last in [
            MailError::NotConfigured,
            MailError::Address,
            MailError::Refused,
            MailError::DailyQuota,
            MailError::MonthlyQuota,
            status(403, Some(7)),
            status(422, None),
        ] {
            assert_eq!(last.wait(), None, "{last}");
        }
    }
}
