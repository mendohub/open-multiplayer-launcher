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

/// How many pings the chart of the client of SA-MP has.
const CLIENT_SAMPLES: usize = 25;

/// The chart as the client of SA-MP draws it, in pixels.
#[derive(Default)]
pub struct ClientShape {
    pub line: String,
    pub dots: String,
    /// Milliseconds between two of its five lines.
    pub step: u32,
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

impl History {
    /// It starts at the left, and moves once it is full.
    pub fn client_shape(&self, width: f32, height: f32) -> ClientShape {
        let pings = self.0.iter().skip(self.0.len().saturating_sub(CLIENT_SAMPLES));
        let highest = pings.clone().flatten().max().copied().unwrap_or(0);
        let mut shape = ClientShape { step: client_step(highest), ..ClientShape::default() };
        let between = width / (CLIENT_SAMPLES - 1) as f32;
        for (i, ping) in pings.enumerate() {
            let Some(ping) = ping else { continue };
            let x = i as f32 * between;
            let y = height * (1.0 - *ping as f32 / (shape.step * 4) as f32);
            let command = if shape.line.is_empty() { "M" } else { " L" };
            let (left, right) = (x - 2.5, x + 2.5);
            // Writing to a text never fails.
            let _ = write!(shape.line, "{command} {x:.1} {y:.1}");
            let _ = write!(
                shape.dots,
                "M {left:.1} {y:.1} A 2.5 2.5 0 1 0 {right:.1} {y:.1} A 2.5 2.5 0 1 0 {left:.1} {y:.1} Z "
            );
        }
        shape
    }
}

/// A round number that leaves the highest ping under the fourth line.
fn client_step(highest: u32) -> u32 {
    let least = highest.max(50).div_ceil(4);
    let round = [15, 20, 25, 30, 40, 50, 75, 100, 125, 150, 200, 250, 300, 400, 500];
    round.into_iter().find(|step| *step >= least).unwrap_or(least.next_multiple_of(500))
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
    fn draws_the_chart_of_the_client() {
        let shape = history(&[Some(190), None, Some(100)]).client_shape(240.0, 60.0);
        assert_eq!((shape.step, shape.line.as_str()), (50, "M 0.0 3.0 L 20.0 30.0"));
        assert_eq!(shape.dots.matches('Z').count(), 2);
        // Only the last ones fit.
        let shape = history(&[Some(40); SAMPLES]).client_shape(240.0, 60.0);
        assert_eq!(shape.dots.matches('Z').count(), CLIENT_SAMPLES);
        assert!(shape.line.ends_with("L 240.0 20.0"));
        for (ping, step) in [(0, 15), (60, 15), (61, 20), (200, 50), (2001, 1000)] {
            assert_eq!(client_step(ping), step, "{ping}");
        }
    }

    #[test]
    fn the_scale_is_round_and_has_room() {
        for (ping, half) in [(0, 20), (1, 20), (53, 30), (180, 125), (390, 225), (999, 600)] {
            assert_eq!(history(&[Some(ping)]).half_scale(), half, "{ping}");
        }
    }
}
