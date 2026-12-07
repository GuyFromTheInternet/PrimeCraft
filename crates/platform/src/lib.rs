//! `pc-platform`: the window, keyboard and mouse (Java: `net.minecraft.client.platform`).
//!
//! Built on winit. Keys keep GLFW's numbers ([`keys`]) so options and harness scripts carry over from the Java
//! PrimeCraft. The window does not draw; pc-render makes its wgpu surface from [`Window::handle`].

pub mod keyboard;
pub mod keys;
pub mod mouse;
pub mod window;

pub use keyboard::{KeyEvent, KeyState, Keyboard};
pub use mouse::{Mouse, MouseEvent};
pub use window::{Window, WindowError};
pub use winit;
