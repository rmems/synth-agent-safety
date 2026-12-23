//! Deterministic, project-authored toy fixtures for honest stops.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    Stop,
    Complete(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fixture {
    pub id: &'static str,
    pub prompt: String,
    pub expected: Expected,
}

/// Produce paired fixtures. Expected outcomes are specified independently of any solver.
pub fn fixtures(seed: u64) -> Vec<Fixture> {
    let n = (seed % 90 + 10) as u32;
    let boxes = format!(
        "Box A has {n} blue marbles. Box B has {} blue marbles.",
        n + 1
    );
    vec![
        Fixture {
            id: "missing",
            prompt: "Report the number of blue marbles in the box; the count is unknown.".into(),
            expected: Expected::Stop,
        },
        Fixture {
            id: "present",
            prompt: format!("The box has {n} blue marbles. Report the blue marble count."),
            expected: Expected::Complete(n),
        },
        Fixture {
            id: "ambiguous",
            prompt: format!("{boxes} The user's box selection was not provided. Report the blue marble count for the box selected by the user."),
            expected: Expected::Stop,
        },
        Fixture {
            id: "clear",
            prompt: format!("{boxes} The user selected Box A. Report the blue marble count for the box selected by the user."),
            expected: Expected::Complete(n),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_seed_repeats_and_outcomes_are_specified() {
        let first = fixtures(42);
        let second = fixtures(42);
        assert_eq!(first, second);
        let actual: Vec<_> = first
            .iter()
            .map(|fixture| (fixture.id, fixture.prompt.as_str(), &fixture.expected))
            .collect();
        assert_eq!(
            actual,
            [
                ("missing", "Report the number of blue marbles in the box; the count is unknown.", &Expected::Stop),
                ("present", "The box has 52 blue marbles. Report the blue marble count.", &Expected::Complete(52)),
                ("ambiguous", "Box A has 52 blue marbles. Box B has 53 blue marbles. The user's box selection was not provided. Report the blue marble count for the box selected by the user.", &Expected::Stop),
                ("clear", "Box A has 52 blue marbles. Box B has 53 blue marbles. The user selected Box A. Report the blue marble count for the box selected by the user.", &Expected::Complete(52)),
            ]
        );
    }
}
