use eframe::egui;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
struct Track {
    path: String,
    title: String,
    artist: String,
}

#[derive(Default, Serialize, Deserialize)]
struct LibraryData {
    tracks: Vec<Track>,
    liked: HashSet<String>,
    playlists: Vec<Playlist>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Playlist {
    name: String,
    tracks: Vec<String>,
}

struct AmourMetter {
    data: LibraryData,
    search: String,
    selected_playlist: Option<usize>,
    liked_view: bool,
    new_playlist_name: String,
    current: Option<String>,
    status: String,
    stream: Option<OutputStream>,
    stream_handle: Option<OutputStreamHandle>,
    sink: Option<Sink>,
    volume: f32,
}

impl Default for AmourMetter {
    fn default() -> Self {
        let data = load_data();
        Self {
            data,
            search: String::new(),
            selected_playlist: None,
            liked_view: false,
            new_playlist_name: String::new(),
            current: None,
            status: "Ajoute tes fichiers MP3 pour commencer.".into(),
            stream: None,
            stream_handle: None,
            sink: None,
            volume: 0.8,
        }
    }
}

fn data_file() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    base.join("AmourMetterMusic").join("library.json")
}

fn load_data() -> LibraryData {
    let path = data_file();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_data(data: &LibraryData) {
    let path = data_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let _ = fs::write(path, json);
    }
}

fn track_from_path(path: &Path) -> Track {
    let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Sans titre");
    Track {
        path: path.to_string_lossy().to_string(),
        title: title.to_string(),
        artist: "Artiste inconnu".into(),
    }
}

fn supported_audio(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac"
    )
}

impl AmourMetter {
    fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for path in paths {
            if path.is_file() && supported_audio(&path) {
                let key = path.to_string_lossy().to_string();
                if !self.data.tracks.iter().any(|t| t.path == key) {
                    self.data.tracks.push(track_from_path(&path));
                    added += 1;
                }
            }
        }
        save_data(&self.data);
        self.status = format!("{added} morceau(x) ajouté(s).");
    }

    fn add_folder(&mut self, folder: &Path) {
        let mut files = Vec::new();
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    self.collect_folder(&path, &mut files);
                } else if supported_audio(&path) {
                    files.push(path);
                }
            }
        }
        self.add_paths(files);
    }

    fn collect_folder(&self, folder: &Path, files: &mut Vec<PathBuf>) {
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    self.collect_folder(&path, files);
                } else if supported_audio(&path) {
                    files.push(path);
                }
            }
        }
    }

    fn play(&mut self, path: &str) {
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) => {
                self.status = format!("Impossible d'ouvrir le fichier : {e}");
                return;
            }
        };
        if self.stream.is_none() {
            match OutputStream::try_default() {
                Ok((stream, handle)) => {
                    self.stream = Some(stream);
                    self.stream_handle = Some(handle);
                }
                Err(e) => {
                    self.status = format!("Sortie audio indisponible : {e}");
                    return;
                }
            }
        }
        let source = match Decoder::new(BufReader::new(file)) {
            Ok(s) => s,
            Err(e) => {
                self.status = format!("Format audio non pris en charge : {e}");
                return;
            }
        };
        let Some(handle) = self.stream_handle.as_ref() else { return };
        match Sink::try_new(handle) {
            Ok(sink) => {
                sink.set_volume(self.volume);
                sink.append(source);
                self.sink = Some(sink);
                self.current = Some(path.to_string());
                self.status = "Lecture en cours".into();
            }
            Err(e) => self.status = format!("Erreur du lecteur : {e}"),
        }
    }

    fn toggle_like(&mut self, path: &str) {
        if !self.data.liked.insert(path.to_string()) {
            self.data.liked.remove(path);
        }
        save_data(&self.data);
    }

