use super::*;
use crate::view::ui::pages::macro_editor::draft::MacroDraft;

impl MxchroApp {
    pub(super) fn close_editor(&mut self) {
        self.editor = None;
    }

    pub(super) fn sync_editor_interaction(&self, cx: &mut App) {
        if let Some(editor) = &self.editor {
            let interaction_locked = self.capture.is_some() || self.confirmation.is_some();
            editor.update(cx, |editor, cx| {
                editor.set_interaction(self.pending, interaction_locked, cx)
            });
        }
    }

    pub(super) fn open_editor(
        &mut self,
        config: Option<MacroEditDTO>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_capture(cx);
        self.collection_name.close();
        let draft = MacroDraft::new(
            config,
            self.filter.collection_id().map(str::to_owned),
            &self.data.keys,
            &self.data.collections,
            window,
            cx,
        );
        let editor = cx.new(|cx| {
            EditorSession::new(
                draft,
                self.data.keys.clone(),
                self.key_capture.is_some(),
                self.passive_input.is_some(),
                cx,
            )
        });
        cx.subscribe_in(&editor, window, |app, editor, intent, _, cx| {
            if app.editor.as_ref() != Some(editor)
                || app.pending
                || app.capture.is_some()
                || app.confirmation.is_some()
            {
                return;
            }
            match intent {
                EditorIntent::Capture(field) => {
                    app.start_capture(CaptureTarget::Editor(*field), cx)
                }
                EditorIntent::Save { old_key, config } => app.send(
                    Command::SaveMacro {
                        old_key: old_key.clone(),
                        config: config.clone(),
                    },
                    cx,
                ),
                EditorIntent::Cancel => {
                    app.close_editor();
                    cx.notify();
                }
            }
        })
        .detach();
        self.editor = Some(editor);
        self.sync_editor_interaction(cx);
        cx.notify();
    }
}
