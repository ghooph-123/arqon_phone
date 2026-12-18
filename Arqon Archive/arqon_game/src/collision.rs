//! Dimension-aware collision primitives for game-authored physics systems.
//! These queries are stateless: they do not impose a movement model, solver,
//! gravity, tile grid, or genre-specific rules.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb2 {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle2 {
    pub center: [f64; 2],
    pub radius: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb3 {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere3 {
    pub center: [f64; 3],
    pub radius: f64,
}

/// A collider is an explicit world-space shape. Transform integration and
/// collider ownership remain the responsibility of the caller/system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CollisionShape {
    Aabb2(Aabb2),
    Circle2(Circle2),
    Aabb3(Aabb3),
    Sphere3(Sphere3),
}

impl Aabb2 {
    pub fn validate(&self) -> Result<(), String> {
        validate_vector(&self.center, "2D box center")?;
        validate_vector(&self.half_extents, "2D box half-extents")?;
        if self.half_extents.iter().any(|v| *v < 0.0)
            || (0..2).any(|axis| !(self.center[axis] - self.half_extents[axis]).is_finite()
                || !(self.center[axis] + self.half_extents[axis]).is_finite()) {
            return Err("2D box bounds must be finite and half-extents non-negative".into());
        }
        Ok(())
    }
}

impl Circle2 {
    pub fn validate(&self) -> Result<(), String> {
        validate_vector(&self.center, "2D circle center")?;
        validate_radius(self.radius)
    }
}

impl Aabb3 {
    pub fn validate(&self) -> Result<(), String> {
        validate_vector(&self.center, "3D box center")?;
        validate_vector(&self.half_extents, "3D box half-extents")?;
        if self.half_extents.iter().any(|v| *v < 0.0)
            || (0..3).any(|axis| !(self.center[axis] - self.half_extents[axis]).is_finite()
                || !(self.center[axis] + self.half_extents[axis]).is_finite()) {
            return Err("3D box bounds must be finite and half-extents non-negative".into());
        }
        Ok(())
    }
}

impl Sphere3 {
    pub fn validate(&self) -> Result<(), String> {
        validate_vector(&self.center, "3D sphere center")?;
        validate_radius(self.radius)
    }
}

impl CollisionShape {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Aabb2(shape) => shape.validate(),
            Self::Circle2(shape) => shape.validate(),
            Self::Aabb3(shape) => shape.validate(),
            Self::Sphere3(shape) => shape.validate(),
        }
    }

    /// Tests overlap, including touching boundaries. Shapes from different
    /// dimensions are rejected rather than silently treated as non-colliding.
    pub fn overlaps(&self, other: &Self) -> Result<bool, String> {
        self.validate()?;
        other.validate()?;
        match (self, other) {
            (Self::Aabb2(a), Self::Aabb2(b)) => aabb2_aabb2(a, b),
            (Self::Circle2(a), Self::Circle2(b)) => circle2_circle2(a, b),
            (Self::Aabb2(a), Self::Circle2(b)) => aabb2_circle2(a, b),
            (Self::Circle2(a), Self::Aabb2(b)) => aabb2_circle2(b, a),
            (Self::Aabb3(a), Self::Aabb3(b)) => aabb3_aabb3(a, b),
            (Self::Sphere3(a), Self::Sphere3(b)) => sphere3_sphere3(a, b),
            (Self::Aabb3(a), Self::Sphere3(b)) => aabb3_sphere3(a, b),
            (Self::Sphere3(a), Self::Aabb3(b)) => aabb3_sphere3(b, a),
            _ => Err("Cannot compare collision shapes from different dimensions".into()),
        }
    }
}

fn validate_vector<const N: usize>(values: &[f64; N], label: &str) -> Result<(), String> {
    if values.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(format!("{label} must contain only finite values"))
    }
}

fn validate_radius(radius: f64) -> Result<(), String> {
    if radius.is_finite() && radius >= 0.0 {
        Ok(())
    } else {
        Err("Collision radius must be finite and non-negative".into())
    }
}

fn aabb2_aabb2(a: &Aabb2, b: &Aabb2) -> Result<bool, String> {
    Ok((0..2).all(|axis| {
        let a_min = a.center[axis] - a.half_extents[axis];
        let a_max = a.center[axis] + a.half_extents[axis];
        let b_min = b.center[axis] - b.half_extents[axis];
        let b_max = b.center[axis] + b.half_extents[axis];
        a_min <= b_max && b_min <= a_max
    }))
}

fn circle2_circle2(a: &Circle2, b: &Circle2) -> Result<bool, String> {
    let radius_sum = a.radius + b.radius;
    if !radius_sum.is_finite() { return Err("Combined circle radius exceeds the supported numeric range".into()); }
    let dx = a.center[0] - b.center[0];
    let dy = a.center[1] - b.center[1];
    Ok(dx.hypot(dy) <= radius_sum)
}

fn aabb2_circle2(box_shape: &Aabb2, circle: &Circle2) -> Result<bool, String> {
    let closest_x = circle.center[0].clamp(
        box_shape.center[0] - box_shape.half_extents[0],
        box_shape.center[0] + box_shape.half_extents[0],
    );
    let closest_y = circle.center[1].clamp(
        box_shape.center[1] - box_shape.half_extents[1],
        box_shape.center[1] + box_shape.half_extents[1],
    );
    let dx = circle.center[0] - closest_x;
    let dy = circle.center[1] - closest_y;
    Ok(dx.hypot(dy) <= circle.radius)
}

