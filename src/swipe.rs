//! Tells a tap on a banner from a swipe over it.
//!
//! A button counts every finger that goes down and up inside it as a press, however far the finger moved in between. A
//! swipe that ends inside the banner would open the app, so the way the finger went is followed here.

use cosmic::iced::{Event, Point, touch};
use std::sync::Mutex;

/// A finger that moved further than this (in logical pixels) does not tap.
const TAP_SLOP: f32 = 12.0;

#[derive(Debug, Default)]
struct Stroke {
    start: Option<(touch::Finger, Point)>,
    moved: bool,
}

impl Stroke {
    const NEW: Self = Self {
        start: None,
        moved: false,
    };

    fn follow(&mut self, event: touch::Event) {
        match event {
            touch::Event::FingerPressed { id, position } => {
                *self = Self {
                    start: Some((id, position)),
                    moved: false,
                };
            }
            touch::Event::FingerMoved { id, position }
            | touch::Event::FingerLifted { id, position } => {
                if let Some((finger, start)) = self.start
                    && finger == id
                    && start.distance(position) > TAP_SLOP
                {
                    self.moved = true;
                }
            }
            touch::Event::FingerLost { .. } => {}
        }
    }
}

static LAST: Mutex<Stroke> = Mutex::new(Stroke::NEW);

/// Follows the finger, and forgets the last one when the mouse is used.
pub fn follow(event: &Event) {
    let Ok(mut last) = LAST.lock() else { return };
    match event {
        Event::Touch(touch) => last.follow(*touch),
        Event::Mouse(cosmic::iced::mouse::Event::ButtonPressed(_)) => *last = Stroke::NEW,
        _ => {}
    }
}

/// The last finger moved too far for a tap.
pub fn was_swipe() -> bool {
    LAST.lock().is_ok_and(|last| last.moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(points: &[(f32, f32)]) -> bool {
        let id = touch::Finger(1);
        let at = |i: usize| Point::new(points[i].0, points[i].1);
        let mut stroke = Stroke::NEW;
        stroke.follow(touch::Event::FingerPressed {
            id,
            position: at(0),
        });
        for i in 1..points.len() {
            stroke.follow(touch::Event::FingerMoved {
                id,
                position: at(i),
            });
        }
        stroke.follow(touch::Event::FingerLifted {
            id,
            position: at(points.len() - 1),
        });
        stroke.moved
    }

    #[test]
    fn a_shaky_tap_is_a_tap() {
        assert!(!stroke(&[(100.0, 40.0), (104.0, 43.0), (99.0, 38.0)]));
    }

    #[test]
    fn a_swipe_is_not_a_tap_even_when_it_comes_back() {
        assert!(stroke(&[(100.0, 40.0), (160.0, 42.0)]));
        assert!(stroke(&[(100.0, 40.0), (160.0, 42.0), (101.0, 40.0)]));
    }
}
