//! `ScreenSizeCalculator`: the GUI's scale for a window, and the window's size in GUI pixels (Java:
//! `net.minecraft.client.gui.ScreenSizeCalculator`).

/// See the module docs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenSizeCalculator {
    w: i32,
    h: i32,
    pub exact_width: f64,
    pub exact_height: f64,
    /// How many window pixels a GUI pixel is.
    pub scale: i32,
}

impl ScreenSizeCalculator {
    /// The largest scale up to `gui_scale` (0: any) that leaves the window at least 320 x 240 GUI pixels; at least 1.
    pub fn new(gui_scale: i32, width: i32, height: i32) -> Self {
        let mut scale = 1;
        let max_scale = if gui_scale == 0 { 1000 } else { gui_scale };
        while scale < max_scale && width / (scale + 1) >= 320 && height / (scale + 1) >= 240 {
            scale += 1;
        }
        let exact_width = width as f64 / scale as f64;
        let exact_height = height as f64 / scale as f64;
        ScreenSizeCalculator {
            w: exact_width.ceil() as i32,
            h: exact_height.ceil() as i32,
            exact_width,
            exact_height,
            scale,
        }
    }

    /// The window's width in GUI pixels, rounded up.
    pub fn get_width(&self) -> i32 {
        self.w
    }

    /// The window's height in GUI pixels, rounded up.
    pub fn get_height(&self) -> i32 {
        self.h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_as_the_java_did() {
        let s = ScreenSizeCalculator::new(0, 854, 480);
        assert_eq!((s.scale, s.get_width(), s.get_height()), (2, 427, 240));
        let s = ScreenSizeCalculator::new(0, 1920, 1080);
        assert_eq!((s.scale, s.get_width(), s.get_height()), (4, 480, 270));
        let s = ScreenSizeCalculator::new(2, 1920, 1080);
        assert_eq!((s.scale, s.get_width(), s.get_height()), (2, 960, 540));
        let s = ScreenSizeCalculator::new(0, 300, 200);
        assert_eq!((s.scale, s.get_width(), s.get_height()), (1, 300, 200));
        let s = ScreenSizeCalculator::new(0, 1281, 721);
        assert_eq!((s.scale, s.get_width(), s.get_height()), (3, 427, 241));
        assert_eq!(s.exact_height, 721.0 / 3.0);
    }
}
