mod cache_on_cdn;
mod game_version;
mod layout;
mod static_files;
mod whitespace;

pub use cache_on_cdn::cache_on_cdn;
pub use game_version::serve_game_version;
pub use layout::share_layout;
pub use static_files::cache_static_files;
pub use whitespace::collapse_html_whitespace;
