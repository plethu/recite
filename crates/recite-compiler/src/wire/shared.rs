use recite_core::compiled::TableRange;

pub(in crate::wire) fn range_to_u32<I: Copy>(
    range: TableRange<I>,
    index: impl Fn(I) -> u32,
) -> (u32, u32) {
    (index(range.start), range.len)
}
