//! A write a store's writer runs for a caller: the job, then its result,
//! which reaches the caller once the commit is known.

use tokio::sync::oneshot;

use crate::{BoxFut, Error, Result, WriteJob};

/// One queued write on transactions of type `T`: its job, then its result
/// once the transaction's commit is known.
pub trait Queued<T>: Send {
    /// Runs the job; returns whether its writes stay.
    fn run<'t>(&'t mut self, txn: &'t mut T) -> BoxFut<'t, bool>;
    /// Delivers the result: `commit` says whether the transaction
    /// committed.
    fn finish(self: Box<Self>, commit: std::result::Result<(), String>);
}

/// A [`WriteJob`] and the channel its result goes back on.
pub struct Request<T, R> {
    job: Option<WriteJob<T, R>>,
    result: Option<Result<R>>,
    reply: oneshot::Sender<Result<R>>,
}

impl<T, R> Request<T, R> {
    /// A request for `job`, and the receiver its result arrives on.
    pub fn new(job: WriteJob<T, R>) -> (Self, oneshot::Receiver<Result<R>>) {
        let (reply, result) = oneshot::channel();
        let request = Self {
            job: Some(job),
            result: None,
            reply,
        };
        (request, result)
    }
}

impl<T: Send + 'static, R: Send + 'static> Queued<T> for Request<T, R> {
    fn run<'t>(&'t mut self, txn: &'t mut T) -> BoxFut<'t, bool> {
        let job = self.job.take();
        Box::pin(async move {
            let Some(job) = job else {
                return false;
            };
            let result = job(txn).await;
            let keep = result.is_ok();
            self.result = Some(result);
            keep
        })
    }

    fn finish(self: Box<Self>, commit: std::result::Result<(), String>) {
        let result = match (commit, self.result) {
            (Ok(()), Some(result)) => result,
            (Err(_), Some(Err(error))) => Err(error),
            (Err(error), Some(Ok(_))) => Err(Error::Internal(error)),
            (Err(error), None) => Err(Error::Internal(error)),
            (Ok(()), None) => Err(Error::internal("the write job never ran")),
        };
        let _ = self.reply.send(result);
    }
}
