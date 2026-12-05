#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Dòng này không nhập được, hoặc cần người dùng xử lý.
    Error,
    /// Nhập được nhưng đáng chú ý.
    Warning,
    Info,
}

#[derive(Clone, Debug)]
pub struct Issue {
    /// Số dòng trong file CSV (khớp số dòng khi mở bằng Excel). 0 = vấn đề của cả file.
    pub line: usize,
    pub severity: Severity,
    pub message: String,
}

impl Issue {
    pub fn new(line: usize, severity: Severity, message: impl Into<String>) -> Self {
        Self {
            line,
            severity,
            message: message.into(),
        }
    }

    pub fn error(line: usize, message: impl Into<String>) -> Self {
        Self::new(line, Severity::Error, message)
    }

    pub fn warning(line: usize, message: impl Into<String>) -> Self {
        Self::new(line, Severity::Warning, message)
    }

    pub fn info(line: usize, message: impl Into<String>) -> Self {
        Self::new(line, Severity::Info, message)
    }
}

pub fn count(issues: &[Issue], severity: Severity) -> usize {
    issues.iter().filter(|i| i.severity == severity).count()
}