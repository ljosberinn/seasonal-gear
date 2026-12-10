mod crawlers;
mod game_version;
mod layout;
mod revalidate;
mod static_files;
mod whitespace;

pub use crawlers::block_crawlers;
pub use game_version::serve_game_version;
pub use layout::share_layout;
pub use revalidate::revalidate_per_deployment;
pub use static_files::cache_static_files;
pub use whitespace::collapse_html_whitespace;
