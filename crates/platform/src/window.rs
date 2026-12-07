//! The game window, on winit: its size, focus, fullscreen, cursor grab and title, and the input it receives.
//!
//! winit owns the event loop, so the window does not poll: the client's event handler passes each event to
//! [`Window::handle_window_event`] and [`Window::handle_device_event`], and the game reads the results from
//! [`Window::keyboard`] and [`Window::mouse`] during its tick, as the Java game read GLFW's queues.
//!
//! Drawing is not the window's business: pc-render makes a wgpu surface from [`Window::handle`].

use crate::keyboard::Keyboard;
use crate::keys;
use crate::mouse::Mouse;
use std::sync::Arc;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceEvent, ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{ModifiersState, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen};

/// Why the window could not be made.
#[derive(Debug, thiserror::Error)]
#[error("could not open the game window: {0}")]
pub struct WindowError(#[from] winit::error::OsError);

pub struct Window {
    window: Arc<winit::window::Window>,
    pub keyboard: Keyboard,
    pub mouse: Mouse,
    modifiers: ModifiersState,
    width: u32,
    height: u32,
    focused: bool,
    close_requested: bool,
    fullscreen: bool,
}

impl Window {
    /// Opens a window whose drawable area is `width` x `height` pixels, centred on the primary monitor.
    pub fn create(
        event_loop: &ActiveEventLoop,
        title: &str,
        width: u32,
        height: u32,
        visible: bool,
    ) -> Result<Self, WindowError> {
        let mut attributes = winit::window::Window::default_attributes()
            .with_title(title)
            .with_inner_size(PhysicalSize::new(width, height))
            .with_visible(visible);
        if let Some(monitor) = event_loop.primary_monitor() {
            let (m, p) = (monitor.size(), monitor.position());
            let x = p.x + (m.width.saturating_sub(width) / 2) as i32;
            let y = p.y + (m.height.saturating_sub(height) / 2) as i32;
            attributes = attributes.with_position(PhysicalPosition::new(x, y));
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        let size = window.inner_size();
        Ok(Self {
            window,
            keyboard: Keyboard::default(),
            mouse: Mouse::default(),
            modifiers: ModifiersState::empty(),
            width: size.width,
            height: size.height,
            focused: visible,
            close_requested: false,
            fullscreen: false,
        })
    }

    /// The winit window, for making a wgpu surface and requesting redraws.
    pub fn handle(&self) -> Arc<winit::window::Window> {
        self.window.clone()
    }

    /// Takes in one window event: size, focus and close changes, keys, text, buttons, the wheel and the cursor.
    pub fn handle_window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(size) => {
                self.width = size.width;
                self.height = size.height;
            }
            WindowEvent::CloseRequested => self.close_requested = true,
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                if !focused {
                    self.keyboard.release_all();
                    self.mouse.release_all();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if *is_synthetic && pressed {
                    // Keys already held when focus returns; GLFW never reported those either.
                    return;
                }
                let key = match event.physical_key {
                    PhysicalKey::Code(code) => keys::from_winit(code),
                    PhysicalKey::Unidentified(_) => keys::KEY_NONE,
                };
                self.keyboard.on_key(key, pressed, event.repeat, event.text.as_deref(), self.modifiers);
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.keyboard.on_text(text),
            WindowEvent::CursorMoved { position, .. } => self.mouse.on_cursor_moved(position.x, position.y),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Back => 3,
                    MouseButton::Forward => 4,
                    MouseButton::Other(n) => *n as i32,
                };
                self.mouse.on_button(button, *state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y as f64,
                    // Trackpads report pixels; GLFW counted a tenth of a notch per point, and so do we.
                    MouseScrollDelta::PixelDelta(p) => p.y / self.window.scale_factor() * 0.1,
                };
                self.mouse.on_scroll(notches);
            }
            _ => {}
        }
    }

    /// Takes in one device event: the mouse's raw movement, which steers the camera while the mouse is grabbed.
    pub fn handle_device_event(&mut self, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.mouse.on_raw_motion(delta.0, delta.1);
        }
    }

    /// Whether the user asked to close the window.
    pub fn should_close(&self) -> bool {
        self.close_requested
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether the window is minimised, when there are no pixels to draw.
    pub fn is_iconified(&self) -> bool {
        self.width == 0 || self.height == 0 || self.window.is_minimized().unwrap_or(false)
    }

    /// The drawable width in pixels; 0 while minimised.
    pub fn framebuffer_width(&self) -> u32 {
        self.width
    }

    /// The drawable height in pixels; 0 while minimised.
    pub fn framebuffer_height(&self) -> u32 {
        self.height
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Fills the monitor the window is on, or returns to the window as it was.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        if fullscreen != self.fullscreen {
            self.fullscreen = fullscreen;
            self.window.set_fullscreen(fullscreen.then(|| Fullscreen::Borderless(self.window.current_monitor())));
        }
    }

    /// Resizes the window so it draws `width` x `height` pixels.
    pub fn set_framebuffer_size(&mut self, width: u32, height: u32) {
        if let Some(size) = self.window.request_inner_size(PhysicalSize::new(width, height)) {
            self.width = size.width;
            self.height = size.height;
        }
    }

    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    /// Hides and holds the cursor for steering the camera, or frees it in the middle of the window.
    pub fn set_mouse_grabbed(&mut self, grab: bool) {
        if grab == self.mouse.grabbed {
            return;
        }
        self.mouse.grabbed = grab;
        if grab {
            // Locked keeps the cursor still; Windows and X11 offer only Confined, which raw motion makes as good.
            if self.window.set_cursor_grab(CursorGrabMode::Locked).is_err() {
                let _ = self.window.set_cursor_grab(CursorGrabMode::Confined);
            }
            self.window.set_cursor_visible(false);
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.window.set_cursor_visible(true);
            let centre = PhysicalPosition::new(self.width as f64 / 2.0, self.height as f64 / 2.0);
            let _ = self.window.set_cursor_position(centre);
        }
        // Switching modes moves the cursor; that jump is not the player's movement.
        self.mouse.reset_motion();
    }

    /// Lets an input method compose text, while a text box has the focus.
    pub fn set_text_input(&self, enabled: bool) {
        self.window.set_ime_allowed(enabled);
    }

    /// Asks for the next frame; the client calls this once per frame it wants drawn.
    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub fn show(&self) {
        self.window.set_visible(true);
        self.window.focus_window();
    }
}
