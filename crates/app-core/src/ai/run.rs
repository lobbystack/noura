//! One loop for every run (ADR 0010): a plain chat's answer is a run of
//! the default Orb, and an Orb's is a run of that Orb. [`machine`] holds
//! the sans-IO step machine, and [`driver`] carries out its effects on
//! this device: requests to the provider, tool calls, questions for you,
//! checkpoints and the run record.

pub(crate) mod blobs;
pub(crate) mod budgets;
pub(crate) mod circles;
pub(crate) mod driver;
pub(crate) mod gates;
pub(crate) mod lease;
pub(crate) mod machine;
pub(crate) mod turns;

pub(crate) use driver::REVIEW_MESSAGE;
pub(crate) use machine::REVIEW;
