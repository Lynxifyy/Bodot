//! `Rect2` and `Rect2i`, mirroring `core/math/rect2.*` and `rect2i.*`.

use super::{fmt_real, real, Vector2, Vector2i};
use std::fmt;

/// A 2D axis-aligned rectangle (`core/math/rect2.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect2 {
    pub position: Vector2,
    pub size: Vector2,
}

impl Rect2 {
    pub const fn new(position: Vector2, size: Vector2) -> Self {
        Self { position, size }
    }

    pub const fn from_xywh(x: real, y: real, w: real, h: real) -> Self {
        Self {
            position: Vector2::new(x, y),
            size: Vector2::new(w, h),
        }
    }

    pub fn abs(self) -> Self {
        let p = self.position + self.size.min(Vector2::ZERO);
        Self::new(p, self.size.abs())
    }

    pub fn encloses(self, b: Rect2) -> bool {
        b.position.x >= self.position.x
            && b.position.y >= self.position.y
            && (b.position.x + b.size.x) <= (self.position.x + self.size.x)
            && (b.position.y + b.size.y) <= (self.position.y + self.size.y)
    }

    pub fn expand(self, to: Vector2) -> Self {
        let mut r = self;
        r.expand_to(to);
        r
    }

    pub fn expand_to(&mut self, to: Vector2) {
        let mut begin = self.position;
        let mut end = self.position + self.size;
        if to.x < begin.x {
            begin.x = to.x;
        }
        if to.y < begin.y {
            begin.y = to.y;
        }
        if to.x > end.x {
            end.x = to.x;
        }
        if to.y > end.y {
            end.y = to.y;
        }
        self.position = begin;
        self.size = end - begin;
    }

    pub fn get_area(self) -> real {
        self.size.x * self.size.y
    }

    pub fn get_center(self) -> Vector2 {
        self.position + self.size * 0.5
    }

    pub fn get_support(self, direction: Vector2) -> Vector2 {
        let mut half = Vector2::ZERO;
        if direction.x > 0.0 {
            half.x = self.size.x;
        }
        if direction.y > 0.0 {
            half.y = self.size.y;
        }
        self.position + half
    }

    pub fn grow(self, by: real) -> Self {
        let mut r = self;
        r.grow_by(by);
        r
    }

    pub fn grow_by(&mut self, by: real) {
        self.position -= Vector2::new(by, by);
        self.size += Vector2::new(by, by) * 2.0;
    }

    pub fn grow_individual(self, left: real, top: real, right: real, bottom: real) -> Self {
        let mut r = self;
        r.grow_individual_by(left, top, right, bottom);
        r
    }

    pub fn grow_individual_by(&mut self, left: real, top: real, right: real, bottom: real) {
        self.position.x -= left;
        self.position.y -= top;
        self.size.x += left + right;
        self.size.y += top + bottom;
    }

    pub fn grow_side(self, side: i32, amount: real) -> Self {
        let mut r = self;
        r.grow_side_by(side, amount);
        r
    }

    pub fn grow_side_by(&mut self, side: i32, amount: real) {
        match side {
            0 => {
                self.position.x -= amount;
                self.size.x += amount;
            }
            1 => {
                self.position.y -= amount;
                self.size.y += amount;
            }
            2 => self.size.x += amount,
            3 => self.size.y += amount,
            _ => panic!("Invalid side: {side}"),
        }
    }

    pub fn has_area(self) -> bool {
        self.size.x > 0.0 && self.size.y > 0.0
    }

    pub fn has_point(self, point: Vector2) -> bool {
        if point.x < self.position.x || point.y < self.position.y {
            return false;
        }
        if point.x >= (self.position.x + self.size.x) || point.y >= (self.position.y + self.size.y) {
            return false;
        }
        true
    }

    pub fn intersection(self, b: Rect2) -> Self {
        let src_min = self.position;
        let src_max = self.position + self.size;
        let mut dst_min = b.position;
        let mut dst_max = b.position + b.size;

        if src_min.x > dst_max.x || src_max.x < dst_min.x || src_min.y > dst_max.y || src_max.y < dst_min.y {
            return Self::default();
        }
        dst_min.x = dst_min.x.max(src_min.x);
        dst_min.y = dst_min.y.max(src_min.y);
        dst_max.x = dst_max.x.min(src_max.x);
        dst_max.y = dst_max.y.min(src_max.y);
        Self::new(dst_min, dst_max - dst_min)
    }

