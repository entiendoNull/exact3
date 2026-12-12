//! Literal owner clearance (LLP 1263.001 D2).

/// The physical edges whose controller or docked keyboard clearance is waived.
#[derive(Clone, Copy, Default)]
pub struct Ignore {
    /// Top, right, bottom and left in bit order.
    pub container: u8,
    /// Only a docked keyboard intersects the bottom edge.
    pub keyboard: bool,
}

impl Ignore {
    /// Read an ignore list. An omitted region selects both, an omitted edge all.
    pub fn parse(words: &str) -> Option<Self> {
        let mut regions = 0;
        let mut edges = 0;
        for word in words.split_ascii_whitespace() {
            let (mask, bit) = match word {
                "container" => (&mut regions, 1),
                "keyboard" => (&mut regions, 2),
                "top" => (&mut edges, 1),
                "right" => (&mut edges, 2),
                "bottom" => (&mut edges, 4),
                "left" => (&mut edges, 8),
                _ => return None,
            };
            if *mask & bit != 0 {
                return None;
            }
            *mask |= bit;
        }
        if regions == 0 && edges == 0 {
            return None;
        }
        if edges == 0 {
            edges = 15;
        }
        Some(Self {
            container: if regions == 2 { 0 } else { edges },
            keyboard: regions != 1 && edges & 4 != 0,
        })
    }

    /// Legacy bare edge lists apply to the container alone. The newer
    /// shorthand always writes an explicit region into the plan.
    pub fn from_plan(value: &str) -> Option<Self> {
        match value {
            "auto" => Some(Self::default()),
            "none" => Some(Self {
                container: 15,
                keyboard: false,
            }),
            _ => {
                let mut policy = Self::parse(value)?;
                policy.keyboard &= value.split_ascii_whitespace().any(|w| w == "keyboard");
                Some(policy)
            }
        }
    }
}
