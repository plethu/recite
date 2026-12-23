//! Matching a call's arguments to the parameters its schema declares.

use super::ParameterDefinition;
use crate::ast::CallArgument;

/// Why an argument belongs to no parameter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MisplacedArgument {
    /// Every parameter already has an argument.
    Extra,
    /// No parameter has this name.
    UnknownName,
    /// The named parameter already has an argument.
    Repeated,
}

/// Which parameter each argument of a call belongs to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArgumentPlaces {
    parameters: Vec<Result<usize, MisplacedArgument>>,
    arguments: Vec<Option<usize>>,
}

impl ArgumentPlaces {
    /// Places arguments without a name in schema order, and named ones by their name.
    #[must_use]
    pub fn new(params: &[ParameterDefinition], args: &[CallArgument]) -> Self {
        let mut arguments = vec![None; params.len()];
        let parameters = args
            .iter()
            .enumerate()
            .map(|(index, argument)| {
                let parameter = match &argument.name {
                    Some(name) => params
                        .iter()
                        .position(|parameter| parameter.name == name.text)
                        .ok_or(MisplacedArgument::UnknownName)?,
                    None if index < params.len() => index,
                    None => return Err(MisplacedArgument::Extra),
                };
                if arguments[parameter].is_some() {
                    return Err(MisplacedArgument::Repeated);
                }
                arguments[parameter] = Some(index);
                Ok(parameter)
            })
            .collect();
        Self {
            parameters,
            arguments,
        }
    }

    /// The parameter each argument belongs to, in source order.
    #[must_use]
    pub fn parameters(&self) -> &[Result<usize, MisplacedArgument>] {
        &self.parameters
    }

    /// The argument each parameter takes, in schema order.
    #[must_use]
    pub fn arguments(&self) -> &[Option<usize>] {
        &self.arguments
    }
}

/// The first argument given by position whose type another argument given by position shares.
/// Swapping those parameters in the schema would change what the call means without an error.
#[must_use]
pub fn first_ambiguous_argument(
    params: &[ParameterDefinition],
    args: &[CallArgument],
) -> Option<usize> {
    let by_position = args
        .iter()
        .zip(params)
        .take_while(|(argument, _)| argument.name.is_none())
        .count();
    first_shared_type(&params[..by_position])
}

/// The first parameter whose type a later one shares.
#[must_use]
pub fn first_shared_type(params: &[ParameterDefinition]) -> Option<usize> {
    params.iter().enumerate().position(|(index, parameter)| {
        params[index + 1..]
            .iter()
            .any(|later| later.type_ref == parameter.type_ref)
    })
}

#[cfg(test)]
mod tests;