    pub fn intersects(self, b: Rect2, include_borders: bool) -> bool {
        if include_borders {
            if self.position.x > (b.position.x + b.size.x)
                || (self.position.x + self.size.x) < b.position.x
                || self.position.y > (b.position.y + b.size.y)
                || (self.position.y + self.size.y) < b.position.y
            {
                return false;
            }
        } else if self.position.x >= (b.position.x + b.size.x)
            || (self.position.x + self.size.x) <= b.position.x
            || self.position.y >= (b.position.y + b.size.y)
            || (self.position.y + self.size.y) <= b.position.y
        {
            return false;
        }
        true
    }

    pub fn is_equal_approx(self, b: Rect2) -> bool {
        self.position.is_equal_approx(b.position) && self.size.is_equal_approx(b.size)
    }

    pub fn is_finite(self) -> bool {
        self.position.is_finite() && self.size.is_finite()
    }

    pub fn merge(self, b: Rect2) -> Self {
        let mut r = self;
        r.merge_with(b);
        r
    }

    pub fn merge_with(&mut self, b: Rect2) {
        self.expand_to(b.position);
        self.expand_to(b.position + b.size);
    }
}

impl fmt::Display for Rect2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[P: ({}, {}), S: ({}, {})]",
            fmt_real(self.position.x),
            fmt_real(self.position.y),
            fmt_real(self.size.x),
            fmt_real(self.size.y)
        )
    }
}

/// A 2D axis-aligned rectangle using integer coordinates (`core/math/rect2i.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect2i {
    pub position: Vector2i,
    pub size: Vector2i,
}

impl Rect2i {
    pub const fn new(position: Vector2i, size: Vector2i) -> Self {
        Self { position, size }
    }

    pub const fn from_xywh(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            position: Vector2i::new(x, y),
            size: Vector2i::new(w, h),
        }
    }

    pub fn abs(self) -> Self {
        let p = self.position + self.size.min(Vector2i::ZERO);
        Self::new(p, self.size.abs())
    }

    pub fn encloses(self, b: Rect2i) -> bool {
        b.position.x >= self.position.x
            && b.position.y >= self.position.y
            && (b.position.x + b.size.x) <= (self.position.x + self.size.x)
            && (b.position.y + b.size.y) <= (self.position.y + self.size.y)
    }

    pub fn expand(self, to: Vector2i) -> Self {
        let mut r = self;
        r.expand_to(to);
        r
    }

    pub fn expand_to(&mut self, to: Vector2i) {
        let mut begin = self.position;
        let mut end = self.position + self.size;
        if to.x < begin.x {
            begin.x = to.x;
        }
        if to.y < begin.y {
            begin.y = to.y;
        }
        if to.x > end.x {
            end.x = to.x;
        }
        if to.y > end.y {
            end.y = to.y;
        }
        self.position = begin;
        self.size = end - begin;
    }

    pub fn get_area(self) -> i32 {
        self.size.x * self.size.y
    }

    pub fn get_center(self) -> Vector2i {
        self.position + self.size / 2
    }

    pub fn grow(self, by: i32) -> Self {
        let mut r = self;
        r.grow_by(by);
        r
    }

    pub fn grow_by(&mut self, by: i32) {
        self.position -= Vector2i::new(by, by);
        self.size += Vector2i::new(by, by) * 2;
    }

    pub fn grow_individual(self, left: i32, top: i32, right: i32, bottom: i32) -> Self {
        let mut r = self;
        r.grow_individual_by(left, top, right, bottom);
        r
    }

    pub fn grow_individual_by(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        self.position.x -= left;
        self.position.y -= top;
        self.size.x += left + right;
        self.size.y += top + bottom;
    }

    pub fn grow_side(self, side: i32, amount: i32) -> Self {
        let mut r = self;
        r.grow_side_by(side, amount);
        r
    }

    pub fn grow_side_by(&mut self, side: i32, amount: i32) {
        match side {
            0 => {
                self.position.x -= amount;
                self.size.x += amount;
            }
            1 => {
                self.position.y -= amount;
                self.size.y += amount;
            }
            2 => self.size.x += amount,
            3 => self.size.y += amount,
            _ => panic!("Invalid side: {side}"),
        }
    }

    pub fn has_area(self) -> bool {
        self.size.x > 0 && self.size.y > 0
    }

    pub fn has_point(self, point: Vector2i) -> bool {
        if point.x < self.position.x || point.y < self.position.y {
            return false;
        }
        if point.x >= (self.position.x + self.size.x) || point.y >= (self.position.y + self.size.y) {
            return false;
        }
        true
    }

    pub fn intersection(self, b: Rect2i) -> Self {
        let src_min = self.position;
        let src_max = self.position + self.size;
        let mut dst_min = b.position;
        let mut dst_max = b.position + b.size;

        if src_min.x > dst_max.x || src_max.x < dst_min.x || src_min.y > dst_max.y || src_max.y < dst_min.y {
            return Self::default();
        }
        dst_min.x = dst_min.x.max(src_min.x);
        dst_min.y = dst_min.y.max(src_min.y);
        dst_max.x = dst_max.x.min(src_max.x);
        dst_max.y = dst_max.y.min(src_max.y);
        Self::new(dst_min, dst_max - dst_min)
    }

    pub fn intersects(self, b: Rect2i) -> bool {
        if self.position.x >= (b.position.x + b.size.x)
            || (self.position.x + self.size.x) <= b.position.x
            || self.position.y >= (b.position.y + b.size.y)
            || (self.position.y + self.size.y) <= b.position.y
        {
            return false;
        }
        true
    }

    pub fn merge(self, b: Rect2i) -> Self {
        let mut r = self;
        r.merge_with(b);
        r
    }

    pub fn merge_with(&mut self, b: Rect2i) {
        self.expand_to(b.position);
        self.expand_to(b.position + b.size);
    }
}

