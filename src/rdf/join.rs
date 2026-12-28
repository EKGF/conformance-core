//! Finds one meaning for the blank nodes of a goal.

use {
    super::{BlankLabel, ComparisonError, Fact, Term, limit::Steps},
    std::collections::{HashMap, HashSet},
};

/// A fact of the goal with blank nodes, and what they can stand for.
#[derive(Debug)]
pub(super) struct Pattern {
    fact:   Fact,
    /// The number of each blank node in the fact, without repeats.
    blanks: Vec<(BlankLabel, usize)>,
    /// Each row has one term for each blank node.
    rows:   HashSet<Box<[u32]>>,
}

impl Pattern {
    pub(super) fn new(
        fact: Fact,
        numbers: &mut HashMap<BlankLabel, usize>,
    ) -> Self {
        let mut blanks: Vec<(BlankLabel, usize)> = Vec::new();
        for term in fact.terms() {
            term.for_each_blank(&mut |label| {
                if blanks.iter().all(|(known, _)| known != label) {
                    let next = numbers.len();
                    let number = *numbers.entry(label.clone()).or_insert(next);
                    blanks.push((label.clone(), number));
                }
            });
        }
        Self { fact, blanks, rows: HashSet::new() }
    }

    /// The predicate, unless it has a blank node.
    pub(super) fn predicate(&self) -> Option<&Term> {
        Some(&self.fact.predicate).filter(|term| !term.has_blank())
    }

    /// Whether no fact fits, so that the goal can't follow.
    pub(super) fn has_no_match(&self) -> bool { self.rows.is_empty() }

    pub(super) fn into_fact(self) -> Fact { self.fact }

    /// Keeps what the blank nodes stand for in this fact. True if that is new.
    pub(super) fn see(
        &mut self,
        fact: &Fact,
        terms: &mut HashMap<Term, u32>,
    ) -> bool {
        if self.fact.graph.is_some() != fact.graph.is_some() {
            return false;
        }
        let mut meaning = vec![None; self.blanks.len()];
        if !self
            .fact
            .terms()
            .zip(fact.terms())
            .all(|(p, t)| self.fits(p, t, &mut meaning))
        {
            return false;
        }
        let row = meaning.into_iter().flatten().map(|term| {
            let next = u32::try_from(terms.len()).unwrap_or(u32::MAX);
            *terms.entry(term.clone()).or_insert(next)
        });
        let row = row.collect();
        self.rows.insert(row)
    }

    fn fits<'t>(
        &self,
        pattern: &Term,
        term: &'t Term,
        meaning: &mut [Option<&'t Term>],
    ) -> bool {
        match (pattern, term) {
            (Term::Blank(label), _) => {
                let Some(at) =
                    self.blanks.iter().position(|(known, _)| known == label)
                else {
                    return false;
                };
                *meaning[at].get_or_insert(term) == term
            },
            (Term::Triple(pattern), Term::Triple(term)) => {
                pattern
                    .terms()
                    .zip(term.terms())
                    .all(|(p, t)| self.fits(p, t, meaning))
            },
            _ => pattern == term,
        }
    }

    /// Puts patterns that share blank nodes, also through others, in one group.
    pub(super) fn groups(patterns: Vec<Self>) -> Vec<Vec<Self>> {
        // `leader[b]` leads from a blank node to the one that stands for its
        // group.
        let count = patterns
            .iter()
            .flat_map(|p| &p.blanks)
            .map(|(_, n)| n + 1)
            .max();
        let mut leader: Vec<usize> = (0..count.unwrap_or(0)).collect();
        let find = |leader: &mut Vec<usize>, mut at: usize| {
            while leader[at] != at {
                leader[at] = leader[leader[at]];
                at = leader[at];
            }
            at
        };
        for pattern in &patterns {
            for pair in pattern.blanks.windows(2) {
                let (a, b) = (
                    find(&mut leader, pair[0].1),
                    find(&mut leader, pair[1].1),
                );
                leader[a] = b;
            }
        }
        let mut groups: Vec<Vec<Self>> = Vec::new();
        let mut place = HashMap::new();
        for pattern in patterns {
            let group = find(&mut leader, pattern.blanks[0].1);
            let at = *place.entry(group).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[at].push(pattern);
        }
        groups
    }
}

