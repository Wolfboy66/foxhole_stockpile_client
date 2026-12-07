#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

use std::path::PathBuf;
use eframe::egui;
use directories::ProjectDirs;
use std::fs;
use std::io;
use tokio;


mod readstockpile;
use readstockpile::read_stockpile;

fn main() -> eframe::Result {
    //env_logger::init(); // Log to stderr (if you run with `RUST_LOG=debug`).
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([320.0, 240.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Foxhole stockpile reader",
        options,
        Box::new(|_cc| {

            Ok(Box::<MyApp>::default())
        }),
    )
}

#[derive(Debug)]
struct Config {
	cache_path: PathBuf,
	upload_server: String,
	api_key: String
}

impl Config {
	fn from_toml(contents: &str) -> Option<Self> {
		let mut cache_path = None;
		let mut upload_server = None;
		let mut api_key = None;

		for line in contents.lines() {
			let line = line.trim();
			if line.is_empty() || line.starts_with('#') {
				continue;
			}

			let Some((key, value)) = line.split_once('=') else {
				continue;
			};
			let key = key.trim();
			let value = value.trim().trim_matches('"');

			match key {
				"cache_path" => cache_path = Some(PathBuf::from(value)),
				"upload_server" => upload_server = Some(value.to_string()),
				"api_key" => api_key = Some(value.to_string()),
				_ => {}
			}
		}

		Some(Self {
			cache_path: cache_path?,
			upload_server: upload_server?,
			api_key: api_key?,
		})
	}
}

struct MyApp {
    config: Config,
    save_status: Option<String>,
}

impl Default for MyApp {
    fn default() -> Self {
		Self {
			config: load_config(),
            save_status: None,
		}
    }
}

impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("My egui Application");
			// text box for cache_path
			ui.horizontal(|ui| {
				ui.label("Cache Path:");
				let mut cache_path_text = self.config.cache_path.to_string_lossy().to_string();
				let response = ui.add(
					egui::TextEdit::singleline(&mut cache_path_text).desired_width(f32::INFINITY),
				);
				if response.changed() {
					self.config.cache_path = PathBuf::from(cache_path_text);
				}
			});
			// text box for upload_server
			ui.horizontal(|ui| {
				ui.label("Upload Server:");
				ui.add(
					egui::TextEdit::singleline(&mut self.config.upload_server)
						.desired_width(f32::INFINITY),
				);

         	});
			//api key text box
			ui.horizontal(|ui| {
				ui.label("API Key:");
				ui.add(
					egui::TextEdit::singleline(&mut self.config.api_key).desired_width(f32::INFINITY),
				);
			});
			// time in minutes for auto upload interval
			ui.horizontal(|ui| {
				ui.label("Auto Upload Interval (minutes):");
				let mut auto_upload_interval = 5; // default value
				ui.add(
					egui::TextEdit::singleline(&mut auto_upload_interval.to_string())
						.desired_width(f32::INFINITY),
				);
			});
			

			// Save button
			if ui.button("Save Config").clicked() {
				match save_config(&self.config) {
					Ok(_) => {
						self.save_status = Some("Saved successfully ✅".to_string());
					}
					Err(e) => {
						self.save_status = Some(format!("Failed to save ❌: {e}"));
						eprintln!("Failed to save config: {}", e);
					}
				}
			}

            if let Some(status) = &self.save_status {
                ui.label(status);
            }

			if ui.button("Read Stockpile").clicked() {
				match read_stockpile(self.config.cache_path.clone()) {
					Ok(data) => {
						let upload_result = tokio::runtime::Builder::new_current_thread()
							.enable_all()
							.build()
							.map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })
							.and_then(|runtime| runtime.block_on(upload_stockpile(data, &self.config)));

						match upload_result {
							Ok(_) => {
								self.save_status = Some("Read stockpile successfully ✅".to_string());
							}
							Err(e) => {
								self.save_status = Some(format!("Failed to upload stockpile ❌: {e}"));
								eprintln!("Failed to upload stockpile: {e}");
							}
						}
					}
					Err(e) => {
						self.save_status = Some(format!("Failed to read stockpile ❌: {e}"));
						eprintln!("Failed to read stockpile: {}", e);
					}
				}
			}

			//delete cache file button in case stockpile gets removed,
			if ui.button("Delete Cache").clicked() {
				readstockpile::delete_cache_file(self.config.cache_path.clone()).unwrap_or_else(|e| {
					self.save_status = Some(format!("Failed to delete cache ❌: {e}"));
					eprintln!("Failed to delete cache: {}", e);
				});
			}

		});

		


    }
}


