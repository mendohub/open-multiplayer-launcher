//! Every theme has to be readable, and its code is saved by the users.

use std::collections::{HashMap, HashSet};

/// As WCAG measures it: 1 is the same color, 21 is black over white.
fn contrast(one: &str, other: &str) -> f64 {
    let light = |color: &str| {
        let part = |at: usize| {
            let value = u8::from_str_radix(&color[at..at + 2], 16).unwrap() as f64 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5) + 0.05
    };
    let (one, other) = (light(one), light(other));
    one.max(other) / one.min(other)
}

#[test]
fn every_theme_can_be_read() {
    let source = include_str!("../ui/common.slint");
    let (_, list) = source.split_once("<[ThemeColors]> all: [").unwrap();
    let (list, _) = list.split_once("];").unwrap();
    let mut codes = HashSet::new();
    for theme in list.split('{').skip(1) {
        let values: HashMap<_, _> = theme
            .split(['}', ',', '\n'])
            .filter_map(|value| value.trim().split_once(": "))
            .collect();
        let code = values["code"];
        assert!(codes.insert(code), "{code} is twice");
        let text = if values["light"] == "true" { "#1C1B22" } else { "#FAFAFA" };
        for under in ["background", "item", "input", "button", "button-hover", "row"] {
            assert!(contrast(text, values[under]) > 7.0, "{code}: text over {under}");
        }
        for under in ["background", "item"] {
            assert!(contrast(values["accent"], values[under]) > 4.0, "{code}: accent over {under}");
        }
        assert!(contrast(values["on-accent"], values["accent"]) > 3.0, "{code}: over accent");
    }
    assert!(codes.contains("\"original\"") && codes.len() > 1);
}