fn aabb3_aabb3(a: &Aabb3, b: &Aabb3) -> Result<bool, String> {
    Ok((0..3).all(|axis| {
        let a_min = a.center[axis] - a.half_extents[axis];
        let a_max = a.center[axis] + a.half_extents[axis];
        let b_min = b.center[axis] - b.half_extents[axis];
        let b_max = b.center[axis] + b.half_extents[axis];
        a_min <= b_max && b_min <= a_max
    }))
}

fn sphere3_sphere3(a: &Sphere3, b: &Sphere3) -> Result<bool, String> {
    let radius_sum = a.radius + b.radius;
    if !radius_sum.is_finite() { return Err("Combined sphere radius exceeds the supported numeric range".into()); }
    let distance = (a.center[0] - b.center[0])
        .hypot(a.center[1] - b.center[1])
        .hypot(a.center[2] - b.center[2]);
    Ok(distance <= radius_sum)
}

fn aabb3_sphere3(box_shape: &Aabb3, sphere: &Sphere3) -> Result<bool, String> {
    let mut distance = 0.0_f64;
    for axis in 0..3 {
        let closest = sphere.center[axis].clamp(
            box_shape.center[axis] - box_shape.half_extents[axis],
            box_shape.center[axis] + box_shape.half_extents[axis],
        );
        distance = distance.hypot(sphere.center[axis] - closest);
    }
    Ok(distance <= sphere.radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_2d_box_and_circle_overlaps() {
        let a = CollisionShape::Aabb2(Aabb2 { center: [0.0, 0.0], half_extents: [2.0, 1.0] });
        let b = CollisionShape::Aabb2(Aabb2 { center: [4.0, 0.0], half_extents: [2.0, 1.0] });
        assert!(a.overlaps(&b).unwrap()); // touching edge
        let circle = CollisionShape::Circle2(Circle2 { center: [2.5, 0.0], radius: 0.5 });
        assert!(a.overlaps(&circle).unwrap());
    }

    #[test]
    fn rejects_2d_corner_near_miss() {
        let box_shape = CollisionShape::Aabb2(Aabb2 { center: [0.0, 0.0], half_extents: [1.0, 1.0] });
        let circle = CollisionShape::Circle2(Circle2 { center: [1.9, 1.9], radius: 1.0 });
        assert!(!box_shape.overlaps(&circle).unwrap());
    }

    #[test]
    fn detects_3d_box_and_sphere_overlaps() {
        let a = CollisionShape::Aabb3(Aabb3 { center: [0.0; 3], half_extents: [1.0; 3] });
        let b = CollisionShape::Sphere3(Sphere3 { center: [1.5, 0.0, 0.0], radius: 0.5 });
        assert!(a.overlaps(&b).unwrap());
    }

    #[test]
    fn detects_3d_sphere_pairs_and_separation() {
        let a = CollisionShape::Sphere3(Sphere3 { center: [0.0; 3], radius: 1.0 });
        let touching = CollisionShape::Sphere3(Sphere3 { center: [2.0, 0.0, 0.0], radius: 1.0 });
        let distant = CollisionShape::Sphere3(Sphere3 { center: [2.01, 0.0, 0.0], radius: 1.0 });
        assert!(a.overlaps(&touching).unwrap());
        assert!(!a.overlaps(&distant).unwrap());
    }

    #[test]
    fn rejects_dimension_mismatch_and_invalid_shapes() {
        let two_d = CollisionShape::Circle2(Circle2 { center: [0.0; 2], radius: 1.0 });
        let three_d = CollisionShape::Sphere3(Sphere3 { center: [0.0; 3], radius: 1.0 });
        assert!(two_d.overlaps(&three_d).is_err());

        let invalid = CollisionShape::Aabb3(Aabb3 {
            center: [0.0; 3],
            half_extents: [1.0, -1.0, 1.0],
        });
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn rejects_nan_and_negative_radius() {
        assert!(Circle2 { center: [f64::NAN, 0.0], radius: 1.0 }.validate().is_err());
        assert!(Sphere3 { center: [0.0; 3], radius: -0.1 }.validate().is_err());
    }

    #[test]
    fn shape_comparison_is_symmetric() {
        let a = CollisionShape::Aabb2(Aabb2 { center: [0.0, 0.0], half_extents: [1.0, 1.0] });
        let b = CollisionShape::Circle2(Circle2 { center: [1.0, 0.0], radius: 0.5 });
        assert_eq!(a.overlaps(&b), b.overlaps(&a));
    }
}


#[cfg(test)]
mod numeric_boundary_tests {
    use super::*;

    #[test]
    fn collision_queries_do_not_turn_overflow_into_false_overlaps() {
        let huge_circle = CollisionShape::Circle2(Circle2 { center: [0.0, 0.0], radius: f64::MAX });
        assert!(huge_circle.overlaps(&huge_circle).is_err());

        let huge_box = CollisionShape::Aabb2(Aabb2 {
            center: [f64::MAX, 0.0],
            half_extents: [f64::MAX, 1.0],
        });
        assert!(huge_box.validate().is_err());

        let far_spheres = CollisionShape::Sphere3(Sphere3 { center: [f64::MAX, 0.0, 0.0], radius: 1.0 });
        let other = CollisionShape::Sphere3(Sphere3 { center: [-f64::MAX, 0.0, 0.0], radius: 1.0 });
        assert!(!far_spheres.overlaps(&other).unwrap());
    }

    #[test]
    fn collision_math_remains_correct_for_large_but_finite_coordinates() {
        let a = CollisionShape::Circle2(Circle2 { center: [1.0e150, 0.0], radius: 1.0e140 });
        let b = CollisionShape::Circle2(Circle2 { center: [1.0e150 + 1.0e140, 0.0], radius: 1.0e140 });
        assert!(a.overlaps(&b).unwrap());
    }
}
