use super::super::{
    DirectoryEntry, ENTRY_LEN, EnvelopeError, MAX_TABLES, PREFIX_LEN, index, layout, schema, word,
    write,
};

pub(in super::super) const fn schema_prefix<const N: usize>() -> [u32; N] {
    let mut widths = [0; N];
    let mut i = 0;
    while i < N {
        widths[i] = schema::WIDTHS[i];
        i += 1;
    }
    widths
}

pub(in super::super) fn pack_group<const N: usize>(
    widths: &[u32],
    start: usize,
    tables: &[Vec<u8>; N],
    pool: &str,
) -> Vec<u8> {
    let mut rows: [&[u8]; schema::TABLE_COUNT] = [&[]; schema::TABLE_COUNT];
    place_rows(&mut rows, start, tables);
    write(widths, &rows[..widths.len()], pool, "header").unwrap()
}

pub(in super::super) fn write_fixture<const N: usize>(
    widths: &[u32; N],
    plan: [usize; N],
    tables: [&[u8]; N],
    pool: &str,
) -> Vec<u8> {
    assert_eq!(tables.map(<[u8]>::len), plan);
    write(widths, &tables, pool, "header").unwrap()
}

pub(in super::super) fn table_start(bytes: &[u8], table: usize) -> usize {
    index(word(bytes, directory_entry(table)).unwrap()).unwrap()
}

pub(in super::super) fn set_table_word(bytes: &mut [u8], table: usize, offset: usize, value: u32) {
    let start = table_start(bytes, table) + offset;
    bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
}

pub(in super::super) fn set_row_word(
    bytes: &mut [u8],
    table: usize,
    row: usize,
    field: usize,
    value: u32,
) {
    let width = index(word(bytes, directory_entry(table) + 12).unwrap()).unwrap();
    set_table_word(bytes, table, row * width + field, value);
}

fn directory_entry(table: usize) -> usize {
    PREFIX_LEN + ENTRY_LEN * table
}

pub(in crate::compiled::flat) fn body_pool_offset(
    row_widths: &[u32],
    table_byte_lengths: &[usize],
) -> Result<u32, EnvelopeError> {
    layout(
        row_widths,
        table_byte_lengths.iter().copied(),
        &mut [DirectoryEntry::default(); MAX_TABLES],
    )
}

pub(in crate::compiled::flat) fn place_rows<'a, const N: usize>(
    target: &mut [&'a [u8]],
    start: usize,
    rows: &'a [Vec<u8>; N],
) {
    schema::place(target, start, rows.each_ref().map(Vec::as_slice));
}
