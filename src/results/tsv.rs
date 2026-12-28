//! The TSV format of results.

use {
    super::{FormatError, result_set::ResultSet, tsv_term},
    crate::rdf::{ComparisonError, ComparisonLimit},
};

pub(super) fn read(
    text: &str,
    limit: ComparisonLimit,
) -> Result<ResultSet, FormatError> {
    if text.is_empty() {
        return Err(FormatError::wrong(
            "it needs a first line with the variables",
        ));
    }
    // A line end ends a line, so there is no line after the last one.
    let text = text.strip_suffix('\n').unwrap_or(text);
    let mut lines = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line));
    let head = lines.next().unwrap_or_default();
    if cells(head).count() > limit.facts {
        return Err(ComparisonError::Facts { limit: limit.facts }.into());
    }
    let columns: Vec<String> = cells(head)
        .map(|name| {
            match name.strip_prefix('?') {
                Some(name) if !name.is_empty() => Ok(name.to_owned()),
                _ => {
                    Err(FormatError::Wrong(format!(
                        "{name:?} in the first line is no variable"
                    )))
                },
            }
        })
        .collect::<Result<_, _>>()?;
    let mut result = ResultSet::new(columns.clone(), limit)?;
    let columns = columns
        .iter()
        .map(|name| result.column(name))
        .collect::<Result<Vec<_>, _>>()?;
    for (line, number) in lines.zip(2..) {
        // With one column, an empty line is a row without a value.
        let is_row = columns.len() == 1 && line.is_empty();
        let count = if is_row { 1 } else { cells(line).count() };
        if count != columns.len() {
            return Err(FormatError::Wrong(format!(
                "{} fields and not {}",
                count,
                columns.len()
            ))
            .at_line(number));
        }
        let row: Result<Vec<_>, FormatError> = columns
            .iter()
            .zip(cells(line))
            .filter(|(_, cell)| !cell.is_empty())
            .map(|(column, cell)| Ok((*column, tsv_term::read(cell)?)))
            .collect();
        result.add_row(row.map_err(|error| error.at_line(number))?, None)?;
    }
    Ok(result)
}

/// The cells of a line. An empty line has none.
fn cells(line: &str) -> impl Iterator<Item = &str> {
    line.split('\t')
        .take(if line.is_empty() { 0 } else { usize::MAX })
}
