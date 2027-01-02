use super::super::scalar::{self, ScalarError};
use super::super::strings::StringBudget;
use super::super::write;
use super::{
    ARGUMENT_WIDTH, ArgumentError, Arguments, CompiledArgument, Envelope, IDENTIFIER, SCALAR_LEN,
    encode,
};
use crate::compiled::flat::tests::packing::body_pool_offset;

fn read_error(row: [u8; SCALAR_LEN], pool: &str, budget: usize) -> ArgumentError {
    let bytes = write(&[ARGUMENT_WIDTH], &[&row], pool, "header").expect("envelope bytes");
    let envelope = Envelope::read(&bytes, &[ARGUMENT_WIDTH]).expect("valid envelope");
    let table = envelope.table(0).expect("argument table");
    let mut remaining = StringBudget::new(budget);
    Arguments::read(&envelope, &table, &mut remaining).unwrap_err()
}

#[test]
fn identifier_tag_is_distinct_from_scalar_string() {
    let offset = body_pool_offset(&[ARGUMENT_WIDTH], &[SCALAR_LEN]).expect("pool offset");
    let mut pool = String::new();
    let row = encode(
        &CompiledArgument::Identifier("変数".into()),
        &mut pool,
        offset,
    )
    .expect("identifier");
    let bytes = write(&[ARGUMENT_WIDTH], &[&row], &pool, "").expect("envelope bytes");
    let envelope = Envelope::read(&bytes, &[ARGUMENT_WIDTH]).expect("valid envelope");
    assert_eq!(
        scalar::read(envelope.body_pool(), &row),
        Err(ScalarError::Tag)
    );
}

#[test]
fn rejects_invalid_tags_references_and_identifier_shapes() {
    let offset = body_pool_offset(&[ARGUMENT_WIDTH], &[SCALAR_LEN]).expect("pool offset");
    for (tag, offset, len, pool, budget, expected) in [
        (
            42,
            offset,
            3,
            "語",
            3,
            ArgumentError::Scalar(ScalarError::Tag),
        ),
        (
            IDENTIFIER,
            offset + 1,
            2,
            "語",
            3,
            ArgumentError::Identifier,
        ),
        (IDENTIFIER, offset, 2, "語", 3, ArgumentError::Identifier),
        (
            IDENTIFIER,
            offset + 3,
            6,
            "語",
            9,
            ArgumentError::Identifier,
        ),
        (IDENTIFIER, u32::MAX, 1, "語", 3, ArgumentError::Identifier),
        (IDENTIFIER, offset, 0, "", 0, ArgumentError::Identifier),
        (IDENTIFIER, offset, 3, "a b", 3, ArgumentError::Identifier),
        (IDENTIFIER, offset, 3, "a b", 2, ArgumentError::StringBudget),
        (0, offset, 3, "語", 2, ArgumentError::StringBudget),
        (3, 2, 0, "", 0, ArgumentError::Scalar(ScalarError::Boolean)),
    ] {
        let words = [tag, offset, len].map(u32::to_le_bytes);
        let row = words.as_flattened().try_into().expect("argument row");
        assert_eq!(
            read_error(row, pool, budget),
            expected,
            "tag {tag}, offset {offset}, len {len}"
        );
    }
}
