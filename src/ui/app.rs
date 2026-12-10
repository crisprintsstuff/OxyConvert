//! Main desktop GUI application for OxyConvert.

use crate::converters::blender::convert_blender_zip;
use crate::converters::detect_zip_ecosystem;
use crate::converters::wasm::PluginRuntime;
use crate::converters::zbrush::{convert_zbrush_zip, convert_zbrush_zsc};
use crate::converters::{
    ConversionOptions, ConversionReport, ConversionResult, FindingKind, convert_script,
    detect_ecosystem,
};
use crate::package::bundle::AddonPackage;
use crate::package::installer::{
    InstalledAddonInfo, install_addon, list_installed_addons, oxybrush_plugins_dir, uninstall_addon,
};
use crate::package::manifest::{AddonCategory, AddonManifest, SourceEcosystem};
use crate::ui::file_dialog::InAppFileDialog;
use crate::ui::theme::{
    AccentPreset, FONT_LICENSE, ThemePreset, apply_oxy_theme, install_ui_style,
};
use crate::ui::widgets::{self, primary_button};
use egui::{Color32, Margin, RichText, Ui, vec2};
use oxy_plugin::addon::AddonInfo;
use std::fs;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    PythonCode,
    WasmCode,
    Manifest,
    Report,
    InstalledManager,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputKind {
    Text,
    Archive,
    Package,
}

type PackageCheck = Result<AddonInfo, String>;

pub struct OxyConvertApp {
    // Theme & styling
    pub theme: ThemePreset,
    pub accent: AccentPreset,

    // Source script state
    pub source_path: Option<PathBuf>,
    pub source_path_input: String,
    pub source_code: String,
    pub selected_ecosystem: SourceEcosystem,
    pub auto_detect: bool,
    input_kind: InputKind,

    // Converted result
    pub conversion: Option<ConversionResult>,
    pub extra_files: std::collections::BTreeMap<String, Vec<u8>>,
    package_icon: Option<Vec<u8>>,

    // Manifest edit state
    pub manifest_draft: AddonManifest,
    pub raw_manifest_mode: bool,
    pub raw_manifest_text: String,

    pub runtime_mode: PluginRuntime,
    package_revision: u64,
    package_check: Option<PackageCheck>,
    check_worker: Option<JoinHandle<(u64, PackageCheck)>>,
    install_worker: Option<JoinHandle<Result<PathBuf, String>>>,
    source_jump: Option<usize>,

    // UI state
    pub right_tab: RightTab,
    pub status_message: String,
    pub is_error_status: bool,
    pub show_about_dialog: bool,
    pub show_spec_dialog: bool,
    pub file_dialog: InAppFileDialog,

    // Installed addons cache
    pub installed_addons: Vec<InstalledAddonInfo>,

    // Suite API loopback server
    pub api_server: Option<crate::api::ServerHandle>,
    api_shutdown: Option<JoinHandle<()>>,
}

impl Default for OxyConvertApp {
    fn default() -> Self {
        let mut app = Self {
            theme: ThemePreset::default(),
            accent: AccentPreset::ClayOrange,
            source_path: None,
            source_path_input: String::new(),
            source_code: String::new(),
            selected_ecosystem: SourceEcosystem::default(),
            auto_detect: true,
            input_kind: InputKind::Text,
            conversion: None,
            extra_files: std::collections::BTreeMap::new(),
            package_icon: None,
            manifest_draft: AddonManifest::default(),
            raw_manifest_mode: false,
            raw_manifest_text: String::new(),
            runtime_mode: PluginRuntime::Python,
            package_revision: 0,
            package_check: None,
            check_worker: None,
            install_worker: None,
            source_jump: None,
            right_tab: RightTab::PythonCode,
            status_message: "Open a script or add-on to get started.".into(),
            is_error_status: false,
            show_about_dialog: false,
            show_spec_dialog: false,
            file_dialog: InAppFileDialog::default(),
            installed_addons: Vec::new(),
            api_server: None,
            api_shutdown: None,
        };

        app.refresh_installed();
        app
    }
}

