use serde::{Deserialize, Serialize};

/// Camera transform for a side-view 2D world. Coordinates are world pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Camera2D {
    pub x: f32,
    pub y: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
    /// Exponential follow rate in inverse seconds. Zero disables smoothing.
    pub smoothing: f32,
}

impl Camera2D {
    pub fn new(viewport_width: f32, viewport_height: f32, smoothing: f32) -> Result<Self, String> {
        let camera = Self { x: 0.0, y: 0.0, viewport_width, viewport_height, smoothing };
        camera.validate()?;
        Ok(camera)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.x.is_finite() || !self.y.is_finite()
            || !self.viewport_width.is_finite() || !self.viewport_height.is_finite()
            || !self.smoothing.is_finite()
            || self.viewport_width <= 0.0 || self.viewport_height <= 0.0
            || self.smoothing < 0.0
        {
            return Err("Camera values must be finite; viewport dimensions must be positive and smoothing non-negative".into());
        }
        Ok(())
    }

    /// Keep the target at the viewport center. A smoothing value of zero snaps immediately.
    pub fn follow(&mut self, target_x: f32, target_y: f32, delta_seconds: f32) -> Result<(), String> {
        self.validate()?;
        if !target_x.is_finite() || !target_y.is_finite() {
            return Err("Camera target must be finite".into());
        }
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err("Camera delta time must be finite and non-negative".into());
        }
        if delta_seconds == 0.0 { return Ok(()); }
        let amount = if self.smoothing == 0.0 {
            1.0
        } else {
            1.0 - (-self.smoothing * delta_seconds.min(0.25)).exp()
        };
        let target_x = target_x - self.viewport_width * 0.5;
        let target_y = target_y - self.viewport_height * 0.5;
        let next_x = self.x + (target_x - self.x) * amount;
        let next_y = self.y + (target_y - self.y) * amount;
        if !next_x.is_finite() || !next_y.is_finite() {
            return Err("Camera follow calculation exceeded finite coordinate range".into());
        }
        self.x = next_x;
        self.y = next_y;
        Ok(())
    }

    pub fn world_to_screen(&self, world_x: f32, world_y: f32) -> (f32, f32) {
        (world_x - self.x, world_y - self.y)
    }

    pub fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> (f32, f32) {
        (screen_x + self.x, screen_y + self.y)
    }

    /// Inclusive tile bounds visible in the viewport, expanded by a tile margin.
    pub fn visible_tile_bounds(&self, tile_size: u16, margin: i64) -> Result<(i64, i64, i64, i64), String> {
        self.validate()?;
        if tile_size == 0 || margin < 0 || margin > 64 {
            return Err("Tile size must be positive and camera margin must be between 0 and 64".into());
        }
        let size = tile_size as f64;
        let left = (((self.x as f64) / size).floor() as i64).saturating_sub(margin);
        let top = (((self.y as f64) / size).floor() as i64).saturating_sub(margin);
        let right = ((((self.x as f64) + self.viewport_width as f64) / size).ceil() as i64).saturating_add(margin);
        let bottom = ((((self.y as f64) + self.viewport_height as f64) / size).ceil() as i64).saturating_add(margin);
        Ok((left, top, right, bottom))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_centers_target_without_smoothing() {
        let mut camera = Camera2D::new(800.0, 600.0, 0.0).unwrap();
        camera.follow(1200.0, 900.0, 1.0).unwrap();
        assert_eq!((camera.x, camera.y), (800.0, 600.0));
    }

    #[test]
    fn camera_smoothing_moves_toward_target_without_overshooting() {
        let mut camera = Camera2D::new(800.0, 600.0, 5.0).unwrap();
        camera.follow(1200.0, 900.0, 0.016).unwrap();
        assert!(camera.x > 0.0 && camera.x < 800.0);
        assert!(camera.y > 0.0 && camera.y < 600.0);
    }

    #[test]
    fn camera_rejects_negative_delta_time() {
        let mut camera = Camera2D::new(320.0, 180.0, 0.0).unwrap();
        assert!(camera.follow(10.0, 10.0, -0.01).is_err());
        assert_eq!((camera.x, camera.y), (0.0, 0.0));
    }

    #[test]
    fn camera_coordinate_conversions_are_inverse() {
        let mut camera = Camera2D::new(320.0, 180.0, 0.0).unwrap();
        camera.follow(-640.0, -320.0, 1.0).unwrap();
        let screen = camera.world_to_screen(-600.0, -280.0);
        assert_eq!(screen, (200.0, 130.0));
        assert_eq!(camera.screen_to_world(screen.0, screen.1), (-600.0, -280.0));
    }

    #[test]
    fn visible_bounds_saturate_at_integer_limits_instead_of_overflowing() {
        let mut camera = Camera2D::new(320.0, 180.0, 0.0).unwrap();
        camera.x = f32::MAX;
        camera.y = f32::MIN;
        let bounds = camera.visible_tile_bounds(16, 64).unwrap();
        assert_eq!(bounds.0, i64::MAX - 64);
        assert_eq!(bounds.1, i64::MIN);
    }

    #[test]
    fn visible_bounds_support_negative_world_coordinates() {
        let mut camera = Camera2D::new(320.0, 180.0, 0.0).unwrap();
        camera.x = -100.0;
        camera.y = -50.0;
        assert_eq!(camera.visible_tile_bounds(16, 1).unwrap(), (-8, -5, 15, 10));
    }
}
