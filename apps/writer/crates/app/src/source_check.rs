//! A background check of the open document's text that keeps only the newest answer.
//!
//! The accepted source is compared with the one last sent. When it changed, the frontend's worker
//! is asked to check it off the UI thread. Each request carries a generation, and a result counts
//! only while the document still holds the text it was checked against.
use recite_writer_model::Document;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

/// Which check a result belongs to. Each request is newer than the last.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CheckGeneration(u64);

impl CheckGeneration {
    const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// A check configured by `C` that answers with `O`.
pub struct SourceCheck<C, O> {
    pub sender: Option<UnboundedSender<Request<C>>>,
    generation: CheckGeneration,
    pub(crate) requested: Option<Stamp<C>>,
    pub(crate) checked: Option<Checked<C, O>>,
}

impl<C, O> Default for SourceCheck<C, O> {
    fn default() -> Self {
        Self {
            sender: None,
            generation: CheckGeneration::default(),
            requested: None,
            checked: None,
        }
    }
}

/// What the latest request covered.
pub(crate) struct Stamp<C> {
    pub(crate) configuration: Arc<C>,
    pub(crate) source: Arc<str>,
}

/// One document source to check.
pub struct Request<C> {
    generation: CheckGeneration,
    pub(crate) configuration: Arc<C>,
    pub(crate) key: String,
    pub(crate) source: Arc<str>,
}

/// A checked source and its outcome.
pub struct Checked<C, O> {
    pub(crate) generation: CheckGeneration,
    pub(crate) configuration: Arc<C>,
    pub(crate) source: Arc<str>,
    pub(crate) outcome: O,
}

impl<C, O> std::fmt::Debug for Checked<C, O> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Checked")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl<C> Request<C> {
    pub(crate) fn answered<O>(self, outcome: O) -> Checked<C, O> {
        Checked {
            generation: self.generation,
            configuration: self.configuration,
            source: self.source,
            outcome,
        }
    }
}

impl<C: PartialEq, O> SourceCheck<C, O> {
    /// Whether nothing has been asked for, as without a configuration.
    pub(crate) fn is_idle(&self) -> bool {
        self.requested.is_none() && self.checked.is_none()
    }

    /// Ask for `document` to be checked when it, or `configuration`, changed since the last
    /// request. Without a configuration nothing is checked and earlier answers go.
    pub(crate) fn request_if_needed(
        &mut self,
        configuration: Option<&Arc<C>>,
        document: &Document,
    ) {
        let Some(configuration) = configuration else {
            self.requested = None;
            self.checked = None;
            return;
        };
        if let Some(stamp) = &mut self.requested
            && (Arc::ptr_eq(&stamp.configuration, configuration)
                || stamp.configuration == *configuration)
        {
            if !Arc::ptr_eq(&stamp.configuration, configuration) {
                stamp.configuration = configuration.clone();
            }
            if std::ptr::eq(stamp.source.as_ref(), document.source()) {
                return;
            }
            // The same text in a new allocation, as after a save, keeps its findings.
            if stamp.source.as_ref() == document.source() {
                stamp.source = document.source_snapshot();
                if let Some(checked) = &mut self.checked
                    && checked.source.as_ref() == document.source()
                {
                    checked.source = stamp.source.clone();
                }
                return;
            }
        }
        let Some(sender) = self.sender.as_ref().filter(|sender| !sender.is_closed()) else {
            return;
        };
        let generation = self.generation.next();
        let request = Request {
            generation,
            configuration: configuration.clone(),
            key: document.key().as_str().to_owned(),
            source: document.source_snapshot(),
        };
        let stamp = Stamp {
            configuration: request.configuration.clone(),
            source: request.source.clone(),
        };
        if sender.send(request).is_ok() {
            self.generation = generation;
            self.requested = Some(stamp);
        }
    }

    /// Keep a worker's result when it answers the newest request.
    pub(crate) fn accept(&mut self, mut checked: Checked<C, O>) {
        let Some(stamp) = &self.requested else {
            return;
        };
        if checked.generation == self.generation {
            // The request's text may have moved to a new allocation while it was checked.
            if !Arc::ptr_eq(&checked.source, &stamp.source) && checked.source == stamp.source {
                checked.source = stamp.source.clone();
            }
            self.checked = Some(checked);
        }
    }

    /// The newest result, while the document still holds the source it checked.
    pub(crate) fn current(&self, document: &Document) -> Option<&Checked<C, O>> {
        self.checked.as_ref().filter(|checked| {
            checked.generation == self.generation
                && std::ptr::eq(checked.source.as_ref(), document.source())
        })
    }

    /// Check again at the next request even though the source is unchanged.
    pub(crate) fn forget_request(&mut self) {
        self.requested = None;
    }
}