impl OxyConvertApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_ui_style(&cc.egui_ctx);
        Self::default()
    }

    pub fn refresh_installed(&mut self) {
        if let Ok(list) = list_installed_addons() {
            self.installed_addons = list;
        }
    }

    fn set_status(&mut self, message: impl Into<String>, error: bool) {
        self.status_message = message.into();
        self.is_error_status = error;
    }

    fn invalidate_package_check(&mut self) {
        self.package_revision = self.package_revision.wrapping_add(1);
        self.package_check = None;
    }

    fn package_ready_to_install(&self) -> bool {
        matches!(self.package_check, Some(Ok(_))) && self.install_worker.is_none()
    }

    fn check_package(&mut self) {
        self.right_tab = RightTab::Report;
        if self.check_worker.is_some() {
            return;
        }
        match self.current_package() {
            Ok(package) => {
                let revision = self.package_revision;
                self.package_check = None;
                self.check_worker = Some(std::thread::spawn(move || {
                    (revision, package.validated_archive().map(|(_, info)| info))
                }));
            }
            Err(error) => self.package_check = Some(Err(error)),
        }
    }

    fn poll_package_jobs(&mut self, ctx: &egui::Context) {
        if self
            .check_worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            let (revision, result) =
                self.check_worker
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| {
                        (
                            self.package_revision,
                            Err("The package check stopped unexpectedly.".into()),
                        )
                    });
            if self.package_revision == revision {
                self.package_check = Some(result);
            }
        }
        if self
            .install_worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            let result = self
                .install_worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("The installer stopped unexpectedly.".into()));
            match result {
                Ok(path) => {
                    self.set_status(format!("Installed to {}", path.display()), false);
                    self.refresh_installed();
                    self.right_tab = RightTab::InstalledManager;
                }
                Err(error) => self.set_status(format!("Installation failed: {error}"), true),
            }
        }
        if self.check_worker.is_some() || self.install_worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn install_label(&self) -> &'static str {
        if self.install_worker.is_some() {
            "Installing…"
        } else if self.package_ready_to_install() {
            "Install to OxyBrush"
        } else {
            "Check Package…"
        }
    }

    fn can_check_or_install(&self) -> bool {
        self.conversion.is_some() && self.check_worker.is_none() && self.install_worker.is_none()
    }

    fn can_convert(&self) -> bool {
        match self.input_kind {
            InputKind::Text => !self.source_code.trim().is_empty(),
            InputKind::Archive => true,
            InputKind::Package => false,
        }
    }

    fn select_runtime_preview(&mut self) {
        self.right_tab = match self.runtime_mode {
            PluginRuntime::Python => RightTab::PythonCode,
            PluginRuntime::Wasm => RightTab::WasmCode,
        };
    }

    pub fn trigger_conversion(&mut self) {
        if self.input_kind != InputKind::Text {
            if self.input_kind == InputKind::Archive
                && let Some(path) = self.source_path.clone()
            {
                self.load_file(path);
            }
            return;
        }
        if !self.can_convert() {
            self.conversion = None;
            self.invalidate_package_check();
            self.set_status("Open a script or enter source code to convert.", false);
            return;
        }
        let ecosystem = if self.auto_detect {
            let filename = self
                .source_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str());
            let detected = detect_ecosystem(&self.source_code, filename);
            self.selected_ecosystem = detected;
            detected
        } else {
            self.selected_ecosystem
        };

        let mut options = ConversionOptions::default();
        if !self.manifest_draft.name.is_empty() && self.manifest_draft.name != "Untitled Addon" {
            options.addon_name = Some(self.manifest_draft.name.clone());
        }
        if !self.manifest_draft.author.is_empty() && self.manifest_draft.author != "Unknown" {
            options.addon_author = Some(self.manifest_draft.author.clone());
        }
        let result = convert_script(&self.source_code, ecosystem, &options);
        self.accept_conversion(result);
    }

    fn accept_conversion(&mut self, result: ConversionResult) {
        self.set_status(
            format!(
                "{} · {} mapped operations · {} warnings",
                result.manifest.name,
                result.report.translated_count(),
                result.report.warnings().count()
            ),
            false,
        );
        self.selected_ecosystem = result.source_ecosystem;
        self.manifest_draft = result.manifest.clone();
        self.raw_manifest_text = serde_json::to_string_pretty(&result.manifest).unwrap_or_default();
        self.conversion = Some(result);
        self.source_jump = None;
        self.invalidate_package_check();
    }

    fn set_text_source(&mut self, path: Option<PathBuf>, source: String, name: Option<String>) {
        self.source_path_input = path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.source_path = path;
        self.source_code = source;
        self.runtime_mode = PluginRuntime::Python;
        self.input_kind = InputKind::Text;
        self.extra_files.clear();
        self.package_icon = None;
        self.raw_manifest_mode = false;
        self.raw_manifest_text.clear();
        self.manifest_draft = AddonManifest::default();
        if let Some(name) = name {
            self.manifest_draft.name = name;
        }
        self.select_runtime_preview();
        self.trigger_conversion();
    }

    fn load_example(&mut self, source: String, name: &str) {
        self.auto_detect = true;
        self.set_text_source(None, source, Some(name.into()));
    }

    fn accept_archive(
        &mut self,
        path: PathBuf,
        mut result: ConversionResult,
        extra_files: std::collections::BTreeMap<String, Vec<u8>>,
    ) {
        self.source_path = Some(path);
        self.input_kind = InputKind::Archive;
        self.source_code = result
            .source_text
            .take()
            .unwrap_or_else(|| result.python_code.clone());
        self.extra_files = extra_files;
        self.package_icon = None;
        self.raw_manifest_mode = false;
        self.accept_conversion(result);
        self.select_runtime_preview();
    }

    fn accept_package(&mut self, path: PathBuf, package: AddonPackage) {
        self.runtime_mode = package.runtime();
        let result = ConversionResult {
            source_ecosystem: package.manifest.source_ecosystem,
            manifest: package.manifest,
            python_code: package.main_script,
            wat_code: package.wat_script,
            source_text: None,
            report: ConversionReport::default(),
        };
        self.accept_archive(path, result, package.extra_files);
        self.input_kind = InputKind::Package;
        self.package_icon = package.icon_png;
        self.set_status(format!("Opened {}", self.manifest_draft.name), false);
    }

    /// Load a supported package, archive, or source script.
    pub fn load_file(&mut self, path: PathBuf) {
        self.load_source_file(path.clone());
        if !self.is_error_status && self.source_path.as_ref() == Some(&path) {
            remember_recent(&path);
        }
    }

    fn load_source_file(&mut self, path: PathBuf) {
        self.source_path_input = path.to_string_lossy().into_owned();
        if !path.exists() {
            self.set_status(format!("File does not exist: {}", path.display()), true);
            return;
        }

        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let options = ConversionOptions::default();
        if ext == "oxyaddon" || (path.is_dir() && path.join("manifest.json").is_file()) {
            match AddonPackage::open(&path) {
                Ok(package) => self.accept_package(path, package),
                Err(error) => self.set_status(format!("Could not open package: {error}"), true),
            }
        } else if ext == "zip" {
            let ecosystem = detect_zip_ecosystem(&path);
            let result = match ecosystem {
                SourceEcosystem::Blender => {
                    convert_blender_zip(&path, &options).map(|result| (result, Default::default()))
                }
                SourceEcosystem::Zbrush => convert_zbrush_zip(&path, &options),
                _ => {
                    if let Ok(package) = AddonPackage::open(&path) {
                        self.accept_package(path, package);
                        return;
                    }
                    convert_zbrush_zip(&path, &options)
                }
            };
            match result {
                Ok((result, assets)) => {
                    self.runtime_mode = PluginRuntime::Python;
                    self.accept_archive(path, result, assets);
                }
                Err(error) => self.set_status(format!("Could not convert archive: {error}"), true),
            }
        } else {
            match fs::read(&path) {
                Ok(bytes) if ext == "zsc" => {
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("plugin.zsc");
                    let result = convert_zbrush_zsc(&bytes, name, &options);
                    self.runtime_mode = PluginRuntime::Python;
                    self.accept_archive(path, result, Default::default());
                }
                Ok(bytes) => {
                    let name = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .map(format_clean_name);
                    self.set_text_source(
                        Some(path),
                        String::from_utf8_lossy(&bytes).into_owned(),
                        name,
                    );
                }
                Err(error) => self.set_status(format!("Could not read source: {error}"), true),
            }
        }
    }

    fn current_package(&self) -> Result<AddonPackage, String> {
        let result = self
            .conversion
            .as_ref()
            .ok_or("Convert a source before exporting.")?;
        let manifest = if self.raw_manifest_mode {
            serde_json::from_str::<AddonManifest>(&self.raw_manifest_text)
                .map_err(|error| format!("Manifest JSON error: {error}"))?
        } else {
            self.manifest_draft.clone()
        };
        let mut package = AddonPackage::new(manifest, &result.python_code);
        package.wat_script = result.wat_code.clone();
        package.icon_png = self.package_icon.clone();
        package.extra_files = self.extra_files.clone();
        Ok(package)
    }

    pub fn save_oxyaddon(&mut self, target_path: PathBuf) {
        if let Ok(target) = target_path.canonicalize()
            && self
                .source_path
                .as_ref()
                .and_then(|source| source.canonicalize().ok())
                == Some(target)
        {
            self.set_status("Choose a different filename to preserve the source.", true);
            return;
        }
        let result = self.current_package().and_then(|package| {
            package
                .save_to_archive(&target_path)
                .map_err(|error| error.to_string())
        });
        match result {
            Ok(()) => {
                remember_recent(&target_path);
                self.set_status(format!("Saved {}", target_path.display()), false);
            }
            Err(error) => self.set_status(format!("Could not save package: {error}"), true),
        }
    }

    pub fn install_to_oxybrush(&mut self) {
        if !self.package_ready_to_install() {
            self.check_package();
            return;
        }
        match self.current_package() {
            Ok(package) => {
                self.set_status("Installing to OxyBrush…", false);
                self.install_worker = Some(std::thread::spawn(move || {
                    install_addon(&package, false, true).map_err(|error| error.to_string())
                }));
            }
            Err(error) => self.set_status(format!("Installation failed: {error}"), true),
        }
    }

    fn start_local_api(&mut self) {
        match crate::api::start_server(8990, None, true)
            .or_else(|_| crate::api::start_server(0, None, true))
        {
            Ok(server) => {
                self.set_status(format!("Local API started at {}", server.endpoint), false);
                self.api_server = Some(server);
            }
            Err(error) => self.set_status(format!("Could not start local API: {error}"), true),
        }
    }

    fn stop_local_api(&mut self) {
        if let Some(server) = self.api_server.take() {
            self.api_shutdown = Some(std::thread::spawn(move || drop(server)));
            self.set_status("Stopping local API…", false);
        }
    }

    fn render_workspace_bar(&mut self, ui: &mut Ui) {
        let warnings = self
            .conversion
            .as_ref()
            .map_or(0, |result| result.report.warnings().count());
        let report = if warnings == 0 {
            "Report".into()
        } else {
            format!("Report ({warnings})")
        };
        let tabs = [
            (RightTab::PythonCode, "Python"),
            (RightTab::WasmCode, "WebAssembly"),
            (RightTab::Manifest, "Manifest"),
            (RightTab::Report, report.as_str()),
            (RightTab::InstalledManager, "Installed"),
        ];
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (tab, label) in tabs.into_iter().rev() {
                if widgets::workspace_tab(ui, label, self.right_tab == tab).clicked() {
                    self.right_tab = tab;
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let current_source = self
                    .source_path
                    .as_deref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy());
                let label = current_source
                    .as_deref()
                    .unwrap_or(if self.source_code.is_empty() {
                        "No source"
                    } else {
                        "Untitled"
                    });
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(11, 5))
                    .show(ui, |ui| ui.add(egui::Label::new(label).truncate()))
                    .inner
                    .on_hover_text(label);
            });
        });
    }

    fn render_source_header(&mut self, ui: &mut Ui) {
        let row_size = vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            row_size,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if ui
                    .add_enabled(
                        self.source_path.is_some() || !self.source_code.is_empty(),
                        egui::Button::new("Clear").frame(false),
                    )
                    .clicked()
                {
                    self.set_text_source(None, String::new(), None);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.heading("Source");
                    if self.conversion.is_some() {
                        let ecosystem = self.selected_ecosystem.display_name();
                        ui.add(egui::Label::new(RichText::new(ecosystem).weak()).truncate())
                            .on_hover_text(ecosystem);
                    }
                });
            },
        );
        ui.horizontal(|ui| {
            let path_edit = ui.add(
                egui::TextEdit::singleline(&mut self.source_path_input)
                    .desired_width((ui.available_width() - 60.0).max(64.0))
                    .hint_text("Enter a path or drop a file"),
            );
            if (path_edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                || ui.add(egui::Button::new("Load").frame(false)).clicked()
            {
                let path = self.source_path_input.trim();
                if !path.is_empty() {
                    self.load_file(PathBuf::from(path));
                }
            }
        });
    }
}