/// The rows of one pattern, found by the value of a blank node.
struct Table {
    /// For each column: the number of its blank node, and the rows by value.
    columns: Vec<(usize, HashMap<u32, Vec<usize>>)>,
    rows:    Vec<Box<[u32]>>,
    all:     Vec<usize>,
}

impl Table {
    fn new(pattern: &Pattern) -> Self {
        let mut rows: Vec<_> = pattern.rows.iter().cloned().collect();
        rows.sort_unstable();
        let columns =
            pattern
                .blanks
                .iter()
                .enumerate()
                .map(|(column, &(_, blank))| {
                    let mut index: HashMap<u32, Vec<usize>> = HashMap::new();
                    for (at, row) in rows.iter().enumerate() {
                        index.entry(row[column]).or_default().push(at);
                    }
                    (blank, index)
                });
        let columns = columns.collect();
        let all = (0..rows.len()).collect();
        Self { columns, rows, all }
    }

    /// The shortest list of rows that has every row that can still fit.
    fn candidates(&self, meaning: &HashMap<usize, u32>) -> &[usize] {
        let known = self.columns.iter().filter_map(|(blank, index)| {
            let value = meaning.get(blank)?;
            Some(index.get(value).map_or(&[][..], Vec::as_slice))
        });
        known.min_by_key(|rows| rows.len()).unwrap_or(&self.all)
    }
}

/// One choice: a pattern, the rows to try, and what the current row settled.
struct Choice<'j> {
    table:   usize,
    rows:    std::slice::Iter<'j, usize>,
    settled: Vec<usize>,
}

/// Looks for one row of each pattern such that shared blank nodes agree.
pub(super) struct Join {
    tables: Vec<Table>,
}

impl Join {
    pub(super) fn new(patterns: &[Pattern]) -> Self {
        Self { tables: patterns.iter().map(Table::new).collect() }
    }

    /// Tries rows, always for the pattern with the fewest that are left. It
    /// goes back when none fits. No recursion: a goal may have many facts.
    pub(super) fn has_match(
        &self,
        steps: &mut Steps,
    ) -> Result<bool, ComparisonError> {
        let mut meaning = HashMap::new();
        let mut used = vec![false; self.tables.len()];
        let mut choices: Vec<Choice<'_>> = Vec::new();
        loop {
            steps.take(self.tables.len())?;
            let next = (0..self.tables.len())
                .filter(|&at| !used[at])
                .map(|at| (at, self.tables[at].candidates(&meaning)))
                .min_by_key(|(_, rows)| rows.len());
            let Some((table, rows)) = next else {
                return Ok(true);
            };
            used[table] = true;
            choices.push(Choice {
                table,
                rows: rows.iter(),
                settled: Vec::new(),
            });
            // Take the next row of the last choice, or give that choice up.
            loop {
                let Some(choice) = choices.last_mut() else {
                    return Ok(false);
                };
                for blank in choice.settled.drain(..) {
                    meaning.remove(&blank);
                }
                if let Some(&row) = choice.rows.next() {
                    steps.take(1)?;
                    if self.settle(choice, row, &mut meaning) {
                        break;
                    }
                } else {
                    used[choice.table] = false;
                    choices.pop();
                }
            }
        }
    }

    /// Gives the blank nodes the values of a row, if they agree with what is
    /// known.
    fn settle(
        &self,
        choice: &mut Choice<'_>,
        row: usize,
        meaning: &mut HashMap<usize, u32>,
    ) -> bool {
        let table = &self.tables[choice.table];
        for ((blank, _), &value) in table.columns.iter().zip(&*table.rows[row])
        {
            match meaning.get(blank) {
                Some(&known) if known != value => return false,
                Some(_) => {},
                None => {
                    meaning.insert(*blank, value);
                    choice.settled.push(*blank);
                },
            }
        }
        true
    }
}
