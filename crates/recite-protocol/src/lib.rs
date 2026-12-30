//! The two-record CLI protocol. Streaming watch has its own lifecycle.
mod command;
pub mod conversion;
mod errors;
mod sequence;

pub use command::{StructuredCommand, StructuredInvocation};
pub use errors::{
    ErrorCategory, ErrorCode, ErrorOperation, MachinePathProjection, StructuredError,
};
pub use sequence::RecordSequence;
use serde::{
    Deserialize, Serialize,
    de::{DeserializeOwned, IgnoredAny},
};

const VERSION: u16 = 1;
pub const FAILURE: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultStatus {
    Success,
    ContentDiagnostics,
}

impl ResultStatus {
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::ContentDiagnostics => FAILURE,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ErrorStatus {
    Failure,
}

#[derive(Serialize, Deserialize)]
struct Record<T, D> {
    version: u16,
    sequence: RecordSequence,
    #[serde(flatten)]
    event: Event<T, D>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event")]
enum Event<T, D> {
    #[serde(rename = "command.started")]
    Started {
        #[serde(flatten)]
        invocation: StructuredInvocation,
    },
    #[serde(rename = "command.result")]
    Result {
        #[serde(flatten)]
        invocation: StructuredInvocation,
        status: ResultStatus,
        exit_code: u8,
        data: T,
    },
    #[serde(rename = "command.error")]
    Error {
        #[serde(flatten)]
        invocation: StructuredInvocation,
        status: ErrorStatus,
        exit_code: u8,
        error: StructuredError<D>,
    },
}

#[derive(Debug)]
pub enum Response<T> {
    Result { status: ResultStatus, data: T },
    Error(StructuredError<IgnoredAny>),
}

#[derive(Debug, thiserror::Error)]
#[error("incompatible Recite command response")]
pub struct InvalidResponse;

impl StructuredInvocation {
    pub fn started(&self) -> impl Serialize {
        Record::<(), ()> {
            version: VERSION,
            sequence: RecordSequence(0),
            event: Event::Started {
                invocation: self.clone(),
            },
        }
    }

    pub fn result<T: Serialize>(self, status: ResultStatus, data: T) -> impl Serialize {
        Record::<_, ()> {
            version: VERSION,
            sequence: RecordSequence(1),
            event: Event::Result {
                invocation: self,
                status,
                exit_code: status.exit_code(),
                data,
            },
        }
    }

    pub fn error<D: Serialize>(self, error: StructuredError<D>) -> impl Serialize {
        Record::<(), _> {
            version: VERSION,
            sequence: RecordSequence(1),
            event: Event::Error {
                invocation: self,
                status: ErrorStatus::Failure,
                exit_code: FAILURE,
                error,
            },
        }
    }

    /// A signal has no process exit code and cannot confirm a complete response.
    pub fn decode<T: DeserializeOwned>(
        &self,
        stdout: &[u8],
        code: Option<i32>,
    ) -> Result<Response<T>, InvalidResponse> {
        let mut lines = stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty());
        let mut record = |sequence| {
            let bytes = lines.next().ok_or(InvalidResponse)?;
            let record: Record<T, IgnoredAny> =
                serde_json::from_slice(bytes).map_err(|_| InvalidResponse)?;
            if record.version != VERSION || record.sequence != RecordSequence(sequence) {
                return Err(InvalidResponse);
            }
            Ok(record.event)
        };
        let Event::Started { invocation } = record(0)? else {
            return Err(InvalidResponse);
        };
        if invocation != *self {
            return Err(InvalidResponse);
        }
        let terminal = record(1)?;
        if lines.next().is_some() {
            return Err(InvalidResponse);
        }
        let (invocation, exit_code, response) = match terminal {
            Event::Result {
                invocation,
                status,
                exit_code,
                data,
            } if status.exit_code() == exit_code => {
                (invocation, exit_code, Response::Result { status, data })
            }
            Event::Error {
                invocation,
                exit_code,
                error,
                ..
            } if exit_code == FAILURE => (invocation, exit_code, Response::Error(error)),
            _ => return Err(InvalidResponse),
        };
        if invocation != *self || Some(i32::from(exit_code)) != code {
            return Err(InvalidResponse);
        }
        Ok(response)
    }
}