impl Drop for OxyConvertApp {
    fn drop(&mut self) {
        if let Some(install) = self.install_worker.take() {
            let _ = install.join();
        }
        if let Some(shutdown) = self.api_shutdown.take() {
            let _ = shutdown.join();
        }
    }
}

impl eframe::App for OxyConvertApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_package_jobs(&ctx);
        apply_oxy_theme(&ctx, self.theme, self.accent);
        ui.painter()
            .rect_filled(ui.max_rect(), 0, ui.visuals().panel_fill);
        if let Some(shutdown) = &self.api_shutdown {
            if shutdown.is_finished() {
                self.api_shutdown = None;
                self.set_status("Local API stopped", false);
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }

        // Handle Drag & Drop files directly onto the window
        ctx.input(|i| {
            for dropped in &i.raw.dropped_files {
                let path = dropped.path();
                if !path.as_os_str().is_empty() && path.exists() {
                    self.load_file(path.to_path_buf());
                } else if let Ok(bytes) = dropped.bytes() {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    self.set_text_source(None, text, None);
                }
            }
        });

        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open…").clicked() {
                        self.file_dialog = InAppFileDialog::open_file();
                        ui.close();
                    }

                    let recent = crate::recent::load();
                    ui.add_enabled_ui(!recent.is_empty(), |ui| {
                        ui.menu_button("Open Recent", |ui| {
                            for path in recent {
                                let name = path
                                    .file_name()
                                    .unwrap_or(path.as_os_str())
                                    .to_string_lossy();
                                if ui
                                    .button(name)
                                    .on_hover_text(path.display().to_string())
                                    .clicked()
                                {
                                    self.load_file(path);
                                    ui.close();
                                }
                            }
                        });
                    });

                    if ui.button("System File Browser…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                "All Plugins & Scripts",
                                &["txt", "zsc", "py", "js", "json", "oxyaddon", "zip"],
                            )
                            .pick_file()
                    {
                        self.load_file(path);
                        ui.close();
                    }

                    ui.menu_button("Load Example", |ui| {
                        if ui.button("ZBrush script").clicked() {
                            self.load_example(sample_zbrush_script(), "Sculpt and Decimate");
                            ui.close();
                        }
                        if ui.button("Blender add-on").clicked() {
                            self.load_example(sample_blender_script(), "Quick Sculpt Remesh");
                            ui.close();
                        }
                        if ui.button("Nomad script").clicked() {
                            self.load_example(sample_nomad_script(), "Nomad Organic Sculpt Pass");
                            ui.close();
                        }
                        if ui.button("Nomad preset").clicked() {
                            self.load_example(sample_nomad_json(), "Heavy Clay Tool");
                            ui.close();
                        }
                    });

                    ui.separator();
                    if ui
                        .add_enabled(
                            self.conversion.is_some(),
                            egui::Button::new("Save Package As…"),
                        )
                        .clicked()
                    {
                        let stem = self.manifest_draft.safe_stem();
                        self.file_dialog = InAppFileDialog::save_file(&format!("{stem}.oxyaddon"));
                        ui.close();
                    }

                    if ui
                        .add_enabled(
                            self.can_check_or_install(),
                            egui::Button::new(self.install_label()),
                        )
                        .clicked()
                    {
                        self.install_to_oxybrush();
                        ui.close();
                    }

                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("Convert", |ui| {
                    if ui
                        .add_enabled(self.can_convert(), egui::Button::new("Convert Now"))
                        .clicked()
                    {
                        self.trigger_conversion();
                        ui.close();
                    }
                    ui.add_enabled_ui(self.input_kind == InputKind::Text, |ui| {
                        if ui
                            .checkbox(&mut self.auto_detect, "Auto-detect ecosystem")
                            .changed()
                        {
                            self.trigger_conversion();
                        }
                        ui.separator();
                        for eco in SourceEcosystem::ALL {
                            if ui
                                .selectable_value(
                                    &mut self.selected_ecosystem,
                                    eco,
                                    eco.display_name(),
                                )
                                .clicked()
                            {
                                self.auto_detect = false;
                                self.trigger_conversion();
                                ui.close();
                            }
                        }
                    });
                });

                ui.menu_button("Appearance", |ui| {
                    ui.label(RichText::new("Theme Preset").strong());
                    for t in ThemePreset::ALL {
                        ui.selectable_value(&mut self.theme, t, t.display_name());
                    }
                    ui.separator();
                    ui.label(RichText::new("Accent Color").strong());
                    for a in AccentPreset::ALL {
                        ui.selectable_value(&mut self.accent, a, a.display_name());
                    }
                });

                ui.menu_button("Plugins", |ui| {
                    if ui.button("Refresh Installed List").clicked() {
                        self.refresh_installed();
                        self.right_tab = RightTab::InstalledManager;
                        ui.close();
                    }
                    if let Some(dir) = oxybrush_plugins_dir()
                        && ui.button("Open OxyBrush Plugins Folder…").clicked()
                    {
                        let _ = rfd::FileDialog::new().set_directory(&dir).pick_folder();
                        ui.close();
                    }
                });

                ui.menu_button("Suite", |ui| {
                    if let Some(server) = &self.api_server {
                        ui.monospace(&server.endpoint);
                        if ui.button("Copy API URL").clicked() {
                            ui.ctx().copy_text(server.endpoint.clone());
                            self.set_status("Copied API URL", false);
                            ui.close();
                        }
                        if ui.button("Stop Local API").clicked() {
                            self.stop_local_api();
                            ui.close();
                        }
                    } else if self.api_shutdown.is_some() {
                        ui.label("Stopping local API…");
                    } else if ui
                        .button("Start Local API")
                        .on_hover_text("Allow authenticated connections from apps on this computer")
                        .clicked()
                    {
                        self.start_local_api();
                        ui.close();
                    }
                });

                ui.menu_button("Help", |ui| {
                    if ui.button(".oxyaddon Specification…").clicked() {
                        self.show_spec_dialog = true;
                        ui.close();
                    }
                    if ui.button("About OxyConvert…").clicked() {
                        self.show_about_dialog = true;
                        ui.close();
                    }
                });
            });
        });

        egui::Panel::bottom("status_bar")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(14, 4)))
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (api_state, api_hint) = if let Some(server) = &self.api_server {
                        ("Local API on", server.endpoint.as_str())
                    } else if self.api_shutdown.is_some() {
                        (
                            "Local API stopping…",
                            "The service is finishing its current request.",
                        )
                    } else {
                        ("Local API off", "Open Suite to start a local session.")
                    };
                    let status = ui.label(RichText::new(api_state).weak());
                    let dot = if self.api_server.is_some() {
                        Color32::from_rgb(117, 191, 149)
                    } else if self.api_shutdown.is_some() {
                        self.accent.color()
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.painter().circle_filled(
                        status.rect.left_center() - vec2(5.0, 0.0),
                        2.5,
                        dot,
                    );
                    status.on_hover_text(api_hint);
                    ui.add_space(8.0);

                    let status_color = if self.is_error_status {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.status_message).color(status_color),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&self.status_message);
                    });
                });
            });

        egui::Panel::top("workspaces")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(Margin::symmetric(14, 5)),
            )
            .show(ui, |ui| self.render_workspace_bar(ui));

        egui::Panel::top("toolbar")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                    .corner_radius(11)
                    .outer_margin(Margin::symmetric(14, 4))
                    .inner_margin(Margin::symmetric(9, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(egui::Button::new("Open…").frame(false)).clicked() {
                        self.file_dialog = InAppFileDialog::open_file();
                    }

                    let convert = ui.add_enabled_ui(self.can_convert(), |ui| {
                        primary_button(ui, "Convert", self.accent.color())
                    });
                    if convert.inner.clicked() {
                        self.trigger_conversion();
                    }

                    if ui
                        .add_enabled(
                            self.conversion.is_some(),
                            egui::Button::new("Save Package…").frame(false),
                        )
                        .clicked()
                    {
                        let stem = self.manifest_draft.safe_stem();
                        self.file_dialog = InAppFileDialog::save_file(&format!("{stem}.oxyaddon"));
                    }

                    if ui
                        .add_enabled(
                            self.can_check_or_install(),
                            egui::Button::new(self.install_label()).frame(false),
                        )
                        .clicked()
                    {
                        self.install_to_oxybrush();
                    }

                    ui.separator();
                    ui.label(match (self.conversion.is_some(), self.runtime_mode) {
                        (false, _) => "Runtime",
                        (true, PluginRuntime::Python) => "Runtime  Python",
                        (true, PluginRuntime::Wasm) => "Runtime  WebAssembly",
                    });

                    ui.separator();
                    if self.input_kind == InputKind::Text
                        && ui.checkbox(&mut self.auto_detect, "Auto-detect").changed()
                    {
                        self.trigger_conversion();
                    }
                });
            });

        let width = ui.available_width();
        let source_pane = widgets::workbench_pane(ui).outer_margin(Margin {
            left: 14,
            right: 6,
            top: 4,
            bottom: 9,
        });
        let output_pane = widgets::workbench_pane(ui).outer_margin(Margin {
            left: 6,
            right: 14,
            top: 4,
            bottom: 9,
        });
        let source = egui::Panel::left("source_panel")
            .default_size(width * 0.5)
            .min_size(280.0)
            .max_size((width - 340.0).max(280.0))
            .show_separator_line(false)
            .frame(source_pane)
            .show(ui, |ui| {
                self.render_source_header(ui);

                let editable = self.input_kind == InputKind::Text;
                if !editable {
                    ui.label(RichText::new("Imported contents · read only").weak());
                }
                ui.add_space(3.0);
                if widgets::code_pane(
                    ui,
                    "source_scroll",
                    &mut self.source_code,
                    editable,
                    "Paste a script or open a supported file",
                    self.source_jump.take(),
                )
                .changed()
                {
                    self.trigger_conversion();
                }
            });
        let divider = source.response.rect.right_center();
        for offset in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(
                divider + vec2(0.0, offset),
                1.2,
                ui.visuals().weak_text_color(),
            );
        }

        egui::CentralPanel::default()
            .frame(output_pane)
            .show(ui, |ui| match self.right_tab {
                RightTab::PythonCode => self.render_python_code_view(ui),
                RightTab::WasmCode => self.render_wasm_code_view(ui),
                RightTab::Manifest => self.render_manifest_view(ui),
                RightTab::Report => self.render_report_view(ui),
                RightTab::InstalledManager => self.render_installed_manager(ui),
            });

        // In-App File Browser Dialog Modal
        if let Some(picked) = self.file_dialog.show(&ctx) {
            if self.file_dialog.is_save_mode {
                self.save_oxyaddon(picked);
            } else {
                self.load_file(picked);
            }
        }

        // About Dialog
        let mut show_about = self.show_about_dialog;
        if show_about {
            let mut close_about = false;
            egui::Window::new("About OxyConvert")
                .collapsible(false)
                .resizable(false)
                .open(&mut show_about)
                .show(&ctx, |ui| {
                    ui.heading("OxyConvert");
                    ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
                    ui.label("Convert scripts into Python and WebAssembly add-ons for OxyBrush.");
                    ui.collapsing("Inter font license", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(180.0)
                            .show(ui, |ui| ui.add(egui::Label::new(FONT_LICENSE).wrap()));
                    });
                    ui.add_space(8.0);
                    if ui.button("Close").clicked() {
                        close_about = true;
                    }
                });
            self.show_about_dialog = show_about && !close_about;
        }

        // Specification Dialog
        let mut show_spec = self.show_spec_dialog;
        if show_spec {
            egui::Window::new(".oxyaddon Specification")
                .default_size(vec2(520.0, 400.0))
                .open(&mut show_spec)
                .show(&ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.heading(".oxyaddon Package Format");
                        ui.label("A .oxyaddon file is a standard ZIP archive containing:");
                        ui.monospace("├── manifest.json   (Metadata, ID, Author, Category)");
                        ui.monospace("├── main.py         (Pure-Python entrypoint using 'oxybrush')");
                        ui.monospace("├── icon.png        (Optional 64x64 or 128x128 icon)");
                        ui.monospace("└── lib/            (Optional additional modules/resources)");
                        ui.add_space(8.0);
                        ui.label("OxyBrush detects .oxyaddon files and extracted folders in:");
                        ui.label("• Windows: %APPDATA%\\oxybrush\\plugins\\ or %LOCALAPPDATA%\\OxyBrush\\plugins\\");
                        ui.label("• Linux: ~/.local/share/oxybrush/plugins/");
                        ui.label("• macOS: ~/Library/Application Support/oxybrush/plugins/");
                    });
                });
            self.show_spec_dialog = show_spec;
        }
    }
}

