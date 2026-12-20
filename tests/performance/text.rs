//! Optional timing in the private gpui-base source copy only.
use std::{sync::OnceLock, time::Instant};

type Record = fn(&'static str, Instant, Instant);
pub static SINK: OnceLock<Record> = OnceLock::new();

pub(crate) struct Timing(&'static str, Instant);

pub(crate) fn span(label: &'static str) -> Timing {
    Timing(label, Instant::now())
}

impl Drop for Timing {
    fn drop(&mut self) {
        if let Some(record) = SINK.get() {
            record(self.0, self.1, Instant::now());
        }
    }
}
