//! VEXELYN world drivers: isolated Chromium sessions for browsing and
//! observation. The browser is a real Chromium process driven over CDP.

pub mod browser;
pub mod computer;

pub use browser::{BrowserConfig, BrowserManager, BrowserSessionView, BrowserTools};
pub use computer::{ComputerAction, ComputerConfig, ComputerManager, ComputerSessionView};
