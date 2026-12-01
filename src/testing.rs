use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
        ("APP_ENV", "testing"),
        ("APP_DEBUG", "true"),
        ("LOG_CHANNEL", "stderr"),
        ("APP_URL", "http://localhost"),
        ("GEAR_DATA_PATH", "tests/fixtures/gear.json"),
        // the committed PTR dataset would otherwise decide whether PTR pages exist
        ("GEAR_PTR_DATA_PATH", "tests/fixtures/missing-ptr.json"),
        ("FOREVER_DATA_PATH", "tests/fixtures/forever.json"),
    ])
}