impl OxyConvertApp {
    fn render_python_code_view(&mut self, ui: &mut Ui) {
        if let Some(res) = &mut self.conversion {
            ui.horizontal(|ui| {
                ui.heading("Python output");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new("Copy code").frame(false))
                        .clicked()
                    {
                        ui.ctx().copy_text(res.python_code.clone());
                        self.status_message = "Copied Python code to clipboard!".into();
                    }
                });
            });

            ui.add_space(3.0);
            let changed =
                widgets::code_pane(ui, "py_scroll", &mut res.python_code, true, "", None).changed();
            if changed {
                self.invalidate_package_check();
            }
        } else {
            ui.heading("Convert a script or add-on");
            ui.label("Open a file, drop it into the window, or paste a script into Source.");
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Open…", self.accent.color()).clicked() {
                    self.file_dialog = InAppFileDialog::open_file();
                }
                if ui.button("Try an example").clicked() {
                    self.load_example(sample_zbrush_script(), "Sculpt and Decimate");
                }
            });
        }
    }

    fn render_wasm_code_view(&mut self, ui: &mut Ui) {
        if let Some(res) = &mut self.conversion {
            if let Some(wat) = &mut res.wat_code {
                ui.horizontal(|ui| {
                    ui.heading("WebAssembly text");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new("Copy WAT").frame(false)).clicked() {
                            ui.ctx().copy_text(wat.clone());
                            self.status_message = "Copied WebAssembly text to clipboard!".into();
                        }
                    });
                });
                ui.add_space(3.0);
                if widgets::code_pane(ui, "wasm_scroll", wat, true, "", None).changed() {
                    self.invalidate_package_check();
                }
            } else if self.runtime_mode == PluginRuntime::Wasm {
                ui.label("This package contains a compiled WebAssembly module.");
            } else {
                ui.label("This source converts to Python. Open an authored WebAssembly add-on to inspect its module.");
            }
        } else {
            ui.label("No conversion generated yet.");
        }
    }

    fn render_manifest_view(&mut self, ui: &mut Ui) {
        let mut edited = false;
        ui.horizontal(|ui| {
            ui.heading("Add-on manifest");
            edited |= ui
                .checkbox(&mut self.raw_manifest_mode, "Raw JSON")
                .changed();
        });

        ui.add_space(4.0);

        if self.raw_manifest_mode {
            edited |= widgets::code_pane(
                ui,
                "manifest_json_scroll",
                &mut self.raw_manifest_text,
                true,
                "",
                None,
            )
            .changed();
        } else {
            egui::ScrollArea::vertical()
                .id_salt("manifest_form_scroll")
                .show(ui, |ui| {
                    ui.spacing_mut().text_edit_width = (ui.available_width() - 155.0).max(110.0);
                    egui::Grid::new("manifest_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Addon ID:");
                            edited |= ui
                                .text_edit_singleline(&mut self.manifest_draft.id)
                                .changed();
                            ui.end_row();

                            ui.label("Display Name:");
                            edited |= ui
                                .text_edit_singleline(&mut self.manifest_draft.name)
                                .changed();
                            ui.end_row();

                            ui.label("Version:");
                            edited |= ui
                                .text_edit_singleline(&mut self.manifest_draft.version)
                                .changed();
                            ui.end_row();

                            ui.label("Author:");
                            edited |= ui
                                .text_edit_singleline(&mut self.manifest_draft.author)
                                .changed();
                            ui.end_row();

                            ui.label("Category:");
                            let field_width = ui.spacing().text_edit_width;
                            let category = self.manifest_draft.category.display_name();
                            ui.allocate_ui(vec2(field_width, ui.spacing().interact_size.y), |ui| {
                                egui::ComboBox::from_id_salt("cat_combo")
                                    .width(field_width)
                                    .truncate()
                                    .selected_text(category)
                                    .show_ui(ui, |ui| {
                                        for c in AddonCategory::ALL {
                                            edited |= ui
                                                .selectable_value(
                                                    &mut self.manifest_draft.category,
                                                    c,
                                                    c.display_name(),
                                                )
                                                .changed();
                                        }
                                    })
                                    .response
                                    .on_hover_text(category);
                            });
                            ui.end_row();

                            ui.label("Description:");
                            edited |= ui
                                .text_edit_multiline(&mut self.manifest_draft.description)
                                .changed();
                            ui.end_row();

                            ui.label("Min OxyBrush Version:");
                            edited |= ui
                                .text_edit_singleline(&mut self.manifest_draft.min_oxybrush_version)
                                .changed();
                            ui.end_row();

                            ui.label("UI Menu Placement:");
                            edited |= ui
                                .text_edit_singleline(&mut self.manifest_draft.ui.menu)
                                .changed();
                            ui.end_row();
                        });
                });
        }
        if edited {
            self.invalidate_package_check();
        }
    }

    fn render_report_view(&mut self, ui: &mut Ui) {
        if self.conversion.is_none() {
            ui.label("Open or convert a file to check its package.");
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Conversion report");
            if self.input_kind == InputKind::Package {
                ui.label(format!("Packaged runtime  {}", self.runtime_mode.display_name()));
            } else {
                ui.label("Recommended runtime  Python");
                ui.label("Supported operations are translated to Python. WebAssembly requires an authored module.");
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let checking = self.check_worker.is_some();
                let label = if checking { "Checking…" } else { "Validate package" };
                if ui.add_enabled(!checking, egui::Button::new(label)).clicked() {
                    self.check_package();
                }
                match &self.package_check {
                    Some(Ok(_)) => {
                        ui.label("OxyBrush loader check passed");
                    }
                    Some(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                    None => {}
                }
            });
            if let Some(Ok(info)) = &self.package_check
                && info.kind == oxy_plugin::addon::AddonKind::Python
            {
                ui.label("The Python entry script is present. Test its behavior in OxyBrush.");
            }

            let Some(result) = &self.conversion else { return };
            ui.add_space(8.0);
            ui.label(format!(
                "{} translated · {} need review",
                result.report.translated_count(),
                result.report.warnings().count(),
            ));
            for finding in result.report.findings() {
                ui.horizontal_wrapped(|ui| {
                    let (label, color) = match finding.kind {
                        FindingKind::Translated => ("Translated", ui.visuals().weak_text_color()),
                        FindingKind::Skipped => ("Skipped", ui.visuals().warn_fg_color),
                        FindingKind::Review => ("Review", ui.visuals().warn_fg_color),
                    };
                    ui.colored_label(color, label);
                    if let Some(line) = finding.line
                        && ui.link(format!("Line {line}")).clicked()
                    {
                        self.source_jump = Some(line);
                        ui.ctx().request_repaint();
                    }
                    ui.label(&finding.message);
                });
            }
        });
    }

    fn render_installed_manager(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Installed add-ons");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new("Refresh").frame(false)).clicked() {
                    self.refresh_installed();
                }
                if let Some(dir) = oxybrush_plugins_dir()
                    && ui
                        .add(egui::Button::new("Open folder").frame(false))
                        .clicked()
                {
                    let _ = std::fs::create_dir_all(&dir);
                    #[cfg(target_os = "windows")]
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                    #[cfg(target_os = "macos")]
                    let _ = std::process::Command::new("open").arg(&dir).spawn();
                    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                }
            });
        });

        ui.add_space(6.0);

        if self.installed_addons.is_empty() {
            ui.label("No addons found in OxyBrush plugins folder.");
        } else {
            let mut remove_path = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for addon in &self.installed_addons {
                    egui::Frame::new()
                        .fill(ui.style().visuals.faint_bg_color)
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let badge = if addon.is_archive {
                                    ".oxyaddon"
                                } else if addon.is_directory {
                                    "folder"
                                } else {
                                    ".py script"
                                };
                                widgets::badge_chip(
                                    ui,
                                    badge,
                                    Color32::from_gray(30),
                                    self.accent.color(),
                                );
                                ui.label(RichText::new(&addon.name).strong());

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("🗑 Uninstall").clicked() {
                                            remove_path = Some(addon.path.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(3.0);
                }
            });

            if let Some(path) = remove_path
                && let Ok(()) = uninstall_addon(&path)
            {
                self.status_message = format!("Removed {}", path.display());
                self.refresh_installed();
            }
        }
    }
}

