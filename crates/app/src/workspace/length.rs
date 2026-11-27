//! The two distances the frame measures, both in points: a width, and how far a pointer is from where its press
//! began. Each has its own type, so one cannot be passed where the other belongs.

use std::ops::{Add, Sub};

/// How wide something is, in points.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub(super) struct Width(f32);

impl Width {
  /// A width of `points`.
  pub(super) const fn new(points: f32) -> Self {
    Self(points)
  }

  /// The width in points.
  pub(super) const fn points(self) -> f32 {
    self.0
  }

  /// Whether the width is a finite number.
  pub(super) fn is_finite(self) -> bool {
    self.0.is_finite()
  }

  /// The narrower of `self` and `other`.
  pub(super) fn narrower(self, other: Self) -> Self {
    Self(self.0.min(other.0))
  }

  /// `self` kept within `min` and `max`; where they cross, `min` wins.
  pub(super) fn clamped(self, min: Self, max: Self) -> Self {
    Self(min.0.max(max.0.min(self.0)))
  }
}

impl Add for Width {
  type Output = Self;

  fn add(self, rhs: Self) -> Self {
    Self(self.0 + rhs.0)
  }
}

impl Sub for Width {
  type Output = Self;

  fn sub(self, rhs: Self) -> Self {
    Self(self.0 - rhs.0)
  }
}

impl Add<Offset> for Width {
  type Output = Self;

  fn add(self, rhs: Offset) -> Self {
    Self(self.0 + rhs.0)
  }
}

impl Sub<Offset> for Width {
  type Output = Self;

  fn sub(self, rhs: Offset) -> Self {
    Self(self.0 - rhs.0)
  }
}

/// How far a pointer is from where its press began, in points: negative to the left.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub(super) struct Offset(f32);

impl Offset {
  /// An offset of `points`.
  pub(super) const fn new(points: f32) -> Self {
    Self(points)
  }

  /// The distance from the press, whichever way the pointer went.
  pub(super) fn abs(self) -> Self {
    Self(self.0.abs())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const NARROW: Width = Width::new(100.0);
  const WIDE: Width = Width::new(300.0);
  const MIDDLE: Width = Width::new(200.0);

  #[test]
  fn width_reports_its_points() {
    // Arrange
    let width = Width::new(42.5);

    // Act
    let points = width.points();

    // Assert
    assert_eq!(points, 42.5);
  }

  #[test]
  fn width_of_a_number_is_finite() {
    // Arrange
    let width = Width::new(1.0);

    // Act
    let finite = width.is_finite();

    // Assert
    assert!(finite);
  }

  #[test]
  fn width_of_infinity_is_not_finite() {
    // Arrange
    let width = Width::new(f32::INFINITY);

    // Act
    let finite = width.is_finite();

    // Assert
    assert!(!finite);
  }

  #[test]
  fn width_of_nan_is_not_finite() {
    // Arrange
    let width = Width::new(f32::NAN);

    // Act
    let finite = width.is_finite();

    // Assert
    assert!(!finite);
  }

  #[test]
  fn narrower_is_the_smaller_width() {
    // Arrange
    let (first, second) = (WIDE, NARROW);

    // Act
    let narrower = first.narrower(second);

    // Assert
    assert_eq!(narrower, NARROW);
  }

  #[test]
  fn clamped_keeps_a_width_within_the_bounds() {
    // Arrange
    let width = MIDDLE;

    // Act
    let clamped = width.clamped(NARROW, WIDE);

    // Assert
    assert_eq!(clamped, MIDDLE);
  }

  #[test]
  fn clamped_raises_a_width_below_the_minimum() {
    // Arrange
    let width = Width::new(10.0);

    // Act
    let clamped = width.clamped(NARROW, WIDE);

    // Assert
    assert_eq!(clamped, NARROW);
  }

  #[test]
  fn clamped_lowers_a_width_above_the_maximum() {
    // Arrange
    let width = Width::new(1000.0);

    // Act
    let clamped = width.clamped(NARROW, WIDE);

    // Assert
    assert_eq!(clamped, WIDE);
  }

  #[test]
  fn clamped_prefers_the_minimum_where_the_bounds_cross() {
    // Arrange
    let width = MIDDLE;

    // Act
    let clamped = width.clamped(WIDE, NARROW);

    // Assert
    assert_eq!(clamped, WIDE);
  }

  #[test]
  fn widths_add_and_subtract() {
    // Arrange
    let (first, second) = (WIDE, NARROW);

    // Act
    let (sum, difference) = (first + second, first - second);

    // Assert
    assert_eq!((sum, difference), (Width::new(400.0), MIDDLE));
  }

  #[test]
  fn an_offset_moves_a_width() {
    // Arrange
    let offset = Offset::new(-25.0);

    // Act
    let (added, subtracted) = (NARROW + offset, NARROW - offset);

    // Assert
    assert_eq!((added, subtracted), (Width::new(75.0), Width::new(125.0)));
  }

  #[test]
  fn abs_of_an_offset_to_the_left_is_its_distance() {
    // Arrange
    let offset = Offset::new(-4.0);

    // Act
    let distance = offset.abs();

    // Assert
    assert_eq!(distance, Offset::new(4.0));
  }
}
