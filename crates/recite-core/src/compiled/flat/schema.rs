use super::{
    availability_reason, block_speaker, condition, effect, interpolation, lookup, metadata,
    scene_header, source_files, source_map, statements, text_rows,
};

pub(super) const TABLE_COUNT: usize = statements::ARM_TABLE + 1;
pub(super) const WIDTHS: [u32; TABLE_COUNT] = {
    let mut widths = [0; TABLE_COUNT];
    put(&mut widths, 0, scene_header::SCENE_HEADER_WIDTHS);
    put(
        &mut widths,
        lookup::BLOCK_LOOKUP_TABLE,
        [lookup::LOOKUP_WIDTH; 3],
    );
    put(
        &mut widths,
        source_files::SOURCE_FILE_TABLE,
        source_files::SOURCE_FILE_WIDTHS,
    );
    widths[source_files::SOURCE_MAP_TABLE] = source_map::SOURCE_MAP_WIDTH;
    put(
        &mut widths,
        block_speaker::BLOCK_TABLE,
        block_speaker::BLOCK_SPEAKER_WIDTHS,
    );
    put(
        &mut widths,
        metadata::METADATA_TABLE,
        metadata::METADATA_WIDTHS,
    );
    put(&mut widths, effect::EFFECT_TABLE, effect::EFFECT_WIDTHS);
    put(
        &mut widths,
        condition::ROOT_TABLE,
        condition::CONDITION_WIDTHS,
    );
    put(
        &mut widths,
        availability_reason::REASON_TABLE,
        availability_reason::AVAILABILITY_REASON_WIDTHS,
    );
    put(
        &mut widths,
        interpolation::DESCRIPTOR_TABLE,
        interpolation::INTERPOLATION_WIDTHS,
    );
    put(
        &mut widths,
        text_rows::LINE_TABLE,
        text_rows::TEXT_ROW_WIDTHS,
    );
    put(&mut widths, statements::STATEMENT_TABLE, statements::WIDTHS);
    widths
};

const fn put<const N: usize>(widths: &mut [u32; TABLE_COUNT], start: usize, group: [u32; N]) {
    let mut i = 0;
    while i < N {
        assert!(widths[start + i] == 0, "scene table groups overlap");
        widths[start + i] = group[i];
        i += 1;
    }
}

pub(super) fn place<T: Copy, const N: usize>(target: &mut [T], start: usize, values: [T; N]) {
    target[start..start + N].copy_from_slice(&values);
}

#[cfg(test)]
pub(super) fn place_rows<'a, const N: usize>(
    target: &mut [&'a [u8]],
    start: usize,
    rows: &'a [Vec<u8>; N],
) {
    place(target, start, rows.each_ref().map(Vec::as_slice));
}
