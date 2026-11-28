//! External notification channels (webhook and Telegram).

pub mod manager;

pub use manager::{ChannelConfig, ChannelKind, ChannelView, NotificationManager};
