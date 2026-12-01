use laravel::config::Section;

/// Where `gear:import` writes each game version's dataset, relative to the application's base path.
/// They default to `resources/data/gear.json` and `resources/data/ptr.json`.
#[derive(Clone, Debug, Section)]
pub struct Gear {
    #[env("GEAR_DATA_PATH")]
    pub data_path: Option<String>,
    #[env("GEAR_PTR_DATA_PATH")]
    pub ptr_data_path: Option<String>,
}