fn sample_zbrush_script() -> String {
    r#"// Name: Auto Dynamesh & Decimate Tool
// Author: DigitalSculptor
// Description: Prepares high-poly sculpts with instant remesh and decimation
[IButton, "Zplugin:OxyTools:AutoClean", "Remesh and decimate active subtool",
    [ISet, "Draw:Draw Size", 45]
    [ISet, "Draw:Z Intensity", 75]
    [IPress, "Brush:Clay"]
    [IPress, "Transform:Activate Symmetry"]
    [IPress, "Tool:Geometry:Divide"]
    [IPress, "Tool:Geometry:Dynamesh"]
    [IPress, "Tool:Geometry:Decimation Master:Decimate Current"]
    [Note, "Auto clean pass finished!"]
]
"#
    .to_string()
}

fn sample_blender_script() -> String {
    r#"bl_info = {
    "name": "Quick Sculpt Remesher",
    "author": "BlendArtist",
    "version": (1, 2, 0),
    "description": "Blender sculpt operator for automated voxel remesh",
    "category": "Sculpt",
}

import bpy

class SCULPT_OT_quick_remesh(bpy.types.Operator):
    bl_idname = "sculpt.quick_remesh"
    bl_label = "Quick Sculpt Remesh"

    def execute(self, context):
        context.object.data.remesh_voxel_size = 0.035
        bpy.ops.object.voxel_remesh()
        bpy.ops.object.subdivision_set(level=1)
        return {'FINISHED'}