impl fmt::Display for Rect2i {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[P: ({}, {}), S: ({}, {})]",
            self.position.x, self.position.y, self.size.x, self.size.y
        )
    }
}

impl From<Rect2> for Rect2i {
    fn from(r: Rect2) -> Self {
        Self::new(r.position.into(), r.size.into())
    }
}

impl From<Rect2i> for Rect2 {
    fn from(r: Rect2i) -> Self {
        Self::new(r.position.into(), r.size.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect2_area_center_support() {
        let r = Rect2::from_xywh(1.0, 2.0, 4.0, 6.0);
        assert_eq!(r.get_area(), 24.0);
        assert_eq!(r.get_center(), Vector2::new(3.0, 5.0));
        assert_eq!(r.get_support(Vector2::new(-1.0, 1.0)), Vector2::new(1.0, 8.0));
    }

    #[test]
    fn rect2_intersection_and_intersects() {
        let a = Rect2::from_xywh(0.0, 0.0, 10.0, 10.0);
        let b = Rect2::from_xywh(5.0, 5.0, 10.0, 10.0);
        assert!(a.intersects(b, false));
        assert_eq!(a.intersection(b), Rect2::from_xywh(5.0, 5.0, 5.0, 5.0));
        let c = Rect2::from_xywh(10.0, 0.0, 5.0, 5.0);
        assert!(!a.intersects(c, false));
        assert!(a.intersects(c, true));
        assert_eq!(a.intersection(c).get_area(), 0.0);
    }

    #[test]
    fn rect2_has_point_excludes_far_edges() {
        let r = Rect2::from_xywh(0.0, 0.0, 2.0, 2.0);
        assert!(r.has_point(Vector2::new(0.0, 0.0)));
        assert!(!r.has_point(Vector2::new(2.0, 2.0)));
    }

    #[test]
    fn rect2_abs_and_merge() {
        let r = Rect2::from_xywh(2.0, 2.0, -4.0, -4.0);
        assert_eq!(r.abs(), Rect2::from_xywh(-2.0, -2.0, 4.0, 4.0));
        let m = Rect2::from_xywh(0.0, 0.0, 1.0, 1.0).merge(Rect2::from_xywh(5.0, 5.0, 1.0, 1.0));
        assert_eq!(m, Rect2::from_xywh(0.0, 0.0, 6.0, 6.0));
    }

    #[test]
    fn rect2i_basics() {
        let r = Rect2i::from_xywh(0, 0, 4, 4);
        assert!(r.has_point(Vector2i::new(3, 3)));
        assert!(!r.has_point(Vector2i::new(4, 4)));
        assert_eq!(r.get_center(), Vector2i::new(2, 2));
        assert_eq!(r.intersection(Rect2i::from_xywh(2, 2, 4, 4)), Rect2i::from_xywh(2, 2, 2, 2));
    }
}
