use super::{ArgumentPlaces, MisplacedArgument, first_ambiguous_argument};
use crate::ast::{Argument, ArgumentName, CallArgument};
use crate::schema::{ParameterDefinition, SchemaTypeRef};
use crate::{SourcePosition, SourceSpan};

fn params(types: &[(&str, SchemaTypeRef)]) -> Vec<ParameterDefinition> {
    types
        .iter()
        .map(|(name, type_ref)| ParameterDefinition::new(*name, type_ref.clone()))
        .collect()
}

fn call(names: &[Option<&str>]) -> Vec<CallArgument> {
    let span = SourceSpan::point(
        "a.recite",
        SourcePosition::new(1, 1).expect("valid position"),
    );
    names
        .iter()
        .map(|name| {
            let argument = CallArgument::from(Argument::identifier("value"));
            match name {
                Some(name) => argument.with_name(ArgumentName::new(*name, span.clone())),
                None => argument,
            }
        })
        .collect()
}

fn transfer() -> Vec<ParameterDefinition> {
    params(&[
        ("from", SchemaTypeRef::Speaker),
        ("to", SchemaTypeRef::Speaker),
        ("count", SchemaTypeRef::Int),
    ])
}

#[test]
fn named_arguments_take_their_own_parameter() {
    let places = ArgumentPlaces::new(&transfer(), &call(&[None, Some("count"), Some("to")]));

    assert_eq!(places.parameters(), [Ok(0), Ok(2), Ok(1)]);
    assert_eq!(places.arguments(), [Some(0), Some(2), Some(1)]);
}

#[test]
fn misplaced_arguments_say_why() {
    let places = ArgumentPlaces::new(&transfer(), &call(&[None, Some("from"), Some("form")]));
    assert_eq!(
        places.parameters(),
        [
            Ok(0),
            Err(MisplacedArgument::Repeated),
            Err(MisplacedArgument::UnknownName)
        ]
    );
    assert_eq!(places.arguments(), [Some(0), None, None]);

    let places = ArgumentPlaces::new(&transfer(), &call(&[None; 4]));
    assert_eq!(places.parameters()[3], Err(MisplacedArgument::Extra));
}

#[test]
fn only_arguments_by_position_that_share_a_type_are_ambiguous() {
    let ambiguous = |names: &[Option<&str>]| first_ambiguous_argument(&transfer(), &call(names));

    assert_eq!(ambiguous(&[None, None, None]), Some(0));
    assert_eq!(ambiguous(&[None, Some("to"), Some("count")]), None);
    assert_eq!(ambiguous(&[Some("from"), Some("to"), Some("count")]), None);

    let later = params(&[
        ("count", SchemaTypeRef::Int),
        ("from", SchemaTypeRef::Speaker),
        ("to", SchemaTypeRef::Speaker),
    ]);
    assert_eq!(first_ambiguous_argument(&later, &call(&[None; 3])), Some(1));
}