"#
    .to_string()
}

fn sample_nomad_script() -> String {
    r#"// Name: Nomad Organic Sculpt Pass
// Author: MobileArtist
// Description: Configures clay brush, runs organic remesh and decimation
nomad.setBrush('clay');
nomad.symmetry = true;
nomad.topology.remesh(0.03);
nomad.decimate(30);
console.log("Nomad organic pass executed");
"#
    .to_string()
}

fn sample_nomad_json() -> String {
    r#"{
    "name": "Heavy Clay Tool",
    "author": "NomadPro",
    "description": "Custom clay brush preset with 40px radius and 0.85 strength",
    "tool": "clay",
    "radius": 40.0,
    "intensity": 0.85,
    "clay_build_up": true
}
"#
    .to_string()
}

fn format_clean_name(stem: &str) -> String {
    let mut words = Vec::new();
    for part in stem.split(['_', '-', '.']) {
        if part.is_empty() {
            continue;
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            let cap = first.to_uppercase().collect::<String>() + chars.as_str();
            words.push(cap);
        }
    }
    if words.is_empty() {
        "Custom Addon".into()
    } else {
        words.join(" ")
    }
}

fn remember_recent(path: &std::path::Path) {
    if let Err(error) = crate::recent::remember(path) {
        log::warn!("Could not save recent files: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_opens_without_an_api_session() {
        let app = OxyConvertApp::default();
        assert!(app.api_server.is_none());
        assert!(app.api_shutdown.is_none());
        assert!(!app.can_convert());
        assert!(app.current_package().is_err());
    }

    #[test]
    fn replacing_and_clearing_source_resets_previous_package_state() {
        let mut app = OxyConvertApp::default();
        app.extra_files
            .insert("assets/old.txt".into(), vec![1, 2, 3]);
        app.manifest_draft.author = "Previous author".into();
        app.raw_manifest_mode = true;

        app.load_example(sample_blender_script(), "New add-on");
        let package = app.current_package().expect("new package");
        assert!(package.extra_files.is_empty());
        assert_ne!(package.manifest.author, "Previous author");
        assert_eq!(package.manifest.name, "New add-on");
        assert!(!app.raw_manifest_mode);

        app.set_text_source(None, String::new(), None);
        assert!(!app.can_convert());
        assert!(app.current_package().is_err());
        assert!(app.source_path_input.is_empty());
    }

    #[test]
    fn mixed_source_reports_what_will_run_and_checks_the_python_package() {
        let mut app = OxyConvertApp::default();
        app.load_example(
            r#"[IPress, "Tool:Geometry:Divide"]
[IPress, "Tool:Unknown:Example"]"#
                .to_owned(),
            "Mixed conversion",
        );

        let result = app.conversion.as_ref().unwrap();
        let findings = result.report.findings();
        assert_eq!(app.runtime_mode, PluginRuntime::Python);
        assert_eq!(findings.len(), 2);
        assert_eq!(
            (findings[0].line, findings[0].kind),
            (Some(1), FindingKind::Translated)
        );
        assert_eq!(
            (findings[1].line, findings[1].kind),
            (Some(2), FindingKind::Skipped)
        );
        assert!(result.python_code.contains("app.subdivide(smooth=True)"));
        assert!(result.wat_code.is_none());

        assert!(!app.package_ready_to_install());
        app.check_package();
        while !app.check_worker.as_ref().unwrap().is_finished() {
            std::thread::yield_now();
        }
        app.poll_package_jobs(&egui::Context::default());
        assert!(app.package_ready_to_install());
        app.invalidate_package_check();
        assert!(!app.package_ready_to_install());
    }

    #[test]
    fn loader_reports_invalid_authored_webassembly() {
        let mut package = AddonPackage::new(AddonManifest::default(), "");
        package.wat_script = Some("(module)".into());
        assert!(
            package
                .validated_archive()
                .unwrap_err()
                .contains("must export")
        );
    }

    #[test]
    fn opens_native_webassembly_with_no_python_entry() {
        let mut app = OxyConvertApp::default();
        let wat = br#"(module (memory (export "memory") 1) (func (export "run") (param i32)))"#;
        let bytes = oxy_plugin::addon::write_archive(&[
            (
                "plugin.json".into(),
                br#"{"name":"Native demo","kind":"wasm","api":1}"#.to_vec(),
            ),
            ("plugin.wat".into(), wat.to_vec()),
        ]);
        let package = AddonPackage::from_reader(std::io::Cursor::new(bytes)).unwrap();
        app.accept_package(PathBuf::from("native.oxyaddon"), package);
        assert_eq!(app.runtime_mode, PluginRuntime::Wasm);
        let (bytes, info) = app.current_package().unwrap().validated_archive().unwrap();
        assert_eq!(info.kind, oxy_plugin::addon::AddonKind::Wasm);
        let files = oxy_plugin::addon::read_archive(&bytes).unwrap();
        assert!(!files.iter().any(|(name, _)| name == "main.py"));
    }

    #[test]
    fn imported_wasm_package_preserves_its_runtime_and_companion_files() {
        let mut app = OxyConvertApp::default();
        app.load_example(sample_zbrush_script(), "Sculpt and Decimate");
        let mut package = app.current_package().unwrap();
        let wat =
            r#"(module (memory (export "memory") 1) (func (export "run") (param i32)))"#.to_owned();
        package.wat_script = Some(wat.clone());
        package.icon_png = Some(vec![1, 2, 3]);
        package
            .extra_files
            .insert("assets/sample.txt".into(), vec![4, 5, 6]);
        package.extra_files.insert(
            "plugin.json".into(),
            br#"{"api":1,"commands":[{"id":"sample","label":"Sample command"}]}"#.to_vec(),
        );
        let package = AddonPackage::from_reader(std::io::Cursor::new(package.to_bytes().unwrap()))
            .expect("open original package");

        app.accept_package(PathBuf::from("example.oxyaddon"), package);
        assert_eq!(app.runtime_mode, PluginRuntime::Wasm);
        assert_eq!(app.right_tab, RightTab::WasmCode);
        assert!(!app.can_convert());

        app.manifest_draft.name = "Renamed add-on".into();
        let output = app.current_package().expect("repack imported add-on");
        assert_eq!(
            output.validated_archive().unwrap().1.kind,
            oxy_plugin::addon::AddonKind::Wasm
        );
        let output = AddonPackage::from_reader(std::io::Cursor::new(output.to_bytes().unwrap()))
            .expect("reopen repacked add-on");
        assert_eq!(output.wat_script.as_deref(), Some(wat.as_str()));
        assert_eq!(output.icon_png, Some(vec![1, 2, 3]));
        assert_eq!(output.extra_files["assets/sample.txt"], vec![4, 5, 6]);
        let native: serde_json::Value =
            serde_json::from_slice(&output.extra_files["plugin.json"]).unwrap();
        assert_eq!(native["commands"][0]["id"], "sample");
        assert_eq!(native["name"], "Renamed add-on");
    }
}
