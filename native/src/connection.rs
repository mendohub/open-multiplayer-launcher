//! Quality of the connection with the selected server: the last pings, what
//! they tell, and the shape of their chart.

use std::collections::VecDeque;
use std::fmt::Write;

/// About a minute, at one ping per second.
pub const SAMPLES: usize = 60;

/// The last pings, in milliseconds. `None` is one that got no answer. They are
/// not shown as packet loss: many servers limit how many queries they answer,
/// so most of them are not lost by the connection.
#[derive(Default)]
pub struct History(VecDeque<Option<u32>>);

#[derive(Default, Debug, PartialEq)]
pub struct Stats {
    pub average: u32,
    /// Mean difference between a ping and the next one.
    pub jitter: u32,
}

/// In the pixels of the chart.
#[derive(Default)]
pub struct Shape {
    pub line: String,
    /// The same line, closed at the bottom to be filled.
    pub area: String,
    pub last: Option<(f32, f32)>,
}

impl History {
    pub fn push(&mut self, ping: Option<u32>) {
        if self.0.len() == SAMPLES {
            self.0.pop_front();
        }
        self.0.push_back(ping);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// `None` until there is an answer.
    pub fn stats(&self) -> Option<Stats> {
        let pings: Vec<u32> = self.0.iter().copied().flatten().collect();
        if pings.is_empty() {
            return None;
        }
        let mean = |sum: u32, count: usize| (sum as f32 / count.max(1) as f32).round() as u32;
        let changes = pings.windows(2).map(|pair| pair[0].abs_diff(pair[1])).sum();
        Some(Stats {
            average: mean(pings.iter().sum(), pings.len()),
            jitter: mean(changes, pings.len().saturating_sub(1)),
        })
    }

    /// How many of the last pings were answered.
    pub fn answered(&self) -> usize {
        self.0.iter().flatten().count()
    }

    /// Half of the scale of the chart: a round number, with some room above.
    pub fn half_scale(&self) -> u32 {
        let highest = self.0.iter().copied().flatten().max().unwrap_or(0);
        let half = highest * 23 / 40;
        let unit = match half {
            ..100 => 10,
            100..300 => 25,
            _ => 100,
        };
        half.div_ceil(unit).max(2) * unit
    }

    /// The most recent ping is always at the right.
    pub fn shape(&self, width: f32, height: f32) -> Shape {
        let top = (self.half_scale() * 2) as f32;
        let step = width / (SAMPLES - 1) as f32;
        let start = SAMPLES - self.0.len();
        let mut shape = Shape::default();
        let mut first_x = 0.0;
        for (i, ping) in self.0.iter().enumerate() {
            let Some(ping) = ping else { continue };
            let x = (start + i) as f32 * step;
            let y = height * (1.0 - *ping as f32 / top);
            // Writing to a text never fails.
            let _ = match shape.last {
                None => {
                    first_x = x;
                    write!(shape.line, "M {x:.1} {y:.1}")
                }
                Some((from_x, from_y)) => {
                    let middle = (from_x + x) / 2.0;
                    write!(
                        shape.line,
                        " C {middle:.1} {from_y:.1} {middle:.1} {y:.1} {x:.1} {y:.1}"
                    )
                }
            };
            shape.last = Some((x, y));
        }
        if let Some((x, _)) = shape.last.filter(|(x, _)| *x > first_x) {
            shape.area =
                format!("{} L {x:.1} {height:.1} L {first_x:.1} {height:.1} Z", shape.line);
        } else {
            // A single point has no line.
            shape.line.clear();
        }
        shape
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(pings: &[Option<u32>]) -> History {
        let mut history = History::default();
        pings.iter().for_each(|&ping| history.push(ping));
        history
    }

    #[test]
    fn measures_the_connection() {
        assert_eq!(history(&[]).stats(), None);
        let stats = history(&[Some(50), None, Some(60), Some(40)]).stats().unwrap();
        assert_eq!(stats, Stats { average: 50, jitter: 15 });
        assert_eq!(history(&[None, None]).stats(), None);

        // The oldest ones are forgotten.
        let mut old = history(&[Some(500)]);
        (0..SAMPLES).for_each(|_| old.push(Some(10)));
        assert_eq!(old.stats().unwrap(), Stats { average: 10, jitter: 0 });
    }

    #[test]
    fn draws_the_pings_that_arrived() {
        let shape = history(&[]).shape(590.0, 60.0);
        assert!(shape.line.is_empty() && shape.last.is_none());
        let shape = history(&[Some(20)]).shape(590.0, 60.0);
        assert!(shape.line.is_empty() && shape.last == Some((590.0, 30.0)));
        let shape = history(&[Some(20), None, Some(20)]).shape(590.0, 60.0);
        assert_eq!(shape.line, "M 570.0 30.0 C 580.0 30.0 580.0 30.0 590.0 30.0");
        assert!(shape.area.ends_with(" L 590.0 60.0 L 570.0 60.0 Z"));
    }

    #[test]
    fn the_scale_is_round_and_has_room() {
        for (ping, half) in [(0, 20), (1, 20), (53, 30), (180, 125), (390, 225), (999, 600)] {
            assert_eq!(history(&[Some(ping)]).half_scale(), half, "{ping}");
        }
    }
}
