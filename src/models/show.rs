use super::simple_placed::simple_placed;

simple_placed!(
    Show,
    ShowNameHistory,
    ShowStatusHistory,
    show_id,
    ShowSave,
    ShowSaveResult,
    ShowChanges,
    show,
    ShowResource,
    from_show,
    "Show",
    "show"
);

impl Show {
    pub(crate) async fn save_as_system(
        target: Option<laravel::str::Uuid>,
        edit: ShowSave,
    ) -> laravel::Result<ShowSaveResult> {
        super::placed::save_as_system(target, edit).await
    }
}
