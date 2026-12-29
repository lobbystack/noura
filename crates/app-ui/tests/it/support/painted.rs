//! Where the window paints its text and dots, which AccessKit's bounds of a
//! whole control can't tell.

use egui::{Rect, Shape};

use super::kit::Ui;

/// Where the first text you see inside `rect` starts.
pub fn text_start(harness: &Ui, rect: Rect) -> f32 {
    fn find(shape: &Shape, rect: Rect, starts: &mut Vec<f32>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| find(shape, rect, starts)),
            // What covers `rect` hides the text painted before it.
            Shape::Rect(cover) if cover.fill.is_opaque() && cover.rect.contains_rect(rect) => {
                starts.clear();
            }
            Shape::Text(text) => {
                let drawn = text.galley.rect.translate(text.pos.to_vec2());
                if !text.galley.is_empty() && rect.expand(1.0).contains(drawn.left_center()) {
                    starts.push(drawn.left());
                }
            }
            _ => {}
        }
    }
    let mut starts = Vec::new();
    for clipped in &harness.output().shapes {
        find(&clipped.shape, rect, &mut starts);
    }
    starts.into_iter().reduce(f32::min).expect("text shows")
}

/// Where `text`, painted inside `rect`, starts.
pub fn start_of(harness: &Ui, rect: Rect, text: &str) -> Option<f32> {
    fn find(shape: &Shape, rect: Rect, text: &str) -> Option<f32> {
        match shape {
            Shape::Vec(shapes) => shapes
                .iter()
                .rev()
                .find_map(|shape| find(shape, rect, text)),
            Shape::Text(drawn) if drawn.galley.job.text == text => {
                let at = drawn.galley.rect.translate(drawn.pos.to_vec2());
                rect.contains(at.left_center()).then_some(at.left())
            }
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .rev()
        .find_map(|clipped| find(&clipped.shape, rect, text))
}

/// The middle of the topmost dot painted inside `rect`.
pub fn dot(harness: &Ui, rect: Rect) -> Option<f32> {
    fn find(shape: &Shape, rect: Rect) -> Option<f32> {
        match shape {
            Shape::Vec(shapes) => shapes.iter().rev().find_map(|shape| find(shape, rect)),
            Shape::Circle(circle) if rect.contains(circle.center) => Some(circle.center.x),
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .rev()
        .find_map(|clipped| find(&clipped.shape, rect))
}
