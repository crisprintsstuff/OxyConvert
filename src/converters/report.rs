//! Source-level conversion findings, separate from package validation.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingKind {
    Translated,
    Skipped,
    Review,
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub kind: FindingKind,
    pub line: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ConversionReport {
    findings: Vec<Finding>,
    line: Option<usize>,
}

impl ConversionReport {
    pub(super) fn at_line(&mut self, line: usize) {
        self.line = Some(line);
    }

    fn record(&mut self, kind: FindingKind, message: impl Into<String>) {
        self.findings.push(Finding {
            kind,
            line: self.line,
            message: message.into(),
        });
    }

    pub(super) fn translated(&mut self, message: impl Into<String>) {
        self.record(FindingKind::Translated, message);
    }

    pub(super) fn skipped(&mut self, message: impl Into<String>) {
        self.record(FindingKind::Skipped, message);
    }

    pub(super) fn review(&mut self, message: impl Into<String>) {
        self.record(FindingKind::Review, message);
    }

    pub(super) fn finish(&mut self, requested: super::wasm::PluginRuntime) {
        self.line = None;
        if requested == super::wasm::PluginRuntime::Wasm {
            self.review("WebAssembly translation is unavailable for this source. The converted output uses Python.");
        }
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    pub fn translated_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.kind == FindingKind::Translated)
            .count()
    }

    pub fn warnings(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| f.kind != FindingKind::Translated)
    }
}