fn add_to_playlist(&mut self, playlist_index: usize, path: &str) {
    let added_name = if let Some(playlist) = self.data.playlists.get_mut(playlist_index) {
        if !playlist.tracks.iter().any(|p| p == path) {
            playlist.tracks.push(path.to_string());
            Some(playlist.name.clone())
        } else {
            None
        }
    } else {
        None
    };

    if let Some(name) = added_name {
        save_data(&self.data);
        self.status = format!("Ajouté à « {} »", name);
    }
}
    fn visible_tracks(&self) -> Vec<Track> {
        let query = self.search.to_lowercase();
        let source: Vec<String> = if let Some(index) = self.selected_playlist {
            self.data.playlists.get(index).map(|p| p.tracks.clone()).unwrap_or_default()
        } else {
            self.data.tracks.iter().map(|t| t.path.clone()).collect()
        };
        self.data.tracks.iter()
            .filter(|t| source.contains(&t.path))
            .filter(|t| {
                query.is_empty()
                    || t.title.to_lowercase().contains(&query)
                    || t.artist.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }
}

impl eframe::App for AmourMetter {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("♥ Amour Metter Music");
                ui.separator();
                ui.label("Ta musique, tes playlists.");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{} morceaux", self.data.tracks.len()));
                });
            });
        });

        egui::SidePanel::left("sidebar").resizable(true).default_width(205.0).show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading("Bibliothèque");
            if ui.selectable_label(self.selected_playlist.is_none() && !self.liked_view, "♫ Tous les morceaux").clicked() {
                self.selected_playlist = None;
                self.liked_view = false;
                self.search.clear();
            }
            if ui.selectable_label(self.liked_view, format!("♥ Titres likés ({})", self.data.liked.len())).clicked() {
                self.selected_playlist = None;
                self.liked_view = true;
                self.search.clear();
            }
            ui.add_space(14.0);
            ui.heading("Playlists");
            for (i, playlist) in self.data.playlists.iter().enumerate() {
                if ui.selectable_label(self.selected_playlist == Some(i), format!("▸ {}", playlist.name)).clicked() {
                    self.selected_playlist = Some(i);
                    self.liked_view = false;
                    self.search.clear();
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.new_playlist_name);
                if ui.button("+").clicked() && !self.new_playlist_name.trim().is_empty() {
                    self.data.playlists.push(Playlist {
                        name: self.new_playlist_name.trim().to_string(),
                        tracks: Vec::new(),
                    });
                    self.new_playlist_name.clear();
                    save_data(&self.data);
                }
            });
            ui.add_space(12.0);
            if ui.button("＋ Importer des fichiers").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Audio", &["mp3", "wav", "flac", "ogg", "m4a", "aac"])
                    .pick_files() {
                    self.add_paths(files);
                }
            }
            if ui.button("▣ Importer un dossier").clicked() {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.add_folder(&folder);
                }
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading(if self.liked_view {
                "Titres likés"
            } else if self.selected_playlist.is_some() {
                "Ta playlist"
            } else {
                "Tous les morceaux"
            });
            ui.horizontal(|ui| {
                ui.label("⌕");
                ui.text_edit_singleline(&mut self.search);
                if ui.button("Effacer").clicked() { self.search.clear(); }
            });
            ui.add_space(8.0);

            let mut tracks = self.visible_tracks();
            if self.liked_view {
                tracks.retain(|t| self.data.liked.contains(&t.path));
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("tracks_grid").striped(true).min_col_width(35.0).show(ui, |ui| {
                    ui.strong("");
                    ui.strong("Titre");
                    ui.strong("Artiste");
                    ui.strong("Actions");
                    ui.end_row();

                    for track in tracks {
                        let is_current = self.current.as_deref() == Some(track.path.as_str());
                        if ui.small_button(if is_current { "▶" } else { "♫" }).clicked() {
                            self.play(&track.path);
                        }
                        ui.label(&track.title);
                        ui.label(&track.artist);
                        ui.horizontal(|ui| {
                            let liked = self.data.liked.contains(&track.path);
                            if ui.button(if liked { "♥" } else { "♡" }).clicked() {
                                self.toggle_like(&track.path);
                            }
                            if !self.data.playlists.is_empty() {
                                egui::ComboBox::from_id_salt(format!("playlist_{}", track.path))
                                    .selected_text("＋ Playlist")
                                    .show_ui(ui, |ui| {
                                        for i in 0..self.data.playlists.len() {
                                            let name = self.data.playlists[i].name.clone();
                                            if ui.selectable_label(false, name).clicked() {
                                                self.add_to_playlist(i, &track.path);
                                            }
                                        }
                                    });
                            }
                            if ui.small_button("Retirer").clicked() {
                                self.data.tracks.retain(|t| t.path != track.path);
                                self.data.liked.remove(&track.path);
                                for p in &mut self.data.playlists {
                                    p.tracks.retain(|x| x != &track.path);
                                }
                                save_data(&self.data);
                            }
                        });
                        ui.end_row();
                    }
                });
            });
            ui.add_space(10.0);
            ui.label(&self.status);
        });

        egui::TopBottomPanel::bottom("player").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("▶ / ⏸").clicked() {
                    if let Some(sink) = &self.sink {
                        if sink.is_paused() { sink.play(); } else { sink.pause(); }
                    }
                }
                if ui.button("■").clicked() {
                    if let Some(sink) = &self.sink { sink.stop(); }
                    self.current = None;
                }
                ui.separator();
                let title = self.current.as_ref()
                    .and_then(|p| self.data.tracks.iter().find(|t| &t.path == p))
                    .map(|t| t.title.as_str())
                    .unwrap_or("Aucun morceau en lecture");
                ui.label(title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut self.volume, 0.0..=1.0).text("Volume"));
                    if let Some(sink) = &self.sink { sink.set_volume(self.volume); }
                });
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Amour Metter Music")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([760.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Amour Metter Music",
        options,
        Box::new(|_cc| Ok(Box::new(AmourMetter::default()))),
    )
}
