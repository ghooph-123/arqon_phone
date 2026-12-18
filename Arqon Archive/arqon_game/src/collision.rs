//! Dimension-aware collision primitives for game-authored physics systems.
//! These queries are stateless: they do not impose a movement model, solver,
//! gravity, tile grid, or genre-specific rules.

/// Bounds collision coordinates and dimensions so distance arithmetic stays finite.
pub const MAX_COLLISION_MAGNITUDE: f64 = 1_000_000_000_000.0;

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
        if self.half_extents.iter().any(|v| *v < 0.0) {
            return Err("2D box half-extents cannot be negative".into());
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
        if self.half_extents.iter().any(|v| *v < 0.0) {
            return Err("3D box half-extents cannot be negative".into());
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
            (Self::Aabb2(a), Self::Aabb2(b)) => Ok(aabb2_aabb2(a, b)),
            (Self::Circle2(a), Self::Circle2(b)) => Ok(circle2_circle2(a, b)),
            (Self::Aabb2(a), Self::Circle2(b)) => Ok(aabb2_circle2(a, b)),
            (Self::Circle2(a), Self::Aabb2(b)) => Ok(aabb2_circle2(b, a)),
            (Self::Aabb3(a), Self::Aabb3(b)) => Ok(aabb3_aabb3(a, b)),
            (Self::Sphere3(a), Self::Sphere3(b)) => Ok(sphere3_sphere3(a, b)),
            (Self::Aabb3(a), Self::Sphere3(b)) => Ok(aabb3_sphere3(a, b)),
            (Self::Sphere3(a), Self::Aabb3(b)) => Ok(aabb3_sphere3(b, a)),
            _ => Err("Cannot compare collision shapes from different dimensions".into()),
        }
    }
}

fn validate_vector<const N: usize>(values: &[f64; N], label: &str) -> Result<(), String> {
    if values.iter().all(|value| value.is_finite() && value.abs() <= MAX_COLLISION_MAGNITUDE) {
        Ok(())
    } else {
        Err(format!("{label} values must be finite and within +/- {}", MAX_COLLISION_MAGNITUDE))
    }
}

fn validate_radius(radius: f64) -> Result<(), String> {
    if radius.is_finite() && (0.0..=MAX_COLLISION_MAGNITUDE).contains(&radius) {
        Ok(())
    } else {
        Err(format!("Collision radius must be between 0 and {}", MAX_COLLISION_MAGNITUDE))
    }
}

fn aabb2_aabb2(a: &Aabb2, b: &Aabb2) -> bool {
    (a.center[0] - b.center[0]).abs() <= a.half_extents[0] + b.half_extents[0]
        && (a.center[1] - b.center[1]).abs() <= a.half_extents[1] + b.half_extents[1]
}

fn circle2_circle2(a: &Circle2, b: &Circle2) -> bool {
    let dx = a.center[0] - b.center[0];
    let dy = a.center[1] - b.center[1];
    dx * dx + dy * dy <= (a.radius + b.radius) * (a.radius + b.radius)
}

fn aabb2_circle2(box_shape: &Aabb2, circle: &Circle2) -> bool {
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
    dx * dx + dy * dy <= circle.radius * circle.radius
}

fn aabb3_aabb3(a: &Aabb3, b: &Aabb3) -> bool {
    (0..3).all(|axis| {
        (a.center[axis] - b.center[axis]).abs()
            <= a.half_extents[axis] + b.half_extents[axis]
    })
}

fn sphere3_sphere3(a: &Sphere3, b: &Sphere3) -> bool {
    let distance_squared = (0..3)
        .map(|axis| {
            let delta = a.center[axis] - b.center[axis];
            delta * delta
        })
        .sum::<f64>();
    distance_squared <= (a.radius + b.radius) * (a.radius + b.radius)
}

fn aabb3_sphere3(box_shape: &Aabb3, sphere: &Sphere3) -> bool {
    let distance_squared = (0..3)
        .map(|axis| {
            let closest = sphere.center[axis].clamp(
                box_shape.center[axis] - box_shape.half_extents[axis],
                box_shape.center[axis] + box_shape.half_extents[axis],
            );
            let delta = sphere.center[axis] - closest;
            delta * delta
        })
        .sum::<f64>();
    distance_squared <= sphere.radius * sphere.radius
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
    fn rejects_magnitudes_that_could_overflow_collision_arithmetic() {
        let extreme = CollisionShape::Circle2(Circle2 { center: [f64::MAX, 0.0], radius: 1.0 });
        assert!(extreme.validate().is_err());
        let extreme_box = CollisionShape::Aabb3(Aabb3 { center: [0.0; 3], half_extents: [f64::MAX, 1.0, 1.0] });
        assert!(extreme_box.validate().is_err());
        let extreme_sphere = CollisionShape::Sphere3(Sphere3 { center: [0.0; 3], radius: f64::MAX });
        assert!(extreme_sphere.validate().is_err());
    }

    #[test]
    fn shape_comparison_is_symmetric() {
        let a = CollisionShape::Aabb2(Aabb2 { center: [0.0, 0.0], half_extents: [1.0, 1.0] });
        let b = CollisionShape::Circle2(Circle2 { center: [1.0, 0.0], radius: 0.5 });
        assert_eq!(a.overlaps(&b), b.overlaps(&a));
    }
}
