//! هستهٔ مشترک Veloce (فاز ۱)
//!
//! این ماژول‌ها عمداً به Tauri وابسته نیستند تا هم اپ دسکتاپ و هم
//! native host افزونه (باینری جداگانه) از همان پیاده‌سازی استفاده کنند:
//! fetch استاتیک، verify امضا، سخت‌سازی کانفیگ و lifecycle ایکس‌ری.
//! «یک منبع حقیقت» برای مدل اعتماد دسکتاپ.

pub mod locations;
pub mod net;
pub mod signing;
pub mod speed;
pub mod xray;
pub mod xray_config;
