use crate::model::ProjectDocument;

const MAX_UNDO_DEPTH: usize = 100;

#[derive(Debug, Default)]
pub struct UndoStack {
    undo: Vec<(String, ProjectDocument)>,
    redo: Vec<(String, ProjectDocument)>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, label: impl Into<String>, snapshot: ProjectDocument) {
        self.undo.push((label.into(), snapshot));
        if self.undo.len() > MAX_UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|(l, _)| l.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|(l, _)| l.as_str())
    }

    pub fn undo(&mut self, current: ProjectDocument) -> Option<ProjectDocument> {
        let (label, prev) = self.undo.pop()?;
        self.redo.push((label, current));
        Some(prev)
    }

    pub fn redo(&mut self, current: ProjectDocument) -> Option<ProjectDocument> {
        let (label, next) = self.redo.pop()?;
        self.undo.push((label, current));
        Some(next)
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}
