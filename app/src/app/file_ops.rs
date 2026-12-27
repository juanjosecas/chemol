//! Opening, saving and the prompts around them.

use super::*;

impl MolSketchApp {
    pub(super) fn handle_close_request(&mut self, ctx: &Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.screenshot_path.is_some() || self.allow_close {
            return;
        }
        if self.dirty || self.confirm_on_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending_confirm = Some(PendingAction::ExitApp);
        }
    }

    pub(super) fn open_save_as_dialog(&mut self, format: SaveLoadFormat) {
        self.file_dialog_format = format;
        self.file_dialog_error = None;
        let base_dir = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|d| d.exists())
            .map(|d| d.to_path_buf())
            .unwrap_or_else(|| self.file_browser_dir.clone());
        self.file_browser_dir = base_dir.clone();
        let default_name = if format == SaveLoadFormat::MolSketchJson {
            self.current_file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|name| match name.rsplit_once('.') {
                    Some((stem, ext)) if !ext.eq_ignore_ascii_case("json") => {
                        format!("{}.{}", stem, format.extension())
                    }
                    _ => name.to_string(),
                })
                .unwrap_or_else(|| format.default_filename().to_string())
        } else {
            format.default_filename().to_string()
        };
        self.save_path_input = base_dir.join(default_name).to_string_lossy().into_owned();
        self.file_dialog_mode = Some(FileDialogMode::SaveAs);
    }

    pub(super) fn open_file_dialog(&mut self, format: SaveLoadFormat, target: OpenTargetMode) {
        self.file_dialog_format = format;
        self.file_open_target = target;
        self.file_dialog_error = None;
        if let Some(parent) = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|d| d.exists())
        {
            self.file_browser_dir = parent.to_path_buf();
        }
        self.save_path_input = self
            .file_browser_dir
            .join(format.default_filename())
            .to_string_lossy()
            .into_owned();
        self.file_dialog_mode = Some(FileDialogMode::Open);
    }

    pub(super) fn quick_save(&mut self, ctx: &Context) -> bool {
        if let Some(path) = self.current_file_path.clone() {
            let path_str = path.to_string_lossy().into_owned();
            let fmt = SaveLoadFormat::from_path(&path_str);
            if matches!(fmt, SaveLoadFormat::Svg | SaveLoadFormat::Pdf | SaveLoadFormat::Png) {
                self.open_save_as_dialog(SaveLoadFormat::MolSketchJson);
                return false;
            }
            if self.ask_before_lossy_save(&path_str, fmt) {
                return false;
            }
            match self.perform_save(&path_str, fmt) {
                Ok(()) => {
                    self.status_msg = format!("Saved {}", path_str);
                    if let Some(action) = self.after_save_action.take() {
                        self.execute_pending_action(action, ctx);
                    }
                    true
                }
                Err(e) => {
                    self.status_msg = format!("Save error: {}", e);
                    self.open_save_as_dialog(fmt);
                    self.file_dialog_error = Some(e);
                    false
                }
            }
        } else {
            self.open_save_as_dialog(SaveLoadFormat::MolSketchJson);
            false
        }
    }

    pub(super) fn ensure_extension(path_str: &str, format: SaveLoadFormat) -> String {
        let trimmed = path_str.trim();
        if trimmed.is_empty() {
            return format.default_filename().to_string();
        }
        if format == SaveLoadFormat::Auto {
            return trimmed.to_string();
        }
        let low = trimmed.to_ascii_lowercase();
        let ext = format.extension();
        let has_ext = match format {
            SaveLoadFormat::MolSketchJson => low.ends_with(".json"),
            SaveLoadFormat::Smiles => low.ends_with(".smi") || low.ends_with(".smiles"),
            _ => low.ends_with(&format!(".{}", ext)),
        };
        if has_ext {
            trimmed.to_string()
        } else {
            format!("{}.{}", trimmed, ext)
        }
    }

    pub(super) fn resolve_save_format(raw_path: &str, format: SaveLoadFormat) -> SaveLoadFormat {
        if format == SaveLoadFormat::Auto {
            SaveLoadFormat::from_path(raw_path)
        } else {
            format
        }
    }

    pub(super) fn content_lost_by(&self, format: SaveLoadFormat) -> Vec<&'static str> {
        format
            .interchange()
            .map(|f| lost_content(&self.doc, f))
            .unwrap_or_default()
    }

    /// Open the content-loss dialog when saving in `format` would drop something.
    pub(super) fn ask_before_lossy_save(&mut self, path: &str, format: SaveLoadFormat) -> bool {
        let format = Self::resolve_save_format(path, format);
        let lost = self.content_lost_by(format);
        if lost.is_empty() {
            return false;
        }
        self.lossy_save = Some(LossySave { path: path.to_string(), format, lost });
        true
    }

    /// Write the document. It only counts as saved when the format keeps all of its content.
    pub(super) fn perform_save(&mut self, raw_path: &str, format: SaveLoadFormat) -> Result<(), String> {
        let resolved_fmt = Self::resolve_save_format(raw_path, format);
        let path_str = Self::ensure_extension(raw_path, resolved_fmt);
        let path = PathBuf::from(&path_str);
        let data = match resolved_fmt {
            SaveLoadFormat::Auto | SaveLoadFormat::MolSketchJson => {
                serde_json::to_string_pretty(&self.doc).map_err(|e| e.to_string())?.into_bytes()
            }
            SaveLoadFormat::MolV2000 => export_mol_v2000(self.doc.page())?.into_bytes(),
            SaveLoadFormat::Sdf => export_sdf(&self.doc)?.into_bytes(),
            SaveLoadFormat::Smiles => export_smiles_file(&self.doc).into_bytes(),
            SaveLoadFormat::Xyz => export_xyz(self.doc.page(), &self.doc.style).into_bytes(),
            SaveLoadFormat::Svg => {
                export_svg(self.doc.page(), &self.doc.style, self.ball_and_stick_3d)?.into_bytes()
            }
            SaveLoadFormat::Pdf => export_pdf(&self.doc, self.ball_and_stick_3d)?,
            SaveLoadFormat::Png => {
                export_png(self.doc.page(), &self.doc.style, self.ball_and_stick_3d, self.png_options)?
            }
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        write_atomic(&path, &data).map_err(|e| e.to_string())?;

        if !matches!(resolved_fmt, SaveLoadFormat::Svg | SaveLoadFormat::Pdf | SaveLoadFormat::Png) {
            if self.content_lost_by(resolved_fmt).is_empty() {
                self.current_file_path = Some(path);
                self.dirty = false;
            }
            self.record_recent_file(&path_str);
        }
        self.save_path_input = path_str;
        Ok(())
    }

    pub(super) fn finish_lossy_save(&mut self, choice: LossChoice) {
        let Some(request) = self.lossy_save.take() else {
            return;
        };
        match choice {
            LossChoice::SaveProject => self.open_save_as_dialog(SaveLoadFormat::MolSketchJson),
            LossChoice::ExportAnyway => {
                match self.perform_save(&request.path, request.format) {
                    Ok(()) => self.status_msg = format!("Exported copy: {}", self.save_path_input),
                    Err(e) => self.status_msg = format!("Save error: {}", e),
                }
                // The document is still unsaved, so ask again before closing or replacing it
                self.pending_confirm = self.after_save_action.take();
            }
            LossChoice::Cancel => self.after_save_action = None,
        }
    }

    /// Fill the MOL text dialog from the current page.
    pub(super) fn refresh_mol_buffer(&mut self) {
        match export_mol_v2000(self.doc.page()) {
            Ok(mol) => {
                self.mol_buffer = mol;
                self.mol_error = None;
            }
            Err(e) => {
                self.mol_buffer.clear();
                self.mol_error = Some(e);
            }
        }
    }

    /// Reminder to append to status messages after copying a SMILES string.
    pub(super) fn smiles_stereo_note(&self) -> &'static str {
        if has_stereochemistry(self.doc.page()) {
            " — stereochemistry is not included"
        } else {
            ""
        }
    }

    pub(super) fn perform_open(
        &mut self,
        raw_path: &str,
        format: SaveLoadFormat,
        target: OpenTargetMode,
    ) -> Result<(), String> {
        let path_str = raw_path.trim().to_string();
        if path_str.is_empty() {
            return Err("Please enter or choose a file path.".into());
        }
        let resolved_fmt = if format == SaveLoadFormat::Auto {
            SaveLoadFormat::from_path(&path_str)
        } else {
            format
        };
        let content = std::fs::read_to_string(&path_str).map_err(|e| e.to_string())?;
        let bl = self.doc.style.bond_length_px();

        match resolved_fmt {
            SaveLoadFormat::Auto | SaveLoadFormat::MolSketchJson => {
                let loaded: Document = serde_json::from_str(&content)
                    .map_err(|e| format!("Invalid CheMol JSON file: {}", e))?;
                match target {
                    OpenTargetMode::ReplaceDocument => {
                        self.doc = loaded;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.current_file_path = Some(PathBuf::from(&path_str));
                        self.dirty = false;
                    }
                    OpenTargetMode::ImportNewPage | OpenTargetMode::AppendCurrentPage => {
                        self.push_undo();
                        let start_idx = self.doc.pages.len();
                        for p in loaded.pages {
                            self.doc.pages.push(p);
                        }
                        self.doc.active_page = start_idx;
                    }
                }
            }
            SaveLoadFormat::MolV2000 => match target {
                OpenTargetMode::ReplaceDocument => {
                    let mut doc = Document::new();
                    doc.style = self.doc.style.clone();
                    import_mol_v2000(&mut doc.pages[0], &content, 410.0, 275.0, bl)?;
                    self.doc = doc;
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.current_file_path = Some(PathBuf::from(&path_str));
                    self.dirty = false;
                }
                OpenTargetMode::ImportNewPage => {
                    self.push_undo();
                    let n = self.doc.pages.len() + 1;
                    let mut page = Page::new(format!("Page {}", n));
                    import_mol_v2000(&mut page, &content, 410.0, 275.0, bl)?;
                    self.doc.pages.push(page);
                    self.doc.active_page = self.doc.pages.len() - 1;
                }
                OpenTargetMode::AppendCurrentPage => {
                    self.push_undo();
                    import_mol_v2000(self.doc.page_mut(), &content, 410.0, 275.0, bl)?;
                }
            },
            SaveLoadFormat::Sdf => {
                let pages = import_sdf(&content, 410.0, 275.0, bl)?;
                match target {
                    OpenTargetMode::ReplaceDocument => {
                        let mut doc = Document::new();
                        doc.style = self.doc.style.clone();
                        doc.pages = pages;
                        doc.active_page = 0;
                        self.doc = doc;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.current_file_path = Some(PathBuf::from(&path_str));
                        self.dirty = false;
                    }
                    OpenTargetMode::ImportNewPage | OpenTargetMode::AppendCurrentPage => {
                        self.push_undo();
                        let start_idx = self.doc.pages.len();
                        self.doc.pages.extend(pages);
                        self.doc.active_page = start_idx;
                    }
                }
            }
            SaveLoadFormat::Smiles => {
                let pages = import_smiles_file(&content, 410.0, 275.0, bl)?;
                match target {
                    OpenTargetMode::ReplaceDocument => {
                        let mut doc = Document::new();
                        doc.style = self.doc.style.clone();
                        doc.pages = pages;
                        doc.active_page = 0;
                        self.doc = doc;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.current_file_path = Some(PathBuf::from(&path_str));
                        self.dirty = false;
                    }
                    OpenTargetMode::ImportNewPage => {
                        self.push_undo();
                        let start_idx = self.doc.pages.len();
                        self.doc.pages.extend(pages);
                        self.doc.active_page = start_idx;
                    }
                    OpenTargetMode::AppendCurrentPage => {
                        self.push_undo();
                        let first_line = content
                            .lines()
                            .map(str::trim)
                            .find(|l| !l.is_empty() && !l.starts_with('#'))
                            .ok_or_else(|| "No SMILES found in file.".to_string())?;
                        import_smiles(self.doc.page_mut(), first_line, 410.0, 275.0, bl)?;
                    }
                }
            }
            SaveLoadFormat::Xyz => match target {
                OpenTargetMode::ReplaceDocument => {
                    let mut doc = Document::new();
                    doc.style = self.doc.style.clone();
                    import_xyz(&mut doc.pages[0], &content, 410.0, 275.0, bl)?;
                    self.doc = doc;
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.current_file_path = Some(PathBuf::from(&path_str));
                    self.dirty = false;
                }
                OpenTargetMode::ImportNewPage => {
                    self.push_undo();
                    let n = self.doc.pages.len() + 1;
                    let mut page = Page::new(format!("Page {}", n));
                    import_xyz(&mut page, &content, 410.0, 275.0, bl)?;
                    self.doc.pages.push(page);
                    self.doc.active_page = self.doc.pages.len() - 1;
                }
                OpenTargetMode::AppendCurrentPage => {
                    self.push_undo();
                    import_xyz(self.doc.page_mut(), &content, 410.0, 275.0, bl)?;
                }
            },
            SaveLoadFormat::Svg | SaveLoadFormat::Pdf | SaveLoadFormat::Png => {
                return Err("SVG, PDF and PNG are export-only image formats.".into());
            }
        }

        if resolved_fmt == SaveLoadFormat::Smiles
            && content.lines().any(|l| !l.trim_start().starts_with('#') && smiles_has_stereo(l))
        {
            self.import_notice = Some(SMILES_STEREO_NOTICE.into());
        }
        self.selected_atoms.clear();
        self.selected_bonds.clear();
        self.selected_objects.clear();
        self.initialized_view = false;
        self.record_recent_file(&path_str);
        Ok(())
    }

    pub fn open_from_command_line(&mut self, path: &str) {
        match self.perform_open(path, SaveLoadFormat::Auto, OpenTargetMode::ReplaceDocument) {
            Ok(()) => self.status_msg = format!("Opened {path}"),
            Err(e) => self.status_msg = format!("Could not open {path}: {e}"),
        }
    }

    pub(super) fn load_sample_molecule(&mut self, name: &str) {
        self.push_undo();
        let page_name = self.doc.page().name.clone();
        if name == "Caffeine" {
            let mut p = build_caffeine_demo(410.0, 275.0);
            p.name = page_name;
            *self.doc.page_mut() = p;
        } else if let Some(&(_, _, smi)) = SAMPLE_MOLECULES.iter().find(|(n, _, _)| *n == name) {
            let mut p = Page::new(page_name);
            let bl = self.doc.style.bond_length_px();
            let _ = import_smiles(&mut p, smi, 410.0, 275.0, bl);
            *self.doc.page_mut() = p;
        }
        self.selected_atoms.clear();
        self.selected_bonds.clear();
        self.selected_objects.clear();
        self.initialized_view = false;
        self.status_msg = format!("Loaded sample molecule: {}", name);
    }

    pub(super) fn request_action(&mut self, action: PendingAction, ctx: &Context) {
        match &action {
            PendingAction::ExitApp => {
                if self.dirty || self.confirm_on_close {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
            PendingAction::DeletePage(idx) => {
                if self.doc.pages.len() <= 1 {
                    return;
                }
                let has_content = self
                    .doc
                    .pages
                    .get(*idx)
                    .map(Self::page_has_content)
                    .unwrap_or(false);
                if has_content {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
            PendingAction::ClearPage | PendingAction::LoadDemo(_) => {
                if self.dirty && Self::page_has_content(self.doc.page()) {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
            PendingAction::NewDocument | PendingAction::OpenDialog | PendingAction::OpenRecent(_) => {
                if self.dirty && self.document_has_content() {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
        }
    }

    pub(super) fn execute_pending_action(&mut self, action: PendingAction, ctx: &Context) {
        match action {
            PendingAction::ExitApp => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            PendingAction::NewDocument => {
                let style = self.doc.style.clone();
                self.doc = Document::new();
                self.doc.style = style;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.selected_atoms.clear();
                self.selected_bonds.clear();
                self.selected_objects.clear();
                self.current_file_path = None;
                self.dirty = false;
                self.initialized_view = false;
                self.status_msg = "Created new blank document".into();
            }
            PendingAction::ClearPage => {
                self.push_undo();
                let name = self.doc.page().name.clone();
                *self.doc.page_mut() = Page::new(name);
                self.selected_atoms.clear();
                self.selected_bonds.clear();
                self.selected_objects.clear();
                self.status_msg = "Cleared current page".into();
            }
            PendingAction::OpenDialog => {
                self.open_file_dialog(SaveLoadFormat::Auto, OpenTargetMode::ReplaceDocument);
            }
            PendingAction::OpenRecent(path) => {
                match self.perform_open(&path, SaveLoadFormat::Auto, OpenTargetMode::ReplaceDocument) {
                    Ok(()) => self.status_msg = format!("Opened {}", path),
                    Err(e) => self.status_msg = format!("Could not open {}: {}", path, e),
                }
            }
            PendingAction::LoadDemo(name) => {
                self.load_sample_molecule(name);
            }
            PendingAction::DeletePage(idx) => {
                if self.doc.pages.len() > 1 && idx < self.doc.pages.len() {
                    self.push_undo();
                    let removed_name = self.doc.pages[idx].name.clone();
                    self.doc.pages.remove(idx);
                    self.doc.active_page = self.doc.active_page.min(self.doc.pages.len() - 1);
                    self.selected_atoms.clear();
                    self.selected_bonds.clear();
                    self.selected_objects.clear();
                    self.status_msg = format!("Deleted {}", removed_name);
                }
            }
        }
    }

    pub(super) fn try_native_file_dialog(
        is_save: bool,
        format: SaveLoadFormat,
        default_path: &str,
    ) -> Option<String> {
        #[cfg(target_os = "linux")]
        {
            let mut cmd = std::process::Command::new("zenity");
            cmd.arg("--file-selection");
            if is_save {
                cmd.arg("--save").arg("--confirm-overwrite");
                cmd.arg(format!("--title=Save as {}", format.label()));
            } else {
                cmd.arg("--title=Open Chemical Structure or Project");
            }
            if !default_path.is_empty() {
                cmd.arg(format!("--filename={}", default_path));
            }
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        return Some(p);
                    }
                }
                return None;
            }
            let mut kcmd = std::process::Command::new("kdialog");
            kcmd.arg(if is_save { "--getsavefilename" } else { "--getopenfilename" });
            kcmd.arg(if default_path.is_empty() { "." } else { default_path });
            if let Ok(out) = kcmd.output() {
                if out.status.success() {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        return Some(p);
                    }
                }
            }
            None
        }
        #[cfg(target_os = "macos")]
        {
            let _ = (format, default_path);
            let script = if is_save {
                "POSIX path of (choose file name)"
            } else {
                "POSIX path of (choose file)"
            };
            let out = std::process::Command::new("osascript")
                .args(["-e", script])
                .output()
                .ok()?;
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
            None
        }
        #[cfg(target_os = "windows")]
        {
            let _ = (format, default_path);
            let ps = if is_save {
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; if ($d.ShowDialog() -eq 'OK') { $d.FileName }"
            } else {
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; if ($d.ShowDialog() -eq 'OK') { $d.FileName }"
            };
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", ps])
                .output()
                .ok()?;
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
            None
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = (is_save, format, default_path);
            None
        }
    }
}
