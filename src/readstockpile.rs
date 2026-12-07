use gvas::GvasFile;
use std::fs::File;
use std::path::{Path, PathBuf};
use gvas::game_version::GameVersion;

pub fn read_stockpile(cache_path: PathBuf) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    println!("Read Stockpile function called!");
    for file in filter_files(get_all_files_in_directory(&cache_path)) {
        println!("Reading file: {:?}", file);
        if let Some(json) = read_sav_file(&file) {
            let output = File::create("out.json")?;
            serde_json::to_writer_pretty(output, &json)?;
            
            return Ok(json);
        }
        eprintln!("Failed to read file: {:?}", file);
    }

    Err("No readable stockpile save file found".into())
}


fn get_all_files_in_directory(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(dir).expect("Failed to read directory") {
            let entry = entry.expect("Failed to read directory entry");
            let path = entry.path();
            if path.is_file() {
                files.push(path);
            }
        }
    }
    files
}


fn filter_files(files: Vec<PathBuf>) -> Vec<PathBuf> {
    // file has to end with _MapData.sav
    
    files.into_iter().filter(|file| {
        file.file_name()
            .and_then(|name| name.to_str())
            .map_or(false, |name| name.ends_with("_MapData.sav"))
    }).collect()
}

fn read_sav_file(file: &Path) -> Option<serde_json::Value> {
    let mut file = File::open(file).expect("Failed to open save file");
    let gvas_file = GvasFile::read(&mut file, GameVersion::Default)
	.expect("Failed to read save file");

    let json = serde_json::from_str::<serde_json::Value>(&serde_json::to_string_pretty(&gvas_file).expect("Failed to serialize gvas_file")).expect("Failed to parse json");

    return Some(<serde_json::Value as Clone>::clone(&json["properties"]["PinnedMapToolTipsC"]["structs"]));
    

}

pub fn delete_cache_file(cache_path: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    // via filter_files
    for file in filter_files(get_all_files_in_directory(&cache_path)) {
        println!("Deleting cache file: {:?}", file);
        if let Err(e) = std::fs::remove_file(&file) {
            eprintln!("Failed to delete cache file: {:?}", e);
            return Err(Box::new(e));
        }
    }
    Ok(())
}