fn write_config(contents: &str) -> io::Result<()> {
    let config_dir = get_config_path()?;
    
    // Create the directory path if it doesn't exist yet
    fs::create_dir_all(&config_dir)?;

    let config_file = config_dir.join("config.toml");
    fs::write(&config_file, contents)?;

    println!("Saved config to: {:?}", config_file);
    Ok(())
}

fn get_config_path() -> io::Result<PathBuf> {
	let proj_dirs = ProjectDirs::from("com", "Wolfboy66", "FhStockpileReader")
		.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Could not find home directory"))?;

	let config_file = proj_dirs.config_dir();
	Ok(config_file.to_path_buf())
}

fn read_config() -> io::Result<String> {

    let config_file = get_config_path()?.join("config.toml");

    // Read the file contents into a String
    fs::read_to_string(&config_file)
}

fn load_config() -> Config {
	match load_or_default_config() {
		Ok(contents) => {
			// Parse the TOML contents into a Config struct
			Config::from_toml(&contents).unwrap_or_else(|| {
				eprintln!("Failed to parse config, using default values.");
				get_default_config()
			})
		}
		Err(e) => {
			eprintln!("Failed to load config: {}, using default values.", e);
			get_default_config()
		}
	}
	// Save the default config back to the file if it was not found
}

fn load_or_default_config() -> io::Result<String> {
    match read_config() {
        Ok(contents) => Ok(contents),
		// Create and return default settings if the file hasn't been created yet
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
			let default_config = get_default_config();
			let contents = config_to_toml(&default_config);
			write_config(&contents)?;
			Ok(contents)
        }
        // Propagate actual errors (e.g., permission denied)
        Err(e) => Err(e),
    }
}

fn get_default_foxhole_data_path() -> Option<Box<PathBuf>> {
	// Get the default path for Foxhole data based on the operating system
	if cfg!(target_os = "windows") {
		// Windows AppData/Local/Foxhole/Saved/SaveGames/
		return dirs::data_dir().map(|path| Box::from(path.join("Foxhole").join("Saved").join("SaveGames")))
	} if cfg!(target_os = "linux") {
		// Linux .local/share/Steam/steamapps/compatdata/505460/pfx/drive_c/users/steamuser/AppData/Local/Foxhole/Saved/SaveGames/
		return dirs::data_dir().map(|path| Box::from(path.join("Steam").join("steamapps").join("compatdata").join("505460").join("pfx").join("drive_c").join("users").join("steamuser").join("AppData").join("Local").join("Foxhole").join("Saved").join("SaveGames")))
	} else {
		return Some(Box::from(PathBuf::from("")))
	}
}

fn get_default_config() -> Config {
	Config {
		cache_path: get_default_foxhole_data_path().unwrap_or_else(|| Box::from(PathBuf::from(""))).to_path_buf(),
		upload_server: String::from("https://example.com/upload"),
		api_key: String::from("your_api_key_here"),
	}
}

fn save_config(config: &Config) -> io::Result<()> {
	let contents = config_to_toml(config);
	write_config(&contents)
}

fn config_to_toml(config: &Config) -> String {
	format!(
		"cache_path = \"{}\"\nupload_server = \"{}\"\napi_key = \"{}\"\n",
		config.cache_path.to_string_lossy(),
		config.upload_server,
		config.api_key
	)
}

async fn upload_stockpile(data: serde_json::Value, config: &Config) -> Result<(), Box<dyn std::error::Error>> {
	// Read the out.json file

	let json_data = serde_json::to_string(&data)?;

	// This function already runs on Tokio's runtime, so await the request directly.
	let response = reqwest::Client::new()
		.post(&config.upload_server)
		.header("Content-Type", "application/json")
		.header("Authorization", format!("Bearer {}", config.api_key))
		.body(json_data)
		.send()
		.await?;

	if response.status().is_success() {
		println!("Successfully uploaded stockpile data.");
		Ok(())
	} else {
		Err(format!("Failed to upload stockpile data. Status: {}", response.status()).into())
	}
}