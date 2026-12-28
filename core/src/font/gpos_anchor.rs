// Stage 1 notes: future positioning code must apply every supported lookup in the `mark`
// feature, not assume every lookup is MarkToBase (for example, Amiri lookup 1 is Pair).
// Mark positioning also needs buffering because RTL visual order emits marks before bases.

use ttf_parser::gpos::PositioningSubtable;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AnchorCoordinates {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MarkToBaseAnchorSelection {
    pub lookup_index: u16,
    pub subtable_index: u16,
    pub mark_glyph: ttf_parser::GlyphId,
    pub base_glyph: ttf_parser::GlyphId,
    pub mark_coverage_index: u16,
    pub base_coverage_index: u16,
    pub mark_class: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum VerificationError {
    MissingGpos,
    InvalidIndex,
    Unsupported,
    Malformed,
    Mismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum VerificationResult {
    Verified,
    NotApplicable,
}

pub(crate) fn verify_mark_to_base_anchor_format1(
    face: &ttf_parser::Face<'_>,
    selection: MarkToBaseAnchorSelection,
    mark_anchor: AnchorCoordinates,
    base_anchor: Option<AnchorCoordinates>,
) -> Result<VerificationResult, VerificationError> {
    let gpos = face.tables().gpos.ok_or(VerificationError::MissingGpos)?;
    let lookup = gpos
        .lookups
        .get(selection.lookup_index)
        .ok_or(VerificationError::InvalidIndex)?;
    let subtable = lookup
        .subtables
        .get::<PositioningSubtable<'_>>(selection.subtable_index)
        .ok_or(VerificationError::InvalidIndex)?;
    let PositioningSubtable::MarkToBase(subtable) = subtable else {
        return Err(VerificationError::Unsupported);
    };

    verify_coverage_indices(
        selection,
        subtable.mark_coverage.get(selection.mark_glyph),
        subtable.base_coverage.get(selection.base_glyph),
    )?;

    let (mark_class, parsed_mark_anchor) = subtable
        .marks
        .get(selection.mark_coverage_index)
        .ok_or(VerificationError::InvalidIndex)?;
    if mark_class != selection.mark_class || coordinates(parsed_mark_anchor) != mark_anchor {
        return Err(VerificationError::Mismatch);
    }

    if selection.base_coverage_index >= subtable.anchors.rows
        || selection.mark_class >= subtable.anchors.cols
    {
        return Err(VerificationError::InvalidIndex);
    }
    if selection.mark_coverage_index >= subtable.marks.len() || subtable.marks.is_empty() {
        return Err(VerificationError::InvalidIndex);
    }
    let parsed_base_anchor = subtable
        .anchors
        .get(selection.base_coverage_index, selection.mark_class)
        .map(coordinates);
    if parsed_base_anchor != base_anchor {
        return Err(VerificationError::Mismatch);
    }

    let raw_gpos = face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"GPOS"))
        .ok_or(VerificationError::MissingGpos)?;

    verify_raw_anchor_pair(raw_gpos, selection, mark_anchor, base_anchor)
}

fn coordinates(anchor: ttf_parser::gpos::Anchor<'_>) -> AnchorCoordinates {
    AnchorCoordinates {
        x: anchor.x,
        y: anchor.y,
    }
}

fn verify_coverage_indices(
    selection: MarkToBaseAnchorSelection,
    mark_coverage_index: Option<u16>,
    base_coverage_index: Option<u16>,
) -> Result<(), VerificationError> {
    if mark_coverage_index != Some(selection.mark_coverage_index)
        || base_coverage_index != Some(selection.base_coverage_index)
    {
        return Err(VerificationError::Mismatch);
    }
    Ok(())
}

fn verify_raw_anchor_pair(
    data: &[u8],
    selection: MarkToBaseAnchorSelection,
    mark_anchor: AnchorCoordinates,
    base_anchor: Option<AnchorCoordinates>,
) -> Result<VerificationResult, VerificationError> {
    if read_u16(data, 0)? != 1 {
        return Err(VerificationError::Unsupported);
    }

    let minor_version = read_u16(data, 2)?;
    let header_size = if minor_version == 0 { 10 } else { 14 };
    let lookup_list_offset = read_u16(data, 8)?;
    let lookup_list = offset_after(data, 0, lookup_list_offset, header_size)?;
    let lookup_count = read_u16(data, lookup_list)?;
    if selection.lookup_index >= lookup_count {
        return Err(VerificationError::InvalidIndex);
    }

    let lookup_records = checked_add(lookup_list, 2)?;
    let lookup_records_size = checked_mul(usize::from(lookup_count), 2)?;
    let lookup_records_end = checked_add(lookup_records, lookup_records_size)?;
    data.get(lookup_records..lookup_records_end)
        .ok_or(VerificationError::Malformed)?;
    let lookup_record = array_record(data, lookup_records, selection.lookup_index, 2)?;
    let lookup_offset = read_u16(data, lookup_record)?;
    let lookup_list_size = checked_add(2, lookup_records_size)?;
    let lookup = offset_after(data, lookup_list, lookup_offset, lookup_list_size)?;
    if read_u16(data, lookup)? != 4 {
        return Err(VerificationError::Unsupported);
    }

    let lookup_flags = read_u16(data, checked_add(lookup, 2)?)?;
    let subtable_count = read_u16(data, checked_add(lookup, 4)?)?;
    if selection.subtable_index >= subtable_count {
        return Err(VerificationError::InvalidIndex);
    }

    let subtable_offsets = checked_add(lookup, 6)?;
    let offsets_size = checked_mul(usize::from(subtable_count), 2)?;
    let offsets_end = checked_add(subtable_offsets, offsets_size)?;
    data.get(subtable_offsets..offsets_end)
        .ok_or(VerificationError::Malformed)?;
    if lookup_flags & 0x0010 != 0 {
        read_u16(data, offsets_end)?;
    }

    let subtable_record = array_record(data, subtable_offsets, selection.subtable_index, 2)?;
    let subtable_offset = read_u16(data, subtable_record)?;
    let lookup_size = checked_add(
        checked_add(6, offsets_size)?,
        if lookup_flags & 0x0010 != 0 { 2 } else { 0 },
    )?;
    let subtable = offset_after(data, lookup, subtable_offset, lookup_size)?;
    if read_u16(data, subtable)? != 1 {
        return Err(VerificationError::Unsupported);
    }

    let mark_coverage_offset = read_u16(data, checked_add(subtable, 2)?)?;
    let base_coverage_offset = read_u16(data, checked_add(subtable, 4)?)?;
    let class_count = read_u16(data, checked_add(subtable, 6)?)?;
    let mark_array_offset = read_u16(data, checked_add(subtable, 8)?)?;
    let base_array_offset = read_u16(data, checked_add(subtable, 10)?)?;
    if selection.mark_class >= class_count {
        return Err(VerificationError::InvalidIndex);
    }

    let mark_array = offset_after(data, subtable, mark_array_offset, 12)?;
    let mark_count = read_u16(data, mark_array)?;
    verify_raw_coverage(
        data,
        subtable,
        mark_coverage_offset,
        mark_count,
        selection.mark_coverage_index,
        selection.mark_glyph,
        12,
    )?;
    if selection.mark_coverage_index >= mark_count {
        return Err(VerificationError::InvalidIndex);
    }
    let mark_records_size = checked_mul(usize::from(mark_count), 4)?;
    let mark_records_start = checked_add(mark_array, 2)?;
    let mark_records_end = checked_add(mark_records_start, mark_records_size)?;
    data.get(mark_records_start..mark_records_end)
        .ok_or(VerificationError::Malformed)?;
    for mark_index in 0..mark_count {
        let mark_record = array_record(data, mark_records_start, mark_index, 4)?;
        let mark_class = read_u16(data, mark_record)?;
        if mark_class >= class_count {
            return Err(VerificationError::InvalidIndex);
        }
    }
    let mark_record = array_record(data, mark_records_start, selection.mark_coverage_index, 4)?;
    let raw_mark_class = read_u16(data, mark_record)?;
    if raw_mark_class >= class_count {
        return Err(VerificationError::InvalidIndex);
    }
    if raw_mark_class != selection.mark_class {
        return Err(VerificationError::Mismatch);
    }
    let mark_anchor_offset = read_u16(data, checked_add(mark_record, 2)?)?;
    verify_raw_anchor(
        data,
        mark_array,
        mark_anchor_offset,
        checked_add(2, mark_records_size)?,
        mark_anchor,
    )?;

    let base_array = offset_after(data, subtable, base_array_offset, 12)?;
    let base_count = read_u16(data, base_array)?;
    verify_raw_coverage(
        data,
        subtable,
        base_coverage_offset,
        base_count,
        selection.base_coverage_index,
        selection.base_glyph,
        12,
    )?;
    if selection.base_coverage_index >= base_count {
        return Err(VerificationError::InvalidIndex);
    }
    let base_record_size = checked_mul(usize::from(class_count), 2)?;
    let base_records_start = checked_add(base_array, 2)?;
    let base_records_size = checked_mul(usize::from(base_count), base_record_size)?;
    let base_records_end = checked_add(base_records_start, base_records_size)?;
    data.get(base_records_start..base_records_end)
        .ok_or(VerificationError::Malformed)?;
    let base_record = array_record(
        data,
        base_records_start,
        selection.base_coverage_index,
        base_record_size,
    )?;
    let base_anchor_record = array_record(data, base_record, selection.mark_class, 2)?;
    let base_anchor_offset = read_u16(data, base_anchor_record)?;
    if base_anchor_offset == 0 {
        return if base_anchor.is_none() {
            Ok(VerificationResult::NotApplicable)
        } else {
            Err(VerificationError::Mismatch)
        };
    }
    let raw_base_anchor = read_raw_anchor(
        data,
        base_array,
        base_anchor_offset,
        checked_add(2, base_records_size)?,
    )?;
    match base_anchor {
        Some(base_anchor) if raw_base_anchor == base_anchor => {}
        Some(_) => return Err(VerificationError::Mismatch),
        None => return Err(VerificationError::Mismatch),
    }
    Ok(VerificationResult::Verified)
}

fn verify_raw_coverage(
    data: &[u8],
    subtable: usize,
    relative_offset: u16,
    expected_count: u16,
    coverage_index: u16,
    expected_glyph: ttf_parser::GlyphId,
    minimum_offset: usize,
) -> Result<(), VerificationError> {
    let coverage = offset_after(data, subtable, relative_offset, minimum_offset)?;
    match read_u16(data, coverage)? {
        1 => {
            let glyph_count = read_u16(data, checked_add(coverage, 2)?)?;
            if glyph_count != expected_count {
                return Err(VerificationError::Malformed);
            }
            if coverage_index >= glyph_count {
                return Err(VerificationError::InvalidIndex);
            }
            let glyphs_start = checked_add(coverage, 4)?;
            let glyphs_size = checked_mul(usize::from(glyph_count), 2)?;
            let glyphs_end = checked_add(glyphs_start, glyphs_size)?;
            data.get(glyphs_start..glyphs_end)
                .ok_or(VerificationError::Malformed)?;
            let mut previous_glyph = None;
            for glyph_index in 0..glyph_count {
                let glyph_record = array_record(data, glyphs_start, glyph_index, 2)?;
                let glyph = ttf_parser::GlyphId(read_u16(data, glyph_record)?);
                if let Some(previous_glyph) = previous_glyph
                    && glyph.0 <= previous_glyph
                {
                    return Err(VerificationError::Malformed);
                }
                previous_glyph = Some(glyph.0);
            }
            let glyph_record = array_record(data, glyphs_start, coverage_index, 2)?;
            let glyph = ttf_parser::GlyphId(read_u16(data, glyph_record)?);
            if glyph != expected_glyph {
                return Err(VerificationError::Mismatch);
            }
        }
        2 => {
            let range_count = read_u16(data, checked_add(coverage, 2)?)?;
            let ranges_start = checked_add(coverage, 4)?;
            let ranges_size = checked_mul(usize::from(range_count), 6)?;
            let ranges_end = checked_add(ranges_start, ranges_size)?;
            data.get(ranges_start..ranges_end)
                .ok_or(VerificationError::Malformed)?;

            let mut coverage_count = 0u32;
            let mut coverage_cursor = 0u16;
            let mut previous_end = None;
            let mut selected_glyph = None;
            for range_index in 0..range_count {
                let range = array_record(data, ranges_start, range_index, 6)?;
                let start = read_u16(data, range)?;
                let end = read_u16(data, checked_add(range, 2)?)?;
                let start_coverage_index = read_u16(data, checked_add(range, 4)?)?;
                if start > end || start_coverage_index != coverage_cursor {
                    return Err(VerificationError::Malformed);
                }
                if let Some(previous_end) = previous_end
                    && start <= previous_end
                {
                    return Err(VerificationError::Malformed);
                }
                let range_size = u32::from(end - start) + 1;
                coverage_count = coverage_count
                    .checked_add(range_size)
                    .ok_or(VerificationError::Malformed)?;
                coverage_cursor = coverage_cursor
                    .checked_add(
                        u16::try_from(range_size).map_err(|_| VerificationError::Malformed)?,
                    )
                    .ok_or(VerificationError::Malformed)?;
                if coverage_index >= start_coverage_index && coverage_index < coverage_cursor {
                    let offset = coverage_index - start_coverage_index;
                    let glyph = start
                        .checked_add(offset)
                        .ok_or(VerificationError::Malformed)?;
                    selected_glyph = Some(ttf_parser::GlyphId(glyph));
                }
                previous_end = Some(end);
            }
            if coverage_count > u32::from(u16::MAX) || coverage_count != u32::from(expected_count) {
                return Err(VerificationError::Malformed);
            }
            if selected_glyph.is_none() {
                return Err(VerificationError::InvalidIndex);
            }
            if selected_glyph != Some(expected_glyph) {
                return Err(VerificationError::Mismatch);
            }
        }
        _ => return Err(VerificationError::Malformed),
    }
    Ok(())
}

fn verify_raw_anchor(
    data: &[u8],
    parent: usize,
    anchor_offset: u16,
    minimum_offset: usize,
    parsed: AnchorCoordinates,
) -> Result<(), VerificationError> {
    let raw = read_raw_anchor(data, parent, anchor_offset, minimum_offset)?;
    if raw != parsed {
        return Err(VerificationError::Mismatch);
    }
    Ok(())
}

fn read_raw_anchor(
    data: &[u8],
    parent: usize,
    anchor_offset: u16,
    minimum_offset: usize,
) -> Result<AnchorCoordinates, VerificationError> {
    let anchor = offset_after(data, parent, anchor_offset, minimum_offset)?;
    if read_u16(data, anchor)? != 1 {
        return Err(VerificationError::Unsupported);
    }
    Ok(AnchorCoordinates {
        x: read_i16(data, checked_add(anchor, 2)?)?,
        y: read_i16(data, checked_add(anchor, 4)?)?,
    })
}

fn array_record(
    data: &[u8],
    start: usize,
    index: u16,
    record_size: usize,
) -> Result<usize, VerificationError> {
    let record_start = checked_add(start, checked_mul(usize::from(index), record_size)?)?;
    let record_end = checked_add(record_start, record_size)?;
    data.get(record_start..record_end)
        .ok_or(VerificationError::Malformed)?;
    Ok(record_start)
}

fn offset_after(
    data: &[u8],
    base: usize,
    relative: u16,
    minimum_offset: usize,
) -> Result<usize, VerificationError> {
    if relative == 0 {
        return Err(VerificationError::Malformed);
    }
    if usize::from(relative) < minimum_offset {
        return Err(VerificationError::Malformed);
    }
    let absolute = checked_add(base, usize::from(relative))?;
    if absolute >= data.len() {
        return Err(VerificationError::Malformed);
    }
    Ok(absolute)
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, VerificationError> {
    let end = checked_add(offset, 2)?;
    let bytes = data.get(offset..end).ok_or(VerificationError::Malformed)?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_i16(data: &[u8], offset: usize) -> Result<i16, VerificationError> {
    let end = checked_add(offset, 2)?;
    let bytes = data.get(offset..end).ok_or(VerificationError::Malformed)?;
    Ok(i16::from_be_bytes([bytes[0], bytes[1]]))
}

fn checked_add(left: usize, right: usize) -> Result<usize, VerificationError> {
    left.checked_add(right).ok_or(VerificationError::Malformed)
}

fn checked_mul(left: usize, right: usize) -> Result<usize, VerificationError> {
    left.checked_mul(right).ok_or(VerificationError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::{
        AnchorCoordinates, MarkToBaseAnchorSelection, VerificationError, VerificationResult,
        checked_add, checked_mul, read_u16, verify_coverage_indices,
        verify_mark_to_base_anchor_format1, verify_raw_anchor_pair, verify_raw_coverage,
    };
    use ttf_parser::{Face, GlyphId, gpos::PositioningSubtable};

    const MARK_GLYPH: GlyphId = GlyphId(5);
    const BASE_GLYPH: GlyphId = GlyphId(7);
    const MARK_ANCHOR: AnchorCoordinates = AnchorCoordinates { x: 12, y: 34 };
    const BASE_ANCHOR: AnchorCoordinates = AnchorCoordinates { x: -56, y: 78 };

    #[derive(Debug)]
    struct Fixture {
        data: Vec<u8>,
        lookup_type: usize,
        lookup_list_offset: usize,
        subtable: usize,
        mark_coverage: usize,
        base_coverage: usize,
        mark_array: usize,
        base_array: usize,
        mark_class: usize,
        mark_anchor_offset: usize,
        base_anchor_offset: usize,
    }

    fn fixture(mark_format: u16, base_format: u16) -> Fixture {
        let mut data = vec![0; 10];
        write_u16(&mut data, 0, 1);
        write_u16(&mut data, 2, 0);

        let lookup_list = data.len();
        write_u16(&mut data, 8, lookup_list as u16);
        push_u16(&mut data, 1);
        push_u16(&mut data, 4);

        let lookup = data.len();
        push_u16(&mut data, 4);
        push_u16(&mut data, 0);
        push_u16(&mut data, 1);
        push_u16(&mut data, 8);

        let subtable = data.len();
        push_u16(&mut data, 1);
        for _ in 0..5 {
            push_u16(&mut data, 0);
        }
        write_u16(&mut data, subtable + 6, 1);

        let mark_coverage = data.len();
        push_u16(&mut data, 1);
        push_u16(&mut data, 1);
        push_u16(&mut data, MARK_GLYPH.0);

        let base_coverage = data.len();
        push_u16(&mut data, 1);
        push_u16(&mut data, 1);
        push_u16(&mut data, BASE_GLYPH.0);

        let mark_array = data.len();
        push_u16(&mut data, 1);
        let mark_class = data.len();
        push_u16(&mut data, 0);
        let mark_anchor_offset = data.len();
        push_u16(&mut data, 6);
        push_anchor(&mut data, mark_format, MARK_ANCHOR);

        let base_array = data.len();
        push_u16(&mut data, 1);
        let base_anchor_offset = data.len();
        push_u16(&mut data, 4);
        push_anchor(&mut data, base_format, BASE_ANCHOR);

        write_u16(&mut data, subtable + 2, (mark_coverage - subtable) as u16);
        write_u16(&mut data, subtable + 4, (base_coverage - subtable) as u16);
        write_u16(&mut data, subtable + 8, (mark_array - subtable) as u16);
        write_u16(&mut data, subtable + 10, (base_array - subtable) as u16);

        Fixture {
            data,
            lookup_type: lookup,
            lookup_list_offset: 8,
            subtable,
            mark_coverage,
            base_coverage,
            mark_array,
            base_array,
            mark_class,
            mark_anchor_offset,
            base_anchor_offset,
        }
    }

    fn push_anchor(data: &mut Vec<u8>, format: u16, coordinates: AnchorCoordinates) {
        push_u16(data, format);
        push_u16(data, coordinates.x as u16);
        push_u16(data, coordinates.y as u16);
        match format {
            2 => push_u16(data, 0),
            3 => {
                push_u16(data, 0);
                push_u16(data, 0);
            }
            _ => {}
        }
    }

    fn selection() -> MarkToBaseAnchorSelection {
        MarkToBaseAnchorSelection {
            lookup_index: 0,
            subtable_index: 0,
            mark_glyph: MARK_GLYPH,
            base_glyph: BASE_GLYPH,
            mark_coverage_index: 0,
            base_coverage_index: 0,
            mark_class: 0,
        }
    }

    fn verify(
        fixture: &Fixture,
        selection: MarkToBaseAnchorSelection,
    ) -> Result<VerificationResult, VerificationError> {
        verify_raw_anchor_pair(&fixture.data, selection, MARK_ANCHOR, Some(BASE_ANCHOR))
    }

    fn coverage_format1(glyphs: &[u16]) -> Vec<u8> {
        let mut data = vec![0; 12];
        let coverage = data.len();
        push_u16(&mut data, 1);
        push_u16(&mut data, glyphs.len() as u16);
        for &glyph in glyphs {
            push_u16(&mut data, glyph);
        }
        assert_eq!(coverage, 12);
        data
    }

    fn coverage_format2(ranges: &[(u16, u16, u16)]) -> Vec<u8> {
        let mut data = vec![0; 12];
        let coverage = data.len();
        push_u16(&mut data, 2);
        push_u16(&mut data, ranges.len() as u16);
        for &(start, end, start_index) in ranges {
            push_u16(&mut data, start);
            push_u16(&mut data, end);
            push_u16(&mut data, start_index);
        }
        assert_eq!(coverage, 12);
        data
    }

    fn push_u16(data: &mut Vec<u8>, value: u16) {
        data.extend_from_slice(&value.to_be_bytes());
    }

    fn write_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
    }

    #[test]
    fn accepts_format1_anchors() {
        assert_eq!(
            verify(&fixture(1, 1), selection()),
            Ok(VerificationResult::Verified)
        );
    }

    #[test]
    fn rejects_format2_anchors() {
        assert_eq!(
            verify(&fixture(2, 1), selection()),
            Err(VerificationError::Unsupported)
        );
        assert_eq!(
            verify(&fixture(1, 2), selection()),
            Err(VerificationError::Unsupported)
        );
    }

    #[test]
    fn rejects_format3_even_without_device_tables() {
        assert_eq!(
            verify(&fixture(3, 1), selection()),
            Err(VerificationError::Unsupported)
        );
        assert_eq!(
            verify(&fixture(1, 3), selection()),
            Err(VerificationError::Unsupported)
        );
    }

    #[test]
    fn rejects_invalid_lookup_and_subtable_indices() {
        let font_fixture = fixture(1, 1);
        let mut selected_glyphs = selection();
        selected_glyphs.lookup_index = 1;
        assert_eq!(
            verify(&font_fixture, selected_glyphs),
            Err(VerificationError::InvalidIndex)
        );

        let mut selected_glyphs = selection();
        selected_glyphs.subtable_index = 1;
        assert_eq!(
            verify(&font_fixture, selected_glyphs),
            Err(VerificationError::InvalidIndex)
        );
    }

    #[test]
    fn rejects_coverage_indices_outside_the_raw_arrays() {
        let font_fixture = fixture(1, 1);
        let mut selected_glyphs = selection();
        selected_glyphs.mark_coverage_index = 1;
        assert_eq!(
            verify(&font_fixture, selected_glyphs),
            Err(VerificationError::InvalidIndex)
        );

        let mut selected_glyphs = selection();
        selected_glyphs.base_coverage_index = 1;
        assert_eq!(
            verify(&font_fixture, selected_glyphs),
            Err(VerificationError::InvalidIndex)
        );
    }

    #[test]
    fn rejects_parsed_coverage_index_mismatches() {
        let mut selection = selection();
        assert_eq!(
            verify_coverage_indices(selection, Some(1), Some(0)),
            Err(VerificationError::Mismatch)
        );
        assert_eq!(
            verify_coverage_indices(selection, Some(0), Some(1)),
            Err(VerificationError::Mismatch)
        );
        selection.mark_coverage_index = 1;
        assert_eq!(
            verify_coverage_indices(selection, Some(0), Some(0)),
            Err(VerificationError::Mismatch)
        );
    }

    #[test]
    fn validates_format1_coverage_glyph_order_and_uniqueness() {
        let valid = coverage_format1(&[5, 7, 11]);
        assert_eq!(
            verify_raw_coverage(&valid, 0, 12, 3, 1, ttf_parser::GlyphId(7), 12),
            Ok(())
        );

        assert_eq!(
            verify_raw_coverage(&valid, 0, 11, 3, 1, ttf_parser::GlyphId(7), 12),
            Err(VerificationError::Malformed)
        );

        let unsorted = coverage_format1(&[7, 5, 11]);
        assert_eq!(
            verify_raw_coverage(&unsorted, 0, 12, 3, 1, ttf_parser::GlyphId(5), 12),
            Err(VerificationError::Malformed)
        );

        let duplicate = coverage_format1(&[5, 5, 11]);
        assert_eq!(
            verify_raw_coverage(&duplicate, 0, 12, 3, 1, ttf_parser::GlyphId(5), 12),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn validates_format2_coverage_ranges() {
        let valid = coverage_format2(&[(5, 7, 0), (10, 12, 3)]);
        assert_eq!(
            verify_raw_coverage(&valid, 0, 12, 6, 4, ttf_parser::GlyphId(11), 12),
            Ok(())
        );

        let overlapping = coverage_format2(&[(5, 7, 0), (7, 9, 3)]);
        assert_eq!(
            verify_raw_coverage(&overlapping, 0, 12, 6, 0, ttf_parser::GlyphId(5), 12),
            Err(VerificationError::Malformed)
        );

        let inconsistent_index = coverage_format2(&[(5, 7, 0), (10, 12, 2)]);
        assert_eq!(
            verify_raw_coverage(&inconsistent_index, 0, 12, 6, 0, ttf_parser::GlyphId(5), 12),
            Err(VerificationError::Malformed)
        );

        let reversed = coverage_format2(&[(10, 12, 0), (5, 7, 3)]);
        assert_eq!(
            verify_raw_coverage(&reversed, 0, 12, 6, 0, ttf_parser::GlyphId(10), 12),
            Err(VerificationError::Malformed)
        );

        let count_mismatch = coverage_format2(&[(5, 7, 0), (10, 12, 3)]);
        assert_eq!(
            verify_raw_coverage(&count_mismatch, 0, 12, 7, 0, ttf_parser::GlyphId(5), 12),
            Err(VerificationError::Malformed)
        );

        let mut range_bounds_mismatch = coverage_format2(&[(5, 7, 0)]);
        write_u16(&mut range_bounds_mismatch, 14, 2);
        assert_eq!(
            verify_raw_coverage(
                &range_bounds_mismatch,
                0,
                12,
                3,
                0,
                ttf_parser::GlyphId(5),
                12
            ),
            Err(VerificationError::Malformed)
        );

        let reversed_bounds = coverage_format2(&[(7, 5, 0)]);
        assert_eq!(
            verify_raw_coverage(&reversed_bounds, 0, 12, 1, 0, ttf_parser::GlyphId(7), 12),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn rejects_mark_and_base_coverage_count_mismatches() {
        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.mark_coverage + 2, 2);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.base_coverage + 2, 2);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.mark_coverage + 2, 0);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.base_coverage + 2, 0);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn rejects_mark_and_base_array_count_mismatches() {
        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.mark_array, 2);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.base_array, 2);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn rejects_class_count_and_matrix_dimension_mismatches() {
        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.subtable + 6, 2);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.mark_class, 1);
        let mut selected = selection();
        selected.mark_class = 1;
        assert_eq!(
            verify(&font_fixture, selected),
            Err(VerificationError::InvalidIndex)
        );
    }

    #[test]
    fn rejects_invalid_mark_class() {
        let fixture = fixture(1, 1);
        let mut selection = selection();
        selection.mark_class = 1;
        assert_eq!(
            verify(&fixture, selection),
            Err(VerificationError::InvalidIndex)
        );
    }

    #[test]
    fn distinguishes_invalid_mark_offset_from_absent_base_anchor() {
        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.mark_anchor_offset, 0);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.base_anchor_offset, 0);
        assert_eq!(
            verify_raw_anchor_pair(&font_fixture.data, selection(), MARK_ANCHOR, None),
            Ok(VerificationResult::NotApplicable)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.base_anchor_offset, 0);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Mismatch)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(
            &mut font_fixture.data,
            font_fixture.mark_anchor_offset,
            u16::MAX,
        );
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(
            &mut font_fixture.data,
            font_fixture.base_anchor_offset,
            u16::MAX,
        );
        assert_eq!(
            verify_raw_anchor_pair(&font_fixture.data, selection(), MARK_ANCHOR, None),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn rejects_truncated_data_and_out_of_bounds_offsets() {
        let mut font_fixture = fixture(1, 1);
        font_fixture.data.truncate(12);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        font_fixture.data.truncate(font_fixture.mark_coverage + 5);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        font_fixture.data.truncate(font_fixture.mark_array + 5);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(
            &mut font_fixture.data,
            font_fixture.lookup_list_offset,
            u16::MAX,
        );
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn rejects_raw_and_parsed_coordinate_mismatches() {
        let fixture = fixture(1, 1);
        assert_eq!(
            verify_raw_anchor_pair(
                &fixture.data,
                selection(),
                AnchorCoordinates { x: 1, y: 2 },
                Some(BASE_ANCHOR),
            ),
            Err(VerificationError::Mismatch)
        );
    }

    #[test]
    fn rejects_raw_mark_class_mismatches() {
        let mut fixture = fixture(1, 1);
        write_u16(&mut fixture.data, fixture.mark_class, 1);
        assert_eq!(
            verify(&fixture, selection()),
            Err(VerificationError::InvalidIndex)
        );
    }

    #[test]
    fn rejects_non_type4_lookups_and_checks_offset_overflow() {
        let mut fixture = fixture(1, 1);
        write_u16(&mut fixture.data, fixture.lookup_type, 9);
        assert_eq!(
            verify(&fixture, selection()),
            Err(VerificationError::Unsupported)
        );
        assert_eq!(
            checked_add(usize::MAX, 1),
            Err(VerificationError::Malformed)
        );
        assert_eq!(
            checked_mul(usize::MAX, 2),
            Err(VerificationError::Malformed)
        );
    }

    #[test]
    fn rejects_offsets_into_parent_headers() {
        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.lookup_list_offset, 9);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.lookup_type + 6, 6);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.subtable + 2, 0);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.subtable + 2, 11);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.subtable + 2, 12);
        assert_eq!(
            verify(&font_fixture, selection()),
            Ok(VerificationResult::Verified)
        );

        let mut font_fixture = fixture(1, 1);
        write_u16(&mut font_fixture.data, font_fixture.subtable + 4, 11);
        assert_eq!(
            verify(&font_fixture, selection()),
            Err(VerificationError::Malformed)
        );
    }

    const FACE_MARK_GLYPH: GlyphId = GlyphId(2);
    const FACE_BASE_GLYPH: GlyphId = GlyphId(4);
    const TEST_FONT: &[u8] =
        include_bytes!("../../../tests/tests/swfs/fonts/device_font_arabic_shaping/TestArabic.ttf");

    fn parsed_selection(
        face: &Face<'_>,
        subtable_index: u16,
    ) -> (
        MarkToBaseAnchorSelection,
        AnchorCoordinates,
        AnchorCoordinates,
    ) {
        let gpos = face.tables().gpos.expect("fixture GPOS table");
        let lookup_index = 0;
        let lookup = gpos.lookups.get(lookup_index).expect("fixture lookup");
        let subtable = lookup
            .subtables
            .get::<PositioningSubtable<'_>>(subtable_index)
            .expect("fixture subtable");
        let PositioningSubtable::MarkToBase(subtable) = subtable else {
            panic!("fixture subtable must be MarkToBase");
        };
        let mark_coverage_index = subtable
            .mark_coverage
            .get(FACE_MARK_GLYPH)
            .expect("fixture mark coverage");
        let base_coverage_index = subtable
            .base_coverage
            .get(FACE_BASE_GLYPH)
            .expect("fixture base coverage");
        let (mark_class, mark_anchor) = subtable
            .marks
            .get(mark_coverage_index)
            .expect("fixture mark record");
        let base_anchor = subtable
            .anchors
            .get(base_coverage_index, mark_class)
            .expect("fixture base anchor");

        (
            MarkToBaseAnchorSelection {
                lookup_index,
                subtable_index,
                mark_glyph: FACE_MARK_GLYPH,
                base_glyph: FACE_BASE_GLYPH,
                mark_coverage_index,
                base_coverage_index,
                mark_class,
            },
            AnchorCoordinates {
                x: mark_anchor.x,
                y: mark_anchor.y,
            },
            AnchorCoordinates {
                x: base_anchor.x,
                y: base_anchor.y,
            },
        )
    }

    fn face_fixture(
        target_mark_format: u16,
        target_base_format: u16,
        omit_target_base_anchor: bool,
    ) -> Vec<u8> {
        let gpos = build_gpos(
            target_mark_format,
            target_base_format,
            omit_target_base_anchor,
        );
        add_gpos_table(TEST_FONT, &gpos)
    }

    fn build_gpos(
        target_mark_format: u16,
        target_base_format: u16,
        omit_target_base_anchor: bool,
    ) -> Vec<u8> {
        let mut data = vec![0; 10];
        write_u16(&mut data, 0, 1);

        let script_list = data.len();
        write_u16(&mut data, 4, script_list as u16);
        push_u16(&mut data, 1);
        push_tag(&mut data, *b"arab");
        push_u16(&mut data, 0);
        let script = data.len();
        write_u16(&mut data, script_list + 6, (script - script_list) as u16);
        push_u16(&mut data, 0);
        push_u16(&mut data, 0);
        let lang_sys = data.len();
        write_u16(&mut data, script, (lang_sys - script) as u16);
        push_u16(&mut data, 0);
        push_u16(&mut data, u16::MAX);
        push_u16(&mut data, 1);
        push_u16(&mut data, 0);

        let feature_list = data.len();
        write_u16(&mut data, 6, feature_list as u16);
        push_u16(&mut data, 1);
        push_tag(&mut data, *b"mark");
        push_u16(&mut data, 0);
        let feature = data.len();
        write_u16(&mut data, feature_list + 6, (feature - feature_list) as u16);
        push_u16(&mut data, 0);
        push_u16(&mut data, 1);
        push_u16(&mut data, 0);

        let lookup_list = data.len();
        write_u16(&mut data, 8, lookup_list as u16);
        push_u16(&mut data, 1);
        push_u16(&mut data, 4);
        let lookup = data.len();
        push_u16(&mut data, 4);
        push_u16(&mut data, 0);
        push_u16(&mut data, 2);
        push_u16(&mut data, 0);
        push_u16(&mut data, 0);

        for subtable_index in 0..2 {
            let subtable = push_mark_to_base_subtable(
                &mut data,
                subtable_index,
                if subtable_index == 1 {
                    target_mark_format
                } else {
                    1
                },
                if subtable_index == 1 {
                    target_base_format
                } else {
                    1
                },
                subtable_index == 1 && omit_target_base_anchor,
            );
            write_u16(
                &mut data,
                lookup + 6 + subtable_index * 2,
                (subtable - lookup) as u16,
            );
        }

        data
    }

    fn push_mark_to_base_subtable(
        data: &mut Vec<u8>,
        subtable_index: usize,
        mark_format: u16,
        base_format: u16,
        omit_target_base_anchor: bool,
    ) -> usize {
        let subtable = data.len();
        push_u16(data, 1);
        for _ in 0..5 {
            push_u16(data, 0);
        }
        write_u16(data, subtable + 6, 2);

        let mark_coverage = data.len();
        push_u16(data, 1);
        push_u16(data, 2);
        push_u16(data, 1);
        push_u16(data, FACE_MARK_GLYPH.0);

        let base_coverage = data.len();
        push_u16(data, 1);
        push_u16(data, 2);
        push_u16(data, 3);
        push_u16(data, FACE_BASE_GLYPH.0);

        let bias = (subtable_index as i16) * 100;
        let mark_array = data.len();
        push_u16(data, 2);
        let mark_record_0 = data.len();
        push_u16(data, 0);
        push_u16(data, 0);
        let mark_record_1 = data.len();
        push_u16(data, 1);
        push_u16(data, 0);
        let mark_coordinates = [AnchorCoordinates {
            x: 12 + bias,
            y: 34,
        }; 2];
        for (index, (record, coordinates)) in [mark_record_0, mark_record_1]
            .iter()
            .copied()
            .zip(mark_coordinates.iter().copied())
            .enumerate()
        {
            let anchor = data.len();
            write_u16(data, record + 2, (anchor - mark_array) as u16);
            push_anchor(data, if index == 1 { mark_format } else { 1 }, coordinates);
        }

        let base_array = data.len();
        push_u16(data, 2);
        let base_records = data.len();
        for _ in 0..4 {
            push_u16(data, 0);
        }
        let base_coordinates = [
            AnchorCoordinates {
                x: -56 + bias,
                y: 78,
            },
            AnchorCoordinates {
                x: 101 + bias,
                y: 102,
            },
            AnchorCoordinates {
                x: 201 + bias,
                y: 202,
            },
            AnchorCoordinates {
                x: -56 + bias,
                y: 78,
            },
        ];
        for (index, coordinates) in base_coordinates.iter().copied().enumerate() {
            if omit_target_base_anchor && index == 3 {
                continue;
            }
            let anchor = data.len();
            write_u16(data, base_records + index * 2, (anchor - base_array) as u16);
            push_anchor(data, if index == 3 { base_format } else { 1 }, coordinates);
        }

        write_u16(data, subtable + 2, (mark_coverage - subtable) as u16);
        write_u16(data, subtable + 4, (base_coverage - subtable) as u16);
        write_u16(data, subtable + 8, (mark_array - subtable) as u16);
        write_u16(data, subtable + 10, (base_array - subtable) as u16);
        subtable
    }

    fn add_gpos_table(font: &[u8], gpos: &[u8]) -> Vec<u8> {
        let table_count = usize::from(read_u16(font, 4).expect("SFNT table count"));
        let mut tables = Vec::with_capacity(table_count + 1);
        for index in 0..table_count {
            let record = 12 + index * 16;
            let mut tag = [0; 4];
            tag.copy_from_slice(&font[record..record + 4]);
            if tag == *b"GPOS" {
                continue;
            }
            let offset = read_u32(font, record + 8).expect("SFNT table offset") as usize;
            let length = read_u32(font, record + 12).expect("SFNT table length") as usize;
            tables.push((tag, font[offset..offset + length].to_vec()));
        }
        tables.push((*b"GPOS", gpos.to_vec()));
        tables.sort_by_key(|(tag, _)| *tag);

        let directory_end = 12 + tables.len() * 16;
        let mut output = vec![0; directory_end];
        output[..12].copy_from_slice(&font[..12]);
        write_u16(&mut output, 4, tables.len() as u16);
        let mut largest_power_of_two = 1usize;
        let mut entry_selector = 0u16;
        while largest_power_of_two * 2 <= tables.len() {
            largest_power_of_two *= 2;
            entry_selector += 1;
        }
        let search_range = largest_power_of_two * 16;
        write_u16(&mut output, 6, search_range as u16);
        write_u16(&mut output, 8, entry_selector);
        write_u16(&mut output, 10, (tables.len() * 16 - search_range) as u16);

        let mut head_offset = None;
        for (index, (tag, mut table_data)) in tables.into_iter().enumerate() {
            if tag == *b"head" {
                table_data[8..12].fill(0);
            }
            while output.len() % 4 != 0 {
                output.push(0);
            }
            let table_offset = output.len();
            let checksum = sfnt_checksum(&table_data);
            output.extend_from_slice(&table_data);

            let record = 12 + index * 16;
            output[record..record + 4].copy_from_slice(&tag);
            write_u32(&mut output, record + 4, checksum);
            write_u32(&mut output, record + 8, table_offset as u32);
            write_u32(&mut output, record + 12, table_data.len() as u32);
            if tag == *b"head" {
                head_offset = Some(table_offset);
            }
        }

        let head_offset = head_offset.expect("SFNT head table");
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(sfnt_checksum(&output));
        write_u32(&mut output, head_offset + 8, adjustment);
        output
    }

    fn sfnt_checksum(data: &[u8]) -> u32 {
        data.chunks(4).fold(0u32, |sum, chunk| {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            sum.wrapping_add(u32::from_be_bytes(word))
        })
    }

    fn push_tag(data: &mut Vec<u8>, tag: [u8; 4]) {
        data.extend_from_slice(&tag);
    }

    fn read_u32(data: &[u8], offset: usize) -> Result<u32, VerificationError> {
        let end = checked_add(offset, 4)?;
        let bytes = data.get(offset..end).ok_or(VerificationError::Malformed)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn write_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    #[test]
    fn face_wrapper_accepts_parsed_anchors_from_multiple_subtables() {
        let font = face_fixture(1, 1, false);
        let face = Face::parse(&font, 0).expect("synthetic GPOS font parses");

        for subtable_index in 0..2 {
            let (selection, mark_anchor, base_anchor) = parsed_selection(&face, subtable_index);
            assert_eq!(selection.mark_coverage_index, 1);
            assert_eq!(selection.base_coverage_index, 1);
            assert_eq!(selection.mark_class, 1);
            assert_eq!(
                verify_mark_to_base_anchor_format1(
                    &face,
                    selection,
                    mark_anchor,
                    Some(base_anchor),
                ),
                Ok(VerificationResult::Verified)
            );
        }
    }

    #[test]
    fn face_wrapper_rejects_format2_and_format3_anchors() {
        for format in [2, 3] {
            let font = face_fixture(format, 1, false);
            let face = Face::parse(&font, 0).expect("synthetic GPOS font parses");
            let (selection, mark_anchor, base_anchor) = parsed_selection(&face, 1);
            assert_eq!(
                verify_mark_to_base_anchor_format1(
                    &face,
                    selection,
                    mark_anchor,
                    Some(base_anchor),
                ),
                Err(VerificationError::Unsupported)
            );

            let font = face_fixture(1, format, false);
            let face = Face::parse(&font, 0).expect("synthetic GPOS font parses");
            let (selection, mark_anchor, base_anchor) = parsed_selection(&face, 1);
            assert_eq!(
                verify_mark_to_base_anchor_format1(
                    &face,
                    selection,
                    mark_anchor,
                    Some(base_anchor),
                ),
                Err(VerificationError::Unsupported)
            );
        }
    }

    #[test]
    fn face_wrapper_rejects_coordinate_and_coverage_correspondence_mismatches() {
        let font = face_fixture(1, 1, false);
        let face = Face::parse(&font, 0).expect("synthetic GPOS font parses");
        let (mut selection, mark_anchor, base_anchor) = parsed_selection(&face, 1);

        assert_eq!(
            verify_mark_to_base_anchor_format1(
                &face,
                selection,
                AnchorCoordinates {
                    x: mark_anchor.x + 1,
                    y: mark_anchor.y,
                },
                Some(base_anchor),
            ),
            Err(VerificationError::Mismatch)
        );

        selection.mark_glyph = GlyphId(1);
        assert_eq!(
            verify_mark_to_base_anchor_format1(&face, selection, mark_anchor, Some(base_anchor)),
            Err(VerificationError::Mismatch)
        );
    }

    #[test]
    fn face_wrapper_treats_zero_base_anchor_offset_as_not_applicable() {
        let font = face_fixture(1, 1, true);
        let face = Face::parse(&font, 0).expect("synthetic GPOS font parses");
        let gpos = face.tables().gpos.expect("fixture GPOS table");
        let lookup = gpos.lookups.get(0).expect("fixture lookup");
        let PositioningSubtable::MarkToBase(subtable) = lookup
            .subtables
            .get::<PositioningSubtable<'_>>(1)
            .expect("fixture subtable")
        else {
            panic!("fixture subtable must be MarkToBase");
        };
        let mark_coverage_index = subtable
            .mark_coverage
            .get(FACE_MARK_GLYPH)
            .expect("fixture mark coverage");
        let base_coverage_index = subtable
            .base_coverage
            .get(FACE_BASE_GLYPH)
            .expect("fixture base coverage");
        let (mark_class, mark_anchor) = subtable
            .marks
            .get(mark_coverage_index)
            .expect("fixture mark record");
        assert!(
            subtable
                .anchors
                .get(base_coverage_index, mark_class)
                .is_none()
        );
        let selection = MarkToBaseAnchorSelection {
            lookup_index: 0,
            subtable_index: 1,
            mark_glyph: FACE_MARK_GLYPH,
            base_glyph: FACE_BASE_GLYPH,
            mark_coverage_index,
            base_coverage_index,
            mark_class,
        };

        assert_eq!(
            verify_mark_to_base_anchor_format1(
                &face,
                selection,
                AnchorCoordinates {
                    x: mark_anchor.x,
                    y: mark_anchor.y,
                },
                None,
            ),
            Ok(VerificationResult::NotApplicable)
        );
    }
}
