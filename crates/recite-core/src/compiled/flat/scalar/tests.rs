use crate::compiled::flat::tests::packing::body_pool_offset;
use std::ptr;

use super::super::Envelope;
use super::super::{index, write};
use super::{EnvelopeError, ScalarError, ScalarValue, ScalarView, encode, read};

#[test]
fn roundtrips_fixed_little_endian_scalars() {
    for (value, expected, tag, payload) in [
        (
            ScalarValue::Integer(i64::MIN),
            ScalarView::Integer(i64::MIN),
            1_u32,
            i64::MIN.to_le_bytes(),
        ),
        (
            ScalarValue::Integer(i64::MAX),
            ScalarView::Integer(i64::MAX),
            1,
            i64::MAX.to_le_bytes(),
        ),
        (
            ScalarValue::Float(-0.0),
            ScalarView::Float(-0.0),
            2,
            (-0.0_f64).to_le_bytes(),
        ),
        (
            ScalarValue::Float(f64::MAX),
            ScalarView::Float(f64::MAX),
            2,
            f64::MAX.to_le_bytes(),
        ),
        (
            ScalarValue::Boolean(false),
            ScalarView::Boolean(false),
            3,
            0_u64.to_le_bytes(),
        ),
        (
            ScalarValue::Boolean(true),
            ScalarView::Boolean(true),
            3,
            1_u64.to_le_bytes(),
        ),
    ] {
        let bytes = encode(&value, &mut String::new(), 0).expect("encodable scalar");
        assert_eq!(bytes[..4], tag.to_le_bytes());
        assert_eq!(bytes[4..], payload);
        let asset = write(&[], &[], "", "").expect("empty envelope");
        let envelope = Envelope::read(&asset, &[]).expect("valid envelope");
        let decoded = read(envelope.body_pool(), &bytes).expect("valid scalar");
        assert_eq!(decoded, expected);
        if let ScalarView::Float(float) = decoded {
            assert_eq!(float.to_le_bytes(), payload);
        }
    }
}

#[test]
fn borrows_body_strings_and_rejects_invalid_references() {
    let offset = body_pool_offset(&[], &[]).expect("pool offset");
    let mut pool = String::new();
    let value = encode(&ScalarValue::String("語\0".into()), &mut pool, offset).expect("string");
    let empty =
        encode(&ScalarValue::String(String::new()), &mut pool, offset).expect("empty string");
    let asset = write(&[], &[], &pool, "header").expect("envelope");
    let envelope = Envelope::read(&asset, &[]).expect("valid envelope");
    let ScalarView::String(borrowed) = read(envelope.body_pool(), &value).expect("valid string")
    else {
        panic!("expected a string");
    };
    assert_eq!(borrowed, "語\0");
    assert!(ptr::eq(
        borrowed.as_ptr(),
        asset[index(offset).expect("offset")..].as_ptr()
    ));
    assert_eq!(
        read(envelope.body_pool(), &empty),
        Ok(ScalarView::String(""))
    );
    for (start, len) in [
        (offset - 1, 1_u32),
        (offset + 1, 1),
        (offset + 4, 1),
        (u32::MAX, 1),
        (offset, u32::MAX),
    ] {
        let mut invalid = value;
        invalid[4..8].copy_from_slice(&start.to_le_bytes());
        invalid[8..].copy_from_slice(&len.to_le_bytes());
        assert_eq!(
            read(envelope.body_pool(), &invalid),
            Err(ScalarError::String)
        );
    }
    assert_eq!(
        encode(&ScalarValue::String("x".into()), &mut pool, u32::MAX),
        Err(ScalarError::Envelope(EnvelopeError::Size))
    );
    assert_eq!(pool, "語\0");
}

#[test]
fn rejects_reserved_tags_nonfinite_floats_and_boolean_padding() {
    let asset = write(&[], &[], "", "").expect("empty envelope");
    let envelope = Envelope::read(&asset, &[]).expect("valid envelope");
    for (tag, payload, error) in [
        (4_u32, 0, ScalarError::Tag),
        (0x100, 0, ScalarError::Tag),
        (2, f64::NAN.to_bits(), ScalarError::Float),
        (2, f64::INFINITY.to_bits(), ScalarError::Float),
        (2, f64::NEG_INFINITY.to_bits(), ScalarError::Float),
        (3, 2, ScalarError::Boolean),
        (3, (1 << 63) | 1, ScalarError::Boolean),
    ] {
        let mut bytes = [0; 12];
        bytes[..4].copy_from_slice(&tag.to_le_bytes());
        bytes[4..].copy_from_slice(&payload.to_le_bytes());
        assert_eq!(read(envelope.body_pool(), &bytes), Err(error));
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            encode(&ScalarValue::Float(value), &mut String::new(), 0),
            Err(ScalarError::Float)
        );
    }
}
