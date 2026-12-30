use std::io::Write;

use recite_protocol::StructuredInvocation;

use super::data::StructuredOutcome;
use super::errors::StructuredError;
use crate::error::CliError;

pub(super) struct ProtocolWriter<'a> {
    output: &'a mut dyn Write,
}

impl<'a> ProtocolWriter<'a> {
    pub(super) fn new(output: &'a mut dyn Write) -> Self {
        Self { output }
    }

    pub(super) fn started(&mut self, invocation: &StructuredInvocation) -> Result<(), CliError> {
        self.write_record(&invocation.started())
    }

    pub(super) fn result(
        &mut self,
        invocation: StructuredInvocation,
        outcome: StructuredOutcome,
    ) -> Result<u8, CliError> {
        let (status, data) = outcome.into_parts();
        self.write_record(&invocation.result(status, data))?;
        Ok(status.exit_code())
    }

    pub(super) fn error(
        &mut self,
        invocation: StructuredInvocation,
        error: StructuredError,
    ) -> Result<u8, CliError> {
        self.write_record(&invocation.error(error))?;
        Ok(recite_protocol::FAILURE)
    }

    fn write_record<T: serde::Serialize>(&mut self, record: &T) -> Result<(), CliError> {
        serde_json::to_writer(&mut *self.output, record).map_err(CliError::TraceJson)?;
        self.output.write_all(b"\n")?;
        self.output.flush()?;
        Ok(())
    }
}
