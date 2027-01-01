use super::simple_placed::simple_placed;

simple_placed!(
    WalkThrough,
    WalkThroughNameHistory,
    WalkThroughStatusHistory,
    walk_through_id,
    WalkThroughSave,
    WalkThroughSaveResult,
    WalkThroughChanges,
    walk_through,
    WalkThroughResource,
    from_walk_through,
    "Walk-through",
    "walk_through"
);

impl WalkThrough {
    pub(crate) async fn save_as_system(
        target: Option<laravel::str::Uuid>,
        edit: WalkThroughSave,
    ) -> laravel::Result<WalkThroughSaveResult> {
        super::placed::save_as_system(target, edit).await
    }
}
